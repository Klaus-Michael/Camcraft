//! #8249 part 1: the saved Rotary Flow ops (one with a lead, one with a
//! shift, one with neither) whose program the page must not change
//! (`off_tip_page`), their programs for the before/after comparison with
//! main, and the probe behind Max tilt's place. Paths are absolute so the
//! file builds on main too.
//! Provenance: our own fixture (the turned bar of
//! `crates/app/tests/operations/rotary_flow_lean.rs`); no vendor material.

use crate::egui_app::tests::*;
use camcraft_app::commands::{
    AddTool, CreateOperation, CreateSetup, GenerateOperation, History, ImportModel, LoadMachine, SetSetupWcsFromPivot, SetStock,
};
use camcraft_app::geometry::{Mesh, Point3, Triangle, feature};
use camcraft_app::operation::{FeatureSel, GeoSel, Height, OpParams, SrcRef};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;

/// A turned bar along world X: wall r6, the shoulder r6 to r5 between
/// x = 2 and x = 8, neck r5; 72 facets around, capped.
fn bar() -> Vec<Triangle> {
    let pt = |rho: f64, s: f64, j: usize| {
        let th = std::f64::consts::TAU * j as f64 / 72.0;
        Point3::new(s, rho * th.cos(), rho * th.sin())
    };
    let meridian = [(0.0, -16.0), (6.0, -16.0), (6.0, -8.0), (6.0, 2.0), (5.0, 8.0), (5.0, 16.0), (0.0, 16.0)];
    let mut f = Vec::new();
    for w in meridian.windows(2) {
        let ((ra, za), (rb, zb)) = (w[0], w[1]);
        for j in 0..72 {
            let k = (j + 1) % 72;
            let (a1, a2, b1, b2) = (pt(ra, za, j), pt(ra, za, k), pt(rb, zb, j), pt(rb, zb, k));
            if ra <= 1e-12 {
                f.push(Triangle::new(a1, b2, b1));
            } else if rb <= 1e-12 {
                f.push(Triangle::new(a1, a2, b2));
            } else {
                f.push(Triangle::new(a1, a2, b2));
                f.push(Triangle::new(a1, b2, b1));
            }
        }
    }
    f
}

fn flow(lead: f64, shift: f64, max_tilt_deg: f64) -> OpParams {
    OpParams::RotaryFlow {
        tolerance: 0.1,
        stepover: Some(2.0),
        clearance_z: Height::fixed(25.0),
        retract_z: None,
        feed: 500.0,
        plunge_feed: 100.0,
        climb: true,
        link_style: camcraft_app::multiaxis::RotaryLinkStyle::Lift,
        lateral_shift: shift,
        stock_to_leave: 0.0,
        lead_deg: lead,
        lag_deg: 0.0,
        max_tilt_deg,
        stated_axis: Some([1.0, 0.0, 0.0]),
        stepdown: None,
        max_passes: None,
        pass_lead: camcraft_app::multiaxis::RotaryLead::None,
    }
}

/// The project text of the bar on the microARC 4 with one Flow "OP".
fn saved(params: OpParams) -> String {
    let world = camcraft_app::world::new_world();
    let mut h = History::default();
    let tool = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == "BN-0600").map(|(_, t)| t).expect("ball");
    h.execute(&world, AddTool::new(&world, "BN-0600", tool).expect("tool"));
    h.execute(&world, LoadMachine::builtin(&world, "Tormach 770MX + microARC 4").expect("machine"));
    let loc = Location {
        pos: Point3::new(-16.0, 0.0, 0.0),
        rot: camcraft_app::geometry::quat_from_axis_angle(1, std::f64::consts::FRAC_PI_2),
    };
    h.execute(&world, SetStock::new(&world, StockShape::Cylinder { diameter: 12.0, height: 32.0 }, loc).expect("stock"));
    h.execute(&world, ImportModel::from_mesh("bar", Mesh::from_facets(bar())));
    // #5455: the WCS origin is on the A centreline, so the post states it.
    h.execute(&world, CreateSetup::new(&world, None, None).expect("setup"));
    h.execute(&world, SetSetupWcsFromPivot::new(&world, "Setup1", Some([0.0; 3])).expect("pivot"));
    let e = model::find_by_name(&world, "bar").expect("bar");
    let f = model::features_of(&world, &e).expect("features");
    let mut sides: Vec<(f64, GeoSel)> = feature::chains(&f)
        .into_iter()
        .filter_map(|c| {
            let pts = feature::chain_points(&f, &c);
            let at = [2.0, 8.0].into_iter().find(|&st| pts.len() >= 10 && pts.iter().all(|p| (p[0] - st).abs() < 1e-4));
            at.map(|st| (st, GeoSel { entity: "bar".into(), feature: FeatureSel::Chain(c.id) }))
        })
        .collect();
    sides.sort_by(|a, b| a.0.total_cmp(&b.0));
    let src = SrcRef::Selection(sides.into_iter().map(|(_, g)| g).collect());
    h.execute(&world, CreateOperation::new(&world, "OP", "BN-0600", src, params).expect("create"));
    camcraft_app::project::save_text(&world).expect("save")
}

/// Generates "OP" and posts the program.
pub(super) fn program(state: &State) -> String {
    let cmd = GenerateOperation::new(&state.world, "OP").expect("generate");
    History::default().execute(&state.world, cmd);
    camcraft_app::posting::post_setup_unwritten(&state.world).expect("post").program
}

/// The three saved ops the page must not change: (case, lead, shift).
pub(super) const SAVED: [(&str, f64, f64); 3] = [("lead", 10.0, 0.0), ("shift", 0.0, 1.0), ("neither", 0.0, 0.0)];

/// The state with the saved op of `lead` and `shift` opened.
pub(super) fn opened(lead: f64, shift: f64) -> State {
    let state = State::new();
    camcraft_app::project::open(&state.world, &saved(flow(lead, shift, 60.0))).expect("open");
    state
}

/// #8249 evidence for the PR body: the program of each saved op, as
/// `<dir>/<case>.nc`. Run on main for "before" (this file copied there)
/// and here for "after"; the files compare byte for byte.
#[test]
#[ignore = "evidence generator: opt-in with CAMCRAFT_8249_NC_OUT"]
fn dump_programs_8249() {
    let Some(dir) = std::env::var_os("CAMCRAFT_8249_NC_OUT").map(std::path::PathBuf::from) else { return };
    let _ = std::fs::create_dir_all(&dir);
    for (case, lead, shift) in SAVED {
        std::fs::write(dir.join(format!("{case}.nc")), program(&opened(lead, shift))).expect("write");
    }
}

/// Why Max tilt sits under Tilt (decision 8249): in Rotary Flow it only
/// clamps a lead or side tilt (`tilt::command_axis`,
/// `command_axis_about`), so with no tilt - Off or Shift - any max tilt
/// posts the same program.
#[test]
fn max_tilt_changes_no_program_without_a_tilt() {
    for shift in [0.0, 1.0] {
        let posted = |max: f64| {
            let state = State::new();
            camcraft_app::project::open(&state.world, &saved(flow(0.0, shift, max))).expect("open");
            program(&state)
        };
        assert_eq!(posted(5.0), posted(90.0), "shift {shift}");
    }
    let leaned = |max: f64| {
        let state = State::new();
        camcraft_app::project::open(&state.world, &saved(flow(10.0, 0.0, max))).expect("open");
        program(&state)
    };
    assert_ne!(leaned(5.0), leaned(90.0), "with a lead, the cone clamps it");
}
