//! Issue #5447: law (d5) names a feed move that goes down steeper than
//! the tool's maximum ramp angle while stock stands under the cutter's
//! flat. A ramp, a helix or a plunge into stock is named once, at its
//! deepest bite. Within the limit, in the air, down a kerf the
//! operation already cut, under the corner radius alone, or with no
//! limit stated, a descent stays clean. Rapids are law (d)'s, and the
//! modes that go down by design stand the law down. The program ahead
//! acquits a descent into a pocket an earlier operation cleared.
//!
//! Provenance: our own fixtures, from the maximum ramping angle a
//! cutting-tool catalogue states for a tool (ISO 13399's RMPX) and the
//! shop rule that an entry goes no steeper than it; no vendor material.
//!
//! Gate map: covers camcraft_sim::verify (ramp_limit, rest, prior).

use std::f64::consts::PI;

use camcraft_sim::cl::{ArcMove, ArcPlane, Move, MoveKind, Toolpath};
use camcraft_sim::geo2d::{Loop, Point2, Region};
use camcraft_sim::geometry::Point3;
use camcraft_sim::stock_sim::{Columns, Dexel};
use camcraft_sim::verify::{acquit_ramp_by_prior, Mode, ToolGeom, VerifyContext, Warning, verify};

fn sq(x0: f64, y0: f64, x1: f64, y1: f64) -> Region {
    let l = Loop::new(vec![Point2::new(x0, y0), Point2::new(x1, y0), Point2::new(x1, y1), Point2::new(x0, y1)]);
    match l.and_then(|l| Region::new(vec![l])) {
        Ok(r) => r,
        Err(e) => panic!("square: {e:?}"),
    }
}

pub(super) fn mv(kind: MoveKind, a: (f64, f64, f64), b: (f64, f64, f64)) -> Move {
    Move {
        rotary: None,
        kind,
        from: Point3::new(a.0, a.1, a.2),
        to: Point3::new(b.0, b.1, b.2),
        feed: if kind == MoveKind::Rapid { None } else { Some(80.0) },
        arc: None,
        axis: None,
    }
}

/// A D10 end mill: flat, or a bull nose with `nose` corners.
pub(super) fn mill(nose: f64) -> ToolGeom {
    ToolGeom {
        radius: 5.0,
        nose_radius: nose,
        flute_len: 30.0,
        shank_radius: 5.0,
        shank_len: 20.0,
        holder_radius: 5.0,
        holder_len: 1.0,
    }
}

/// The 80 mm stock square, top Z 0.
pub(super) fn block() -> Region {
    sq(-40.0, -40.0, 40.0, 40.0)
}

/// `moves` by `tool` in `mode` over `stock` (top Z 0) in a 100 mm
/// square region, the tool stating `limit`; then, given the stock the
/// operations ahead left, the program ahead's acquittal.
pub(super) fn judge_on(moves: Vec<Move>, tool: &ToolGeom, stock: &Region, mode: Mode, limit: Option<f64>, prior: Option<&Dexel>) -> Vec<Warning> {
    let region = sq(-50.0, -50.0, 50.0, 50.0);
    let cx = VerifyContext {
        region: &region,
        stock: Some(stock),
        tool,
        mode,
        stock_top_z: 0.0,
        clearance_z: 12.0,
        gouge_tol: 0.01,
        z_tol: 0.05,
        max_ramp_deg: limit,
        ..Default::default()
    };
    let path = Toolpath { moves, ..Toolpath::default() };
    let mut w = verify(&path, &cx);
    if let Some(d) = prior {
        acquit_ramp_by_prior(&path, &cx, &Columns::of_grid(d), &mut w);
    }
    w
}

/// `moves` by the flat D10 in a pocket over the stock square.
pub(super) fn judge(moves: Vec<Move>, limit: Option<f64>) -> Vec<Warning> {
    judge_on(moves, &mill(0.0), &block(), Mode::Area, limit, None)
}

/// The ramp law's findings: (move, degrees, limit, mm).
pub(super) fn ramps(w: &[Warning]) -> Vec<(usize, f64, f64, f64)> {
    w.iter()
        .filter_map(|w| match *w {
            Warning::RampTooSteep { at, deg, limit_deg, mm } => Some((at, deg, limit_deg, mm)),
            _ => None,
        })
        .collect()
}

/// A straight ramp from the stock top, 5 down over 20 along X: 14.04 deg.
fn ramp() -> Move {
    mv(MoveKind::Feed, (0.0, 0.0, 0.0), (20.0, 0.0, -5.0))
}

/// Half a helix turn of radius 10 about the origin from the stock top,
/// dropping `drop`.
fn half_turn(drop: f64) -> Move {
    let mut m = mv(MoveKind::Feed, (10.0, 0.0, 0.0), (-10.0, 0.0, -drop));
    m.arc = Some(ArcMove::xy(Point2::new(0.0, 0.0), true));
    m
}

/// The drop of [`half_turn`] at `deg`.
fn helix_drop(deg: f64) -> f64 {
    10.0 * PI * deg.to_radians().tan()
}

#[test]
fn a_ramp_steeper_than_the_tool_limit_into_stock_is_named() {
    let w = judge(vec![ramp()], Some(5.0));
    let r = ramps(&w);
    assert_eq!(r.len(), 1, "{w:?}");
    let (at, deg, limit, mm) = r[0];
    assert_eq!((at, limit, mm), (0, 5.0, 5.0), "{w:?}");
    assert!((deg - 5.0_f64.atan2(20.0).to_degrees()).abs() < 1e-9, "{deg}");
    assert_eq!(w.len(), 1, "the law speaks alone here: {w:?}");
    assert!(!w[0].blocks_post(), "advisory: the risk is the tool, the post is not held");
    let text = w[0].to_string();
    assert!(text.contains("goes down at 14.0 deg into stock, 5.000 mm under the cutter's flat"), "{text}");
    assert!(text.contains("steeper than the tool's maximum ramp angle (5.0 deg)"), "{text}");
}

#[test]
fn no_stated_limit_keeps_every_verdict_as_it_was() {
    let w = judge(vec![ramp()], None);
    assert!(w.is_empty(), "{w:?}");
}

#[test]
fn a_ramp_within_the_limit_is_clean() {
    let w = judge(vec![ramp()], Some(15.0));
    assert!(w.is_empty(), "{w:?}");
}

#[test]
fn a_contour_s_ramp_is_judged_as_a_pocket_s_is() {
    let w = judge_on(vec![ramp()], &mill(0.0), &block(), Mode::Boundary, Some(5.0), None);
    assert_eq!(ramps(&w).len(), 1, "{w:?}");
}

#[test]
fn a_helix_at_exactly_the_limit_is_clean() {
    let w = judge(vec![half_turn(helix_drop(5.0))], Some(5.0));
    assert!(ramps(&w).is_empty(), "{w:?}");
}

#[test]
fn a_steep_helix_is_named_at_its_own_pitch_angle() {
    // An arc's chords run shorter than the arc and read steeper (by
    // 0.003 deg here): the law reads the helix's own angle.
    let drop = helix_drop(10.0);
    let r = ramps(&judge(vec![half_turn(drop)], Some(5.0)));
    assert_eq!(r.len(), 1, "{r:?}");
    assert!((r[0].1 - 10.0).abs() < 1e-6, "{r:?}");
    assert!((r[0].3 - drop).abs() < 1e-9, "{r:?}");
}

#[test]
fn a_plunge_into_stock_reads_ninety_degrees() {
    let w = judge(vec![mv(MoveKind::Plunge, (0.0, 0.0, 0.0), (0.0, 0.0, -3.0))], Some(5.0));
    assert_eq!(ramps(&w), vec![(0, 90.0, 5.0, 3.0)], "{w:?}");
}

#[test]
fn a_tool_that_states_ninety_degrees_plunges_clean() {
    let w = judge(vec![mv(MoveKind::Plunge, (0.0, 0.0, 0.0), (0.0, 0.0, -3.0))], Some(90.0));
    assert!(ramps(&w).is_empty(), "{w:?}");
}

#[test]
fn a_plunge_down_the_kerf_the_operation_cut_is_clean() {
    // The ramp, a level along its floor back to its start, a lift, and
    // a plunge at the middle of the kerf: the level cleared the flat's
    // whole disc to the floor, so only the ramp takes stock.
    let w = judge(
        vec![
            ramp(),
            mv(MoveKind::Feed, (20.0, 0.0, -5.0), (0.0, 0.0, -5.0)),
            mv(MoveKind::Rapid, (0.0, 0.0, -5.0), (0.0, 0.0, 2.0)),
            mv(MoveKind::Rapid, (0.0, 0.0, 2.0), (10.0, 0.0, 2.0)),
            mv(MoveKind::Plunge, (10.0, 0.0, 2.0), (10.0, 0.0, -5.0)),
        ],
        Some(5.0),
    );
    let at: Vec<usize> = ramps(&w).iter().map(|r| r.0).collect();
    assert_eq!(at, vec![0], "{w:?}");
}

#[test]
fn a_descent_in_the_air_over_the_stock_is_clean() {
    let w = judge(vec![mv(MoveKind::Feed, (0.0, 0.0, 10.0), (20.0, 0.0, 5.0))], Some(5.0));
    assert!(ramps(&w).is_empty(), "{w:?}");
}

#[test]
fn stock_under_the_corner_radius_alone_is_the_side_cutting() {
    // A 1 mm rib 3.5 to 4.5 beside the path: under a bull nose's R2
    // corner (its flat ends at 3), under a flat end mill's flat.
    let rib = sq(3.5, -20.0, 4.5, 20.0);
    let path = || vec![mv(MoveKind::Feed, (0.0, -10.0, 0.0), (0.0, 10.0, -5.0))];
    let bull = judge_on(path(), &mill(2.0), &rib, Mode::Area, Some(5.0), None);
    assert!(ramps(&bull).is_empty(), "{bull:?}");
    let flat = judge_on(path(), &mill(0.0), &rib, Mode::Area, Some(5.0), None);
    assert_eq!(ramps(&flat).len(), 1, "{flat:?}");
}

#[test]
fn a_rapid_is_law_d_s_and_not_the_ramp_law_s() {
    let w = judge(vec![mv(MoveKind::Rapid, (0.0, 0.0, 10.0), (0.0, 0.0, -3.0))], Some(5.0));
    assert!(ramps(&w).is_empty(), "{w:?}");
    assert!(w.iter().any(|w| matches!(w, Warning::RapidInStock { .. })), "{w:?}");
}

#[test]
fn modes_that_go_down_by_design_stand_the_law_down() {
    for mode in [Mode::Engrave, Mode::Envelope] {
        let w = judge_on(vec![ramp()], &mill(0.0), &block(), mode, Some(5.0), None);
        assert!(ramps(&w).is_empty(), "{mode:?}: {w:?}");
    }
}

/// The stock as the operations ahead left it: the stock square with a
/// 40 x 20 pocket over the ramp cut down to Z `floor`.
pub(super) fn pocketed(floor: f64) -> Dexel {
    let mut d = match Dexel::block(-40.0, -40.0, 40.0, 40.0, 0.0, 0.25) {
        Ok(d) => d,
        Err(e) => panic!("block: {e:?}"),
    };
    for iy in 0..d.ny {
        for ix in 0..d.nx {
            let c = d.center(ix, iy);
            if c.x > -10.0
                && c.x < 30.0
                && c.y.abs() < 10.0
                && let Some(k) = d.col(c)
            {
                d.lower(k, floor);
            }
        }
    }
    d
}

#[test]
fn a_ramp_into_a_pocket_an_earlier_operation_cleared_is_acquitted() {
    let w = judge_on(vec![ramp()], &mill(0.0), &block(), Mode::Area, Some(5.0), Some(&pocketed(-6.0)));
    assert!(w.is_empty(), "{w:?}");
}

#[test]
fn a_ramp_past_the_prior_floor_still_stands_at_the_depth_left() {
    // The pocket left the floor at Z -2: the ramp's last 3 mm take stock.
    let w = judge_on(vec![ramp()], &mill(0.0), &block(), Mode::Area, Some(5.0), Some(&pocketed(-2.0)));
    let r = ramps(&w);
    assert_eq!(r.len(), 1, "{w:?}");
    assert_eq!(r[0].3, 3.0, "{r:?}");
}

#[test]
fn a_prior_that_cannot_be_read_under_the_ramp_leaves_it_standing() {
    // A grid that holds none of the ramp's columns: the raw stock stands.
    let far = match Dexel::block(100.0, 100.0, 140.0, 140.0, -20.0, 0.25) {
        Ok(d) => d,
        Err(e) => panic!("block: {e:?}"),
    };
    let w = judge_on(vec![ramp()], &mill(0.0), &block(), Mode::Area, Some(5.0), Some(&far));
    let found = ramps(&judge(vec![ramp()], Some(5.0)));
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(ramps(&w), found, "as found: {w:?}");
}

#[test]
fn a_prior_read_under_only_part_of_the_ramp_leaves_it_standing() {
    // A grid that ends at X 10, the middle of the ramp, faced deep to
    // Z -20: the stations it holds read no bite, but the ramp's far half
    // stands in stock the prior cannot read. An unread station is the
    // raw stock (fail closed), so the conviction stands as found.
    let mut half = match Dexel::block(-40.0, -40.0, 10.0, 40.0, 0.0, 0.25) {
        Ok(d) => d,
        Err(e) => panic!("block: {e:?}"),
    };
    for k in 0..half.nx * half.ny {
        half.lower(k, -20.0);
    }
    let w = judge_on(vec![ramp()], &mill(0.0), &block(), Mode::Area, Some(5.0), Some(&half));
    let found = ramps(&judge(vec![ramp()], Some(5.0)));
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(ramps(&w), found, "as found: {w:?}");
}

/// A feed arc of radius 10 about (0, 0) in `plane` (in-plane word order:
/// (X, Z) for XZ, (Y, Z) for YZ), from `a` to `b`.
fn vertical_arc(plane: ArcPlane, ccw: bool, a: (f64, f64, f64), b: (f64, f64, f64)) -> Move {
    let mut m = mv(MoveKind::Feed, a, b);
    m.arc = Some(ArcMove { center: Point2::new(0.0, 0.0), ccw, plane });
    m
}

#[test]
fn a_vertical_arc_with_level_ends_is_named_on_its_descent() {
    // A G18 and a G19 half circle from the stock top dip to Z -10 and
    // come back up to Z 0: the ends do not go down, but the chords on
    // the way down go into stock far steeper than 5 deg.
    let arcs = [
        ("XZ", vertical_arc(ArcPlane::Xz, false, (-10.0, 0.0, 0.0), (10.0, 0.0, 0.0))),
        ("YZ", vertical_arc(ArcPlane::Yz, true, (0.0, -10.0, 0.0), (0.0, 10.0, 0.0))),
    ];
    for (name, m) in arcs {
        let r = ramps(&judge(vec![m], Some(5.0)));
        assert_eq!(r.len(), 1, "{name}: {r:?}");
        assert!(r[0].3 > 9.0, "{name}: named at its deepest bite near Z -10: {r:?}");
    }
}

#[test]
fn a_vertical_arc_with_rising_ends_is_named_on_its_descent() {
    // From the stock top at the circle's side, down through Z -10 and up
    // over the far side to end at Z 8 (G18) or Z 6 (G19): the end stands
    // above the start, the descent is still into stock.
    let arcs = [
        ("XZ", vertical_arc(ArcPlane::Xz, false, (-10.0, 0.0, 0.0), (6.0, 0.0, 8.0))),
        ("YZ", vertical_arc(ArcPlane::Yz, true, (0.0, -10.0, 0.0), (0.0, 8.0, 6.0))),
    ];
    for (name, m) in arcs {
        let r = ramps(&judge(vec![m], Some(5.0)));
        assert_eq!(r.len(), 1, "{name}: {r:?}");
        assert!(r[0].3 > 9.0, "{name}: named at its deepest bite near Z -10: {r:?}");
    }
}

#[test]
fn a_vertical_arc_that_only_rises_is_clean() {
    // A G18 quarter from the bottom of the circle up to its side: no
    // chord goes down.
    let m = vertical_arc(ArcPlane::Xz, false, (0.0, 0.0, -10.0), (10.0, 0.0, 0.0));
    let w = judge(vec![m], Some(5.0));
    assert!(ramps(&w).is_empty(), "{w:?}");
}

#[test]
fn a_prior_that_holds_the_ramp_but_not_its_whole_flat_leaves_it_standing() {
    // The grid ends at X 20.25: it holds every station of the ramp's tip
    // and is faced to Z -20, but the D10's flat reaches to X 25 inside the
    // declared stock, where the prior holds no column. That stock is
    // unknown, so the conviction stands as found.
    let mut short = match Dexel::block(-40.0, -40.0, 20.25, 40.0, 0.0, 0.25) {
        Ok(d) => d,
        Err(e) => panic!("block: {e:?}"),
    };
    for k in 0..short.nx * short.ny {
        short.lower(k, -20.0);
    }
    let w = judge_on(vec![ramp()], &mill(0.0), &block(), Mode::Area, Some(5.0), Some(&short));
    let found = ramps(&judge(vec![ramp()], Some(5.0)));
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(ramps(&w), found, "as found: {w:?}");
}

#[test]
fn a_ramp_from_past_the_stock_s_edge_into_faced_stock_is_acquitted() {
    // It starts 5 past the edge at X 40, over air, and goes down into
    // stock an earlier operation faced to Z -6 right across: the part
    // of it over air is not an unknown prior.
    let edge = || vec![mv(MoveKind::Feed, (45.0, 0.0, 0.0), (25.0, 0.0, -5.0))];
    assert_eq!(ramps(&judge(edge(), Some(5.0))).len(), 1, "raw stock under the flat");
    let mut faced = match Dexel::block(-40.0, -40.0, 40.0, 40.0, 0.0, 0.25) {
        Ok(d) => d,
        Err(e) => panic!("block: {e:?}"),
    };
    for k in 0..faced.nx * faced.ny {
        faced.lower(k, -6.0);
    }
    let w = judge_on(edge(), &mill(0.0), &block(), Mode::Area, Some(5.0), Some(&faced));
    assert!(w.is_empty(), "{w:?}");
}
