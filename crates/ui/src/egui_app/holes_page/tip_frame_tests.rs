//! #7909: the Drill page's "Deepest tip Z" is the Z the posted drill cycle
//! reaches - the program Z in the setup's work offset, as its own hint says -
//! on a self-made block with the work zero at the stock top, and with the
//! work zero at the model origin, where the number does not move.
//! Provenance: our own tests over RS-274 work-offset semantics and the
//! drill depth rule of machining handbooks; no vendor material.
//! Gate map: covers ui::egui_app::holes_page::summary.

use camcraft_app::commands::{AddTool, CreateOperation, ImportModel};
use camcraft_app::drilling::{BreakThroughFrom, CycleChoice, Hole};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::{Tool, catalog};
use camcraft_app::units::Unit;

use crate::state::{CommandKind, State};

const TOOL: &str = "DR-0600";

fn run(state: &mut State, k: CommandKind) {
    state.pending.push_back(k);
    state.drain_actions();
}

fn drill_tool() -> Tool {
    catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("DR-0600")
}

/// One through hole of 6 mm in the stock beside the part: entry at the stock
/// top (Z 20), floor at Z 6, so the tip stays above the stock bottom (Z 0)
/// and the 16.8 mm depth within the drill's 18 mm flute.
fn drill() -> OpParams {
    let hole = Hole { xy: Point2::new(-24.0, 0.0), radius: 3.0, entry_z: 20.0, floor_z: 6.0, through: true, stepped: false };
    OpParams::Drill {
        clearance_z: Height::fixed(40.0),
        retract_z: None,
        top_z: Height::fixed(22.0),
        bottom_z: None,
        cycle: CycleChoice::Auto,
        peck: 0.0,
        dwell: 0.0,
        feed: 200.0,
        plunge_feed: 100.0,
        holes: vec![hole],
        cross: Vec::new(),
        break_through: Some(1.0),
        break_through_from: BreakThroughFrom::FullDiameter,
        picks: Default::default(), deep_peck: None,
    }
}

/// A 60 x 60 x 20 stock (Z 0..20) round a part that leaves the hole's place
/// free; the work zero at `wcs_z`, or never placed. The Drill "D1" is shown.
fn block(wcs_z: Option<f64>) -> State {
    let mut state = State::new();
    run(&mut state, CommandKind::SetStock { shape: StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, pos: [0.0; 3], yaw_deg: 0.0 });
    state.history.execute(&state.world, AddTool::new(&state.world, TOOL, drill_tool()).expect("tool"));
    let part = ImportModel::from_mesh("part", cube(Point3::new(-15.0, -15.0, 6.0), Point3::new(15.0, 15.0, 18.0)));
    state.history.execute(&state.world, part);
    if let Some(z) = wcs_z {
        run(&mut state, CommandKind::SetWcs { pos: [0.0, 0.0, z], roll_deg: 0.0, pitch_deg: 0.0, yaw_deg: 0.0 });
    }
    let op = CreateOperation::new(&state.world, "D1", TOOL, SrcRef::Entity("part".into()), drill()).expect("operation");
    state.history.execute(&state.world, op);
    state.op_ui.name = "D1".into();
    state.op_ui.tool = TOOL.into();
    state.op_ui.params = drill();
    run(&mut state, CommandKind::Select(Some("D1".into())));
    state
}

/// The page's "Deepest tip Z ..." line, as its Geometry tab builds it.
fn page_tip(state: &mut State) -> String {
    let setup = crate::interact::shown_setup(state);
    let tool = drill_tool();
    let lines = super::cached(state, crate::egui_app::op_tabs::SEC_GEO, setup.as_deref(), Some(&tool), Unit::Millimeters);
    lines.expect("a through hole has a deepest tip").tip.clone()
}

/// The Z word of the posted drill cycle (G73 / G81 / G82 / G83).
fn posted_cycle_z(state: &mut State) -> f64 {
    run(state, CommandKind::GenerateOperation("D1".into()));
    let posted = camcraft_app::posting::post_setup_unwritten(&state.world).unwrap_or_else(|e| panic!("post: {e}; {}", state.status));
    let cycle = |w: &str| matches!(w, "G73" | "G81" | "G82" | "G83");
    let zs: Vec<f64> = posted
        .program
        .lines()
        .filter(|l| l.split_whitespace().any(cycle))
        .flat_map(|l| l.split_whitespace().filter_map(|w| w.strip_prefix('Z').and_then(|z| z.parse().ok())).collect::<Vec<f64>>())
        .collect();
    assert_eq!(zs.len(), 1, "one cycle Z for one hole: {zs:?}\n{}", posted.program);
    zs[0]
}

/// #7909 (2): the work zero at the stock top (Z 20). The page's deepest tip is
/// the Z the posted cycle drills to: floor 6 - 1 mm break-through - the
/// 118 deg point of a 6 mm drill (1.803) - 20 = -16.803.
#[test]
fn the_deepest_tip_is_the_z_the_posted_cycle_reaches() {
    let mut state = block(Some(20.0));
    let tip = page_tip(&mut state);
    let posted = posted_cycle_z(&mut state);
    assert!((posted + 16.803).abs() < 1e-3, "the post drills to {posted}");
    assert_eq!(tip, format!("Deepest tip Z {posted:.3}"), "the page says the posted Z");
}

/// #7909: the work zero at the model origin, placed or never placed: the tip
/// is world Z as before (6 - 2.803 = 3.197), and still the posted Z.
#[test]
fn a_work_zero_at_the_model_origin_moves_no_tip() {
    for wcs in [Some(0.0), None] {
        let mut state = block(wcs);
        let tip = page_tip(&mut state);
        assert_eq!(tip, "Deepest tip Z 3.197", "{wcs:?}");
        let posted = posted_cycle_z(&mut state);
        assert!((posted - 3.197).abs() < 1e-3, "{wcs:?}: the post drills to {posted}");
    }
}

/// #7909: the frame is part of the summary cache's key: a still page builds
/// nothing, a moved work zero builds the lines once, in the new frame.
#[test]
fn a_moved_work_zero_builds_the_tip_again() {
    let mut state = block(Some(20.0));
    assert_eq!(page_tip(&mut state), "Deepest tip Z -16.803");
    let once = state.frame_cache.drill_tip.builds();
    assert_eq!(page_tip(&mut state), "Deepest tip Z -16.803");
    assert_eq!(state.frame_cache.drill_tip.builds(), once, "a still page builds nothing");
    run(&mut state, CommandKind::SetWcs { pos: [0.0, 0.0, 10.0], roll_deg: 0.0, pitch_deg: 0.0, yaw_deg: 0.0 });
    assert_eq!(page_tip(&mut state), "Deepest tip Z -6.803", "3.197 - 10");
    assert_eq!(state.frame_cache.drill_tip.builds(), once + 1, "a moved work zero builds once");
}
