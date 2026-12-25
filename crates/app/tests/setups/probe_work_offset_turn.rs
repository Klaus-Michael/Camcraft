//! #8684: a turn of the part while "Probe work offset" is on. The probe of
//! the setup finds its target at each generation, so it does not stop the
//! turn. A probe that a user made or edited does.
//! Gate map: covers app::commands::turn_places, app::commands::setup_probe
//! and app::operation::job.
//! Provenance: our own block, our own numbers.

use super::{CreateOperation, CreateSetup, GenerateOperation, History, OpParams, OpStatus, Point3, SrcRef, box_stock, catalog_tool, model, new_world};
use camcraft_app::commands::{AddTool, AlignPartToSetup, EditOperationParams, ImportModel, SetSetupProbeWorkOffset};
use camcraft_app::geometry::{Mesh, Triangle};
use camcraft_app::posting::{self, builtin_post_text};
use camcraft_app::probing::{ProbeDir, ProbeMode};
use flecs_ecs::prelude::World;

const PROBE: &str = "ProbeWCS1";

/// A part of 40 x 30 x 15 in a stock, and a setup with its own probe.
fn probed() -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    box_stock(&world, &mut h, 60.0, 60.0, 20.0);
    let p = |i: usize| Point3::new([-20.0, 20.0][i & 1], [-15.0, 15.0][i >> 1 & 1], [0.0, 15.0][i >> 2 & 1]);
    let sides = [[0, 2, 3, 1], [4, 5, 7, 6], [0, 1, 5, 4], [2, 6, 7, 3], [0, 4, 6, 2], [1, 3, 7, 5]];
    let part = sides.iter().flat_map(|q| [Triangle::new(p(q[0]), p(q[1]), p(q[2])), Triangle::new(p(q[0]), p(q[2]), p(q[3]))]).collect();
    h.execute(&world, ImportModel::from_mesh("part", Mesh::from_facets(part)));
    h.execute(&world, AddTool::new(&world, "PRB-0400", catalog_tool("PRB-0400")).expect("probe tool"));
    h.execute(&world, CreateSetup::new(&world, None, None).expect("setup"));
    h.execute(&world, SetSetupProbeWorkOffset::new(&world, Some("Setup1"), true).expect("enable"));
    (world, h)
}

fn params(world: &World) -> OpParams {
    model::operation_of(world, &model::find_by_name(world, PROBE).expect("the probe")).expect("operation").params
}

fn generate(world: &World, h: &mut History) {
    h.execute(world, GenerateOperation::new(world, PROBE).expect("generates"));
}

fn posted(world: &World) -> Result<(), String> {
    posting::program_context(world, builtin_post_text("Haas").expect("the post"), None).map(|_| ())
}

fn turn(world: &World) -> Result<AlignPartToSetup, String> {
    AlignPartToSetup::angles(world, "Setup1", [90.0, 0.0, 0.0]).map_err(|e| e.to_string())
}

/// The height of the stock top, and of the touch over it.
fn touch(world: &World) -> (f64, f64) {
    let top = model::stock_world_aabb_for(world, Some("Setup1")).expect("stock").max.z;
    let path = model::toolpath_of(world, &model::find_by_name(world, PROBE).expect("the probe")).expect("a path").path;
    (top, path.probes.first().expect("a touch").target.z - top)
}

#[test]
fn the_part_turns_and_the_probe_finds_the_new_stock_top() {
    let (world, mut h) = probed();
    generate(&world, &mut h);
    assert_eq!(posted(&world), Ok(()));
    let before = touch(&world);
    h.execute(&world, turn(&world).expect("the probe of the setup does not stop the turn"));
    let e = model::find_by_name(&world, PROBE).expect("the probe");
    assert_eq!(camcraft_app::operation::status_of(&world, &e), OpStatus::Stale, "the old path is not posted");
    assert!(posted(&world).is_err());
    generate(&world, &mut h);
    assert_eq!(posted(&world), Ok(()));
    let after = touch(&world);
    assert!((after.0 - before.0).abs() > 1.0, "the stock top is at another height: {before:?} {after:?}");
    assert!((after.1 - before.1).abs() < 1e-6, "the touch goes with the stock top: {before:?} {after:?}");
}

#[test]
fn an_edited_probe_and_the_probe_of_a_user_still_stop_the_turn() {
    // The direction edited, and the mode edited with the direction still down.
    for (new_mode, new_dir) in [(ProbeMode::Face, ProbeDir::XPos), (ProbeMode::Boss, ProbeDir::ZNeg)] {
        let (world, mut h) = probed();
        let mut edited = params(&world);
        let OpParams::Probe { mode, dir, .. } = &mut edited else { panic!("a probe") };
        (*mode, *dir) = (new_mode, new_dir);
        h.execute(&world, EditOperationParams::new(&world, PROBE, edited).expect("the user edits the probe"));
        assert!(turn(&world).is_err_and(|w| w.contains("ProbeWCS1: the probe target")), "{new_mode:?} {new_dir:?}");
    }

    let (world, mut h) = probed();
    let mut own = params(&world);
    let OpParams::Probe { set_wcs, .. } = &mut own else { panic!("a probe") };
    *set_wcs = None;
    h.execute(&world, CreateOperation::new(&world, "Mine", "PRB-0400", SrcRef::Stock, own).expect("the probe of a user"));
    assert!(turn(&world).is_err_and(|w| w.contains("Mine: the probe target")));
}
