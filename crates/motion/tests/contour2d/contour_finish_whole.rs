//! Provenance: issue #4308's band order for whole-model contour sources
//! (every ring and depth band at one radial band before the next, the
//! floor allowance held), pinned on a synthetic stepped block.
//! Gate map: covers camcraft_motion::machining2d (contour_whole_finish,
//! contour_whole, contour_whole_fence).

use std::ops::Range;

use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::geometry::{Point3, Triangle, cube};
use camcraft_motion::machining2d::{
    ContourFinish, ContourParams, GenError, Lead, Side, contour_finish_whole, contour_whole_bodies_with,
};
use camcraft_motion::machining3d::Entry3D;

const R: f64 = 3.0;
const CLEAR: f64 = 20.0;
/// The shoulder between the narrow top block and the wide base.
const SHOULDER: f64 = -3.0;

/// A 20 x 20 block on [-3, 0] standing on a 40 x 40 base on [-9, -3]: two
/// touching bodies, so the outline grows below Top Z.
fn stepped() -> (Vec<Triangle>, Vec<Range<usize>>) {
    let base = cube(Point3::new(-20.0, -20.0, -9.0), Point3::new(20.0, 20.0, SHOULDER));
    let top = cube(Point3::new(-10.0, -10.0, SHOULDER), Point3::new(10.0, 10.0, 0.0));
    let mut f = base.facets.to_vec();
    let n = f.len();
    f.extend(top.facets.iter().cloned());
    let m = f.len();
    (f, vec![0..n, n..m])
}

fn top_region() -> Region {
    let l = Loop::new(vec![
        Point2::new(-10.0, -10.0),
        Point2::new(10.0, -10.0),
        Point2::new(10.0, 10.0),
        Point2::new(-10.0, 10.0),
    ])
    .expect("loop");
    Region::new(vec![l]).expect("square")
}

fn params(leave: f64) -> ContourParams {
    ContourParams {
        tool_diameter: 2.0 * R,
        stock_to_leave: leave,
        clearance_z: CLEAR,
        retract_z: 10.0,
        top_z: 0.0,
        bottom_z: -6.0,
        stepdown: 3.0,
        feed: 1000.0,
        plunge_feed: 300.0,
        climb: true,
        side: Side::Outside,
        lead: Lead::Arc { radius: 1.0 },
        tolerance: 0.01,
        tab_count: 0,
        tab_width: 0.0,
        tab_height: 0.0,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        blend_turns: false,
        blend_radius: None,
        links: camcraft_motion::links::Links::PLANAR,
        picks: Default::default(),
        stock_footprint: None,
        stock_solid: None,
    }
}

fn banded(p: &ContourParams, f: &ContourFinish, feed: Option<f64>) -> Result<Toolpath, GenError> {
    let (part, bodies) = stepped();
    contour_finish_whole(&top_region(), &part, &bodies, p, f, feed, &mut Ok).map(|(path, _)| path)
}

fn plain(p: &ContourParams) -> Toolpath {
    let (part, bodies) = stepped();
    contour_whole_bodies_with(&top_region(), &part, &bodies, p, &mut Ok).expect("plain whole contour").0
}

/// The distinct wall offsets (from the top block's wall, and from the
/// base's wall) of the long straight cuts at `feed`.
fn offsets(path: &Toolpath, feed: f64) -> (Vec<f64>, Vec<f64>) {
    let (mut top, mut base) = (Vec::new(), Vec::new());
    let cuts = path.moves.iter().filter(|m| m.kind == MoveKind::Feed && m.feed == Some(feed) && m.arc.is_none());
    for m in cuts.filter(|m| (m.from.x - m.to.x).abs() > 5.0 || (m.from.y - m.to.y).abs() > 5.0) {
        let c = m.to.x.abs().max(m.to.y.abs());
        if c < 20.0 { top.push(c - 10.0) } else { base.push(c - 20.0) }
    }
    for v in [&mut top, &mut base] {
        v.sort_by(f64::total_cmp);
        v.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
    }
    (top, base)
}

/// The distinct Z levels of the level straight cuts around the top block
/// and around the base, over every band. A band whose ring stops higher
/// than the plain path's adds a level, so no band can hide behind another.
fn levels(path: &Toolpath) -> (Vec<f64>, Vec<f64>) {
    let (mut top, mut base) = (Vec::new(), Vec::new());
    let cuts = path.moves.iter().filter(|m| m.kind == MoveKind::Feed && m.arc.is_none());
    for m in cuts.filter(|m| (m.from.z - m.to.z).abs() < 1e-9) {
        if m.to.x.abs().max(m.to.y.abs()) < 20.0 { top.push(m.to.z) } else { base.push(m.to.z) }
    }
    for v in [&mut top, &mut base] {
        v.sort_by(f64::total_cmp);
        v.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
    }
    (top, base)
}

#[test]
fn every_ring_and_depth_band_is_cut_at_one_radial_band_before_the_next() {
    let f = ContourFinish { allowance: 0.5, passes: 1, spring_passes: 0 };
    let path = banded(&params(0.0), &f, Some(600.0)).expect("bands");
    let (top, base) = offsets(&path, 1000.0);
    assert_eq!((top.len(), base.len()), (1, 1), "rough: one offset on each wall: {top:?} {base:?}");
    assert!((top[0] - (R + 0.5)).abs() < 1e-6 && (base[0] - (R + 0.5)).abs() < 1e-6, "rough at r + S + A");
    let (top, base) = offsets(&path, 600.0);
    assert_eq!((top.len(), base.len()), (1, 1), "finish: one offset on each wall: {top:?} {base:?}");
    assert!((top[0] - R).abs() < 1e-6 && (base[0] - R).abs() < 1e-6, "finish at r + S");
    // Every rough cut comes before every finishing cut, with a rise to
    // clearance between them.
    let feeds: Vec<usize> =
        path.moves.iter().enumerate().filter(|(_, m)| m.kind == MoveKind::Feed).map(|(i, _)| i).collect();
    let k = feeds.iter().position(|&i| path.moves[i].feed == Some(600.0)).expect("a finishing cut");
    assert!(feeds[k..].iter().all(|&i| path.moves[i].feed == Some(600.0)), "the bands do not interleave");
    let (a, b) = (feeds[k - 1], feeds[k]);
    assert!(path.moves[a..b].iter().any(|m| (m.to.z - CLEAR).abs() < 1e-9), "no keep-down link across bands");
}

#[test]
fn the_finish_allowance_never_moves_a_floor() {
    // S = 0.2: the top block's ring stops at the shoulder plus S. A radial
    // band that read its own allowance A as the floor leave would stop at
    // the shoulder plus S + A instead.
    let p = params(0.2);
    let (top, base) = levels(&plain(&p));
    assert_eq!(top.len(), 1, "the top block's ring is cut at one level: {top:?}");
    assert!((top[0] - (SHOULDER + 0.2)).abs() < 1e-9, "the top block's ring stops at the shoulder + S: {top:?}");
    for a in [0.0, 0.5, 2.0] {
        let f = ContourFinish { allowance: a, passes: 2, spring_passes: 1 };
        let (t, b) = levels(&banded(&p, &f, None).expect("bands"));
        assert_eq!(t.len(), top.len(), "allowance {a} moved a floor of the top block's ring: {t:?} vs {top:?}");
        assert!(t.iter().zip(&top).all(|(x, y)| (x - y).abs() < 1e-9), "allowance {a}: {t:?} vs {top:?}");
        assert_eq!(b.len(), base.len(), "allowance {a} moved a level of the base ring: {b:?} vs {base:?}");
        assert!(b.iter().zip(&base).all(|(x, y)| (x - y).abs() < 1e-9), "allowance {a}: {b:?} vs {base:?}");
    }
}

#[test]
fn a_failed_later_band_refuses_the_operation_by_band() {
    let (part, bodies) = stepped();
    let p = params(0.0);
    // The re-slices the rough band plans; the next one fails.
    let mut calls = 0usize;
    contour_whole_bodies_with(&top_region(), &part, &bodies, &p, &mut |r| {
        calls += 1;
        Ok(r)
    })
    .expect("plain");
    assert!(calls > 0, "the stepped block is re-sliced");
    let mut seen = 0usize;
    let mut area_at = |r: Region| {
        seen += 1;
        if seen > calls { Err(GenError::Invalid("no machinable region".into())) } else { Ok(r) }
    };
    let f = ContourFinish { allowance: 0.5, passes: 1, spring_passes: 0 };
    let err = contour_finish_whole(&top_region(), &part, &bodies, &p, &f, None, &mut area_at).expect_err("refused");
    assert!(err.to_string().contains("finishing band 2 of 2"), "{err}");
}

#[test]
fn inside_and_bad_values_are_refused_by_name() {
    let mut p = params(0.0);
    p.side = Side::Inside;
    let err = banded(&p, &ContourFinish::DEFAULT, None).expect_err("inside");
    assert!(err.to_string().contains("Outside side"), "{err}");
    let bad = ContourFinish { allowance: -1.0, passes: 1, spring_passes: 0 };
    let err = banded(&params(0.0), &bad, None).expect_err("negative allowance");
    assert!(err.to_string().contains("finish allowance"), "{err}");
    let err = banded(&params(0.0), &ContourFinish::DEFAULT, Some(0.0)).expect_err("zero feed");
    assert!(err.to_string().contains("finish feed"), "{err}");
}
