//! #8226: the multi-setup refusal names a carried stock only for a setup
//! that takes one. Provenance: our own tests; no vendor material.
//!
//! Gate map: covers app::stock_view (multi_setup_refusal).

use super::*;

use crate::commands::{AlignPartToSetup, CreateSetup, History, ImportModel, SetSetupMachine};
use crate::geometry::cube;
use crate::setup_align::AlignPreset;

/// The refusal of a plan with two operations in Setup1 and two in Setup2.
fn refusal(world: &flecs_ecs::prelude::World) -> String {
    multi_setup_refusal(world, [Some("Setup1"), Some("Setup1"), Some("Setup2"), Some("Setup2")].into_iter())
}

#[test]
fn only_a_setup_that_takes_the_carried_stock_is_named() {
    let world = crate::world::new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", cube(Point3::ZERO, Point3::new(9.0, 9.0, 9.0))));
    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
    h.execute(&world, CreateSetup::new(&world, None, Some("Setup1")).expect("Setup2"));
    assert_eq!(refusal(&world), MULTI_SETUP_REFUSAL, "the same hold: its own stock");
    h.execute(&world, AlignPartToSetup::preset(&world, "Setup2", AlignPreset::FlipX).expect("flip"));
    let named = format!("{MULTI_SETUP_REFUSAL}; the operations of Setup2 use what Setup1 leaves behind");
    assert_eq!(refusal(&world), named, "once for its two operations");
    // #5435: a 30 degree skew turn carries, so Setup2 still takes the stock.
    h.execute(&world, AlignPartToSetup::angles(&world, "Setup2", [0.0, 0.0, 30.0]).expect("skew"));
    assert_eq!(crate::setup_stock::carry_refusal(&world, "Setup2"), None, "a skew turn carries");
    assert_eq!(refusal(&world), named, "the skew-turned Setup2 takes the carried stock");
    // A carry that is refused (#404, a machine change) hands Setup2 no stock.
    h.execute(&world, SetSetupMachine::builtin(&world, "Setup2", "Tormach 770M").expect("Setup2's own machine"));
    assert!(crate::setup_stock::carry_refusal(&world, "Setup2").is_some(), "a machine change is refused");
    assert_eq!(crate::setup_stock::effective(&world, "Setup2"), Some(crate::setup_stock::StockSource::FromPrevious));
    assert_eq!(refusal(&world), MULTI_SETUP_REFUSAL);
}
