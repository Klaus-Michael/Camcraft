//! #7666 step 2: a 3D Finish limited by an area keeps the same moves when its raster marches only the lines that
//! can reach the area. The oracle is the whole raster (`parallel_with_angle`): clipped to the same centre area by
//! `finish_clip::clip_path`, the windowed raster (`parallel_within`) must give the same moves, bit for bit (kind,
//! from, to, feed, arc, in order). Self-made surface: a rippled field with a steep-walled mesa, a narrow slot and
//! walls round it, and a trench across it that leaves the lines over it empty; areas at a corner, in the middle, thin strips across and along the lines, an L, a frame with a
//! hole, strips one line off the ground's edge, and an include-only area larger than the model.

use super::super::finish_clip::clip_path;
use super::*;
use crate::cl::Move;

const W: f64 = 40.0;
const H: f64 = 30.0;

fn p(x: f64, y: f64, z: f64) -> Point3 {
    Point3::new(x, y, z)
}

fn height(i: usize, j: usize) -> f64 {
    let (x, y) = (i as f64, j as f64);
    let mut z = 5.0 + 1.2 * (x * 0.35).sin() * (y * 0.28).cos() + 0.3 * ((x + y) * 0.9).sin();
    if (12..=22).contains(&i) && (8..=18).contains(&j) {
        z += 4.0; // a mesa: its sides climb 4 mm over 1 mm, steep, so lines break there
    }
    if (30..=31).contains(&i) && (4..=26).contains(&j) {
        z -= 3.0; // a slot narrower than the ball: bridged or hopped
    }
    if (25..=26).contains(&j) {
        z -= 4.0; // a trench across the model, too narrow for the ball: the lines over it find no ground
    }
    z
}

/// The surface on a 1 mm grid over `[0, W] x [0, H]`, with four walls down to z 0.
fn surface() -> Vec<Triangle> {
    let (ni, nj) = (W as usize, H as usize);
    let top = |i: usize, j: usize| p(i as f64, j as f64, height(i, j));
    let mut f = Vec::new();
    for i in 0..ni {
        for j in 0..nj {
            let (a, b, c, d) = (top(i, j), top(i + 1, j), top(i + 1, j + 1), top(i, j + 1));
            f.push(Triangle::new(a, b, c));
            f.push(Triangle::new(a, c, d));
        }
    }
    let ring: Vec<(usize, usize)> = (0..ni)
        .map(|i| (i, 0))
        .chain((0..nj).map(|j| (ni, j)))
        .chain((1..=ni).rev().map(|i| (i, nj)))
        .chain((1..=nj).rev().map(|j| (0, j)))
        .collect();
    for k in 0..ring.len() {
        let ((i0, j0), (i1, j1)) = (ring[k], ring[(k + 1) % ring.len()]);
        let (t0, t1) = (top(i0, j0), top(i1, j1));
        let (b0, b1) = (p(t0.x, t0.y, 0.0), p(t1.x, t1.y, 0.0));
        f.push(Triangle::new(b0, b1, t1));
        f.push(Triangle::new(b0, t1, t0));
    }
    f
}

fn params(pattern: finishing3d::FinishPattern) -> Finish3DParams {
    Finish3DParams {
        gap_link: finishing3d::GapLink::Jump,
        pattern,
        stepover: Some(0.9),
        tool_diameter: 3.0,
        tolerance: 0.05,
        chord_tolerance: None,
        clearance_z: 25.0,
        retract_z: None,
        top_z: 10.0,
        bottom_z: 0.0,
        feed: 1000.0,
        plunge_feed: 300.0,
        climb: true,
        ramp: false,
        min_step: None,
        ramp_angle: 45.0,
        entry_ramp: false,
        steep_stepover: None,
        pencil_reference: None,
        waterlines: false,
    }
}

fn poly(pts: &[(f64, f64)]) -> Loop {
    Loop::new(pts.iter().map(|&(x, y)| Point2::new(x, y)).collect()).expect("loop")
}

fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Loop {
    poly(&[(x0, y0), (x1, y0), (x1, y1), (x0, y1)])
}

/// The areas, by name, with whether the windowed raster must be smaller than the whole one at angle 0.
fn areas() -> Vec<(&'static str, Region, bool)> {
    let r = |loops: Vec<Loop>| Region::new(loops).expect("region");
    vec![
        ("corner", r(vec![rect(-5.0, -5.0, 15.0, 12.0)]), true),
        ("middle", r(vec![rect(14.0, 10.0, 26.0, 20.0)]), true),
        ("strip across the lines", r(vec![rect(19.0, -5.0, 20.5, 35.0)]), false),
        ("strip along the lines", r(vec![rect(-5.0, 14.2, 45.0, 14.6)]), true),
        ("L", r(vec![poly(&[(-2.0, -2.0), (42.0, -2.0), (42.0, 8.0), (10.0, 8.0), (10.0, 32.0), (-2.0, 32.0)])]), false),
        ("frame with a hole", r(vec![rect(5.0, 5.0, 35.0, 25.0), rect(15.0, 10.0, 25.0, 20.0)]), true),
        ("one line off the far edge", r(vec![rect(-10.0, 29.4, 50.0, 45.0)]), true),
        ("one line off the near edge", r(vec![rect(-10.0, -10.0, 50.0, 0.4)]), true),
        ("off the far side", r(vec![rect(39.6, -10.0, 50.0, 40.0)]), false),
        ("beside the trench", r(vec![rect(-5.0, 26.2, 45.0, 27.6)]), true),
    ]
}

/// The first move where `a` and `b` differ, bit for bit (Debug prints each f64 so that it reads back to the bit).
fn first_difference(a: &[Move], b: &[Move]) -> Option<String> {
    let n = a.len().max(b.len());
    (0..n).find_map(|i| {
        let (x, y) = (a.get(i).map(|m| format!("{m:?}")), b.get(i).map(|m| format!("{m:?}")));
        (x != y).then(|| format!("move {i} of {} / {}: whole {x:?}, windowed {y:?}", a.len(), b.len()))
    })
}

/// `clip(whole)` against `clip(windowed)` for each area at `angle`; returns the cases it ran.
fn compare(facets: &[Triangle], fp: &Finish3DParams, angle: f64, ramp_top: f64, label: &str) -> usize {
    let whole = finishing3d::parallel_with_angle(facets, fp, angle).expect("whole raster");
    let mut ran = 0;
    for (name, area, smaller) in areas() {
        let win = finishing3d::parallel_within(facets, fp, angle, Some(&area)).expect("windowed raster");
        assert!(win.moves.len() <= whole.moves.len(), "{label} {name}: the window made more moves");
        if smaller && angle == 0.0 {
            assert!(win.moves.len() < whole.moves.len(), "{label} {name}: the window marched every line");
        }
        let a = clip_path(whole.clone(), &area, fp, ramp_top);
        let b = clip_path(win, &area, fp, ramp_top);
        match (a, b) {
            (Ok(a), Ok(b)) => {
                if let Some(d) = first_difference(&a.moves, &b.moves) {
                    panic!("{label} at {angle} deg, {name}: {d}");
                }
            }
            (Err(a), Err(b)) => assert_eq!(a.to_string(), b.to_string(), "{label} {name}"),
            (a, b) => panic!("{label} at {angle} deg, {name}: whole {:?} against windowed {:?}", a.err(), b.err()),
        }
        ran += 1;
    }
    ran
}

#[test]
fn the_windowed_raster_keeps_the_moves_of_the_whole_raster_inside_each_area() {
    let facets = surface();
    let mut ran = 0;
    let plain = params(finishing3d::FinishPattern::Parallel);
    for angle in [0.0, 30.0, 90.0] {
        ran += compare(&facets, &plain, angle, f64::INFINITY, "parallel");
    }
    // The scallop law's own spacing, the straight gap link with sloped links, and the rings after the raster.
    let mut q = plain;
    (q.stepover, q.gap_link, q.ramp, q.retract_z) = (None, finishing3d::GapLink::Straight, true, Some(12.0));
    ran += compare(&facets, &q, 30.0, f64::INFINITY, "straight links");
    // The hop at a retract plane under the clearance: the link into a run lands where its plunge starts.
    q = plain;
    q.retract_z = Some(12.0);
    ran += compare(&facets, &q, 0.0, f64::INFINITY, "retract plane");
    q = plain;
    q.waterlines = true;
    ran += compare(&facets, &q, 0.0, f64::INFINITY, "with waterlines");
    // The crossing passes (the second starts where the first ended) and the steep-shallow split.
    for pattern in [finishing3d::FinishPattern::ParallelMulti, finishing3d::FinishPattern::Scallop, finishing3d::FinishPattern::SteepShallow] {
        ran += compare(&facets, &params(pattern), 0.0, f64::INFINITY, "crossing / split");
    }
    // Ramp as the operation runs it: sloped links, and the clip's re-entries ramp along the kept chain.
    q = plain;
    (q.ramp, q.entry_ramp) = (true, true);
    ran += compare(&facets, &q, 0.0, 8.0, "ramp");
    assert_eq!(ran, 10 * 10);
}

#[test]
fn an_include_only_area_marches_and_cuts_as_today() {
    // An include boundary adds area: the centre area covers the whole model, so every line is marched.
    let facets = surface();
    let area = Region::new(vec![rect(-20.0, -20.0, 60.0, 50.0)]).expect("region");
    for angle in [0.0, 30.0, 90.0] {
        let fp = params(finishing3d::FinishPattern::Parallel);
        let whole = finishing3d::parallel_with_angle(&facets, &fp, angle).expect("whole");
        let win = finishing3d::parallel_within(&facets, &fp, angle, Some(&area)).expect("windowed");
        assert_eq!(first_difference(&whole.moves, &win.moves), None, "unclipped, {angle} deg");
        assert_eq!(whole.notes, win.notes, "{angle} deg");
    }
}
