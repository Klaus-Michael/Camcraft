//! #6888 review: a refused seed stops only the step from Auto to a stated
//! value, never the step back. A row on Auto keeps its toggle disabled and
//! says why; a stated row can always go back to Auto, because writing
//! `None` needs no seed.
//! Provenance: our own tests over the form helper `auto_opt`.

use camcraft_app::operation::{AutoField, OpType, SeedInputs, auto_seed};
use camcraft_app::units::Unit;
use egui::Vec2;
use egui::accesskit::Role;
use egui_kittest::kittest::{NodeT, Queryable};

use crate::egui_app::fields;
use crate::egui_app::test_harness::Harness;

/// A seed the law refuses: a Drill has no Stepover row.
fn refused() -> camcraft_app::operation::Seed {
    auto_seed(OpType::Drill, AutoField::Stepover, SeedInputs::new())
}

fn harness(start: Option<f64>) -> Harness<'static, Option<f64>> {
    Harness::builder().with_size(Vec2::new(600.0, 120.0)).build_ui_state(
        |ui, v: &mut Option<f64>| {
            super::auto_opt(ui, "Stepover", "Auto", v, "scallop law", refused(), |ui, x| {
                fields::num(ui, Unit::Millimeters, x);
            });
        },
        start,
    )
}

#[test]
fn a_stated_value_with_a_refused_seed_can_go_back_to_auto() {
    let mut h = harness(Some(1.5));
    h.run();
    let toggle = h.get_by_role_and_label(Role::CheckBox, "Auto");
    assert!(!toggle.accesskit_node().is_disabled(), "the way back to Auto stays open");
    toggle.click();
    h.run_steps(2);
    assert_eq!(*h.state(), None, "a click writes Auto without reading the seed");
}

#[test]
fn a_row_on_auto_with_a_refused_seed_stays_on_auto_and_says_why() {
    let mut h = harness(None);
    h.run();
    let toggle = h.get_by_role_and_label(Role::CheckBox, "Auto");
    assert!(toggle.accesskit_node().is_disabled(), "no number to seed: the toggle is locked");
    toggle.click();
    h.run_steps(2);
    assert_eq!(*h.state(), None, "a locked toggle leaves the row on Auto");
    let why = refused().refusal().map(ToString::to_string).unwrap_or_default();
    assert!(!why.is_empty());
    h.get_by_label(&why);
}
