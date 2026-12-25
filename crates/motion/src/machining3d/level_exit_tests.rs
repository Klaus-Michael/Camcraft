//! #7479 slice B: the level end's lead-out arc.

use std::cell::Cell;

use super::super::level_ctx::LevelCtx;
use super::super::params::{Entry3D, Pocket3DParams};
use super::close;
use crate::approach::Approach;
use crate::cl::{MoveKind, PathBuilder};
use crate::geo2d::{Loop, Point2, Region};
use crate::geometry::Point3;
use crate::links::{Link, Links};
use crate::machining2d::PocketStrategy;

const Z: f64 = 5.0;

fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Region {
    let p = Point2::new;
    Region::new(vec![Loop::new(vec![p(x0, y0), p(x1, y0), p(x1, y1), p(x0, y1)]).expect("loop")]).expect("region")
}

fn params(on: bool) -> Pocket3DParams {
    let mut links = Links::ROUGH3D;
    links.approach = Approach { level_exit_arc: on, ..Approach::DEFAULT };
    Pocket3DParams {
        pass_start: Default::default(),
        tool_diameter: 2.0,
        stepover: 0.8,
        stock_to_leave: 0.0,
        clearance_z: 20.0,
        top_z: 10.0,
        bottom_z: 0.0,
        stepdown: 1.0,
        feed: 400.0,
        plunge_feed: 100.0,
        climb: true,
        strategy: PocketStrategy::Zigzag,
        retract_z: None,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        optimal_load: 0.15,
        links,
    }
}

fn ctx<'a>(cen: &'a Region, p: &'a Pocket3DParams) -> LevelCtx<'a> {
    LevelCtx {
        cen,
        passes: &[],
        z: Z,
        hop_z: 20.0,
        p,
        field: None,
        rest: None,
        rest_whole: false,
        now: None,
        tz: 20.0,
        kept: false,
        settle: Cell::new(0.0),
        arcs: None,
        feed_scales: &[],
        active_feed_scale: Cell::new(1.0),
    }
}

/// A level that ends cutting along +X to (x_end, 0).
fn cut_to(x_end: f64) -> PathBuilder {
    let mut b = PathBuilder::new(Point3::new(0.0, 0.0, Z));
    b.push(MoveKind::Feed, Point3::new(x_end, 0.0, Z), Some(400.0));
    b
}

#[test]
fn the_level_leaves_along_a_quarter_arc_tangent_to_its_last_cut() {
    let cen = rect(-1.0, -5.0, 20.0, 5.0);
    let p = params(true);
    let mut b = cut_to(10.0);
    close(&mut b, &ctx(&cen, &p), 20.0, None);
    let path = b.finish();
    let out = &path.moves[1..];
    assert!(out.len() > 2, "an arc fan, not a lift: {out:?}");
    // Every chord moves: the fan's last point is not the arc's top again.
    assert!(out.iter().all(|m| m.from != m.to), "a zero-length chord: {out:?}");
    // Tangent at the start: the first chord rises far less than it runs.
    let f = out[0];
    assert!((f.to.z - f.from.z) < 0.5 * (f.to.x - f.from.x), "not tangent: {f:?}");
    // It runs forward, rises monotonically, and ends one tool diameter (the
    // arc radius) ahead and above, every point inside the level's room.
    for w in out.windows(2) {
        assert!(w[1].to.z >= w[0].to.z && w[1].to.x >= w[0].to.x);
    }
    let end = out.last().expect("end").to;
    assert!((end.x - 12.0).abs() < 1e-6 && (end.z - (Z + 2.0)).abs() < 1e-6, "{end:?}");
    assert!(out.iter().all(|m| m.kind == MoveKind::Feed && m.to.y == 0.0));
    assert!(path.notes.is_empty());
}

#[test]
fn an_arc_that_leaves_the_room_halves_then_stands_down_named() {
    let p = params(true);
    // Room for 1 mm ahead: the 2 mm arc halves to 1 mm and fits.
    let cen = rect(-1.0, -5.0, 11.0, 5.0);
    let mut b = cut_to(10.0);
    close(&mut b, &ctx(&cen, &p), 20.0, None);
    let end = b.at();
    assert!((end.x - 11.0).abs() < 1e-6 && (end.z - (Z + 1.0)).abs() < 1e-6, "{end:?}");
    // No room ahead: the straight lift stays, the level named.
    let wall = rect(-1.0, -5.0, 10.0, 5.0);
    let mut b = cut_to(10.0);
    close(&mut b, &ctx(&wall, &p), 20.0, Some(&super::super::hsm::Seam { lo: 0.0, hi: 1.0, period: 1.0, reach: 0.0 }));
    let path = b.finish();
    assert_eq!(path.moves.len(), 1, "nothing posted past the cut");
    assert!(path.notes.iter().any(|n| n.starts_with("level R 5.000: lead-out:") && n.ends_with("a straight lift instead")), "{:?}", path.notes);
}

#[test]
fn the_arc_stays_under_the_lift_plane() {
    let p = params(true);
    let cen = rect(-1.0, -5.0, 20.0, 5.0);
    let mut b = cut_to(10.0);
    close(&mut b, &ctx(&cen, &p), Z + 0.5, None);
    assert!(b.moves().iter().all(|m| m.to.z <= Z + 0.5 + 1e-9));
    assert!((b.at().z - (Z + 0.5)).abs() < 1e-9, "a partial sweep up to the ceiling");
}

#[test]
fn the_arc_rises_at_the_nominal_feed_after_a_thin_wall_pass() {
    // Main's per-pass feed scale slows a pass's cut only; its lifts (the
    // HSM microlift) fly at the nominal feed. The lead-out is a lift too:
    // a last pass at half feed does not slow the arc.
    let p = params(true);
    let cen = rect(-1.0, -5.0, 20.0, 5.0);
    let passes = [vec![Point2::new(0.0, 0.0)], vec![Point2::new(10.0, 0.0)]];
    let mut lvl = ctx(&cen, &p);
    lvl.passes = &passes;
    lvl.feed_scales = &[1.0, 0.5];
    let mut b = PathBuilder::new(Point3::new(0.0, 0.0, Z));
    b.push(MoveKind::Feed, Point3::new(10.0, 0.0, Z), Some(200.0));
    close(&mut b, &lvl, 20.0, None);
    let out = &b.moves()[1..];
    assert!(out.len() > 2 && out.iter().all(|m| m.feed == Some(400.0)), "{out:?}");
}

#[test]
fn off_or_kept_down_leaves_the_lift() {
    let cen = rect(-1.0, -5.0, 20.0, 5.0);
    let off = params(false);
    let mut b = cut_to(10.0);
    close(&mut b, &ctx(&cen, &off), 20.0, None);
    let path = b.finish();
    assert_eq!(path.moves.len(), 1);
    assert!(path.notes.is_empty());
    let mut kept = params(true);
    kept.links.level = Link::KeepDown;
    let mut b = cut_to(10.0);
    close(&mut b, &ctx(&cen, &kept), 20.0, None);
    let path = b.finish();
    assert_eq!(path.moves.len(), 1);
    assert!(path.notes.iter().any(|n| n.contains("keeps the tool down")));
}
