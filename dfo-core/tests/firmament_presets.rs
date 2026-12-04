//! A local invariant over the Firmament presets: every preset is keyed by its lower-case id, and every
//! preset prices from at least one channel (a weapon skill, a magic school, or its own channels). The Q2
//! question (does a preset change the folded numbers for a fixed tree?) is answered in
//! `tests/firmament_preset.rs`.

use dfo_core::firmament::{build_by_id, build_ids};
use dfo_core::value::Value::Str;

#[test]
fn every_preset_has_a_priceable_channel_and_a_lower_case_id() {
    let ids = build_ids();
    assert!(!ids.is_empty(), "the preset table is not empty");
    for id in &ids {
        let key = id.to_js_string();
        assert_eq!(key, key.to_lowercase(), "a preset id is lower case");
        let build = build_by_id(&Str(key.clone())).expect("build_by_id accepts its own id");
        let has_channel = !build.get("channels").items().is_empty();
        let has_skill_or_school =
            build.get("skill").as_str().is_some() || build.get("school").as_str().is_some();
        assert!(
            has_skill_or_school || has_channel,
            "preset {key} prices from a skill, a school or its own channels"
        );
    }
}
