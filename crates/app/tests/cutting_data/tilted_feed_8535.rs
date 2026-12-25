//! #8535: a tilted (3+2) Slot, Pocket or Contour drives Z in the program
//! and is judged by the slowest-axis rule (`feed_problem_in`), so its
//! suggested feed must be held to Z when Z is slower than X and Y.
//! Operations with no tilt or a tilt of 0 keep their X/Y suggestion.
//! Provenance: our own tests on the shipped "Tilt-head 5-axis" machine
//! (X/Y 5000, Z 3000 mm/min, A and B rotary axes).

use super::*;
use camcraft_app::machining3d::Entry3D;
use camcraft_app::operation::{OpType, Tilt, seed_params};

const BIT: &str = "Router up-cut 1/4 in";
const MACHINE: &str = "Tilt-head 5-axis";

fn tilt_deg(b_deg: f64) -> Option<Tilt> {
    Some(Tilt { basis_version: 1, a_deg: 0.0, b_deg, origin: [0.0, 0.0, 0.0] })
}

fn params_for(kind: OpType, tilt: Option<Tilt>) -> OpParams {
    let mut p = match kind {
        OpType::Slot => {
            let mut s = slot_params();
            if let OpParams::Slot { entry, clearance_z, retract_z, top_z, bottom_z, .. } = &mut s {
                *entry = Entry3D::Plunge;
                *clearance_z = Height::fixed(40.0);
                *retract_z = Some(Height::fixed(35.0));
                *top_z = Height::fixed(20.0);
                *bottom_z = Height::fixed(17.0);
            }
            s
        }
        OpType::Pocket => {
            let mut pk = seed_params(OpType::Pocket.ordinal());
            if let OpParams::Pocket { entry, clearance_z, retract_z, top_z, bottom_z, stepdown, stepover, .. } = &mut pk {
                *entry = Entry3D::Plunge;
                *clearance_z = Height::fixed(40.0);
                *retract_z = Some(Height::fixed(35.0));
                *top_z = Height::fixed(20.0);
                *bottom_z = Height::fixed(17.0);
                *stepdown = 3.0;
                *stepover = 4.0;
            }
            pk
        }
        OpType::Contour => {
            let mut ct = seed_params(OpType::Contour.ordinal());
            if let OpParams::Contour { clearance_z, retract_z, top_z, bottom_z, stepdown, .. } = &mut ct {
                *clearance_z = Height::fixed(40.0);
                *retract_z = Height::fixed(35.0);
                *top_z = Height::fixed(20.0);
                *bottom_z = Height::fixed(17.0);
                *stepdown = 3.0;
            }
            ct
        }
        other => panic!("unexpected op kind {other:?}"),
    };
    if let Some(slot) = p.tilt_slot() {
        *slot = tilt;
    }
    p
}

fn tilted_job(kind: OpType, tilt: Option<Tilt>) -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, LoadMachine::builtin(&world, MACHINE).expect("the shipped 5-axis machine mounts"));
    h.execute(&world, SetWorkMaterial::new(&world, Some(WorkMaterial::Hardwood)).expect("material"));
    h.execute(&world, AddTool::new(&world, BIT, catalog_tool(BIT)).expect("tool"));
    let stock = SetStock::new(&world, StockShape::Box { dx: 100.0, dy: 100.0, dz: 20.0 }, Default::default());
    h.execute(&world, stock.expect("stock"));
    h.execute(&world, CreateOperation::new(&world, "Op1", BIT, SrcRef::Stock, params_for(kind, tilt)).expect("create"));
    (world, h)
}

fn mounted_machine(world: &World) -> Machine {
    camcraft_app::machine::of_setup(world, None).1.expect("the 5-axis machine is mounted")
}

#[test]
fn tilted_slot_pocket_and_contour_pass_the_machine_feed_check() {
    for kind in [OpType::Slot, OpType::Pocket, OpType::Contour] {
        let (world, mut h) = tilted_job(kind, tilt_deg(30.0));
        let apply = ApplyCuttingData::new(&world, "Op1").expect("a suggestion");
        let s = apply.suggestion().clone();
        h.execute(&world, apply);
        h.execute(&world, GenerateOperation::new(&world, "Op1").expect("generate"));
        let path = model::find_by_name(&world, "Op1")
            .and_then(|e| model::toolpath_of(&world, &e))
            .expect("a generated path")
            .path;
        let has_cut_at_feed = path.moves.iter().any(|m| m.feed == Some(s.feed));
        assert!(has_cut_at_feed, "{kind:?}: path must contain moves at the suggested feed {}", s.feed);
        let c = check_document(&world, &mounted_machine(&world)).expect("checks");
        let feed_problems: Vec<_> = c.problems.iter().filter(|p| p.contains("feeds ") || p.contains("tops out")).collect();
        assert!(feed_problems.is_empty(), "{kind:?} tilted feed problems: {feed_problems:?}");
        assert_eq!(s.feed, 3000.0, "{kind:?} tilted should be held to Z 3000: {s:?}");
        assert!(
            s.notes.iter().any(|n| n.contains("held to the machine's 3000")),
            "{kind:?}: {:?}",
            s.notes
        );
        assert!(
            s.notes.iter().any(|n| n.contains("tilted")) && !s.notes.iter().any(|n| n.contains("slope")),
            "{kind:?} note must name tilt, not slope: {:?}",
            s.notes
        );
    }
}

#[test]
fn untilted_and_zero_tilt_slot_pocket_and_contour_keep_their_xy_suggestion() {
    for kind in [OpType::Slot, OpType::Pocket, OpType::Contour] {
        for (label, tilt) in [("no tilt", None), ("tilt 0", tilt_deg(0.0))] {
            let (world, _h) = tilted_job(kind, tilt);
            let apply = ApplyCuttingData::new(&world, "Op1").expect("a suggestion");
            let s = apply.suggestion();
            assert!(
                s.feed > 3000.0 && s.feed <= 5000.0,
                "{kind:?} ({label}) should keep X/Y suggestion above Z 3000: {s:?}"
            );
            assert!(
                !s.notes.iter().any(|n| n.contains("tilted")),
                "{kind:?} ({label}) must not carry a tilt note: {:?}",
                s.notes
            );
        }
    }
}
