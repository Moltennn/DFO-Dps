# Sources and provenance

## The authority

| | |
|---|---|
| Repository | `Lattymoy/daggerfall-js-source` (DFO Online, open-source edition) |
| Commit | `a3eb1605ea1dc391b691fe314377458a7e63e483` |
| Date | 2026-11-02 |
| Licence | MIT, Copyright (c) 2026 Lattymoy — the text is in `NOTICE` |
| Upstream README | states that live development continues in a **private repository** |

Lattymoy published this open-source client snapshot and is no longer part of
the DFO project; **JaeTheBae** is the current lead developer of Daggerfall
Online. The snapshot stays the pin: this document and `NOTICE` keep the
attribution.

Everything after this snapshot is unverifiable from here; a mechanic that
behaves differently live is a re-pin, not a silent edit.

The port is itself derived from Daggerfall Unity (`Interkarma/daggerfall-unity`,
MIT); upstream's own comments cite `FormulaHelper.cs` and friends. We cite the
port, because the port is what the game runs.

## How citations resolve

Every `path:line` and `dist:` citation in this repository and its comments
resolves in one of four ways:

1. **A path ending `@a3eb1605`** (for example `gateBrain.js:1298-1335@a3eb1605`),
   and an upstream module path such as `combat/pcaao.js` in the tables below, is
   relative to the `src/` directory of the upstream source at
   `a3eb1605ea1dc391b691fe314377458a7e63e483` in the public
   `Lattymoy/daggerfall-js-source` repository. The vendored subset also resolves
   in this repository at tag `last-js`, under `vendor/upstream/a3eb1605/src/`;
   a module marked "full checkout" was not vendored and resolves only upstream.
2. **A bare `src/*.js`, `test/*.test.js` or `tools/*.mjs` path** is this
   project's former JavaScript, at tag `last-js`.
3. **A `dfo-core/tests/*_oracle.mjs` path** is one of the three dfo-core
   differential scripts (`planner_oracle.mjs`, `probe_oracle.mjs`,
   `sidebar_oracle.mjs`). They are not in this tree; their stdout is committed at
   `tests/frozen/oracle/`, and the scripts themselves are at tag `last-js`, under
   `rust/dfo-core/tests/`.
4. **A `dist:` citation** (`dist:<chunk>:<sha16>:<offset>@<version>`) is a fact
   read off a shipped, minified build, pinned by
   `dist-pins/<version>.json`. It is **weak evidence**: valid for local-invariant
   tests only, and it never closes an assumption.

The committed records are `dfo-core/src/generated/*` (the data tables, each
header naming its source), `dist-pins/` (the shipped-build pin records),
`tests/frozen/` (the sampled answers) and `dfo-forge/tests/snapshots/` (the CLI
answers). The tables are compiled in, so the CLI reads no client code or data
table. Its only inputs are the save, the launcher's `config.json` and the
`ARENA2/SPELLS.STD` it points to (or `--data`) for spell and Cast When Strikes
pricing, and a Combat Probe capture for `probe`.

## What the combat model took from upstream

The model reimplements what the simulator needs from the client's combat graph,
over the modules it read and the data tables they import:

| Area | Modules |
|---|---|
| Per-hit core | `combat/combatStats.js`, `combat/pcaao.js`, `combat/formulas.js`, `combat/playerWeapon.js` (the swing table) |
| Cadence | `characters/weaponStates.js`, `combat/swingLaw.js`, `combat/twoHands/handsLaw.js`, `combat/bowBloom.js` |
| Power ceilings | `systems/powerCeiling.js`, `systems/entityMods.js`, `systems/weaponMastery.js`, `systems/martialPowers.js`, `systems/martialPaths.js`, `systems/firmamentPowers.js`, `systems/loot/lootPowers.js`, `systems/loot/lootRarity.js`, `systems/loot/lootLevelGate.js` |
| Spells | `systems/spellcast.js` (`savingChance`, `savingThrow`, `savingLands`, `careerTolerance`, `spellHasFlags`, `rollMagnitude`) |
| Stats and skills | `systems/statMods.js`, `systems/skills.js`, `systems/skillSoftcap.js`, `systems/masterSkills.js` |
| Relay boss law | `net/gate/gateBrain.js`, `net/gate/gateMods.js`, `scenes/gate/standInSpell.js`, `scenes/gate/gateCourt.js`, `net/wire.js`, `net/firmament/firmamentLaw.js` |
| Foes and gear | `systems/bossTraits.js`, `systems/equip.js`, `systems/armorMaterials.js`, `characters/equipTable.js`, `characters/weapons.js`, `characters/handWrapsIds.js`, `characters/thunderlockIds.js`, `characters/enemy/*`, `combat/enemyGroups.js`, `combat/enemyEquipment.js`, `systems/enemyExpansion/dexEquipment.js`, `combat/rriEnemyEquipment.js`, `combat/clawMetal.js`, `combat/healthShare.js` |
| Foe bodies | `systems/enemyExpansion/dexInstall.js` (`dexClassicRow`, `installEnemyExpansion`) and `world/gate/gateBoss.js` (`bossStandIn`, `BOSS_ARMOR`), with `characters/meanerMonsters.js`, `combat/pcaaoMeanerMonsters.js` and `characters/mobile/mobileUnit.js` |
| Martial and enchantment dependencies | `systems/sigil/sigilSets.js`, `systems/sigil/setReach.js`, `systems/sigil/sigil.js`, `formats/magicDef.js`, `formats/save/saveTreeFile.js` |
| Items, wear, settings | `systems/item/itemTemplates.js`, `systems/item/itemFields.js`, `systems/item/itemInfo.js`, `systems/inventory.js`, `systems/conditionRepair.js`, `systems/enchantments.js`, `systems/modSettings.js`, `systems/settings/*`, `systems/powerBlows.js`, `systems/spell/spellPower.js`, `systems/online/onlineLane.js` |

The Firmament tree and law and the item templates came from the same snapshot;
the tree is generated into `dfo_core::generated::firmament` and the law is
ported in `dfo_core::firmament_law`. `dist-pins/0.1.14631.json` is the shipped
build's pin record.

The harness measured the **offline, un-modded client**: mod settings read their
defaults, UI preferences read nothing, sigil sets and the online lane are asleep.
Foe bodies are the one place the boot matters: the shipped defaults load
Daggerfall Enemy Expansion with MUDEX, which owns the classic rows, and
`dfo_core::boot` takes that switch set explicitly.

## The source mapping (simulator → game)

The left column names the module that implements the rule now (`dfo-core` or
`dfo-forge`); the right column names the reference as it is at `@a3eb1605`
(see [How citations resolve](#how-citations-resolve)).

| Implementation | Reference at `@a3eb1605` | Verification |
|---|---|---|
| `dfo_core::model_blow` hit card | `combat/combatStats.js` `hitModel`, `combat/pcaao.js` `pcaaoSuccessfulHit` | verified: hit chance matches exactly |
| `dfo_core::model_blow` / `weapon_blow` | `combat/combatStats.js` `damageModel`, `combat/pcaao.js` `pcaaoWeaponAttackDamage`, `systems/entityMods.js` (blow modifiers) | verified per-weapon; elemental and the missing reduction are waived |
| `dfo_core::model_blow` crit | `combat/combatStats.js` `criticalModel`, `combat/pcaao.js` `pcaaoCriticalStrike` | verified |
| `dfo_core::swing` cadence | `characters/weaponStates.js` `swingFrameSeconds`/`swingHeft`/`swingHandling` | verified |
| `dfo_core::swing` ranged cadence | `combat/bowBloom.js` (BOW_FAST/BOW_KINDS), `characters/weaponStates.js` (`bowReloadSeconds`, the reload) | constants verified; full cycle not yet a stage |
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
| `dfo_core::maxprofile` `legal_gear`/`legal_frontier` | the game's own `skillKin`/`legendariesFor` (through `gear_profile`), and `dfo_core::analyze` for the DPS search | the frontier point that maximises uncapped, per-hit-capped or allowance DPS; tied points kept |
| `dfo_core::model_blow` `classic_strength` | `combat/formulas.js:88-92` (`damageModifier` + the override), `combat/pcaao.js:224-227` (`pcaaoDamageModifier`), `:1873-1875` (the install), `systems/modSettings.js:1269-1276` (`fixedStrengthDamageModifier` default), `combat/formulas.js:470-495`/`:420-440` (the stock arms) | differential `Strength damage modifier` (live `/10`, stock `/5`, overhaul) and `classic Strength end-to-end` (2 modes × 7 strengths × 9 builds) |
| `dfo_core::model_blow` `overhaul_racial`/`classic_racial`/`racial_modifiers` | `combat/pcaao.js:281-361` (`pcaaoRacialModifiers`), `combat/formulas.js:292-306` (`racialModifiers`), `systems/races.js:34-43` | differential `racial modifiers (overhaul and classic)` (144 + 48 exact), end-to-end, the backstab/condition/armour/traits/cap sample and the off-hand sample |
| `dfo_core::model_blow` `condition_percent` / `condition_multiplier` | `systems/item/itemTemplates.js:277-279` (`conditionPercentage`), `combat/pcaao.js:607-637` (`pcaaoAlterDamageBasedOnWepCondition`), applied at `:1800-1804` | differential stage `weapon condition bands` (every integer threshold, blade/blunt, sharpEdge on/off), end-to-end, off-hand/ranged and armour/traits/cap stages |
| `dfo_core::model_blow` `backstab_damage` / `hit_model` backstabBonus / `analyze` mixture | `combat/pcaao.js:469-479` (`pcaaoBackstabDamage`), `:1706` (`chanceToHitMod += backstab`), `:1724/1768`, `:1777`; `combat/formulas.js:507`; `scenes/hostCombat.js:327-332` (full checkout; `backstabChanceOf`, the facing test and the Watchful revenant) | differential stages `backstab damage roll` (exact), `backstab hit bonus and x3 mixture` (6 skills × 4 caps), `backstab off-hand`, `backstab ranged` |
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
| `dfo_core::model_blow` `echo_chances` / `after_share` echo branch (Stage 2.11b) | `systems/loot/lootPowers.js:374-376` (the roll), `:444-454` `again` (`n = max(1, round(damage))`, `door.hurtFoe` or `oweFoe`), `systems/playerDoor.js:47-56` `oweFoe`/`takeOwed`, `scenes/dungeonContext.js:4528-4531` (full checkout) `landOnBoss` (the owed number resisted as melee, added to the resisted blow, one claim) | the echo rides the claim on a relay body and is its own hit on an ordinary foe; compared value by value with the host's composition |
| `dfo_core::loot` `loot_power_terms` / `strikes_net` / `weapon_of` `powers` (Stage 2.11a) | `systems/loot/lootRarity.js:1196-1271` `LEGENDARY_POWERS`, `powerOf`, `powerIdsOf`; `systems/loot/lootPowers.js:244-258` `wornPowers`, `:265-268` `blowPowers`, `:286-347` `lootBlow` (conditions `:304-336`, `shareOf` `:176-181`, `out + flat` `:346`); `systems/enchantments.js:415-423` `mobileAffinityMatches`, `:622-631` / `:886-892` Potent Vs / Low Damage Vs, `:1031-1075` `doItemEnchantmentPayloads`; `combat/formulas.js:826-840` | an item's powers and rows are read by the code the what-if uses; verified against the oracle holding the item worn |
| `dfo_core::analyze` `analyze(...).with` / `weapon_blow` `opts.loot` / `after_share` `potent_vs` (pricing) | `systems/loot/lootPowers.js:176-181` `shareOf`, `:286-347` `lootBlow`; `systems/enchantments.js:622-631`, `:1031-1075` `doItemEnchantmentPayloads`; `combat/formulas.js:826-840` (`whole`, the Strikes payloads); `combat/twoHands/handsLaw.js` `OFF_HAND_BLOW` | one calculation; a what-if enters the blow where the game puts it |
| `dfo_core::target` `armour_piece` / `equip_armour` / `gear_enemy` | `combat/enemyEquipment.js` `armorOfMaterial`, `enemyArmorValues`, `equipmentVariantFor`, `assignEnemyStartingEquipment` (the fallback arm); the client's boot installs `systems/enemyExpansion/dexEquipment.js` `createDexEquipmentAssigner`, which `combat/enemyEquipment.js:346` calls before ItemHelper, and its class arm is `combat/rriEnemyEquipment.js:240-425`; `dfo_core::target` reads the mod's tables per roll with `systems/enemyExpansion/dexInstall.js` `dexRead` (nothing is installed globally); `systems/equip.js` `armorBodyParts`/`slotForBodyPart`; `scenes/hostCombat.js` `equipEnemy` (the placement) | the booted delegate's own item minter and ArmorValues pass; the stock `assignEnemyStartingEquipment` arm is only the fallback. `scenes/hostCombat.js` was not vendored, so the seven-slot placement is reproduced and pinned by the armour tests |
| `dfo_core::spells` `saving_chance_outcome` | `systems/spellcast.js` `savingChance` (`:130-190`), `savingLands` (`:194-199`), `careerTolerance` (`:61-68`), `spellHasFlags` (`:70-86`) | differential stages `spell career tolerance`, `spell player-race tolerance`, `saving lands and career tolerance`; `elementalResistanceChance`/the dice are not modelled |
| `dfo_core::theory`, `dfo_core::firmament` | `systems/firmamentPowers.js`, `net/firmament/*` | law/tree vendored byte-identical earlier; application is now ported and the `apply` family prices it |
