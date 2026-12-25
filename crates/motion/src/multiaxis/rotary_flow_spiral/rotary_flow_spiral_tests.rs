//! The rotary_flow_spiral module's own unit tests: the range law's
//! first-turn rule, the full-band read, the spiral walk's one-stepover
//! advance and one direction, the seam crossing's short way, and the
//! stacked bands' shared chain. A child module of `rotary_flow_spiral`
//! (`#[cfg(test)] mod` there), so the parent's private reads stay in
//! reach while the module file itself keeps its 400-line shape.

use super::{super::rotary_flow_unwrap::basis, rotary_flow_spiral_ring_tests::NO_RINGS};
use super::*;
use crate::geometry::Triangle;

fn p3(x: f64, y: f64, z: f64) -> Point3 {
    Point3::new(x, y, z)
}

pub(super) fn ax() -> Axis {
    Axis {
        origin: Point3::ZERO,
        dir: p3(0.0, 0.0, 1.0),
    }
}

/// A cylinder's wall about world Z: `n` side quads from z0 to z1.
pub(super) fn cylinder(n: usize, r: f64, z0: f64, z1: f64) -> Vec<Triangle> {
    let pt = |th: f64, z: f64| p3(r * th.cos(), r * th.sin(), z);
    let mut f = Vec::with_capacity(2 * n);
    for j in 0..n {
        let (t0, t1) = (TAU * j as f64 / n as f64, TAU * (j + 1) as f64 / n as f64);
        let (a0, a1) = (pt(t0, z0), pt(t1, z0));
        let (b0, b1) = (pt(t0, z1), pt(t1, z1));
        f.push(Triangle::new(a0, a1, b1));
        f.push(Triangle::new(a0, b1, b0));
    }
    f
}

/// An unwrapped closed ring at radius `rho` and station `v`,
/// `n` vertices, the closing span carried.
pub(super) fn ring(n: usize, rho: f64, v: f64) -> Unwrapped {
    Unwrapped {
        th: (0..=n).map(|k| TAU * k as f64 / n as f64).collect(),
        v: vec![v; n + 1],
        rho: vec![rho; n + 1],
        u: (0..=n).map(|k| k as f64 / n as f64).collect(),
    }
}

#[test]
fn the_range_law_walks_every_bands_first_turn_and_drops_the_laps_closing_one() {
    assert_eq!(spiral_range(false, 10), Some((0, 10)));
    // A later band walks its first revolution too: the previous
    // band's spiral touches the shared boundary chain at its one
    // exit point alone, so the strip one stepover past the chain is
    // this band's own to cut. A range that opened at revolution 1
    // left that strip uncut at each later band's start.
    assert_eq!(spiral_range(false, 10), Some((0, 10)));
    assert_eq!(spiral_range(true, 10), Some((0, 9)));
    // A one-span lap keeps its only revolution.
    assert_eq!(spiral_range(true, 1), Some((0, 1)));
    // A one-span later band walks its only revolution - the whole
    // band, from the shared chain to the far edge.
    assert_eq!(spiral_range(false, 1), Some((0, 1)));
}

#[test]
fn a_full_band_is_read_and_open_or_mismatched_ones_are_not() {
    let b = basis(&ax()).unwrap();
    let a = ring(24, 10.0, 2.0);
    let full = ring(24, 10.0, 6.0);
    assert!(
        band_is_full(&ax(), &b, &a, &full, 2.0),
        "two closed rings at one radius and station range are a full band"
    );
    // An open pair: the second chain advances in station (a
    // helix), its ends never meet.
    let mut helix = ring(24, 10.0, 0.0);
    helix.v = (0..=24).map(|k| 3.0 * k as f64 / 24.0).collect();
    assert!(
        !band_is_full(&ax(), &b, &a, &helix, 2.0),
        "a helix pair is not a full band"
    );
    // A wound-against pair: the winding counts disagree.
    let mut back = ring(24, 10.0, 6.0);
    back.reverse();
    assert!(
        !band_is_full(&ax(), &b, &a, &back, 2.0),
        "a backwards-wound pair is not a full band"
    );
    // A ZERO-turn pair: two closed side-wall loops that do not
    // encircle the axis (or open arcs shorter than the stepover) - the
    // counts agree at zero, so only the one-turn law refuses it: the
    // one-revolution-per-span read says nothing there.
    let still_a = Unwrapped {
        th: vec![0.7; 5],
        v: vec![2.0; 5],
        rho: vec![10.0; 5],
        u: (0..5).map(|k| k as f64 / 4.0).collect(),
    };
    let still_e = Unwrapped {
        th: vec![0.7; 5],
        v: vec![2.5; 5],
        rho: vec![10.0; 5],
        u: (0..5).map(|k| k as f64 / 4.0).collect(),
    };
    assert!(
        !band_is_full(&ax(), &b, &still_a, &still_e, 2.0),
        "a zero-turn pair is not a full band"
    );
    // A DOUBLE-turn pair: both guides wind the same TWO turns - the
    // counts agree, so only the one-turn law refuses it: the spiral's
    // spans carry one revolution per stepover, not two.
    let mut twice_a = ring(24, 10.0, 2.0);
    twice_a.th = (0..=24).map(|k| TAU * k as f64 / 12.0).collect();
    twice_a.v = vec![2.0; 25];
    twice_a.rho = vec![10.0; 25];
    twice_a.u = (0..=24).map(|k| k as f64 / 24.0).collect();
    let mut twice_e = ring(24, 10.0, 2.5);
    twice_e.th = (0..=24).map(|k| TAU * k as f64 / 12.0).collect();
    twice_e.v = vec![2.5; 25];
    twice_e.rho = vec![10.0; 25];
    twice_e.u = (0..=24).map(|k| k as f64 / 24.0).collect();
    assert!(
        !band_is_full(&ax(), &b, &twice_a, &twice_e, 2.0),
        "a two-turn pair is not a full band"
    );
    // A seam gap over the stepover: the band does not close. Two
    // open loops that each miss their closing quarter turn read a
    // TAU/4 gap: R 10 * TAU/4 = 15.7 mm of missing arc.
    let mut a4 = ring(24, 10.0, 2.0);
    let mut e4 = ring(24, 10.0, 6.0);
    for t in [&mut a4, &mut e4] {
        t.th.truncate(19); // 0 .. 3/4 TAU
        t.v.truncate(19);
        t.rho.truncate(19);
        t.u.truncate(19);
    }
    assert!(
        !band_is_full(&ax(), &b, &a4, &e4, 2.0),
        "a quarter-turn seam gap is over the stepover"
    );
}

/// The station advance from one revolution to the next at the same
/// unwound azimuth: for each center, the center whose unwound
/// azimuth stands closest to one whole turn earlier, and how far
/// its station stands away.
fn stepover_read(ax: &Axis, b: &Basis, centers: &[Point3]) -> Vec<f64> {
    let mut out = Vec::new();
    let mut unwound: Vec<(f64, f64)> = Vec::with_capacity(centers.len());
    for c in centers {
        let (_, th, _) = cyl_of(ax, b, *c);
        let th = match unwound.last() {
            Some(&(pt, _)) => {
                let raw = (th - (pt % TAU)).rem_euclid(TAU);
                let raw = if raw > std::f64::consts::PI {
                    raw - TAU
                } else {
                    raw
                };
                pt + raw
            }
            None => th,
        };
        let (_, v, _) = cyl_of(ax, b, *c);
        unwound.push((th, v));
    }
    for i in 0..unwound.len() {
        let mut best: Option<(f64, usize)> = None;
        let mut j = i;
        while j > 0 {
            j -= 1;
            let err = (unwound[i].0 - unwound[j].0 - TAU).abs();
            if err > 0.3 && unwound[i].0 - unwound[j].0 > TAU + 0.3 {
                break;
            }
            if best.is_none_or(|(be, _)| err < be) {
                best = Some((err, j));
            }
        }
        if let Some((err, j)) = best
            && err < 0.3
        {
            out.push((unwound[i].1 - unwound[j].1).abs());
        }
    }
    out
}

#[test]
fn the_spiral_walk_advances_one_stepover_per_revolution_and_one_direction() {
    // A full band: two closed rings at R 10, stations 2 and 6, at
    // a 1.0 mm stepover: spans = 4, four revolutions, each
    // advancing one stepover in station while theta circulates one
    // way. The entry is the first edge's own guide point.
    let b = basis(&ax()).unwrap();
    let facets = cylinder(48, 10.0, 2.0, 6.0);
    let boxes = super::super::rotary_flow_pass::boxes_of(&facets);
    let drop = RadialDrop::new(&facets, &ax(), 1.0).expect("the radial drop builds");
    let a = ring(24, 10.0, 2.0);
    let e = ring(24, 10.0, 6.0);
    let out = spiral_band(
        &ax(), &b, &facets, &boxes, &a, &e, &drop, 0, 4, 4, 1e-6, 1.0, 0.01, false, NO_RINGS,
    )
        .expect("the full band's spiral walks");
    assert!(
        out.centers.len() >= 8,
        "the spiral held {} stations",
        out.centers.len()
    );
    // The entry is edge a's own guide point, pushed out to the
    // ball radius.
    let entry = out.centers[0];
    let (v, _, rho) = cyl_of(&ax(), &b, entry);
    assert!((v - 2.0).abs() < 1e-6, "the entry stands at station {v}");
    let rho = rho.expect("the entry states a radius off the axis");
    assert!(
        (rho - 11.01).abs() < 0.02,
        "the entry rides at rho {rho}, the ball radius off the wall"
    );
    // Theta circulates ONE way: every unwound step advances.
    let mut prev: Option<f64> = None;
    let mut total = 0.0f64;
    for c in &out.centers {
        let (_, th, _) = cyl_of(&ax(), &b, *c);
        if let Some(pt) = prev {
            let d = th - pt;
            let d = if d.abs() > std::f64::consts::PI {
                d - d.signum() * TAU
            } else {
                d
            };
            assert!(d > -1e-6, "the spiral stepped {d:.6} rad backwards");
            total += d;
        }
        prev = Some(th);
    }
    assert!(
        (total - 4.0 * TAU).abs() < 0.2,
        "the spiral wound {total:.3} rad, not four revolutions"
    );
    // Each full revolution advances one stepover in station: the
    // station at the same unwound azimuth one turn on differs by
    // at most the stepover plus the walk's own dust.
    for d in stepover_read(&ax(), &b, &out.centers) {
        assert!(
            d <= 1.0 + 0.05,
            "a turn advanced {d:.4} in station, over the stepover's reach"
        );
    }
}

#[test]
fn a_seam_gap_crosses_the_short_way_without_a_wrap() {
    // The pair's guides are open loops: each misses its closing
    // arc, so the band stands open by TAU/24 of azimuth at R 10 =
    // 2.6 mm - over the dust, under the 4.0 mm stepover. The
    // spiral bridges each seam the short way forward: theta stays
    // one-directional through the crossing, and no step jumps the
    // whole revolution backwards.
    let b = basis(&ax()).unwrap();
    let facets = cylinder(48, 10.0, 2.0, 6.0);
    let boxes = super::super::rotary_flow_pass::boxes_of(&facets);
    let drop = RadialDrop::new(&facets, &ax(), 1.0).expect("the radial drop builds");
    let mut a = ring(24, 10.0, 2.0);
    let mut e = ring(24, 10.0, 6.0);
    // Drop the closing vertex: the unwound span reads TAU - step.
    a.th.truncate(24);
    a.v.truncate(24);
    a.rho.truncate(24);
    a.u.truncate(24);
    e.th.truncate(24);
    e.v.truncate(24);
    e.rho.truncate(24);
    e.u.truncate(24);
    assert!(
        band_is_full(&ax(), &b, &a, &e, 4.0),
        "a gap under the stepover is development dust"
    );
    let out = spiral_band(
        &ax(), &b, &facets, &boxes, &a, &e, &drop, 0, 4, 4, 1e-6, 1.0, 0.01, false, NO_RINGS,
    )
        .expect("the gapped band's spiral walks");
    let mut prev: Option<f64> = None;
    for c in &out.centers {
        let (_, th, _) = cyl_of(&ax(), &b, *c);
        if let Some(pt) = prev {
            let d = th - pt;
            let d = if d.abs() > std::f64::consts::PI {
                d - d.signum() * TAU
            } else {
                d
            };
            assert!(d > -1e-6, "the crossing stepped {d:.6} rad backwards");
            assert!(
                d < std::f64::consts::PI,
                "a step jumped {d:.6} rad - the long way"
            );
        }
        prev = Some(th);
    }
}

#[test]
fn every_bands_first_turn_connects_to_the_previous_bands_end() {
    // Two stacked full bands on one cylinder wall: band 0 between
    // the stations 2 and 6 rings, band 1 between the stations 6 and
    // 10 rings - the station-6 ring is band 1's shared boundary
    // chain. Each band's spiral enters at the range law's own first
    // revolution. Band 0's exit is its last revolution's end on the
    // shared chain; band 1's entry must stand on that same chain
    // spot - its first revolution starts at cross 0, where the
    // previous band's coverage ends. A range law that omits a later
    // band's first turn starts band 1 one stepover into the band,
    // and this pin reads the gap.
    let b = basis(&ax()).unwrap();
    let facets = cylinder(48, 10.0, 2.0, 10.0);
    let boxes = super::super::rotary_flow_pass::boxes_of(&facets);
    let drop = RadialDrop::new(&facets, &ax(), 1.0).expect("the radial drop builds");
    let chains = [ring(24, 10.0, 2.0), ring(24, 10.0, 6.0), ring(24, 10.0, 10.0)];
    let mut prev_exit: Option<Point3> = None;
    for k in 0..2 {
        let (m0, m1) = spiral_range(false, 4).expect("the band's range is never empty");
        let out = spiral_band(
            &ax(), &b, &facets, &boxes, &chains[k], &chains[k + 1], &drop, m0, m1, 4, 1e-6,
            1.0, 0.01, false, EdgeRings::of(false, k),
        )
        .expect("each stacked band's spiral walks");
        let entry = out.centers[0];
        let (v, _, _) = cyl_of(&ax(), &b, entry);
        assert!(
            (v - (2.0 + 4.0 * k as f64)).abs() < 1e-4,
            "band {k}'s entry stands at station {v}, not on its own first chain"
        );
        if let Some(exit) = prev_exit {
            let d = entry - exit;
            let gap = d.dot(d).sqrt();
            assert!(
                gap < 0.05,
                "band {k}'s entry stands {gap:.4} off the previous band's exit - its first \
                 turn was omitted"
            );
        }
        prev_exit = out.centers.last().copied();
    }
}

#[test]
fn a_span_the_walk_cannot_flatten_is_capped_and_flagged_never_silent() {
    // The depth cap's own law: a station oracle that JUMPS - the
    // measure-zero pathology the smooth tracks never make - keeps
    // half its jump of deviation at every bisection, so the walk
    // reaches the depth cap and accepts the span the chord still
    // clears, FLAGGED in the pass's own record. The band loop reads
    // that flag for BOTH families through one unconditional note (the
    // pass family's and the continuous spiral's), so a capped span is
    // said in the notes, never silently absent. A span the capped
    // chord cannot clear is refused at the cap, by name.
    use super::super::rotary_flow_pass::{PassOut, Walk, boxes_of};
    // A jump of 0.03 mm at parameter 0.5: over the 0.01 tolerance,
    // under any facet's reach - the facet below pins the refusal side.
    let at = |x: f64| -> Result<Point3, GenError> {
        Ok(if x < 0.5 {
            p3(0.0, 0.0, 0.0)
        } else {
            p3(0.0, 0.0, 0.03)
        })
    };
    // No facets: every capped chord clears, so the span is accepted
    // and flagged.
    let walk = Walk {
        at: &at,
        facets: &[],
        boxes: &[],
        r: 3.0,
        tol: 0.01,
        what: "the cap pin's walk",
        kind: "Rotary Flow",
    };
    let mut out = PassOut {
        centers: Vec::new(),
        depth_capped: false,
    };
    walk.flatten(0.0, at(0.0).expect("the pin's own station"), 1.0, at(1.0).expect("the pin's own station"), 0, &mut out)
        .expect("a chord that clears is accepted at the depth cap");
    assert!(
        out.depth_capped,
        "the span the walk flattened at the depth cap is flagged"
    );
    // The refusal side: a facet the capped chord cuts through - the
    // chord rides z 0 -> 0.03, the facet's plane stands at z 0.015.
    let facet = Triangle::new(
        p3(-2.0, -2.0, 0.015),
        p3(2.0, -2.0, 0.015),
        p3(0.0, 2.0, 0.015),
    );
    let facets = vec![facet];
    let boxes = boxes_of(&facets);
    let walk = Walk {
        at: &at,
        facets: &facets,
        boxes: &boxes,
        r: 3.0,
        tol: 0.01,
        what: "the cap pin's walk",
        kind: "Rotary Guided",
    };
    let mut out = PassOut {
        centers: Vec::new(),
        depth_capped: false,
    };
    let e = walk
        .flatten(0.0, at(0.0).expect("the pin's own station"), 1.0, at(1.0).expect("the pin's own station"), 0, &mut out)
        .expect_err("a chord the cap cannot clear is refused");
    let msg = format!("{e}");
    assert!(
        msg.contains("Rotary Guided: a flow chord sweeps") && msg.contains("chord depth cap"),
        "the refusal names its kind and the depth cap: {msg}"
    );
}
