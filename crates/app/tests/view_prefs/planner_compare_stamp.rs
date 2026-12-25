//! #8181: a change of DEBUGGING V2 PATHS leaves no path of the other
//! planner current: a 2D Contour generated under one choice reads Stale
//! under the other, and a kind outside phase 1 (Drill) stays current.
//! Provenance: our own tests of the operation stamp.

use super::{OP, cached, pocket_block, pocket_job};
use camcraft_app::commands::{GenerateOperation, History};
use camcraft_app::operation::planner_choice::{V2_EXPERIMENTAL, planner_env_override, set_planner_choice};
use camcraft_app::operation::{self, OpStatus};
use camcraft_app::{model, project, setup};
use flecs_ecs::prelude::World;

fn status(world: &World, name: &str) -> OpStatus {
    let e = model::find_by_name(world, name).expect("op");
    operation::status_of(world, &e)
}

fn is_v2(world: &World) -> bool {
    cached(world).expect("path").notes.iter().any(|n| n.starts_with(V2_EXPERIMENTAL))
}

#[test]
fn a_contour_of_one_planner_reads_stale_under_the_other_and_generates_again() {
    assert_eq!(planner_env_override(), None, "CAMCRAFT_PLANNER is set: unset it to run this pin");
    for start_v2 in [false, true] {
        let (world, mut h) = pocket_job(Some(super::TOOL), pocket_block());
        set_planner_choice(&world, start_v2);
        h.execute(&world, GenerateOperation::new(&world, OP).expect("generate"));
        assert_eq!((status(&world, OP), is_v2(&world)), (OpStatus::Ok, start_v2), "v2 = {start_v2}");
        set_planner_choice(&world, !start_v2);
        assert_eq!(status(&world, OP), OpStatus::Stale, "a path of the other planner is not current (v2 = {start_v2})");
        h.execute(&world, GenerateOperation::new(&world, OP).expect("generate again"));
        assert_eq!((status(&world, OP), is_v2(&world)), (OpStatus::Ok, !start_v2), "the new path is of the new choice");
        set_planner_choice(&world, start_v2);
        assert_eq!(status(&world, OP), OpStatus::Stale, "and back again (v2 = {start_v2})");
    }
}

/// The default (v1) stamp is the stamp of before #8181: a saved project
/// stays current when it opens under v1, and reads Stale under v2.
#[test]
fn a_saved_v1_contour_stays_current_under_v1_and_reads_stale_under_v2() {
    assert_eq!(planner_env_override(), None, "CAMCRAFT_PLANNER is set: unset it to run this pin");
    let (world, mut h) = pocket_job(Some(super::TOOL), pocket_block());
    h.execute(&world, GenerateOperation::new(&world, OP).expect("generate"));
    let path = std::env::temp_dir().join(format!("camcraft-8181-{}.camproj", std::process::id()));
    project::save(&world, &path).expect("save");
    for v2 in [false, true] {
        let back = camcraft_app::world::new_world();
        set_planner_choice(&back, v2);
        project::load(&back, &path).expect("load");
        let want = if v2 { OpStatus::Stale } else { OpStatus::Ok };
        assert_eq!(status(&back, OP), want, "opened under v2 = {v2}");
    }
    let _ = std::fs::remove_file(&path);
}

#[test]
fn a_drill_stays_current_through_both_changes() {
    let world = camcraft_app::world::new_world();
    let proj = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/catalog/2d/first-part/first-part.camproj");
    project::load(&world, &proj).expect("load the first part");
    let mut h = History::default();
    for (op, _) in setup::operation_order(&world) {
        h.execute(&world, GenerateOperation::new(&world, &op).expect("generate"));
    }
    assert_eq!(status(&world, "Drill1"), OpStatus::Ok);
    for v2 in [true, false] {
        set_planner_choice(&world, v2);
        assert_eq!(status(&world, "Drill1"), OpStatus::Ok, "v2 = {v2}");
    }
}
