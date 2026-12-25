//! Which own block is an old copy of the stock that its setup takes (#8755):
//! a block, a bar and a model, turned and changed.
//! Provenance: our own blocks, our own numbers.

use super::is_old;
use crate::commands::{ActivateSetup, AlignPartToSetup, CreateSetup, History, ImportModel, SetSetupStockSource, SetStock};
use crate::geometry::{Point3, cube};
use crate::setup_stock::{self, StockSource};
use crate::stock::StockShape;

/// Setup2 takes the stock of Setup1, turned by `turn`; then Setup1 gets `then`.
fn old(first: StockShape, turn: f64, then: Option<StockShape>, source: StockSource) -> bool {
    let world = crate::world::new_world();
    let mut h = History::default();
    let block = |top: f64| cube(Point3::new(-30.0, -20.0, 0.0), Point3::new(30.0, 20.0, top));
    h.execute(&world, ImportModel::from_mesh("part", block(20.0)));
    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
    h.execute(&world, SetStock::new(&world, first, Default::default()).expect("stock"));
    h.execute(&world, CreateSetup::new(&world, None, Some("Setup1")).expect("Setup2"));
    if turn != 0.0 {
        h.execute(&world, AlignPartToSetup::angles(&world, "Setup2", [turn, 0.0, 0.0]).expect("turn"));
    }
    if setup_stock::effective(&world, "Setup2") != Some(source) {
        h.execute(&world, SetSetupStockSource::new(&world, "Setup2", source).expect("source"));
    }
    if let Some(shape) = then {
        h.execute(&world, ImportModel::from_mesh("low", block(12.0)));
        h.execute(&world, ActivateSetup::new(&world, Some("Setup1")).expect("Setup1"));
        h.execute(&world, SetStock::new(&world, shape, Default::default()).expect("the changed stock"));
    }
    is_old(&world, Some("Setup2"))
}

#[test]
fn a_copy_is_old_only_when_the_stock_of_the_setup_before_it_changed() {
    let block = |dz: f64| StockShape::Box { dx: 60.0, dy: 40.0, dz };
    let bar = |diameter: f64, height: f64| StockShape::Cylinder { diameter, height };
    let model = |name: &str| StockShape::FromModel { source: name.into() };
    // A lean makes the own block an upright box again. That is not the leaned
    // block that Setup1 leaves, so the chain starts on the real one.
    assert!(old(block(20.0), 30.0, None, StockSource::FromPrevious), "a leaned setup");
    for turn in [0.0, 90.0, 180.0] {
        // A bar cannot lie on its side: that turn is refused.
        let lies = |shape: &StockShape| turn == 90.0 && matches!(shape, StockShape::Cylinder { .. });
        for first in [block(20.0), bar(80.0, 20.0), model("part")].into_iter().filter(|s| !lies(s)) {
            assert!(!old(first.clone(), turn, None, StockSource::FromPrevious), "{first:?} turned {turn}: the copy is right");
        }
        for (first, then) in [
            (block(20.0), block(19.6)),
            (bar(80.0, 20.0), bar(80.0, 19.6)),
            (bar(80.0, 20.0), bar(79.0, 20.0)),
            (model("part"), model("low")),
            (block(20.0), bar(80.0, 20.0)),
        ].into_iter().filter(|(first, _)| !lies(first)) {
            assert!(old(first.clone(), turn, Some(then.clone()), StockSource::FromPrevious), "{first:?} to {then:?}, turned {turn}");
        }
        assert!(!old(block(20.0), turn, Some(block(10.0)), StockSource::Own), "its own stock is no copy that it takes");
    }
}
