//! #7409 review: the rotary stock to leave at the document, on the cases
//! the counted review named:
//! - the pass spacing is the REAL ball's: Rotary Parallel refuses a
//!   stepover past the real diameter with an allowance as at 0;
//! - a stated radial band holds the emitted cut on the review's keyed
//!   bar (6.5..9.8 mm, 1.5 mm stepover) with 0.5 mm left;
//! - an allowance no grown ball can carry is refused by name;
//! - undo, redo, copy and delete keep the allowance with the operation;
//! - the next rotary finish is judged against the declared blank, not
//!   the stock the allowance pass left (the limit the guide states).
//!
//! Gate map (#7409): covers app::operation, app::commands, sim::verify, motion::multiaxis.
//!
//! Provenance: our own fixtures and engines; nothing from vendor binaries.

mod common;

use camcraft_app::cl::{Move, MoveKind};
use camcraft_app::commands::{
    AddTool, CreateOperation, DeleteOperation, EditOperationParams, GenerateOperation, History, ImportModel,
    PasteOperation, SetStock,
};
use camcraft_app::geometry::{quat_from_axis_angle, Mesh, Point3, Triangle};
use camcraft_app::model;
use camcraft_app::operation::{self, Height, OpParams, OpStatus, RadialHeight, SrcRef};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::verify::Warning;
use camcraft_app::world::new_world;
use common::rotary_bar::{params, world_for, Kind, BAR_R, HALF_L};
use flecs_ecs::prelude::World;

fn leave_of(p: &OpParams) -> f64 {
    match p {
        OpParams::RotaryParallel { stock_to_leave, .. }
        | OpParams::RotaryFlow { stock_to_leave, .. }
        | OpParams::RotaryGuided { stock_to_leave, .. } => *stock_to_leave,
        _ => unreachable!("a rotary ball kind"),
    }
}

fn set_leave(p: &mut OpParams, s: f64) {
    match p {
        OpParams::RotaryParallel { stock_to_leave, .. }
        | OpParams::RotaryFlow { stock_to_leave, .. }
        | OpParams::RotaryGuided { stock_to_leave, .. } => *stock_to_leave = s,
        _ => unreachable!("a rotary ball kind"),
    }
}

fn op_params(world: &World, name: &str) -> OpParams {
    let e = model::find_by_name(world, name).expect("op");
    model::operation_of(world, &e).expect("operation").params
}

#[test]
fn a_stepover_past_the_real_ball_is_refused_with_an_allowance() {
    // BN-0600 is 6 mm: passes 6.5 mm apart leave uncut ground under it.
    // A 3 mm allowance plans a 12 mm ball, and the passes are still
    // refused - the spacing is the real ball's.
    let world = world_for(Kind::Parallel);
    let mut h = History::default();
    for s in [0.0, 3.0] {
        let mut p = params(Kind::Parallel);
        if let OpParams::RotaryParallel { stepover, .. } = &mut p {
            *stepover = Some(6.5);
        }
        set_leave(&mut p, s);
        h.execute(&world, EditOperationParams::new(&world, "OP", p).expect("edit"));
        let err = GenerateOperation::new(&world, "OP").map(|_| ()).expect_err("refused").to_string();
        assert!(err.contains("stepover 6.5 mm reaches the scallop ceiling"), "{s}: {err}");
    }
}

/// A closed prism along +x from `x0` to `x1` over the cross-section
/// `ring` (y, z), counter-clockwise and star-shaped from the axis.
fn prism(ring: &[(f64, f64)], x0: f64, x1: f64) -> Vec<Triangle> {
    let p = |x: f64, (y, z): (f64, f64)| Point3::new(x, y, z);
    let mut t = Vec::new();
    for k in 0..ring.len() {
        let (a, b) = (ring[k], ring[(k + 1) % ring.len()]);
        t.push(Triangle::new(p(x0, a), p(x0, b), p(x1, b)));
        t.push(Triangle::new(p(x0, a), p(x1, b), p(x1, a)));
        t.push(Triangle::new(p(x0, (0.0, 0.0)), p(x0, b), p(x0, a)));
        t.push(Triangle::new(p(x1, (0.0, 0.0)), p(x1, a), p(x1, b)));
    }
    t
}

/// The review's keyed bar: R 10 along x from 0 to 60, a keyway in its
/// +y side over stations 20..40 (walls at z = +-5, floor at y = 6).
fn keyed_bar() -> Vec<Triangle> {
    let arc = |n: usize, from: f64, to: f64| -> Vec<(f64, f64)> {
        (0..=n).map(|j| from + (to - from) * j as f64 / n as f64).map(|th| (10.0 * th.cos(), 10.0 * th.sin())).collect()
    };
    let tau = std::f64::consts::TAU;
    let a = 0.5f64.asin();
    let round = &arc(64, 0.0, tau)[..64];
    let mut key = arc(60, a, tau - a);
    key.extend([(6.0, -5.0), (6.0, 5.0)]);
    let mut t = prism(round, 0.0, 20.0);
    t.extend(prism(&key, 20.0, 40.0));
    t.extend(prism(round, 40.0, 60.0));
    t
}

/// The cut tips' radius span about the bar's axis (x), as the band trim
/// reads it: the ball centre's radius less the real `r`. The cut is
/// every Feed with no Rapid beside it (the relink's lifts lead to one).
fn cut_span(moves: &[Move], r: f64) -> (f64, f64) {
    let rapid = |i: Option<usize>| i.and_then(|i| moves.get(i)).is_some_and(|m| m.kind == MoveKind::Rapid);
    let mut span = (f64::INFINITY, f64::NEG_INFINITY);
    for (i, m) in moves.iter().enumerate() {
        if m.kind != MoveKind::Feed || rapid(i.checked_sub(1)) || rapid(Some(i + 1)) {
            continue;
        }
        let a = m.axis.unwrap_or([0.0, 0.0, 1.0]);
        for t in [m.from, m.to] {
            let rho = (t.y + a[1] * r).hypot(t.z + a[2] * r) - r;
            span = (span.0.min(rho), span.1.max(rho));
        }
    }
    span
}

#[test]
fn a_stated_band_holds_the_cut_with_the_allowance() {
    let world = new_world();
    let mut h = History::default();
    let tool = catalog().into_iter().find(|(n, _)| *n == "BN-0600").map(|(_, t)| t).expect("catalog ball");
    h.execute(&world, AddTool::new(&world, "BN-0600", tool).expect("tool"));
    let loc = Location { pos: Point3::new(0.0, 0.0, 0.0), rot: quat_from_axis_angle(1, std::f64::consts::FRAC_PI_2) };
    h.execute(&world, SetStock::new(&world, StockShape::Cylinder { diameter: 20.4, height: 60.0 }, loc).expect("bar stock"));
    h.execute(&world, ImportModel::from_mesh("key", Mesh::from_facets(keyed_bar())));
    let band = |s: f64| OpParams::RotaryParallel {
        pass_lead: Default::default(),
        tolerance: 0.1,
        chord_tolerance: None,
        stepover: Some(1.5),
        clearance_z: Height::fixed(25.0),
        retract_z: None,
        top_z: Height::fixed(10.2),
        bottom_z: Height::fixed(-10.2),
        clearance_r: Some(RadialHeight::absolute(25.0)),
        retract_r: None,
        top_r: Some(RadialHeight::absolute(9.8)),
        bottom_r: Some(RadialHeight::absolute(6.5)),
        feed: 500.0,
        plunge_feed: 100.0,
        climb: true,
        lead_deg: 0.0,
        lag_deg: 0.0,
        max_tilt_deg: 60.0,
        stated_axis: None,
        picks: Default::default(),
        stock_to_leave: s,
        stepdown: None,
        max_passes: None,
    };
    h.execute(&world, CreateOperation::new(&world, "OP", "BN-0600", SrcRef::Entity("key".into()), band(0.0)).expect("create"));
    for s in [0.0, 0.5] {
        h.execute(&world, EditOperationParams::new(&world, "OP", band(s)).expect("edit"));
        h.execute(&world, GenerateOperation::new(&world, "OP").expect("the band cuts"));
        let e = model::find_by_name(&world, "OP").expect("op");
        let path = model::toolpath_of(&world, &e).expect("cached").path;
        let (lo, hi) = cut_span(&path.moves, 3.0);
        // The trim's own edge read rides the chord budget (tol / 4).
        assert!(lo >= 6.5 - 0.025 && hi <= 9.8 + 0.025, "{s}: the cut spans {lo:.4}..{hi:.4}, outside 6.5..9.8");
    }
}

#[test]
fn an_allowance_no_ball_can_grow_by_is_refused_by_name() {
    for kind in [Kind::Parallel, Kind::Flow, Kind::Guided] {
        let world = world_for(kind);
        let mut h = History::default();
        let mut p = params(kind);
        set_leave(&mut p, 1e308);
        h.execute(&world, EditOperationParams::new(&world, "OP", p).expect("a finite value is storable"));
        let err = GenerateOperation::new(&world, "OP").map(|_| ()).expect_err("refused").to_string();
        assert!(err.contains("the stock to leave 1e308 mm is too large"), "{kind:?}: {err}");
    }
}

#[test]
fn undo_redo_copy_and_delete_keep_the_allowance() {
    for kind in [Kind::Parallel, Kind::Flow, Kind::Guided] {
        let world = world_for(kind);
        let mut h = History::default();
        let mut p = params(kind);
        set_leave(&mut p, 0.5);
        h.execute(&world, EditOperationParams::new(&world, "OP", p).expect("edit"));
        assert_eq!(leave_of(&op_params(&world, "OP")), 0.5, "{kind:?}");
        h.undo(&world);
        assert_eq!(leave_of(&op_params(&world, "OP")), 0.0, "{kind:?}: undo");
        h.redo(&world);
        assert_eq!(leave_of(&op_params(&world, "OP")), 0.5, "{kind:?}: redo");
        // Copy: the pasted op keeps the allowance and starts without a path.
        let e = model::find_by_name(&world, "OP").expect("op");
        let copied = model::operation_of(&world, &e).expect("operation");
        h.execute(&world, PasteOperation::new(&world, "COPY", copied, Vec::new()).expect("paste"));
        assert_eq!(leave_of(&op_params(&world, "COPY")), 0.5, "{kind:?}: copy");
        let c = model::find_by_name(&world, "COPY").expect("copy");
        assert!(model::toolpath_of(&world, &c).is_none(), "{kind:?}: a copy starts without a path");
        // Delete, then undo: the definition comes back whole.
        h.execute(&world, DeleteOperation::new(&world, "OP").expect("delete"));
        assert!(model::find_by_name(&world, "OP").is_none(), "{kind:?}: deleted");
        h.undo(&world);
        assert_eq!(leave_of(&op_params(&world, "OP")), 0.5, "{kind:?}: delete undone");
    }
}

/// The rotary finish's own verdict: its blocking and its rest findings.
fn verdict(world: &World, name: &str) -> Vec<Warning> {
    let e = model::find_by_name(world, name).expect("op");
    assert_eq!(operation::status_of(world, &e), OpStatus::Ok, "{name}: fresh");
    model::toolpath_of(world, &e).expect("cached").warnings
}

/// A thick blank, an allowance pass with the 6 mm ball, then a finish
/// with a 3 mm ball: the finish is judged against the declared blank
/// (its verdict is the same with the allowance pass ahead of it or not).
/// More stock than the pass left is judged - safe, and it may flag a
/// link or a holder in stock the pass already took; the guide states it.
#[test]
fn the_next_rotary_finish_is_judged_against_the_declared_blank() {
    let finish = |with_pass: bool| {
        let world = world_for(Kind::Parallel);
        let mut h = History::default();
        let thick = BAR_R + 1.5;
        let loc = Location { pos: Point3::new(-HALF_L, 0.0, 0.0), rot: quat_from_axis_angle(1, std::f64::consts::FRAC_PI_2) };
        h.execute(&world, SetStock::new(&world, StockShape::Cylinder { diameter: 2.0 * thick, height: 2.0 * HALF_L }, loc).expect("thick blank"));
        let mut p = params(Kind::Parallel);
        set_leave(&mut p, 0.5);
        h.execute(&world, EditOperationParams::new(&world, "OP", p).expect("edit"));
        if with_pass {
            h.execute(&world, GenerateOperation::new(&world, "OP").expect("the allowance pass"));
        } else {
            h.execute(&world, DeleteOperation::new(&world, "OP").expect("no pass ahead"));
        }
        let ball = catalog().into_iter().find(|(n, _)| *n == "BN-0300").map(|(_, t)| t).expect("3 mm ball");
        h.execute(&world, AddTool::new(&world, "BN-0300", ball).expect("tool"));
        let mut q = params(Kind::Parallel);
        if let OpParams::RotaryParallel { stepover, .. } = &mut q {
            *stepover = Some(1.0);
        }
        let fin = CreateOperation::new(&world, "FIN", "BN-0300", SrcRef::Entity("bar".into()), q);
        h.execute(&world, fin.expect("finish"));
        h.execute(&world, GenerateOperation::new(&world, "FIN").expect("the finish"));
        verdict(&world, "FIN")
    };
    let after_pass = finish(true);
    let alone = finish(false);
    assert_eq!(after_pass, alone, "the finish reads the declared blank, not the stock the allowance pass left");
}

/// The three kinds' projects as main saved them before #7409 (the
/// suite's bar on the TORMACH 4th axis, WCS on the pivot, the cached
/// moves stripped so this build plans them again), and the programs
/// main posted from them. Opened here, each regenerates at 0 and posts
/// the same NC, byte for byte.
///
/// The flow program is re-recorded since #7372 (#7397): a picked closed
/// ring is cut with its closing edge, so the old project posts 360
/// degrees on that guide, not 355
/// (docs/decisions/7372-pre-7409-flow-pin.md).
const PRE: [(&str, &str, &str); 3] = [
    ("parallel", include_str!("fixtures/rotary_parallel_pre_7409.camproj"), include_str!("fixtures/rotary_parallel_pre_7409.nc")),
    ("flow", include_str!("fixtures/rotary_flow_pre_7409.camproj"), include_str!("fixtures/rotary_flow_pre_7409.nc")),
    ("guided", include_str!("fixtures/rotary_guided_pre_7409.camproj"), include_str!("fixtures/rotary_guided_pre_7409.nc")),
];

#[test]
fn a_pre_change_project_posts_the_same_nc_at_zero() {
    for (kind, text, want) in PRE {
        assert!(!text.contains("stock_to_leave"), "{kind}: the file predates the key");
        let world = new_world();
        camcraft_app::project::open(&world, text).expect("the saved project opens");
        assert_eq!(leave_of(&op_params(&world, "OP")), 0.0, "{kind}: a missing key reads 0");
        let mut h = History::default();
        h.execute(&world, GenerateOperation::new(&world, "OP").expect("regenerate"));
        let out = std::env::temp_dir().join(format!("rotary-pre-7409-{kind}-{}.nc", std::process::id()));
        let posted = camcraft_app::posting::post_setup(&world, &out).expect("posts").program;
        let _ = std::fs::remove_file(out);
        assert!(posted == want, "{kind}: the NC differs from main's program (first change at line {:?})",
            posted.lines().zip(want.lines()).position(|(a, b)| a != b));
    }
}
