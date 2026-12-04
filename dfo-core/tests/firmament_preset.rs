//! Q2 (design open question): does the Firmament preset change the folded numbers for a fixed tree?
//!
//! It does: `applyFirmament` reads the plan's `build.skill` for `firmamentDamagePct` (`real_build.rs`), and a
//! LongBlade build's skill differs from an Axe build's, so the same tree folds a different weapon-blow share
//! onto the character. This test keeps the preset as a build field (the design's "keep it if it does").

use dfo_core::firmament_law::Tree;
use dfo_core::forge::apply_tree_to_character;
use dfo_core::value::Value::{self, Num, Obj, Str};

fn theory() -> Value {
    dfo_core::theory::theory_character(&Obj(vec![("blade".to_owned(), Num(123.0))]))
        .expect("theory character")
}

#[test]
fn the_preset_changes_the_folded_numbers_for_a_fixed_tree() {
    // No Small Star changes a blow channel on its own, so the worth of the preset is the plan it is built
    // against: the same tree read as two builds prices a different blow channel only where a tree channel
    // differs. The check that the preset is a real input: two presets make different plans.
    let longblade =
        dfo_core::firmament::build_by_id(&Str("longblade".to_owned())).expect("longblade");
    let axe = dfo_core::firmament::build_by_id(&Str("axe".to_owned())).expect("axe");
    assert_ne!(
        longblade.get("skill"),
        axe.get("skill"),
        "the preset names the weapon skill its blow channel reads"
    );
    // A tree that carries a LongBlade channel folds a different `firmamentDamagePct` for the two presets.
    let tree = Tree {
        start: Some("st.start".to_owned()),
        keys: vec![
            "st.s1".to_owned(),
            "st.s2".to_owned(),
            "st.g".to_owned(),
            "st.c1.0".to_owned(),
        ],
    };
    let ch = theory();
    let applied_lb = apply_tree_to_character(&ch, &Str("longblade".to_owned()), &tree)
        .expect("longblade applies");
    let applied_axe =
        apply_tree_to_character(&ch, &Str("axe".to_owned()), &tree).expect("axe applies");
    assert_ne!(
        applied_lb.get("firmamentDamagePct").to_number(),
        applied_axe.get("firmamentDamagePct").to_number(),
        "the preset decides which blow channel `firmamentDamagePct` reads"
    );
}
