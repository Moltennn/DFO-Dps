/*
 * test/weaponWear14631.test.js - the 0.1.14631 weapon-wear ratio (drift finding WEAR-14631).
 *
 * LOCAL INVARIANTS: every number below is read from the shipped `dist:` build 0.1.14631 (weak evidence, AGENTS.md
 * rule 1/10), never from an upstream oracle. The game hands `damageEquipment` `trunc(T * s)` with
 * `s = a > 0 ? max(0, raw)/max(1, raw + a) : 1` (`Sy`), `T` the blow after the target's defence and the off-hand
 * share; the 20% floor roll's gate is `T > 0` alone, because the shipped leaf `r === 0 && dice100(20)` has no check
 * on its `n`. The offsets are recorded in CHANGELOG-MECHANICS.md WEAR-14631 and pinned in
 * `test/build14631.test.js`'s pin check.
 *
 * What is pinned here:
 *   amount      the four spec cases (T, raw roll, add) and the floor's `T > 0` gate
 *   ratios      the per-blow ratios of a card, in `damageModel`'s (adds outer, rolls inner, enemy-type bonus
 *               innermost) order; null off 14631
 *   fight       a scaled fight wears on the truncated amount and draws only the floor at rolls below 0.2
 *   merge       the split fight/carry tiers keep Σp·E[wear] equal to the unmerged full tier's
 *   bonus       a card whose enemy-type bonus is wider than one still carries a ratio on every blow (and a dual
 *               split: two wear inputs interleaved by the bonus fold into one sub-row each)
 *   control     the same seed's blow values match before wear diverges them; 14512 and no-durability do not move
 */
import test from 'node:test';
import assert from 'node:assert/strict';

import { referenceFoe, weaponOf, gearRatio, gearBlowAdd, gearWearRatios, damageModel, SWING_DIRECTIONS } from '../src/model.js';
import { blowOutcomes, mergeToFightTier, mergeToCarryTier, blowFightTier, createBlowSampler } from '../src/blowOutcomes.js';
import { blowWear, blowWearScaled, wearAmount } from '../src/durability.js';
import { simulateFight } from '../src/simulateFight.js';
import { createRng } from '../src/rng.js';
import { enemyTarget } from '../src/target.js';
import { character, simCharacter, weapon } from './harness/fixtures.mjs';

const DESC = () => character({
  level: 30, raceId: 1, stats: { strength: 70, agility: 60, speed: 60, luck: 50 },
  skills: 0, skillOverride: { 29: 70, 34: 40 }, online: true,
});
/** A build with `gear` points on Long Blade (the gear add's channel), otherwise quiet: no Swing line, roll pinned. */
const geared = (gear, { online = true } = {}) => {
  const ch = simCharacter(character({
    level: 30, raceId: 1, stats: { strength: 50 }, skills: 0, skillOverride: { 29: 100, 34: 0 }, online,
  }), weapon(121, { material: 1 }));
  ch._mods.skills[29] = gear;
  return ch;
};
const ONE_ROLL = (n = 10) => ({ ...weaponOf(weapon(121, { material: 1 })), min: n, max: n });
const STRUCK = () => referenceFoe(5, 'tough');

test('WEAR-14631: the ratio and the four spec cases, with the floor gated on T > 0', () => {
  // Local invariant, cited from the shipped dist: build 0.1.14631 (weak evidence). `a > 0 ? max(0,raw)/max(1,raw+a) : 1`.
  assert.equal(gearRatio(10, 37), 10 / 47);
  assert.equal(gearRatio(1, 250), 1 / 251);
  assert.equal(gearRatio(-5, 20), 0, 'max(0, raw)');
  assert.equal(gearRatio(10, 0), 1, 'no add is 1');
  assert.equal(gearRatio(10, -3), 1, 'a negative add is 1, not a division');

  // T=120, r=10, a=37 -> wd=25, wear 3 (the old unscaled arm wore 12).
  const noDraw = () => { throw new Error('a whole amount must not draw'); };
  assert.equal(gearRatio(10, 37), 10 / 47);
  assert.equal(Math.trunc(120 * (10 / 47)), 25);
  assert.equal(blowWearScaled(120, Math.trunc(120 * (10 / 47)), noDraw), 3);
  assert.equal(wearAmount(120), 12, 'the unscaled arm is what the game no longer hands in');

  // T=24, same ratio -> wd=5, wear 1, no draw.
  assert.equal(Math.trunc(24 * (10 / 47)), 5);
  assert.equal(blowWearScaled(24, Math.trunc(24 * (10 / 47)), noDraw), 1);

  // T=23, same ratio -> wd=4, wear 1 inside the 20% floor and 0 outside it.
  assert.equal(Math.trunc(23 * (10 / 47)), 4);
  assert.equal(blowWearScaled(23, 4, () => 0.199), 1);
  assert.equal(blowWearScaled(23, 4, () => 0.2), 0);

  // T=120, r=1, a=250 -> wd=0: the floor still applies at 20%, because its gate is T > 0.
  assert.equal(Math.trunc(120 * (1 / 251)), 0);
  assert.equal(blowWearScaled(120, 0, () => 0.199), 1);
  assert.equal(blowWearScaled(120, 0, () => 0.2), 0);
  // The old gate (`wearDamage > 0`) would refuse the floor here; `blowWear(0)` with no wear is the shipped law too.
  assert.equal(blowWear(120, noDraw), 12, 'the unscaled arm is unchanged');

  // T=0: nothing, no draw, whatever the amount.
  let draws = 0;
  assert.equal(blowWearScaled(0, 0, () => { draws += 1; return 0; }), 0);
  assert.equal(draws, 0, 'T=0 draws nothing');
  assert.equal(blowWearScaled(0, 25, () => { draws += 1; return 0; }), 3, 'a handed amount still wears');
  assert.equal(blowWear(0, () => { draws += 1; return 0; }), 0, 'and the unscaled T=0 arm draws nothing');
  assert.equal(draws, 0);
});

test('WEAR-14631: the card carries one ratio per enumerated blow, null off 14631 and for fists', () => {
  // gear 20 -> adds 2..4; a 10 roll: {10/12, 10/13, 10/14}, adds outer and the roll inner.
  const ch = geared(20);
  const w = ONE_ROLL(10);
  const gear = gearBlowAdd(ch, w, STRUCK(), {});
  assert.deepEqual(gear, { lo: 2, hi: 4 });
  assert.deepEqual(gearWearRatios(w, gear), [10 / 12, 10 / 13, 10 / 14]);
  assert.equal(gearWearRatios(w, null), null, 'no add, no ratio');

  const tgt = STRUCK();
  const live = blowOutcomes(ch, { target: tgt, weapon: w, swing: 'StrikeLeft' });
  const hits = live.outcomes.filter((o) => o.hit);
  assert.ok(hits.length > 0);
  for (const o of hits) assert.deepEqual([10 / 12, 10 / 13, 10 / 14].includes(o.wearRatio), true, `ratio ${o.wearRatio}`);
  for (const o of live.outcomes.filter((o) => !o.hit)) assert.equal(o.wearRatio, null, 'a miss carries no ratio');

  // 14512: no add, so no ratio at all.
  const cut = blowOutcomes(ch, { target: tgt, weapon: w, swing: 'StrikeLeft', gameBuild: '14512' });
  assert.ok(cut.outcomes.every((o) => o.wearRatio === null));
  // Fists and a warded/player target get no add either.
  const fists = blowOutcomes(ch, { target: tgt, weapon: null, swing: 'StrikeLeft' });
  assert.ok(fists.outcomes.every((o) => o.wearRatio === null));
  const warded = blowOutcomes(ch, { target: { ...tgt, warded: true }, weapon: w, swing: 'StrikeLeft' });
  assert.ok(warded.outcomes.every((o) => o.wearRatio === null));

  // The off hand uses its OWN weapon's gear (the same add, its own roll range), and the off-hand share scales `T`
  // before the ratio. The ratios are that weapon's own raw rolls over each add.
  const offCh = geared(20);
  offCh.offWeapon = { ...weapon(121, { material: 1 }), equipSlot: 21 };
  offCh._dual = true;
  const off = blowOutcomes(offCh, { target: tgt, weapon: w, swing: 'StrikeLeft', hand: 'off', dual: true });
  const offWeapon = weaponOf(offCh.offWeapon);
  const allowed = new Set(gearWearRatios(offWeapon, gearBlowAdd(offCh, offWeapon, tgt, {})));
  assert.ok(off.outcomes.filter((o) => o.hit).every((o) => allowed.has(o.wearRatio)), 'the off weapon\'s ratios');
  // The main hand is not the off weapon's ratio when the two differ.
  assert.notDeepEqual([...allowed], [10 / 12, 10 / 13, 10 / 14]);
});

test('WEAR-14631: the merge splits a row by (T, trunc(T*ratio)) and keeps the wear expectation', () => {
  // The full tier's per-atom wear expectation against the split fight tier's: Σp·E[wear] must agree, where a zero
  // amount still expects the 20% floor when T > 0.
  const ch = geared(20);
  const tgt = STRUCK();
  const w = ONE_ROLL(10);
  for (const carry of [false, true]) {
    const full = blowOutcomes(ch, { target: tgt, weapon: w, swing: 'StrikeLeft', carry });
    const fight = blowFightTier(ch, { target: tgt, weapon: w, swing: 'StrikeLeft', carry }, { wearSplit: true });
    const expect = (o) => {
      const ratio = o.wearRatio;
      if (ratio == null) return wearAmount(o.strikesDamage);
      const wd = Math.trunc(o.strikesDamage * ratio);
      const amount = wearAmount(wd);
      return amount > 0 ? amount : (o.strikesDamage > 0 ? 0.2 : 0);
    };
    const want = full.outcomes.reduce((s, o) => s + o.p * expect(o), 0);
    const got = fight.outcomes.reduce((s, o) => s + o.p * expect(o), 0);
    assert.ok(Math.abs(want - got) <= 1e-12, `carry=${carry}: full ${want} vs split ${got}`);
    // And the split tier is a refinement: every row has a wearRatio, and no row outlives its key.
    assert.ok(fight.outcomes.every((o) => 'wearRatio' in o));
    // A row's own ratio agrees with its damage's ratio (the same blow draw lands on the same blow, barring float edges).
    for (const o of fight.outcomes) {
      if (o.wearRatio == null) continue;
      assert.ok(Number.isFinite(o.wearRatio) && o.wearRatio >= 0 && o.wearRatio <= 1, `ratio ${o.wearRatio}`);
    }
  }
  // Without the flag the tier is exactly the old one: no `wearRatio` field, same rows.
  const plain = blowFightTier(ch, { target: tgt, weapon: w, swing: 'StrikeLeft' });
  assert.ok(plain.outcomes.every((o) => !('wearRatio' in o)));
});

test('WEAR-14631: the split tier may add rows, but the same blow draw still lands on the same blow', () => {
  // A wide card (many rolls x adds) where the old key merged different `T`s with equal blow. The split only refines:
  // every split row's blow is one the old tier had, and the probability sums are the same.
  const ch = geared(250); // adds 25..50
  const w = { ...weaponOf(weapon(121, { material: 1 })), min: 5, max: 30 };
  const tgt = STRUCK();
  const args = { target: tgt, weapon: w, swing: 'StrikeLeft' };
  const old = blowFightTier(ch, args);
  const split = blowFightTier(ch, args, { wearSplit: true });
  const blows = new Set(old.outcomes.map((o) => o.blow));
  for (const o of split.outcomes) assert.ok(blows.has(o.blow), `split blow ${o.blow} is one the old tier had`);
  assert.ok(Math.abs(old.total - split.total) <= 1e-12);
  assert.ok(split.outcomes.length >= old.outcomes.length, 'splitting only refines');
});

test('WEAR-14631: a scaled fight wears on trunc(T*s) and draws the floor only below 20%', () => {
  // min=max=1, gear 1250 (adds 125..250), a large pool: T stays under 630, so every blow's truncated wear is 0 and
  // only the floor can wear. Roll 0.99: no wear at all; roll 0.0: one point per T>0 landed blow, and no break.
  const ch = geared(1250);
  const it = { ...weapon(121, { material: 9 }), minDamage: 1, maxDamage: 1, maxCondition: 100000, currentCondition: 100000 };
  const base = {
    target: referenceFoe(30, 'tough'), health: 200000, weapon: weaponOf(it), durability: true, trace: true, maxBlows: 12, seed: 3,
  };
  const quiet = simulateFight(ch, { ...base, conditionRolls: () => 0.99 });
  const landedQuiet = quiet.trace.filter((e) => e.strikesDamage > 0);
  assert.ok(landedQuiet.length > 0);
  assert.ok(landedQuiet.every((e) => e.strikesDamage < 630), 'T < 630');
  assert.equal(quiet.wear, 0, 'roll 0.99: outside the floor, truncated wear is 0');

  const floored = simulateFight(ch, { ...base, conditionRolls: () => 0.0 });
  const landed = floored.trace.filter((e) => e.strikesDamage > 0);
  assert.ok(landed.length > 0);
  assert.deepEqual(landed.map((e) => e.wear), landed.map(() => 1), 'one per T>0 blow');
  assert.ok(floored.trace.filter((e) => !(e.strikesDamage > 0)).every((e) => e.wear === 0), 'a miss or T=0 wears nothing');
  assert.equal(floored.wear, landed.length);
  assert.equal(floored.breaks.length, 0, 'the 100000-point pool does not break');
  assert.ok(floored.trace.filter((e) => e.strikesDamage > 0).every((e) => e.wearRatio > 0 && e.wearRatio < 1), 'the trace carries the drawn ratio');
});

test('WEAR-14631 control: the ratio never changes a blow; 14512 and no-durability do not move', () => {
  const it = { ...weapon(121, { material: 9 }), maxCondition: 4000, currentCondition: 4000 };
  const base = {
    target: referenceFoe(30, 'tough'), health: 200000, weapon: weaponOf(it), durability: true, trace: true, maxBlows: 10, seed: 11,
  };
  const stem = (e) => `${e.blow}|${e.claim}|${e.strikesDamage}|${e.remaining}`;

  // No gear add: the ratio is null and both builds are the same fight.
  const plain = geared(0);
  const livePlain = simulateFight(plain, { ...base, conditionRolls: () => 0.99 });
  const cutPlain = simulateFight(plain, { ...base, conditionRolls: () => 0.99, gameBuild: '14512' });
  assert.deepEqual(livePlain.trace.map(stem), cutPlain.trace.map(stem), 'no gear: the two builds agree');

  // A gear add: the ratio changes only the wear, so two condition streams that differ only in the floor draw leave
  // every blow, hit point and break the same. Roll 0.99 is outside the 20% floor, so each row's wear is exactly
  // wearAmount(trunc(T*s)); roll 0.0 is inside it, so a zero amount wears 1.
  const ch = geared(1250);
  const quiet = simulateFight(ch, { ...base, conditionRolls: () => 0.99 });
  const floored = simulateFight(ch, { ...base, conditionRolls: () => 0.0 });
  assert.ok(quiet.trace[0].wearRatio !== null, '14631 carries a ratio');
  assert.deepEqual(quiet.trace.map(stem), floored.trace.map(stem), 'the blows are the same');
  for (const e of quiet.trace) {
    const wd = Math.trunc(e.strikesDamage * (e.wearRatio ?? 0));
    assert.equal(e.wear, wearAmount(wd), `roll 0.99 wears the truncated amount (T=${e.strikesDamage}, wd=${wd})`);
  }
  for (const e of floored.trace) {
    const wd = Math.trunc(e.strikesDamage * (e.wearRatio ?? 0));
    const amount = wearAmount(wd);
    assert.equal(e.wear, amount > 0 ? amount : (e.strikesDamage > 0 ? 1 : 0), `roll 0.0 floors (T=${e.strikesDamage})`);
  }
  assert.ok(quiet.trace.some((e) => e.wear > 0), 'the scaled amount really wears something here');

  // 14512 carries no ratio and keeps the unscaled wear.
  const cut = simulateFight(ch, { ...base, conditionRolls: () => 0.0, gameBuild: '14512' });
  assert.ok(cut.trace.every((e) => e.wearRatio === null));
  for (const e of cut.trace.filter((e) => e.strikesDamage > 0)) {
    assert.equal(e.wear, wearAmount(e.strikesDamage), 'the cut is unscaled');
  }

  // No durability: the whole path is off, and the trace carries neither field. (The no-gear pair above is the control
  // that the two builds agree where the ratio is absent; with a gear add the 14631 card is a different card.)
  const off = simulateFight(ch, { ...base, durability: false });
  assert.ok(off.trace.every((e) => !('wear' in e) && !('wearRatio' in e)));
});

test('WEAR-14631: the sampler still draws the split table', () => {
  // A split tier is a normal fight tier: its CDF sums to its total and a deterministic draw lands on a live row.
  const ch = geared(20);
  const w = ONE_ROLL(10);
  const tier = blowFightTier(ch, { target: STRUCK(), weapon: w, swing: 'StrikeLeft' }, { wearSplit: true });
  const sampler = createBlowSampler(tier);
  assert.ok(Math.abs(sampler.total - tier.total) <= 1e-12);
  const rng = createRng(7);
  const stream = rng.stream('blow');
  for (let i = 0; i < 50; i += 1) {
    const o = sampler.sample(stream);
    assert.ok(o.p > 0);
  }
  assert.equal(SWING_DIRECTIONS.length, 6, 'a melee card is still the six strikes');
});

/** A target of a group the `attackModifierFlags` bonus applies to: the flags' bit and the group must agree. */
const BONUS_TARGET = () => enemyTarget(31, { playerLevel: 20, level: 20, exactLevel: true, rolls: () => 0.5 });
/** An attacker whose enemy-type bonus against `BONUS_TARGET` is a value > 1, so the card lays the bonus innermost. */
const bonusGeared = (gear) => {
  const ch = simCharacter(character({
    level: 30, raceId: 1, stats: { strength: 50, willpower: 100 }, skills: 0, skillOverride: { 29: 100, 34: 0 },
    online: true, career: { attackModifierFlags: 0x02 },
  }), weapon(121, { material: 1 }));
  ch._mods.skills[29] = gear;
  return ch;
};

test('WEAR-14631: an enemy-type bonus wider than one gives each blow the ratio of its (add, roll) pair', () => {
  // Local invariant: `damageModel` lays the card out with the bonus INNERMOST (`shared.index.flatMap(k => bonuses.map
  // ...)`). A blow's index `r` therefore reads its pair at `floor(r / N)`, where `N` = card blows / pair count. Before
  // the fix the list was indexed by the raw `r` (a JS `undefined` ratio; the port panicked) - and a modulo
  // `r % pairs` would give a DIFFERENT (wrong) ratio, which this test rejects by pinning the floor value itself.
  const ch = bonusGeared(250);
  const w = { ...weaponOf(weapon(121, { material: 1 })), min: 5, max: 8 };
  const tgt = BONUS_TARGET();
  const gear = gearBlowAdd(ch, w, tgt, {});
  assert.ok(gear, 'the gear add exists');
  const ratios = gearWearRatios(w, gear);
  const pairs = (gear.hi - gear.lo + 1) * (8 - 5 + 1);
  assert.equal(ratios.length, pairs, 'one ratio per (add, roll) pair');

  const full = blowOutcomes(ch, { target: tgt, weapon: w, swing: 'StrikeLeft' });
  // The card's true length: one direction, one part count, one crit state, the whole roll list.
  const d = damageModel(ch, w, tgt, 'StrikeLeft', 'overhaul', {});
  const nRoll = d.plainRolls.length;
  const n = nRoll / ratios.length;
  assert.equal(n, 10, 'the bonus is 10 wide (theory Willpower 100, a level-20 foe)');
  assert.ok(n > 1, 'the bonus is wider than one');

  // Every landed atom: `wearRatio === ratios[floor(roll / n)]`, exactly (not the modulo mapping).
  let checked = 0;
  let differsFromModulo = 0;
  for (const o of full.outcomes) {
    if (!o.hit || o.roll < 0) continue;
    const want = ratios[Math.floor(o.roll / n)];
    assert.equal(o.wearRatio, want, `roll ${o.roll}: floor(${o.roll}/${n}) = ${Math.floor(o.roll / n)}`);
    // Record where the modulo mapping would differ; at least one such roll must exist, or the test would not tell them
    // apart.
    if (o.wearRatio !== ratios[o.roll % ratios.length]) differsFromModulo += 1;
    checked += 1;
  }
  assert.ok(checked > 0, 'some landed blow was checked');
  assert.ok(differsFromModulo > 0, 'the modulo mapping differs on at least one roll');
  // A blow beyond `pairs` exists, so the wrong (raw) index would have been out of bounds.
  assert.ok(full.outcomes.some((o) => o.hit && o.roll >= pairs), 'a blow lies beyond the pair list');
});

test('WEAR-14631: the split groups by wear key across the whole row, so an interleaved bonus folds its sub-rows', () => {
  // A hand-built full tier in the shape the card produces: one merged row whose atoms interleave two wear inputs
  // A, B, A (the enemy-type fold puts equal wear inputs apart). Consecutive grouping would make THREE sub-rows (A, B,
  // A again); grouping by key across the row makes TWO, and the two A atoms fold together.
  const atom = (p, ratio) => ({
    p, direction: 'StrikeLeft', directionIndex: 0, facing: false, backstab: false, crit: false, hit: true, whole: true,
    part: 0, roll: 0, preFinish: 0, card: 0, blow: 17, echoDamage: 0, damage: 17, claim: 17, cappedDamage: 17,
    echoMask: 0, echoHits: 0, echoEligible: false, formulaPositive: true,
    strikesDamage: 10, strikesPositive: true, wearRatio: ratio,
  });
  const full = {
    kind: 'full', exact: true, hand: 'main', cap: 0, directions: ['StrikeLeft'],
    outcomes: [atom(0.2, 0.5), atom(0.3, 0.9), atom(0.5, 0.5)], total: 1,
    meta: {},
  };
  const split = mergeToFightTier(full, { wearSplit: true });
  assert.equal(split.outcomes.length, 2, 'A, B, A is two wear inputs, not three runs');
  const a = split.outcomes.filter((o) => o.wearRatio === 0.5);
  assert.equal(a.length, 1, 'the two A atoms fold into one sub-row');
  assert.ok(Math.abs(a[0].p - 0.7) <= 1e-12, `the A sub-row carries both probabilities (got ${a[0].p})`);
  const b = split.outcomes.filter((o) => o.wearRatio === 0.9);
  assert.equal(b.length, 1);
  assert.ok(Math.abs(b[0].p - 0.3) <= 1e-12);
  // Without the flag the row is one, as before.
  assert.equal(mergeToFightTier(full).outcomes.length, 1);
});

test('WEAR-14631: the split tier of a bonus card sums to the full tier (its sub-rows fold the interleaved wear inputs)', () => {
  // The card interleaves the bonus, so two atoms of one merged row with the SAME wear input are often not adjacent.
  // Grouping only consecutive atoms would make two sub-rows for one wear input (and bias the row); the map grouping
  // folds them. Pin: Σp·E[wear] over the split equals the unmerged full tier's, and no wear key appears twice under
  // one row key.
  const ch = bonusGeared(250);
  const w = { ...weaponOf(weapon(121, { material: 1 })), min: 5, max: 8 };
  const tgt = BONUS_TARGET();
  const full = blowOutcomes(ch, { target: tgt, weapon: w, swing: 'StrikeLeft' });
  const split = mergeToFightTier(full, { wearSplit: true });
  const expect = (o) => {
    if (o.wearRatio == null) return wearAmount(o.strikesDamage);
    const wd = Math.trunc(o.strikesDamage * o.wearRatio);
    const amount = wearAmount(wd);
    return amount > 0 ? amount : (o.strikesDamage > 0 ? 0.2 : 0);
  };
  const unmerged = full.outcomes.reduce((s, o) => s + o.p * expect(o), 0);
  const got = split.outcomes.reduce((s, o) => s + o.p * expect(o), 0);
  assert.ok(Math.abs(unmerged - got) <= 1e-12, `full ${unmerged} vs split ${got}`);
  const rowKey = (o) => `${o.directionIndex}|${o.facing ? 1 : 0}|${o.backstab ? 1 : 0}|${o.crit ? 1 : 0}|${o.hit ? 1 : 0}|${o.whole ? 1 : 0}|${o.echoMask}|${o.blow}|${o.echoDamage}`;
  const wearKey = (o) => (o.wearRatio == null ? 'n' : `${o.strikesDamage}|${Math.trunc(o.strikesDamage * o.wearRatio)}`);
  const seen = new Map();
  for (const o of split.outcomes) {
    const k = `${rowKey(o)}|${wearKey(o)}`;
    seen.set(k, (seen.get(k) ?? 0) + 1);
  }
  assert.deepEqual([...seen.values()].filter((n) => n > 1), [], 'no wear key appears twice under one row key');
});

test('WEAR-14631: the gear ratios are built after the card\'s own range guard, never instead of it', () => {
  // A gear add whose `Array.from` length is past the JS array bound: `damageModel`'s guard throws its `RangeError`
  // before any ratio list is built, exactly as before. If `gearWearRatios` ran FIRST, its own add loop would be the one
  // that spun, or a different error would surface.
  const ch = simPowered();
  const w = { ...weaponOf(weapon(121, { material: 1 })), min: 1, max: 2 };
  assert.throws(
    () => blowOutcomes(ch, { target: STRUCK(), weapon: w, swing: 'StrikeLeft' }),
    (e) => e instanceof RangeError,
    'the card\'s own Invalid array length',
  );
  // The ratio list itself is a pure function of the add range and does not throw for a legal card.
  assert.equal(gearWearRatios(w, { lo: 2, hi: 4 }).length, 6, '3 adds x 2 rolls');
});

/** A build with a huge gear add (a legal attacker, an impossible array length). */
const simPowered = () => {
  const ch = simCharacter(character({
    level: 30, raceId: 1, stats: { strength: 50 }, skills: 0, skillOverride: { 29: 100, 34: 0 }, online: true,
  }), weapon(121, { material: 1 }));
  ch._mods.skills[29] = 1e12;
  return ch;
};
test('WEAR-14631: a split sub-row has the ordinary fight-row shape (no part/base/branch, no roll detail)', () => {
  // The JS `fightRow` strips `part`, `blowBase` and `branch` off a non-carry tier and never carries `roll`/`detail`;
  // a split sub-row must be the same shape, or a consumer reading the tier sees fields the unsplit tier never had.
  const ch = bonusGeared(250);
  const w = { ...weaponOf(weapon(121, { material: 1 })), min: 5, max: 8 };
  const full = blowOutcomes(ch, { target: BONUS_TARGET(), weapon: w, swing: 'StrikeLeft' });
  const split = mergeToFightTier(full, { wearSplit: true });
  assert.ok(split.outcomes.length > 0);
  for (const o of split.outcomes) {
    for (const k of ['part', 'blowBase', 'branch', 'roll', 'preFinish', 'card']) {
      assert.equal(k in o, false, `a fight sub-row has no ${k}`);
    }
  }
  // The carry tier keeps part/base/branch (its key) and still has no roll detail.
  const carry = mergeToCarryTier(blowOutcomes(ch, { target: BONUS_TARGET(), weapon: w, swing: 'StrikeLeft', carry: true }), { wearSplit: true });
  for (const o of carry.outcomes) {
    assert.ok('part' in o && 'blowBase' in o && 'branch' in o, 'a carry sub-row keeps its key fields');
    for (const k of ['roll', 'preFinish', 'card']) assert.equal(k in o, false, `a carry sub-row has no ${k}`);
  }
});
