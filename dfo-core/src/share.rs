//! The share code: a whole [`Build`] as one pasteable `DFO…` string, std only.
//!
//! ```text
//! code    = "DFO" base64url_nopad( version:u8 | flags:u8 | payload | crc32_ieee_le:u32 )
//! payload = the packed build (notes and stash left out)
//! ```
//!
//! The payload is a varint stream: a number is a zigzag integer when it is one, and a `1` varint followed by its
//! eight little-endian bytes otherwise; catalogue ids (stars, affix kinds, gems, Legendaries, paths, traits,
//! encounters, imprints, presets) are indices into the frozen [`v1`](self) tables. Version 1 is fixed forever: a data
//! regeneration that changes a frozen table fails [`tests::the_frozen_tables_equal_their_sources`] and forces a v2,
//! while this decoder keeps reading v1.
//!
//! The CRC catches paste damage; it is not a security feature. Input over 8 KiB of text or 4 KiB decoded is
//! [`ShareFault::TooLong`], checked before any allocation. No compression in v1: flag bit 0 is reserved for deflate
//! and must be 0 here.
//!
//! The memo in [`crate::evaluate`] uses its own fixed-width exact packer (a key is compared, never shipped); this one
//! spends bytes on varints because a code is read by a human and by a chat client. Both are exact; neither hashes.

use crate::build::{
    Build, CareerField, CareerRecord, CharacterSpec, Enchantment, FirmamentSpec, Gear, Gender,
    ItemSpec, Line, Origin, Param, RaceId, Rarity, SavedVitals, Sky, Slot,
};
use crate::scenario::{
    CoreRules, EncounterId, GameBuild, Hands, RefFoe, ScenarioSpec, Swing, TargetSpec, Trait,
};
use crate::share_tables::*;
use crate::sidebar::Fact;

/// The text prefix.
pub const PREFIX: &str = "DFO";
/// The wire format version this encoder writes and this decoder accepts.
pub const VERSION: u8 = 1;
/// Flag bit 0 ("deflate") is reserved in v1 and must be 0.
pub const FLAG_DEFLATE: u8 = 1;

const MAX_TEXT: usize = 8 * 1024;
const MAX_BYTES: usize = 4 * 1024;
const MAX_STRING: usize = 256;

/// Why a code cannot be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ShareFault {
    /// The text does not start with [`PREFIX`].
    Prefix,
    /// The body is not base64url without padding.
    Base64,
    /// The text or the decoded bytes exceed the caps.
    TooLong,
    /// The stream ends before the build does.
    Truncated,
    /// The CRC-32 does not match.
    Checksum,
    /// A version this decoder does not know.
    UnknownVersion(u8),
    /// A flag bit v1 does not use is set.
    Flags(u8),
    /// A catalogue index or a count is outside its table.
    Table(&'static str, u32),
    /// Bytes remain after the build's last field.
    Trailing,
    /// A varint is overlong or has a stray high bit.
    BadVarint,
    /// A text field is not valid UTF-8.
    Utf8,
}

impl ShareFault {
    pub fn message(&self) -> String {
        match self {
            ShareFault::Prefix => format!("a share code starts with \"{PREFIX}\""),
            ShareFault::Base64 => {
                "the share code has a character base64url does not use".to_owned()
            }
            ShareFault::TooLong => "the share code is too long".to_owned(),
            ShareFault::Truncated => "the share code ends early".to_owned(),
            ShareFault::Checksum => "the share code was damaged in transit".to_owned(),
            ShareFault::UnknownVersion(v) => {
                format!("share code version {v} is newer than this build")
            }
            ShareFault::Flags(flags) => format!("share code flags {flags:#04x} are not used by v1"),
            ShareFault::Table(table, index) => format!("{table} index {index} is out of range"),
            ShareFault::Trailing => "bytes remain after the build".to_owned(),
            ShareFault::BadVarint => "a packed number is malformed".to_owned(),
            ShareFault::Utf8 => "a text field is not valid UTF-8".to_owned(),
        }
    }
}

// ─── the frozen v1 tables ───────────────────────────────────────────

/// The Firmament star keys, v1 (frozen).
pub fn v1_nodes() -> &'static [&'static str] {
    V1_NODES
}

/// The affix kind names, v1 (frozen).
pub fn v1_affixes() -> &'static [&'static str] {
    V1_AFFIXES
}

/// Every gem id (grade-prefixed included), v1 (frozen).
pub fn v1_gems() -> &'static [&'static str] {
    V1_GEMS
}

/// The Legendary record ids, v1 (frozen).
pub fn v1_legendaries() -> &'static [&'static str] {
    V1_LEGENDARIES
}

/// The martial path keys, v1 (frozen).
pub fn v1_paths() -> &'static [&'static str] {
    V1_PATHS
}

/// The boss trait keys, v1 (frozen).
pub fn v1_traits() -> &'static [&'static str] {
    V1_TRAITS
}

/// The encounter ids, v1 (frozen).
pub fn v1_encounters() -> &'static [&'static str] {
    V1_ENCOUNTERS
}

/// The weapon imprint ids, v1 (frozen).
pub fn v1_imprints() -> &'static [&'static str] {
    V1_IMPRINTS
}

/// The Firmament preset ids, v1 (frozen).
pub fn v1_presets() -> &'static [&'static str] {
    V1_PRESETS
}

// ─── encode ────────────────────────────────────────────────────────

/// Encode a build. Defined for any `Build`; an edit the wire refuses simply fails to [`decode`].
/// Encode a build. The build is canonicalized first ([`crate::build::canonical`]), so two builds the model
/// cannot tell apart share one code, and this refuses anything [`decode`] would: a text over the cap, a
/// count past its limit, or a payload over 4 KiB.
pub fn encode(build: &Build) -> Result<String, ShareFault> {
    let build = crate::build::canonical(build);
    let mut w = Writer::default();
    write_build(&mut w, &build);
    if let Some(fault) = w.fault {
        return Err(fault);
    }
    let mut body = Vec::with_capacity(w.bytes.len() + 6);
    body.push(VERSION);
    body.push(0); // flags
    body.extend_from_slice(&w.bytes);
    if body.len() > MAX_BYTES {
        return Err(ShareFault::TooLong);
    }
    let crc = crc32(&body);
    body.extend_from_slice(&crc.to_le_bytes());
    Ok(format!("{PREFIX}{}", base64_encode(&body)))
}

#[derive(Default)]
struct Writer {
    bytes: Vec<u8>,
    /// The first refusal the build would hit on decode; further writes are harmless.
    fault: Option<ShareFault>,
}

impl Writer {
    fn varint(&mut self, mut value: u64) {
        loop {
            let byte = (value & 0x7f) as u8;
            value >>= 7;
            if value == 0 {
                self.bytes.push(byte);
                return;
            }
            self.bytes.push(byte | 0x80);
        }
    }

    fn zigzag(&mut self, value: i64) {
        self.varint(((value << 1) ^ (value >> 63)) as u64);
    }

    /// An integral number as a zigzag varint shifted one bit; every non-integral (or too large) number as
    /// `1` then its eight exact bytes.
    fn num(&mut self, value: f64) {
        if value.is_finite() && value.fract() == 0.0 && value.abs() < 4.0e18 {
            let integer = value as i64;
            if (integer as f64) == value {
                let zigzag = ((integer << 1) ^ (integer >> 63)) as u64;
                if zigzag <= u64::MAX >> 1 {
                    self.varint(zigzag << 1);
                    return;
                }
            }
        }
        self.varint(1);
        self.bytes.extend_from_slice(&value.to_bits().to_le_bytes());
    }

    fn opt_num(&mut self, value: Option<f64>) {
        match value {
            Some(v) => {
                self.varint(1);
                self.num(v);
            }
            None => self.varint(0),
        }
    }

    fn boolean(&mut self, value: bool) {
        self.bytes.push(u8::from(value));
    }

    fn count(&mut self, count: usize) {
        if count > MAX_BYTES {
            self.refuse(ShareFault::Table("count", count as u32));
        }
        self.varint(count as u64);
    }

    /// A count the decoder caps at `max`; a larger one would be `Table` on the way back, so refuse it here.
    fn count_max(&mut self, count: usize, max: usize, name: &'static str) {
        if count > max {
            self.refuse(ShareFault::Table(name, count as u32));
        }
        self.varint(count as u64);
    }

    fn text(&mut self, text: &str) {
        if text.len() > MAX_STRING {
            self.refuse(ShareFault::Table("string", text.len() as u32));
        }
        self.varint(text.len() as u64);
        self.bytes.extend_from_slice(text.as_bytes());
    }

    fn refuse(&mut self, fault: ShareFault) {
        if self.fault.is_none() {
            self.fault = Some(fault);
        }
    }

    /// A catalogue id: its index plus one, or `0` and the raw string when the id is not in the table.
    fn key(&mut self, table: &'static [&'static str], id: &str) {
        match table.iter().position(|candidate| *candidate == id) {
            Some(index) => self.varint(index as u64 + 1),
            None => {
                self.varint(0);
                self.text(id);
            }
        }
    }
}

fn write_build(w: &mut Writer, build: &Build) {
    w.text(&build.name);
    write_character(w, &build.character);
    w.count(build.gear.slots.len());
    for (slot, item) in &build.gear.slots {
        w.varint(u64::from(slot.0));
        write_item(w, item);
    }
    write_firmament(w, &build.firmament);
    write_scenario(w, &build.scenario);
}

fn write_character(w: &mut Writer, c: &CharacterSpec) {
    w.num(c.level);
    w.varint(u64::from(c.race.0));
    w.varint(match c.gender {
        Gender::Male => 0,
        Gender::Female => 1,
    });
    match &c.career {
        Some(career) => {
            w.varint(1);
            w.text(&career.name);
            w.count_max(career.fields.len(), 17, "career field");
            for (field, value) in &career.fields {
                w.varint(career_field_index(*field) as u64);
                w.num(*value);
            }
        }
        None => w.varint(0),
    }
    for value in c.stats {
        w.num(value);
    }
    for value in c.skills {
        w.num(value);
    }
    w.boolean(c.master_skills);
    w.count_max(c.mastered.len(), 35, "mastered");
    for id in &c.mastered {
        w.varint(u64::from(*id));
    }
    match &c.martial_path {
        Some(path) => {
            w.varint(1);
            w.key(v1_paths(), path);
        }
        None => w.varint(0),
    }
    w.boolean(c.online);
    w.num(c.reflexes);
    for fact in [
        c.vitals.max_health,
        c.vitals.max_magicka,
        c.vitals.health,
        c.vitals.magicka,
        c.vitals.spell_point_bitfield,
        c.vitals.hit_points_per_level,
    ] {
        w.opt_num(fact.value());
    }
    w.opt_num(c.renown);
}

fn write_item(w: &mut Writer, item: &ItemSpec) {
    w.varint(u64::from(item.template));
    w.varint(u64::from(item.material));
    w.varint(match item.rarity {
        Rarity::Common => 0,
        Rarity::Magic => 1,
        Rarity::Rare => 2,
        Rarity::Legendary => 3,
    });
    match &item.record {
        Some(record) => {
            w.varint(1);
            w.key(v1_legendaries(), record);
        }
        None => w.varint(0),
    }
    w.count_max(item.lines.len(), 16, "lines");
    for line in &item.lines {
        w.key(v1_affixes(), line.kind.as_str());
        match &line.param {
            None => w.varint(0),
            Some(Param::Name(name)) => {
                w.varint(1);
                w.text(name);
            }
            Some(Param::Id(id)) => {
                w.varint(2);
                w.num(*id);
            }
        }
        w.num(line.value);
    }
    w.count_max(item.sockets.len(), 8, "sockets");
    for gem in &item.sockets {
        match gem {
            Some(gem) => {
                w.varint(1);
                w.key(v1_gems(), gem);
            }
            None => w.varint(0),
        }
    }
    w.count_max(item.enchantments.len(), 10, "enchantments");
    for enchantment in &item.enchantments {
        w.zigzag(i64::from(enchantment.kind));
        w.zigzag(i64::from(enchantment.param));
    }
    w.count_max(item.imprints.len(), 8, "imprints");
    for imprint in &item.imprints {
        w.key(v1_imprints(), imprint);
    }
    match item.condition {
        Some((current, max)) => {
            w.varint(1);
            w.num(current);
            w.num(max);
        }
        None => w.varint(0),
    }
    match &item.name {
        Some(name) => {
            w.varint(1);
            w.text(name);
        }
        None => w.varint(0),
    }
    w.varint(match item.origin {
        Origin::Minted => 0,
        Origin::Imported => 1,
    });
}

fn write_firmament(w: &mut Writer, f: &FirmamentSpec) {
    match &f.sky {
        Sky::Unknown => w.varint(0),
        Sky::Tree(tree) => {
            w.varint(1);
            match &tree.start {
                Some(start) => {
                    w.varint(1);
                    w.key(v1_nodes(), start);
                }
                None => w.varint(0),
            }
            w.count_max(tree.keys.len(), v1_nodes().len(), "tree keys");
            for key in &tree.keys {
                w.key(v1_nodes(), key);
            }
        }
    }
    w.key(v1_presets(), &f.preset);
    match f.budget {
        Some(budget) => {
            w.varint(1);
            w.num(budget.stars);
            w.num(budget.craft);
        }
        None => w.varint(0),
    }
}

fn write_scenario(w: &mut Writer, s: &ScenarioSpec) {
    match &s.target {
        TargetSpec::Reference { preset, level } => {
            w.varint(0);
            w.varint(match preset {
                RefFoe::Soft => 0,
                RefFoe::Tough => 1,
                RefFoe::Armoured => 2,
                RefFoe::Human => 3,
            });
            w.opt_num(*level);
        }
        TargetSpec::Boss {
            level,
            health,
            armor,
            traits,
            mobile,
        } => {
            w.varint(1);
            w.num(*level);
            w.num(*health);
            w.num(*armor);
            write_traits(w, traits);
            match mobile {
                Some(mobile) => {
                    w.varint(1);
                    w.varint(u64::from(*mobile));
                }
                None => w.varint(0),
            }
        }
        TargetSpec::Gate {
            level,
            players,
            blow_x,
            health,
            traits,
        } => {
            w.varint(2);
            w.opt_num(*level);
            w.num(*players);
            w.num(*blow_x);
            w.opt_num(*health);
            write_traits(w, traits);
        }
        TargetSpec::Encounter {
            id,
            level,
            players,
            traits,
        } => {
            w.varint(3);
            w.key(v1_encounters(), id.as_str());
            w.opt_num(*level);
            w.num(*players);
            write_traits(w, traits);
        }
    }
    w.varint(match s.core {
        CoreRules::Overhaul => 0,
        CoreRules::Classic => 1,
    });
    w.varint(match s.game_build {
        GameBuild::B14512 => 0,
        GameBuild::B14631 => 1,
    });
    w.boolean(s.rri);
    write_traits(w, &s.traits);
    w.num(s.health);
    w.varint(match s.swing {
        Swing::Random => 0,
        Swing::StrikeLeft => 1,
        Swing::StrikeRight => 2,
        Swing::StrikeUp => 3,
        Swing::StrikeDownRight => 4,
        Swing::StrikeDownLeft => 5,
        Swing::StrikeDown => 6,
    });
    w.boolean(s.crit_damage);
    w.boolean(s.passive_on);
    w.num(s.stacks);
    w.boolean(s.rhythm);
    w.boolean(s.unaware);
    w.boolean(s.first_blow);
    w.num(s.health_share);
    w.num(s.attacker_health_share);
    w.num(s.backstab_uptime);
    w.varint(match s.hands {
        Hands::Main => 0,
        Hands::Dual => 1,
        Hands::Pair => 2,
    });
    w.boolean(s.bow_spam);
    w.num(s.potency_pct);
    w.num(s.pierce);
}

fn write_traits(w: &mut Writer, traits: &[Trait]) {
    w.count_max(traits.len(), v1_traits().len(), "traits");
    for trait_ in traits {
        w.key(v1_traits(), trait_.as_str());
    }
}

// ─── the career field order ────────────────────────────────────────

const CAREER_FIELDS: [CareerField; 17] = [
    CareerField::ResistanceFlags,
    CareerField::ImmunityFlags,
    CareerField::LowToleranceFlags,
    CareerField::CriticalWeaknessFlags,
    CareerField::AttackModifierFlags,
    CareerField::WeaponArmorShieldsBitfield,
    CareerField::SpellAbsorptionFlags,
    CareerField::HitPointsPerLevel,
    CareerField::AbilityFlagsAndSpellPointsBitfield,
    CareerField::Strength,
    CareerField::Intelligence,
    CareerField::Willpower,
    CareerField::Agility,
    CareerField::Endurance,
    CareerField::Personality,
    CareerField::Speed,
    CareerField::Luck,
];

fn career_field_index(field: CareerField) -> usize {
    CAREER_FIELDS
        .iter()
        .position(|candidate| *candidate == field)
        .expect("every CareerField is in the v1 order")
}

// ─── decode ────────────────────────────────────────────────────────

/// Decode a share code. Runs no validation; the caller runs [`crate::build::validate`].
pub fn decode(code: &str) -> Result<Build, ShareFault> {
    if code.len() > MAX_TEXT {
        return Err(ShareFault::TooLong);
    }
    let body = code.strip_prefix(PREFIX).ok_or(ShareFault::Prefix)?;
    let bytes = base64_decode(body)?;
    if bytes.len() > MAX_BYTES {
        return Err(ShareFault::TooLong);
    }
    if bytes.len() < 6 {
        return Err(ShareFault::Truncated);
    }
    // The CRC covers everything but itself, so it is checked before the version and flags: a damaged frame is
    // `Checksum`, not a misleading `UnknownVersion`/`Flags` read out of a corrupt byte.
    let (covered, crc_bytes) = bytes.split_at(bytes.len() - 4);
    let expected = u32::from_le_bytes(crc_bytes.try_into().map_err(|_| ShareFault::Truncated)?);
    if crc32(covered) != expected {
        return Err(ShareFault::Checksum);
    }
    let (version, rest) = covered.split_first().ok_or(ShareFault::Truncated)?;
    if *version != VERSION {
        return Err(ShareFault::UnknownVersion(*version));
    }
    let (flags, payload) = rest.split_first().ok_or(ShareFault::Truncated)?;
    if *flags != 0 {
        return Err(ShareFault::Flags(*flags));
    }
    let mut r = Reader {
        bytes: payload,
        at: 0,
    };
    let build = read_build(&mut r)?;
    if r.at != r.bytes.len() {
        return Err(ShareFault::Trailing);
    }
    Ok(build)
}

struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    fn byte(&mut self) -> Result<u8, ShareFault> {
        let byte = *self.bytes.get(self.at).ok_or(ShareFault::Truncated)?;
        self.at += 1;
        Ok(byte)
    }

    fn varint(&mut self) -> Result<u64, ShareFault> {
        let mut value: u64 = 0;
        let mut shift = 0;
        loop {
            let byte = self.byte()?;
            if shift >= 64 {
                return Err(ShareFault::BadVarint);
            }
            // The ninth byte (shift 63) may carry only one value bit; a stray high bit there or a tenth byte
            // would silently wrap, so both are refused.
            if shift == 63 && byte & 0x7f > 1 {
                return Err(ShareFault::BadVarint);
            }
            value |= u64::from(byte & 0x7f) << shift;
            if byte & 0x80 == 0 {
                // A continuation byte that adds nothing (leading zero groups) is an overlong encoding.
                if shift > 0 && byte == 0 {
                    return Err(ShareFault::BadVarint);
                }
                return Ok(value);
            }
            shift += 7;
        }
    }

    fn zigzag(&mut self) -> Result<i64, ShareFault> {
        let raw = self.varint()?;
        Ok(((raw >> 1) as i64) ^ -((raw & 1) as i64))
    }

    fn num(&mut self) -> Result<f64, ShareFault> {
        let tag = self.varint()?;
        if tag == 1 {
            let bytes: [u8; 8] = self
                .bytes
                .get(self.at..self.at + 8)
                .ok_or(ShareFault::Truncated)?
                .try_into()
                .map_err(|_| ShareFault::Truncated)?;
            self.at += 8;
            return Ok(f64::from_bits(u64::from_le_bytes(bytes)));
        }
        if tag & 1 == 1 {
            return Err(ShareFault::Table("number", tag as u32));
        }
        let zigzag = tag >> 1;
        Ok((((zigzag >> 1) as i64) ^ -((zigzag & 1) as i64)) as f64)
    }

    fn opt_num(&mut self) -> Result<Option<f64>, ShareFault> {
        match self.varint()? {
            0 => Ok(None),
            1 => Ok(Some(self.num()?)),
            tag => Err(ShareFault::Table("option", tag as u32)),
        }
    }

    fn boolean(&mut self) -> Result<bool, ShareFault> {
        match self.byte()? {
            0 => Ok(false),
            1 => Ok(true),
            other => Err(ShareFault::Table("bool", u32::from(other))),
        }
    }

    fn count(&mut self) -> Result<usize, ShareFault> {
        let count = self.varint()?;
        if count > MAX_BYTES as u64 {
            return Err(ShareFault::Table("count", count as u32));
        }
        Ok(count as usize)
    }

    fn text(&mut self) -> Result<String, ShareFault> {
        let len = self.varint()?;
        if len > MAX_STRING as u64 {
            return Err(ShareFault::Table("string", len as u32));
        }
        let len = len as usize;
        let slice = self
            .bytes
            .get(self.at..self.at + len)
            .ok_or(ShareFault::Truncated)?;
        self.at += len;
        String::from_utf8(slice.to_vec()).map_err(|_| ShareFault::Utf8)
    }

    fn key(
        &mut self,
        table: &'static [&'static str],
        name: &'static str,
    ) -> Result<String, ShareFault> {
        match self.varint()? {
            0 => self.text(),
            index => {
                let at = (index - 1) as usize;
                table
                    .get(at)
                    .map(|id| (*id).to_owned())
                    .ok_or(ShareFault::Table(name, index as u32))
            }
        }
    }
}

fn read_build(r: &mut Reader) -> Result<Build, ShareFault> {
    let name = r.text()?;
    let character = read_character(r)?;
    let mut gear = Gear::empty();
    let mut last_slot: Option<u8> = None;
    for _ in 0..r.count()? {
        let slot = u8::try_from(r.varint()?).map_err(|_| ShareFault::Table("slot", 0))?;
        // Slots travel in ascending order, one piece each: a duplicate or an out-of-order slot is not a build
        // this encoder writes, so it is refused rather than silently collapsing in the map.
        if last_slot.is_some_and(|last| slot <= last) {
            return Err(ShareFault::Table("slot order", u32::from(slot)));
        }
        last_slot = Some(slot);
        gear.slots.insert(Slot(slot), read_item(r)?);
    }
    let firmament = read_firmament(r)?;
    let scenario = read_scenario(r)?;
    Ok(Build {
        name,
        notes: String::new(),
        character,
        gear,
        firmament,
        scenario,
        stash: Vec::new(),
    })
}

fn read_character(r: &mut Reader) -> Result<CharacterSpec, ShareFault> {
    let level = r.num()?;
    let race = RaceId(u8::try_from(r.varint()?).map_err(|_| ShareFault::Table("race", 0))?);
    let gender = match r.varint()? {
        0 => Gender::Male,
        1 => Gender::Female,
        other => return Err(ShareFault::Table("gender", other as u32)),
    };
    let career = match r.varint()? {
        0 => None,
        1 => {
            let name = r.text()?;
            let count = r.count()?;
            if count > CAREER_FIELDS.len() {
                return Err(ShareFault::Table("career field", count as u32));
            }
            let mut fields = std::collections::BTreeMap::new();
            for _ in 0..count {
                let index = r.varint()?;
                let field = CAREER_FIELDS
                    .get(index as usize)
                    .copied()
                    .ok_or(ShareFault::Table("career field", index as u32))?;
                fields.insert(field, r.num()?);
            }
            Some(CareerRecord { name, fields })
        }
        other => return Err(ShareFault::Table("career", other as u32)),
    };
    let mut stats = [0.0; 8];
    for value in &mut stats {
        *value = r.num()?;
    }
    let mut skills = [0.0; 35];
    for value in &mut skills {
        *value = r.num()?;
    }
    let master_skills = r.boolean()?;
    let mastered_count = r.count()?;
    if mastered_count > 35 {
        return Err(ShareFault::Table("mastered", mastered_count as u32));
    }
    let mut mastered = Vec::with_capacity(mastered_count);
    for _ in 0..mastered_count {
        mastered.push(u8::try_from(r.varint()?).map_err(|_| ShareFault::Table("mastered", 0))?);
    }
    let martial_path = match r.varint()? {
        0 => None,
        1 => Some(r.key(v1_paths(), "path")?),
        other => return Err(ShareFault::Table("path", other as u32)),
    };
    let online = r.boolean()?;
    let reflexes = r.num()?;
    let vitals = SavedVitals {
        max_health: fact(r.opt_num()?),
        max_magicka: fact(r.opt_num()?),
        health: fact(r.opt_num()?),
        magicka: fact(r.opt_num()?),
        spell_point_bitfield: fact(r.opt_num()?),
        hit_points_per_level: fact(r.opt_num()?),
    };
    let renown = r.opt_num()?;
    Ok(CharacterSpec {
        level,
        race,
        gender,
        career,
        stats,
        skills,
        master_skills,
        mastered,
        martial_path,
        online,
        reflexes,
        vitals,
        renown,
    })
}

fn fact(value: Option<f64>) -> Fact {
    value.map_or(Fact::Unknown, Fact::Known)
}

fn read_item(r: &mut Reader) -> Result<ItemSpec, ShareFault> {
    let template = u16::try_from(r.varint()?).map_err(|_| ShareFault::Table("template", 0))?;
    let material = u16::try_from(r.varint()?).map_err(|_| ShareFault::Table("material", 0))?;
    let rarity = match r.varint()? {
        0 => Rarity::Common,
        1 => Rarity::Magic,
        2 => Rarity::Rare,
        3 => Rarity::Legendary,
        other => return Err(ShareFault::Table("rarity", other as u32)),
    };
    let record = match r.varint()? {
        0 => None,
        1 => Some(r.key(v1_legendaries(), "legendary")?),
        other => return Err(ShareFault::Table("legendary", other as u32)),
    };
    let line_count = r.count()?;
    if line_count > 16 {
        return Err(ShareFault::Table("lines", line_count as u32));
    }
    let mut lines = Vec::with_capacity(line_count);
    for _ in 0..line_count {
        let kind = r.key(v1_affixes(), "affix kind")?;
        let kind =
            crate::build::AffixKind::from_name(&kind).ok_or(ShareFault::Table("affix kind", 0))?;
        let param = match r.varint()? {
            0 => None,
            1 => Some(Param::Name(r.text()?)),
            2 => Some(Param::Id(r.num()?)),
            other => return Err(ShareFault::Table("param", other as u32)),
        };
        lines.push(Line {
            kind,
            param,
            value: r.num()?,
        });
    }
    let socket_count = r.count()?;
    if socket_count > 8 {
        return Err(ShareFault::Table("sockets", socket_count as u32));
    }
    let mut sockets = Vec::with_capacity(socket_count);
    for _ in 0..socket_count {
        sockets.push(match r.varint()? {
            0 => None,
            1 => Some(r.key(v1_gems(), "gem")?),
            other => return Err(ShareFault::Table("socket", other as u32)),
        });
    }
    let enchantment_count = r.count()?;
    if enchantment_count > 10 {
        return Err(ShareFault::Table("enchantments", enchantment_count as u32));
    }
    let mut enchantments = Vec::with_capacity(enchantment_count);
    for _ in 0..enchantment_count {
        let kind = r.zigzag()?;
        let param = r.zigzag()?;
        let kind = i16::try_from(kind).map_err(|_| ShareFault::Table("enchantment", 0))?;
        let param = i16::try_from(param).map_err(|_| ShareFault::Table("enchantment", 0))?;
        enchantments.push(Enchantment { kind, param });
    }
    let imprint_count = r.count()?;
    if imprint_count > 8 {
        return Err(ShareFault::Table("imprints", imprint_count as u32));
    }
    let mut imprints = Vec::with_capacity(imprint_count);
    for _ in 0..imprint_count {
        imprints.push(r.key(v1_imprints(), "imprint")?);
    }
    let condition = match r.varint()? {
        0 => None,
        1 => Some((r.num()?, r.num()?)),
        other => return Err(ShareFault::Table("condition", other as u32)),
    };
    let name = match r.varint()? {
        0 => None,
        1 => Some(r.text()?),
        other => return Err(ShareFault::Table("item name", other as u32)),
    };
    let origin = match r.varint()? {
        0 => Origin::Minted,
        1 => Origin::Imported,
        other => return Err(ShareFault::Table("origin", other as u32)),
    };
    Ok(ItemSpec {
        template,
        material,
        rarity,
        record,
        lines,
        sockets,
        enchantments,
        imprints,
        condition,
        name,
        origin,
    })
}

fn read_firmament(r: &mut Reader) -> Result<FirmamentSpec, ShareFault> {
    let sky = match r.varint()? {
        0 => Sky::Unknown,
        1 => {
            let start = match r.varint()? {
                0 => None,
                1 => Some(r.key(v1_nodes(), "node")?),
                other => return Err(ShareFault::Table("tree start", other as u32)),
            };
            let count = r.count()?;
            if count > v1_nodes().len() {
                return Err(ShareFault::Table("tree keys", count as u32));
            }
            let mut keys = Vec::with_capacity(count);
            for _ in 0..count {
                keys.push(r.key(v1_nodes(), "node")?);
            }
            Sky::Tree(crate::firmament_law::Tree { start, keys })
        }
        other => return Err(ShareFault::Table("sky", other as u32)),
    };
    let preset = r.key(v1_presets(), "preset")?;
    let budget = match r.varint()? {
        0 => None,
        1 => Some(crate::forge::Budget::new(r.num()?, r.num()?)),
        other => return Err(ShareFault::Table("budget", other as u32)),
    };
    Ok(FirmamentSpec {
        sky,
        preset,
        budget,
    })
}

fn read_traits(r: &mut Reader) -> Result<Vec<Trait>, ShareFault> {
    let count = r.count()?;
    if count > v1_traits().len() {
        return Err(ShareFault::Table("traits", count as u32));
    }
    let mut traits = Vec::with_capacity(count);
    for _ in 0..count {
        let name = r.key(v1_traits(), "trait")?;
        let trait_ = Trait::from_name(&name).ok_or(ShareFault::Table("trait", 0))?;
        traits.push(trait_);
    }
    Ok(traits)
}

fn read_scenario(r: &mut Reader) -> Result<ScenarioSpec, ShareFault> {
    let target = match r.varint()? {
        0 => {
            let preset = match r.varint()? {
                0 => RefFoe::Soft,
                1 => RefFoe::Tough,
                2 => RefFoe::Armoured,
                3 => RefFoe::Human,
                other => return Err(ShareFault::Table("ref foe", other as u32)),
            };
            TargetSpec::Reference {
                preset,
                level: r.opt_num()?,
            }
        }
        1 => TargetSpec::Boss {
            level: r.num()?,
            health: r.num()?,
            armor: r.num()?,
            traits: read_traits(r)?,
            mobile: match r.varint()? {
                0 => None,
                1 => Some(u16::try_from(r.varint()?).map_err(|_| ShareFault::Table("mobile", 0))?),
                other => return Err(ShareFault::Table("mobile", other as u32)),
            },
        },
        2 => TargetSpec::Gate {
            level: r.opt_num()?,
            players: r.num()?,
            blow_x: r.num()?,
            health: r.opt_num()?,
            traits: read_traits(r)?,
        },
        3 => {
            let name = r.key(v1_encounters(), "encounter")?;
            let id = EncounterId::from_name(&name).ok_or(ShareFault::Table("encounter", 0))?;
            TargetSpec::Encounter {
                id,
                level: r.opt_num()?,
                players: r.num()?,
                traits: read_traits(r)?,
            }
        }
        other => return Err(ShareFault::Table("target", other as u32)),
    };
    let core = match r.varint()? {
        0 => CoreRules::Overhaul,
        1 => CoreRules::Classic,
        other => return Err(ShareFault::Table("core", other as u32)),
    };
    let game_build = match r.varint()? {
        0 => GameBuild::B14512,
        1 => GameBuild::B14631,
        other => return Err(ShareFault::Table("game build", other as u32)),
    };
    let rri = r.boolean()?;
    let traits = read_traits(r)?;
    let health = r.num()?;
    let swing = match r.varint()? {
        0 => Swing::Random,
        1 => Swing::StrikeLeft,
        2 => Swing::StrikeRight,
        3 => Swing::StrikeUp,
        4 => Swing::StrikeDownRight,
        5 => Swing::StrikeDownLeft,
        6 => Swing::StrikeDown,
        other => return Err(ShareFault::Table("swing", other as u32)),
    };
    let crit_damage = r.boolean()?;
    let passive_on = r.boolean()?;
    let stacks = r.num()?;
    let rhythm = r.boolean()?;
    let unaware = r.boolean()?;
    let first_blow = r.boolean()?;
    let health_share = r.num()?;
    let attacker_health_share = r.num()?;
    let backstab_uptime = r.num()?;
    let hands = match r.varint()? {
        0 => Hands::Main,
        1 => Hands::Dual,
        2 => Hands::Pair,
        other => return Err(ShareFault::Table("hands", other as u32)),
    };
    let bow_spam = r.boolean()?;
    let potency_pct = r.num()?;
    let pierce = r.num()?;
    Ok(ScenarioSpec {
        target,
        core,
        game_build,
        rri,
        traits,
        health,
        swing,
        crit_damage,
        passive_on,
        stacks,
        rhythm,
        unaware,
        first_blow,
        health_share,
        attacker_health_share,
        backstab_uptime,
        hands,
        bow_spam,
        potency_pct,
        pierce,
    })
}

// ─── base64url (no padding) ───────────────────────────────────────

const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

fn base64_encode(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b0 = u32::from(chunk[0]);
        let b1 = chunk.get(1).copied().map_or(0, u32::from);
        let b2 = chunk.get(2).copied().map_or(0, u32::from);
        let triple = (b0 << 16) | (b1 << 8) | b2;
        out.push(ALPHABET[(triple >> 18) as usize & 0x3f] as char);
        out.push(ALPHABET[(triple >> 12) as usize & 0x3f] as char);
        if chunk.len() > 1 {
            out.push(ALPHABET[(triple >> 6) as usize & 0x3f] as char);
        }
        if chunk.len() > 2 {
            out.push(ALPHABET[triple as usize & 0x3f] as char);
        }
    }
    out
}

fn base64_decode(text: &str) -> Result<Vec<u8>, ShareFault> {
    // A base64url body is 0, 2 or 3 characters past a multiple of four; one leftover character cannot decode.
    if text.len() % 4 == 1 {
        return Err(ShareFault::Base64);
    }
    let mut out = Vec::with_capacity(text.len() / 4 * 3 + 3);
    let mut acc: u32 = 0;
    let mut bits = 0u32;
    for byte in text.bytes() {
        let value = match byte {
            b'A'..=b'Z' => byte - b'A',
            b'a'..=b'z' => byte - b'a' + 26,
            b'0'..=b'9' => byte - b'0' + 52,
            b'-' => 62,
            b'_' => 63,
            _ => return Err(ShareFault::Base64),
        };
        acc = (acc << 6) | u32::from(value);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
        }
    }
    // Canonical base64: the unused trailing bits must be zero. Without this a flipped padding bit would decode to
    // the same bytes, so the "every single-bit flip is refused" promise would not hold.
    if bits > 0 && acc & ((1u32 << bits) - 1) != 0 {
        return Err(ShareFault::Base64);
    }
    Ok(out)
}

// ─── CRC-32 (IEEE) ────────────────────────────────────────────────

const fn crc_table() -> [u32; 256] {
    let mut table = [0u32; 256];
    let mut i = 0;
    while i < 256 {
        let mut value = i as u32;
        let mut bit = 0;
        while bit < 8 {
            value = if value & 1 == 1 {
                0xedb8_8320 ^ (value >> 1)
            } else {
                value >> 1
            };
            bit += 1;
        }
        table[i] = value;
        i += 1;
    }
    table
}

static CRC_TABLE: [u32; 256] = crc_table();

fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = 0xffff_ffffu32;
    for byte in bytes {
        crc = CRC_TABLE[((crc ^ u32::from(*byte)) & 0xff) as usize] ^ (crc >> 8);
    }
    crc ^ 0xffff_ffff
}
