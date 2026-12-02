/*
 * dfo-dps - the Gilded loot records whose POWER the model reads.
 *
 * The vendored cut (a3eb1605) has no `retributions-call` record; the shipped 0.1.14631 build does, and its `brand`
 * power is what the 14631 build's loot switch adds. `powerOf` in `vendor/upstream/.../lootRarity.js` answers the cut's
 * registry only (`_gilded` is module-private and unset on that import path), so this module is the ONE home for the
 * shipped record and `powerOf` here is the model's read: the vendored answer first, then this record.
 *
 * Drift finding BRAND-14631 (`CHANGELOG-MECHANICS.md`): the record is `Retribution`, a fire `brand` of flat 8. Only
 * the power is modelled; the Gilded item itself is not. The `brand` damage arm is 14631-only, so the cut's numbers do
 * not move while the record is readable at both builds.
 */
import { powerOf as cutPowerOf } from '../vendor/upstream/a3eb1605/src/systems/loot/lootRarity.js';

/** `retributions-call`'s power record, as the shipped build holds it (drift finding BRAND-14631). */
export const RETRIBUTIONS_CALL = Object.freeze({ name: 'Retribution', kind: 'brand', element: 'fire', flat: 8 });

const GILDED_POWERS = Object.freeze({ 'retributions-call': RETRIBUTIONS_CALL });

/** `powerOf`, the model's read: the vendored registry, then the shipped Gilded record it does not carry. */
export const powerOf = (id) => cutPowerOf(id) ?? (typeof id === 'string' ? (GILDED_POWERS[id] ?? null) : null);
