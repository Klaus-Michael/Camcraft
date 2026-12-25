//! #2588: a pointed drill and its drilling operation in the sim job of the shipped first
//! part.
//! Provenance: our own `examples/first-part.camproj`.
//!
//! Gate map (#2588): covers app::sim_job.

use std::path::Path;

use flecs_ecs::prelude::World;

use camcraft_app::commands::History;
use camcraft_app::operation::resolve_params;
use camcraft_app::world::new_world;
use camcraft_app::{model, project};
use camcraft_sim::sim_bundle::BundleToolKind;

use super::{Tmp, export, generate, path_of};

/// The shipped first part with its three operations generated.
pub(super) fn first_part() -> (World, History) {
    let world = new_world();
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/first-part.camproj");
    project::load(&world, &path).expect("the example loads");
    let mut h = History::default();
    for name in ["Face1", "2D Pocket1", "Drill1"] {
        generate(&world, &mut h, name);
    }
    (world, h)
}

#[test]
fn the_shipped_first_part_exports_its_drill_and_its_cycles() {
    let (world, _h) = first_part();
    let tmp = Tmp::new("drill");
    let job = export(&world, &tmp.join("job"));
    let tool = |name: &str| job.tools.iter().find(|t| t.name.as_deref() == Some(name)).expect("tool");
    let stored = model::tool_of(&world, &model::find_by_name(&world, "DR-0600").expect("tool")).expect("tool");
    let drill = tool("DR-0600");
    assert_eq!(drill.kind, Some(BundleToolKind::Drill));
    assert_eq!((drill.tip_angle_deg, drill.corner_radius_mm), (Some(stored.tip_angle), Some(0.0)));
    assert_eq!(stored.tip_angle, 118.0);
    assert_eq!((drill.dia_mm, drill.flute_length_mm, drill.loc_mm), (Some(6.0), Some(stored.flute_len), Some(stored.flute_len)));
    assert_eq!((drill.shank_dia_mm, drill.stickout_mm), (Some(stored.shank_d), Some(stored.flute_len + stored.shank_len)));
    assert_eq!((drill.holder_dia_mm, drill.holder_length_mm), (Some(stored.holder_d), Some(stored.holder_len)));
    for name in ["EM-1000-4FL", "EM-0600-4FL"] {
        assert_eq!((tool(name).kind, tool(name).tip_angle_deg), (Some(BundleToolKind::EndMill), None));
    }

    let plan = job.plan.as_ref().expect("plan");
    let op = plan.iter().find(|o| o.name == "Drill1").expect("the drilling operation");
    assert_eq!(drill.number, Some(i64::from(op.tool_number)));
    let stored_op = model::operation_of(&world, &model::find_by_name(&world, "Drill1").expect("op")).expect("op");
    let heights = resolve_params(&world, None, Some(&stored_op.src), &stored_op.params).expect("heights");
    assert_eq!((op.clearance_z_mm, op.retract_z_mm), (heights.clearance, heights.retract.unwrap_or(heights.clearance)));
    let text = camcraft_app::cl::text::to_text(&path_of(&world, "Drill1")).expect("text");
    assert_eq!(op.toolpath, camcraft_app::cl::text::from_text(&text).expect("reads"));
    let cycles = path_of(&world, "Drill1").cycles;
    assert_eq!((cycles.len(), op.toolpath.cycles.len()), (4, 4));
    for (read, made) in op.toolpath.cycles.iter().zip(&cycles) {
        assert_eq!((read.kind, read.r_z, read.bottom_z, read.peck), (made.kind, made.r_z, made.bottom_z, made.peck));
    }
}
