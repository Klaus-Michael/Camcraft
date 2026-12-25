//! #8412, review 2 of #8431: two carries that no test held. The holes of a
//! linked setup, and the holes in a turned setup when the part itself moves.
//! Each compares the stored holes with a new recognition of the same part.
//! Provenance: our own tests, over the analytic plate of the parent suite.
use super::turn::{drill_holes, upright_drill};
use super::*;
use camcraft_app::commands::{CreateSetup, MoveModel, SetOperationSetup, SetSetupRelative};
use camcraft_app::drilling::Hole;

/// The holes that recognition finds now, in the setup of the operation.
fn detected_now(world: &World) -> Vec<Hole> {
    let e = model::find_by_name(world, "Cut").expect("the drill");
    let op = model::operation_of(world, &e).expect("an operation");
    let found = operation::detect_holes(world, "Cut", &op.params, op.setup.as_deref(), &op.src).expect("the plate has holes");
    let OpParams::Drill { holes, .. } = found.params else { panic!("expected Drill") };
    holes
}

/// Each stored hole is on a hole of the part, and none is counted twice.
pub(super) fn on_the_part(world: &World) {
    let mut found = detected_now(world);
    let stored = drill_holes(world);
    assert_eq!(stored.len(), 2);
    for h in &stored {
        let at = found.iter().position(|f| {
            (f.xy.x - h.xy.x).hypot(f.xy.y - h.xy.y) < 1e-5 && (f.entry_z - h.entry_z).abs() < 1e-5 && (f.floor_z - h.floor_z).abs() < 1e-5
        });
        found.remove(at.unwrap_or_else(|| panic!("{h:?} is on no hole of {found:?}")));
    }
}

#[test]
fn a_turn_of_the_parent_carries_the_holes_of_a_linked_setup() {
    let (world, mut h) = upright_drill();
    h.execute(&world, CreateSetup::new(&world, None, None).expect("a second setup"));
    h.execute(&world, SetOperationSetup::new(&world, "Cut", Some("Setup2")).expect("the drill goes there"));
    h.execute(&world, SetSetupRelative::link(&world, "Setup2", "Setup1", [0.0; 3]).expect("link"));
    on_the_part(&world);
    let before = drill_holes(&world);
    h.execute(&world, AlignPartToSetup::angles(&world, "Setup1", [0.0, 0.0, 90.0]).expect("turn the parent"));
    let after = drill_holes(&world);
    assert!(before.iter().zip(&after).all(|(b, a)| (b.xy.x - a.xy.x).hypot(b.xy.y - a.xy.y) > 1.0), "the holes moved: {before:?} {after:?}");
    on_the_part(&world);
    assert!(h.undo(&world));
    assert_eq!(drill_holes(&world), before);
    on_the_part(&world);
}

#[test]
fn a_move_of_the_part_in_a_turned_setup_carries_the_holes_in_the_setup_axes() {
    let (world, mut h) = upright_drill();
    h.execute(&world, AlignPartToSetup::angles(&world, "Setup1", [0.0, 0.0, 90.0]).expect("turn"));
    let before = drill_holes(&world);
    let at = Location { pos: Point3::new(4.0, 1.0, 2.0), ..Default::default() };
    h.execute(&world, MoveModel::new(&world, "part", at).expect("move the part"));
    // The move is stated in the document: X4 Y1 is X-1 Y4 after the turn.
    for (b, a) in before.iter().zip(&drill_holes(&world)) {
        assert!((a.xy.x - b.xy.x + 1.0).abs() < 1e-5 && (a.xy.y - b.xy.y - 4.0).abs() < 1e-5, "{b:?} {a:?}");
    }
    on_the_part(&world);
    assert!(h.undo(&world));
    assert_eq!(drill_holes(&world), before);
}
