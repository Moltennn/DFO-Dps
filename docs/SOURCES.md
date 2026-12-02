# Sources and provenance

## The authority

| | |
|---|---|
| Repository | `Lattymoy/daggerfall-js-source` (DFO Online, open-source edition) |
| Commit | `a3eb1605ea1dc391b691fe314377458a7e63e483` |
| Date | 2026-11-02 |
| Licence | MIT, Copyright (c) 2026 Lattymoy — the text is in `NOTICE`; the verbatim file was `vendor/upstream/a3eb1605/LICENSE.upstream` |
| Upstream README | was `vendor/upstream/a3eb1605/LICENSE.upstream.md` |

The upstream README states that live development continues in a **private
repository**. Everything after this snapshot is unverifiable from here; a
mechanic that behaves differently live is a re-pin, not a silent edit.

The port is itself derived from Daggerfall Unity (`Interkarma/daggerfall-unity`,
MIT); upstream's own comments cite `FormulaHelper.cs` and friends. We cite the
port, because the port is what the game runs.

## Where that source lives now

The JavaScript tree and the vendored copy of this snapshot were removed from
this repository with the JavaScript. Everything they said was turned into
committed Rust before they went, and a citation still names them:

- a path such as `systems/loot/lootRarity.js:2085-2088` is relative to
  `vendor/upstream/a3eb1605/src/` as it was, and a citation ending `@a3eb1605`
  is the same snapshot in the short form;
- the committed records are `rust/dfo-core/src/generated/*` (the data tables,
  each header naming its `// source: vendor/...` path), `rust/dist-pins/` (the
  shipped-build pin records), `rust/tests/frozen/` (the sampled answers) and
  `rust/dfo-cli/tests/snapshots/` (the CLI answers);
- the `last-js` tag is the last revision that still carried `src/`, `test/`,
  `tools/` and `vendor/`. Check the tag out to read any cited file.

Nothing in the Rust CLI reads a client file: the tables are compiled in and the
save is the only input.

## What was vendored, and why

303 files out of roughly 900 modules in the client's combat import graph, plus
the JSON data files those modules import whole. It was cut to the modules the
simulator reimplements or needs to build the same inputs:

| Area | Modules |
|---|---|
| Per-hit core | `combat/combatStats.js`, `combat/pcaao.js`, `combat/formulas.js`, `combat/playerWeapon.js` (the swing table) |
| Cadence | `characters/weaponStates.js`, `combat/swingLaw.js`, `combat/twoHands/handsLaw.js`, `combat/bowBloom.js` |
| Power ceilings | `systems/powerCeiling.js`, `systems/entityMods.js`, `systems/weaponMastery.js`, `systems/martialPowers.js`, `systems/martialPaths.js`, `systems/firmamentPowers.js`, `systems/loot/lootPowers.js`, `systems/loot/lootRarity.js`, `systems/loot/lootLevelGate.js` |
| Spells | `systems/spellcast.js` (`savingChance`, `savingThrow`, `savingLands`, `careerTolerance`, `spellHasFlags`, `rollMagnitude`; vendored actual, not a stub). Its `player/motor.js` edge remained a stub for capsule/missile geometry; `savingChance` does not read those constants. |
| Stats and skills | `systems/statMods.js`, `systems/skills.js`, `systems/skillSoftcap.js`, `systems/masterSkills.js` |
| Relay boss law | `net/gate/gateBrain.js`, `net/gate/gateMods.js` (with `textManager`). Added by the wider cut (re-pin of the same commit, parity unchanged): `scenes/gate/standInSpell.js` (a stand-in's spell claims: round summing, the `turned` gate), `scenes/gate/gateCourt.js` (the claim door `hit`, `COURT_ROUND_MS`), `net/wire.js` (the wire constants `COURT_ROUND_MS` reads) and `net/firmament/firmamentLaw.js` (the sky law, formerly a stub). Their imports into `scenes/`, `render/`, `ui/` and the rest of `net/` stayed stubs; the host scene `scenes/dungeonContext.js` was deliberately NOT vendored (it pulls in 148 files and cannot be called) and is cited as `full:`. |
| Foes and gear | `systems/bossTraits.js`, `systems/equip.js`, `systems/armorMaterials.js`, `characters/equipTable.js`, `characters/weapons.js`, `characters/handWrapsIds.js`, `characters/thunderlockIds.js`, `characters/enemy/*`, `combat/enemyGroups.js`, `combat/enemyEquipment.js` (the enemy loadout and its ArmorValues pass), `systems/enemyExpansion/dexEquipment.js` and `combat/rriEnemyEquipment.js` (the booted delegate's class arm), `combat/clawMetal.js`, `combat/healthShare.js` |
| Foe bodies (Stage 2.8) | `systems/enemyExpansion/dexInstall.js` (`dexClassicRow`, `installEnemyExpansion` — the classic rows Daggerfall Enemy Expansion and MUDEX leave, and the boot the oracle realm runs), `world/gate/gateBoss.js` (`bossStandIn`, `BOSS_ARMOR`: the one constructor of the Breach, Sky-ketch and Abyss bodies). The roots pull in the mod's tables and readers, `characters/meanerMonsters.js`, `combat/pcaaoMeanerMonsters.js` and `characters/mobile/mobileUnit.js`; their render, net and scene edges stayed stubs. |
| Martial and enchantment dependencies (Stage 2.9) | `systems/sigil/sigilSets.js` + `systems/sigil/setReach.js` (`setsDueling`: `lootPowers.js:245` `wornPowers` returns nothing while it is true; the stub's inert truthy answer meant **no worn Legendary power or imprint ever fired in the oracle**; Stage 2.11a), `systems/sigil/sigil.js` (`sigilDueling`: `martialPowers.js:124` asks it before any path acts; the stub's inert truthy answer switched every path off in the oracle), `formats/magicDef.js` and its `formats/save/saveTreeFile.js` (`ENCHANTMENT_TYPES`: the stub keyed the payload registry by proxies, so no Strikes payload ran). Added as roots; vendor parity ran a held path's fold and a Potent Vs payload in both trees. |
| Items, wear, settings | `systems/item/itemTemplates.js`, `systems/item/itemFields.js`, `systems/item/itemInfo.js`, `systems/inventory.js`, `systems/conditionRepair.js`, `systems/enchantments.js`, `systems/modSettings.js`, `systems/settings/*`, `systems/powerBlows.js`, `systems/spell/spellPower.js`, `systems/online/onlineLane.js` |

Everything the closure reached was copied **whole and unmodified**. Three of
those (mod settings, settings, inventory) were added after the parity tool
proved a stub was changing a measured answer.

The Firmament tree and law (`vendor/firmament/`) and the item templates
(`vendor/enchanting/`) came from the same snapshot; the tree is generated into
`dfo_core::generated::firmament` and the law is ported in
`dfo_core::firmament_law`. `vendor/dist-pins/0.1.14631.json` is copied verbatim
at `rust/dist-pins/0.1.14631.json`.

## Stubbed edges (168 files)

The combat graph reached UI, rendering, world geometry, baked assets, the
network and player-movement code. Vendoring those would have copied a 27 MB
client. Each such edge instead became a **stub at its upstream path**:

- it was importable (upstream calls registration seams at import time);
- calls were inert, because a registration must not throw at load;
- anything read as a **number** yielded `NaN` and anything read as a **string**
  yielded `[vendored stub]`;
- simple constant exports (`export const X = 60`) kept their upstream literal.

So a stub that leaked into a measured result was loud: the harness
`assertFinite()` rejected it, and the differential suite compared against the
real modules. `STUBS.md` (at `last-js`) recorded every stub, its reason and the
bindings its importers asked for.

The harness measured the **offline, un-modded client**, which is what every
stub assumes: mod settings read their defaults, UI preferences read nothing,
sigil sets and the online lane are asleep.

Foe bodies are the one place the boot itself mattered: the shipped defaults load
Daggerfall Enemy Expansion with MUDEX (`scenes/shared.js:1518`), which owns the
classic rows. The oracle minted every body in its own realm after that boot, so
the boot's in-place table edit and its equipment delegate never reached the
simulator's own modules (the assumptions register A15).

## The gate that proved the pruning changed no answer

While both trees existed (at `last-js`):

```bash
node tools/vendor-parity.mjs --from /path/to/daggerfall-js-source
```

That loaded both the vendored subset and the **full** checkout and ran a fixed
seeded battery through each (weapon tables, hands, types, skill families,
damage modifiers, the card over 300 characters × 2 cores × 2 swings × 4 foes,
12,000 seeded blows through `pcaaoAttackDamage` against the Warden's body, trait
resistance, ceilings, bow laws, swing law; every classic foe's mint, the Enemy
Expansion/MUDEX rows, `bossStandIn`, the boot itself and every booted mint,
stand-in and class loadout; a held martial path's fold and `liveStat`, and a
Potent Vs payload) and failed on any difference.

Final result: **1855 checks, 1855 identical, 0 diverged**. The tool went with
the JavaScript at `last-js`; the Rust suite now replays the answers it recorded
(`rust/tests/frozen/` and `rust/dfo-cli/tests/snapshots/`), and
`cargo xtask gate` proves no test reads the JavaScript.

## Re-pinning upstream (no longer possible from this tree)

The steps below were the procedure while the JavaScript existed. They need a
checkout of the upstream client and the deleted generators, so a re-pin is now a
**separate restoration task**: check out `last-js`, follow these steps there,
and bring the regenerated tables, sample and citations back as their own change.

1. Check out the new commit in the upstream clone; note that it must be clean.
2. Update `UPSTREAM` in `tools/vendor-upstream.mjs` and `COMMIT` in
   `test/harness/upstream.mjs` (both at `last-js`).
3. `node tools/vendor-upstream.mjs --from <checkout>` — refuses a dirty tree or
   the wrong commit.
4. `node tools/vendor-parity.mjs --from <checkout>` — must be 0 diverged.
5. Re-derive the golden fixtures in `test/golden-upstream.test.js` from the
   new commit's tests; update the waiver table (also at `last-js`).
6. Run the suite, then record the re-pin and any behaviour change in
   `CHANGELOG-MECHANICS.md`.

## Source mapping (simulator → game)

The left column names the module that implements the rule now (`rust/dfo-core` or
`rust/dfo-cli`); the right column names the JavaScript as it was at `@a3eb1605`.
A path without a crate prefix is under `vendor/upstream/a3eb1605/src/`.

| Simulator | Game | Notes |
|---|---|---|
| `dfo_core::model_blow` hit card | `combat/combatStats.js` `hitModel`, `combat/pcaao.js` `pcaaoSuccessfulHit` | verified: hit chance matches exactly |
| `dfo_core::model_blow` / `weapon_blow` | `combat/combatStats.js` `damageModel`, `combat/pcaao.js` `pcaaoWeaponAttackDamage`, `systems/entityMods.js` (blow modifiers) | verified per-weapon; elemental and the missing reduction are waived |
| `dfo_core::model_blow` crit | `combat/combatStats.js` `criticalModel`, `combat/pcaao.js` `pcaaoCriticalStrike` | verified |
| `dfo_core::swing` cadence | `characters/weaponStates.js` `swingFrameSeconds`/`swingHeft`/`swingHandling` | verified |
| `dfo_core::swing` ranged cadence | `combat/bowBloom.js` (BOW_FAST/BOW_KINDS), `systems/weaponStates` (reload) | constants verified; full cycle not yet a stage |
| `dfo_core::generated::data` tables | `characters/weapons.js`, `combat/fpsWeapon.js`, `characters/equipTable.js`, `combat/formulas.js` | verified programmatically for every template |
| `dfo_core::save` | `systems/statMods.js`, `systems/skills.js`, `systems/skillSoftcap.js`, `systems/masterSkills.js` | boundaries verified (100/125/200, 100→115) |
| `dfo_core::enchants` | `systems/enchantments.js`, `systems/loot/lootPowers.js` | procs not yet a differential stage (waived: budget) |
| `dfo_core::allowance` (shared by `purse` and `analyze`) | `net/gate/gateBrain.js` `joinFight`, `applyHit`, `spendBlow` | verified claim by claim against the game's own functions in the frozen vectors |
| `dfo_core::dual_wield` (a thin adapter) | `combat/twoHands/handsLaw.js`, `characters/weaponStates.js` | the exchange, the off hand's terms and its burden; driven against the game's machine |
| `dfo_core::boss_traits` (a thin adapter) | `systems/bossTraits.js` `relayBossTraits` + `bossStrike` | the trait law itself, not a copy; tested for all three bosses and a 1,000-case grid |
| `dfo_core::target` (the target model) | `characters/enemy/enemyBasics.js` (`ENEMY_BASICS`, `enemyCareerIndex`, `enemyEntityType`), `combat/enemyGroups.js` (`enemyEntityGroup`), `combat/pcaao.js` (`pcaaoNaturalDamageResistance`, `pcaaoPercentageReductionCalculationForMonsters`, the `minMetalToHit` multiplier), `systems/loot/lootPowers.js:164-167` (`elementShare`), `combat/pcaao.js` (`PCAAO_REDUCTION_ROWS`, `pcaaoArmorMaterialIdentifier`, `pcaaoAlterArmorReducBasedOnItemCondition`, the shield/armour reduction functions, `pcaaoShieldBlockChanceCalculation`, `pcaaoCompareShieldToUnderArmor`), `combat/enemyEquipment.js` (`armorOfMaterial`, `enemyArmorValues`), `systems/armorMaterials.js`, `systems/equip.js` (`slotForBodyPart`, `armorBodyParts`) | the enemy row, career group, intrinsic-defence law and the worn-armour/shield tables. The stages compare the material id, condition multiplier, every reduction row, the block chance and the under-armour comparison, and sample the whole blow with gear; `careerTolerance` is a direct port of `systems/spellcast.js:61-68`, compared with it and `savingChance` |
| `dfo_core::target` `enemy_type_group`/`enemy_type_bonus_range`/`enemy_type_bonus_value`/`enemy_type_bonus_values` | `combat/pcaao.js:491-522`, `combat/formulas.js:176-197` (`GROUP_BITS`, `careerAttackModifier`), `combat/enemyGroups.js` (`enemyEntityGroup`) | differential stage `enemy-type bonus and phobia` (13,824 exact values); the target group is the career's, not the affinity's |
| `dfo_core::target` `silver_applies`/`is_skeletal_target`/`skeletal_silver_damage` | `combat/pcaao.js:549-590` (`SILVER_DOUBLED_CAREERS`, Skeletal Warrior), `combat/formulas.js:462-470` (`silverDoubles`) | differential stages `silver, skeletal and the enemy-type bonus in the weapon blow` (1,200 multisets) and `the Skeletal Warrior 0x10 weapon-flag exception` |
| `dfo_core::model_blow` `martial_blow_pct` (Ranger/Crusader) | `systems/martialPowers.js:194-225` via `systems/loot/lootPowers.js:142-157` (`foeGroup`) | the animal/undead-daedra group is upstream's affinity-first `foeGroup`, not the career group |
| `dfo_core::model_blow` `damage_model` (the silver/skeletal and enemy-type slots) | `combat/pcaao.js:555-600` (weapon and fist arms), `:1740-1843` (crit/material/condition after) | the weapon-blow multiset stage compares the whole stage exactly; the sampled end-to-end stages compare the blow with armour, traits and caps |
| `dfo_core::gear_profile` (a thin adapter) | `systems/loot/lootRarity.js` (`AFFIX_RANGES`, `AFFIX_COUNTS`, `kindLines`/`kindParams`, `skillKin`, `legendariesFor`, `exaltLegendary`, `honeableLines`, `affixBand`), `systems/loot/lootLevelGate.js` | the slot options, the legal frontier and the validator; the bands, the records and a 3,000-draw Exalted oracle are pinned |
| `dfo_core::maxprofile` `legal_gear`/`legal_frontier` | the game's own `skillKin`/`legendariesFor` (through `gear_profile`), and `dfo_core::analysis` for the DPS search | the frontier point that maximises uncapped, per-hit-capped or allowance DPS; tied points kept |
| `dfo_core::model_blow` `classic_strength` | `combat/formulas.js:88-92` (`damageModifier` + the override), `combat/pcaao.js:224-227` (`pcaaoDamageModifier`), `:1873-1875` (the install), `systems/modSettings.js:1269-1276` (`fixedStrengthDamageModifier` default), `combat/formulas.js:470-495`/`:420-440` (the stock arms) | differential `Strength damage modifier` (live `/10`, stock `/5`, overhaul) and `classic Strength end-to-end` (2 modes × 7 strengths × 9 builds) |
| `dfo_core::model_blow` `overhaul_racial`/`classic_racial`/`racial_modifiers` | `combat/pcaao.js:281-361` (`pcaaoRacialModifiers`), `combat/formulas.js:292-306` (`racialModifiers`), `systems/races.js:34-43` | differential `racial modifiers (overhaul and classic)` (144 + 48 exact), end-to-end, the backstab/condition/armour/traits/cap sample and the off-hand sample |
| `dfo_core::model_blow` `condition_percent` / `condition_multiplier` | `systems/item/itemTemplates.js:277-279` (`conditionPercentage`), `combat/pcaao.js:607-637` (`pcaaoAlterDamageBasedOnWepCondition`), applied at `:1800-1804` | differential stage `weapon condition bands` (every integer threshold, blade/blunt, sharpEdge on/off), end-to-end, off-hand/ranged and armour/traits/cap stages |
| `dfo_core::model_blow` `backstab_damage` / `hit_model` backstabBonus / `analyze` mixture | `combat/pcaao.js:469-479` (`pcaaoBackstabDamage`), `:1706` (`chanceToHitMod += backstab`), `:1724/1768`, `:1777`; `combat/formulas.js:507`; `scenes/hostCombat.js:327-332` (`backstabChanceOf`, the facing test and the Watchful revenant) | differential stages `backstab damage roll` (exact), `backstab hit bonus and x3 mixture` (6 skills × 4 caps), `backstab off-hand`, `backstab ranged` |
| `dfo_core::model_blow` `weapon_resist_factor` | `systems/bossTraits.js` `bluntBlow`/`bladeBlow` | the weapon-kind classifier behind the factor |
| `dfo_core::target` `target_part_damage` / `target_expected_damage` | `combat/pcaao.js:1349-1590` (`pcaaoArmorDamageReductionWithWeapon/Unarmed`, the shield row, `pcaaoShieldBlockChanceCalculation`, `pcaaoCompareShieldToUnderArmor`), `combat/pcaao.js:1815-1843` (the branch order) | the per-body-part defence and its expected value; the differential stages compare the rows exactly and the whole blow with a seeded sample |
| `dfo_core::target` `UPSTREAM_BOOT` / `mint_row` / `enemy_target` (Stage 2.8) | `characters/enemy/enemyEntity.js:160-233` `makeEnemyEntity` (level `:202/:207/:212`, armour `:210/:215/:232`, skills `:233`, metal `:257`, affinity `:277`), the row edit `:178` composed as the boot leaves it: `systems/enemyExpansion/dexInstall.js` `dexClassicRow` (Enemy Expansion with MUDEX) over `characters/enemy/enemyBasics.js:1960` `VANILLA_ENEMY_BASICS`, else `combat/pcaaoMeanerMonsters.js:138` over `characters/meanerMonsters.js:194`; the switches' shipped defaults from `systems/modSettings.js` `MOD_SETTINGS` | every body (43 monsters, 19 classes) compared field by field with upstream's own mint in a booted realm; vendor parity checked the rows and the booted mint against the full client |
| `dfo_core::target` `stand_in_target`; `model_blow` `boss_target` / `gate_target`; `encounters` `encounter_target` | `world/gate/gateBoss.js:151-170` `bossStandIn`, `BOSS_ARMOR :106`; the looks: Breach 31, Sky-ketch Warden 36 (full checkout `scenes/ketch/ketchFight.js:57,348`), Abyss Remnant 36 (`scenes/superDungeon/sdRemnant.js:97,529`) | one construction path for every relay boss; compared with the booted realm's own `bossStandIn` at four content levels |
| `dfo_core::target` `target_part_outcomes` / `model_blow` `resolve_blow`, `blow_distribution` (Stage 2.9) | `combat/pcaao.js:1784-1796` (strong spot, `pcaaoShieldBlockChanceCalculation`, `pcaaoCompareShieldToUnderArmor`), `:1815-1850` (the reduction by branch, then `shared`), `systems/bossTraits.js` `bossStrike`, `net/gate/gateBrain.js` `applyHit` (the cap) | the block is one `dice100` per blow; each outcome is run through the off hand, the trait and the cap; compared value by value with upstream's blows |
| `dfo_core::model_blow` `bow_of` / `bow_blow` | `combat/arrowFlight.js:501-510` (full checkout; `shaftOnRelayBody`, `playerArrowHitFoe`), `combat/bowBloom.js:73-79` `bowFastDamage` (called as is) | the pull acts on the finished blow, after the share, before the trait and the cap |
| `dfo_core::model_blow` `stat` / `combat_stat` | `systems/martialPowers.js:364-375` `martialFold`, `systems/entityMods.js:160-185` `computeEntityMods`, `systems/statMods.js:121-141` `liveStat` | the path's bonus is summed into `_mods.stats` before the clamp |
| `dfo_core::model_blow` `martial_blow_pct` / `martial_pace` (Frenzy) | `systems/martialPowers.js:216-218`, `:274-276`, `systems/martialPaths.js:71` `N.frenzy`, `combat/healthShare.js:36-48` `healthShare` | the attacker's `health/maxHealth`, strictly below 0.5 |
| `dfo_core::model_blow` `swing_directions` / `blow_distribution` (Stage 2.13) | `characters/weaponStates.js:278` `CLICK_ATTACK_DIRECTIONS`; `characters/anims.js:33` `DIRECTION_TO_STRIKE`; `combat/playerWeapon.js:1032` `_rollClickStrike`, `:1108` `clickAttack`, `:1113` the bow forced to `StrikeDown`; `FormulaHelper.CalculateSwingModifiers` -> `playerWeapon.js:83-90` `SWING_MODS`, `playerAttackOptions` :1344 | the six-way draw is a per-attack mixture enumerated exactly; each direction verified against `pcaaoAttackDamage` with its own `damageMod`/`toHitMod`, and the mixture against seeded draws |
| `dfo_core::fight` / `allowance` `per_claim_at` / `objectives` (Stage 2.12b) | `net/gate/gateBrain.js` `joinFight` :1213, `applyHit` :1298 (`got = min(claim, HIT_CAP_X x ref, bucket, hp)`), `spendBlow` :3411; the claim read at the health that stands (`combat/healthShare.js:24-40`) | one law with a health-dependent claim, verified claim for claim against `applyHit`; the objectives name the metric and the target |
| `dfo_core::fight` (Stage 2.12a) | `combat/healthShare.js:24-40` (the share), `systems/weaponMastery.js:114-126` (axe below / blunt at-or-above 0.5), `systems/loot/lootPowers.js:320` (venom), `:329` (execute), `systems/martialPowers.js:217`, `:276` (the wielder's share: rage, Frenzy) | the fight evaluates the same blow at each share the pool passes through; mastery is compared exactly with `weaponPastPct`, venom and execute with the worn-item blow at each share, and a whole fight with a seeded blow-by-blow |
| `dfo_core::gear_lines` (Stage 2.11b) | `systems/loot/lootRarity.js:2085-2088` `layGemLines`, `:2151-2165` `gemPieceCap`/`readLines`, `:839-847` `validAffix`, `:2373-2406` `affixFold`, `:2475-2479` `affixWeaponDamage`, `:2004-2011` `socketMax`, `:2040` `gemLine`; `systems/loot/lootPowers.js:129-132` `linesOf`, `:286-347` `lootBlow` | the adapter calls those functions; a differential over 400 seeded items checks stats, skills, damage %, slayer and elemental against them, and four whole builds against the worn-item blow |
| `dfo_core::model_blow` `echo_chances` / `after_share` echo branch (Stage 2.11b) | `systems/loot/lootPowers.js:374-376` (the roll), `:444-454` `again` (`n = max(1, round(damage))`, `door.hurtFoe` or `oweFoe`), `systems/playerDoor.js:47-56` `oweFoe`/`takeOwed`, `scenes/dungeonContext.js:4528-4531` `landOnBoss` (the owed number resisted as melee, added to the resisted blow, one claim) | the echo rides the claim on a relay body and is its own hit on an ordinary foe; compared value by value with the host's composition |
| `dfo_core::loot` `loot_power_terms` / `strikes_net` / `weapon_of` `powers` (Stage 2.11a) | `systems/loot/lootRarity.js:1196-1271` `LEGENDARY_POWERS`, `powerOf`, `powerIdsOf`; `systems/loot/lootPowers.js:244-258` `wornPowers`, `:265-268` `blowPowers`, `:286-347` `lootBlow` (conditions `:304-336`, `shareOf` `:176-181`, `out + flat` `:346`); `systems/enchantments.js:415-423` `mobileAffinityMatches`, `:622-631` / `:886-892` Potent Vs / Low Damage Vs, `:1031-1075` `doItemEnchantmentPayloads`; `combat/formulas.js:826-840` | an item's powers and rows are read by the code the what-if uses; verified against the oracle holding the item worn |
| `dfo_core::analyze` `analyze(...).with` / `weapon_blow` `opts.loot` / `after_share` `potent_vs` (pricing) | `systems/loot/lootPowers.js:176-181` `shareOf`, `:286-347` `lootBlow`; `systems/enchantments.js:622-631`, `:1031-1075` `doItemEnchantmentPayloads`; `combat/formulas.js:826-840` (`whole`, the Strikes payloads); `combat/twoHands/handsLaw.js` `OFF_HAND_BLOW` | one calculation; a what-if enters the blow where the game puts it |
| `dfo_core::target` `armour_piece` / `equip_armour` / `gear_enemy` | `combat/enemyEquipment.js` `armorOfMaterial`, `enemyArmorValues`, `equipmentVariantFor`, `assignEnemyStartingEquipment` (the fallback arm); the client's boot installs `systems/enemyExpansion/dexEquipment.js` `createDexEquipmentAssigner`, which `combat/enemyEquipment.js:346` calls before ItemHelper, and its class arm is `combat/rriEnemyEquipment.js:240-425`; `dfo_core::target` reads the mod's tables per roll with `systems/enemyExpansion/dexInstall.js` `dexRead` (nothing is installed globally); `systems/equip.js` `armorBodyParts`/`slotForBodyPart`; `scenes/hostCombat.js` `equipEnemy` (the placement) | the booted delegate's own item minter and ArmorValues pass; the stock `assignEnemyStartingEquipment` arm is only the fallback. `scenes/hostCombat.js` was not vendored, so the seven-slot placement is reproduced and pinned by the armour tests |
| `dfo_core::spells` `saving_chance_outcome` | `systems/spellcast.js` `savingChance` (`:130-190`), `savingLands` (`:194-199`), `careerTolerance` (`:61-68`), `spellHasFlags` (`:70-86`) | differential stages `spell career tolerance`, `spell player-race tolerance`, `saving lands and career tolerance`; `elementalResistanceChance`/the dice are not modelled |
| `dfo_core::theory`, `dfo_core::firmament` | `systems/firmamentPowers.js`, `net/firmament/*` | law/tree vendored byte-identical earlier; application is now ported and the `apply` family prices it |
