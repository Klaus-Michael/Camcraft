//! #3371: the column engine sweeps a flat- or ball-tip taper along an
//! oblique chord and along XY arcs (a helix and a level arc) exactly:
//! each column is held against a brute-force scan of the tool's own
//! bottom over the move, written here independently of `taper_tip`.
//! The old atoms (disc, ball, cones, bull nose) are held the same way, on
//! each platform. Split from `stock_taper_tip.rs` by the 400-line law.
//! Provenance: the swept-volume law (the lowest steel over a column is
//! the minimum over the move of the tool's bottom above it) and
//! RS-274's helical interpolation; our own self-made moves.
//!
//! Gate map (M4.4): covers camcraft_sim::stock_sim::{dexel_tip,
//! dexel_arc}.

use super::stock_taper_tip::{arc, ball_bottom, cot, feed, flat_bottom, flat_tip, old_atom_moves, old_atoms, p, tapered_ball};
use camcraft_sim::cl::Move;
use camcraft_sim::geo2d::Point2;
use camcraft_sim::geometry::Point3;
use camcraft_sim::stock_sim::{simulate, Dexel, SimOp};

/// The lowest bottom over a straight chord by a dense scan of its
/// parameter, refined beside the coarse best (the bottom is convex in it).
fn chord_scan(q: Point2, a: Point3, b: Point3, bottom: &impl Fn(f64) -> f64, r: f64) -> Option<f64> {
    let at = |t: f64| {
        let rho = (q.x - a.x - (b.x - a.x) * t).hypot(q.y - a.y - (b.y - a.y) * t);
        (rho <= r).then(|| a.z + (b.z - a.z) * t + bottom(rho))
    };
    let n = 2000;
    let (mut best, mut tb) = (None::<f64>, 0.0);
    for i in 0..=n {
        let t = f64::from(i) / f64::from(n);
        if let Some(v) = at(t)
            && best.is_none_or(|w| v < w)
        {
            (best, tb) = (Some(v), t);
        }
    }
    for i in 0..=2000 {
        let t = (tb + (f64::from(i) / 1000.0 - 1.0) / f64::from(n)).clamp(0.0, 1.0);
        if let Some(v) = at(t) {
            best = Some(best.map_or(v, |w| w.min(v)));
        }
    }
    best
}

#[test]
fn an_oblique_chord_cuts_the_tip_as_the_scan_finds_it() {
    // A climbing, slanted chord: the column's cut is the least bottom
    // over the move, as a brute-force scan finds it.
    let (a, b) = (p(-6.0, -1.0, 2.0), p(7.0, 2.0, 6.0));
    for ball in [true, false] {
        let moves = [feed(a, b)];
        let (op, bottom, r): (SimOp, Box<dyn Fn(f64) -> f64>, f64) = if ball {
            (tapered_ball(&moves, 1.0, 10.0, 3.0), Box::new(|rho| ball_bottom(rho, 1.0, 10.0)), 3.0)
        } else {
            (flat_tip(&moves, 0.8, 15.0, 2.0), Box::new(|rho| flat_bottom(rho, 0.8, 15.0)), 2.0)
        };
        let mut dex = Dexel::block(-10.0, -5.0, 11.0, 6.0, 40.0, 0.23).expect("block");
        simulate(&mut dex, &[op]).expect("cut");
        let (mut n, mut tight) = (0, 0);
        for iy in 0..dex.ny {
            for ix in 0..dex.nx {
                let q = dex.center(ix, iy);
                let got = dex.top_at(ix + iy * dex.nx);
                match chord_scan(q, a, b, &bottom, r) {
                    Some(want) => {
                        assert!(got <= want + 1e-9 && got >= want - 2e-3, "{q:?} ball={ball}: {got} vs scan {want}");
                        n += 1;
                        tight += usize::from((got - want).abs() < 1e-6);
                    }
                    None => assert!(got >= 40.0 - 1e-9 || got > 2.0 + 1.0, "phantom cut at {q:?}: {got}"),
                }
            }
        }
        assert!(n > 1000 && tight * 10 >= n * 8, "ball={ball}: {tight} of {n} columns within 1e-6 of the scan");
    }
}

/// The lowest bottom over an XY arc by a dense scan of its travel,
/// refined beside the coarse best.
fn arc_scan(q: Point2, m: &Move, bottom: &impl Fn(f64) -> f64, r: f64) -> Option<f64> {
    let a = m.arc.expect("an arc");
    let o = a.center;
    let rad = (m.from.x - o.x).hypot(m.from.y - o.y);
    let a0 = (m.from.y - o.y).atan2(m.from.x - o.x);
    let a1 = (m.to.y - o.y).atan2(m.to.x - o.x);
    let span = if a.ccw { a1 - a0 } else { a0 - a1 }.rem_euclid(std::f64::consts::TAU);
    let dir = if a.ccw { 1.0 } else { -1.0 };
    if ((q.x - o.x).hypot(q.y - o.y) - rad).abs() > r + 1e-9 {
        return None;
    }
    let at = |t: f64| {
        let th = a0 + dir * span * t;
        let rho = (q.x - o.x - rad * th.cos()).hypot(q.y - o.y - rad * th.sin());
        (rho <= r).then(|| m.from.z + (m.to.z - m.from.z) * t + bottom(rho))
    };
    let n = 1500;
    let (mut best, mut tb) = (None::<f64>, 0.0);
    for i in 0..=n {
        let t = f64::from(i) / f64::from(n);
        if let Some(v) = at(t)
            && best.is_none_or(|b| v < b)
        {
            (best, tb) = (Some(v), t);
        }
    }
    for i in 0..=2000 {
        let t = (tb + (f64::from(i) / 1000.0 - 1.0) / f64::from(n)).clamp(0.0, 1.0);
        if let Some(v) = at(t) {
            best = Some(best.map_or(v, |b| b.min(v)));
        }
    }
    best
}

#[test]
fn an_xy_arc_cuts_the_tip_as_the_scan_finds_it() {
    // A helical quarter arc, descending, and a level half arc: each
    // column is the lowest steel the scan finds over the true arc.
    let (c, half, r, top) = (1.0, 10.0, 3.0, 40.0);
    let (w, fh, fr) = (0.8, 15.0, 2.0);
    let helix = arc(p(5.0, 0.0, 12.0), p(0.0, 5.0, 9.0), Point2::new(0.0, 0.0), true);
    let level = arc(p(4.0, 0.0, 10.0), p(-4.0, 0.0, 10.0), Point2::new(0.0, 0.0), false);
    let cases: [(&Move, bool); 4] = [(&helix, true), (&level, true), (&helix, false), (&level, false)];
    for (m, ball) in cases {
        let moves = [*m];
        let (op, bottom, rr): (SimOp, Box<dyn Fn(f64) -> f64>, f64) = if ball {
            (tapered_ball(&moves, c, half, r), Box::new(move |rho| ball_bottom(rho, c, half)), r)
        } else {
            (flat_tip(&moves, w, fh, fr), Box::new(move |rho| flat_bottom(rho, w, fh)), fr)
        };
        let mut dex = Dexel::block(-9.0, -9.0, 9.0, 9.0, top, 0.3).expect("block");
        simulate(&mut dex, &[op]).expect("cut");
        let (mut n, mut tight) = (0, 0);
        for iy in 0..dex.ny {
            for ix in 0..dex.nx {
                let q = dex.center(ix, iy);
                let got = dex.top_at(ix + iy * dex.nx);
                match arc_scan(q, m, &bottom, rr) {
                    Some(want) => {
                        // Exact atom, the scan an upper bound: at or below
                        // it, by no more than the scan's step can hide.
                        assert!(got <= want + 1e-9 && got >= want - 2e-3, "{q:?} ball={ball}: {got} vs scan {want}");
                        n += 1;
                        tight += usize::from((got - want).abs() < 1e-6);
                    }
                    None => assert!(got >= top - 1e-9 || got > 9.0 + 0.5, "phantom cut at {q:?}: {got}"),
                }
            }
        }
        assert!(n > 300 && tight * 10 >= n * 8, "ball={ball}: {tight} of {n} columns within 1e-6 of the scan");
    }
}

#[test]
fn the_old_atoms_stand_on_the_scan() {
    // The atoms that #3371 must not move, on a ramp, a helix and a level
    // arc: each column is the least bottom that the scan finds over the
    // three moves. The bit prints of `stock_taper_tip` hold on the measured
    // platforms only; this law reads no stored number, so it holds on all.
    let moves = old_atom_moves();
    let (top, cell) = (10.0, 0.4);
    // The profiles above the tip, from the handbook forms.
    fn round(rho: f64, c: f64) -> f64 {
        c - (c * c - rho * rho).max(0.0).sqrt()
    }
    type Bottom = fn(f64) -> f64;
    let bottoms: [(&str, Bottom); 5] = [
        ("disc", |_| 0.0),
        ("ball", |rho| round(rho, 1.5)),
        ("chamfer cone", |rho| rho * cot(30.0)),
        ("bull nose", |rho| round((rho - 1.5).max(0.0), 0.5)),
        ("drill cone", |rho| rho * cot(59.0)),
    ];
    for (op, (name, bottom)) in old_atoms(&moves).into_iter().zip(bottoms) {
        // Off the round numbers: a centre exactly on a rim (4 + 2 from the
        // arc's centre) is a tie that the last bit decides.
        let mut dex = Dexel::block(-9.07, -9.11, 9.0, 9.0, top, cell).expect("block");
        simulate(&mut dex, &[op]).expect("cut");
        let (mut n, mut tight) = (0, 0);
        for iy in 0..dex.ny {
            for ix in 0..dex.nx {
                let q = dex.center(ix, iy);
                let got = dex.top_at(ix + iy * dex.nx);
                let ramp = chord_scan(q, moves[0].from, moves[0].to, &bottom, op.radius);
                let arcs = moves[1..].iter().filter_map(|m| arc_scan(q, m, &bottom, op.radius));
                let want = ramp.into_iter().chain(arcs).fold(top, f64::min);
                assert!(got <= want + 1e-9 && got >= want - 2e-3, "{name} {q:?}: {got} vs scan {want}");
                n += usize::from(want < top);
                tight += usize::from(want < top && (got - want).abs() < 1e-6);
            }
        }
        assert!(n > 200 && tight * 10 >= n * 8, "{name}: {tight} of {n} columns within 1e-6 of the scan");
    }
}

#[test]
fn an_xz_or_yz_arc_cuts_the_tip_within_its_chord_sag() {
    // Half a turn of radius 10 through the bottom, in XZ and in YZ: the
    // column engine cuts each 3-D chord (at most 1 um inside the arc), so
    // each column lies above the lowest bottom over the true arc by at most
    // that sag times (1 + the flank's slope), and never below it by more
    // than the scan's step can hide.
    use camcraft_sim::cl::ArcPlane;
    for plane in [ArcPlane::Xz, ArcPlane::Yz] {
        let xz = plane == ArcPlane::Xz;
        let (from, to, ccw) = if xz { (p(-10.0, 0.0, 10.0), p(10.0, 0.0, 10.0), false) } else { (p(0.0, -10.0, 10.0), p(0.0, 10.0, 10.0), true) };
        let m = Move::new(camcraft_sim::cl::MoveKind::Feed, from, to, Some(100.0)).with_arc_in(Point2::new(0.0, 10.0), ccw, plane);
        for ball in [true, false] {
            let moves = [m];
            let (op, bottom, r): (SimOp, Box<dyn Fn(f64) -> f64>, f64) = if ball {
                (tapered_ball(&moves, 1.0, 10.0, 3.0), Box::new(|rho| ball_bottom(rho, 1.0, 10.0)), 3.0)
            } else {
                (flat_tip(&moves, 0.8, 15.0, 2.0), Box::new(|rho| flat_bottom(rho, 0.8, 15.0)), 2.0)
            };
            let sag = 1e-3 * (1.0 + 1.0 / (if ball { 10.0_f64 } else { 15.0 }).to_radians().tan());
            let (w, h) = if xz { (12.0, 3.2) } else { (3.2, 12.0) };
            let mut dex = Dexel::block(-w, -h, w, h, 40.0, 0.2).expect("block");
            simulate(&mut dex, &[op]).expect("cut");
            let n = 3000;
            let mut cut = 0;
            for iy in 0..dex.ny {
                for ix in 0..dex.nx {
                    let q = dex.center(ix, iy);
                    // along the arc's own axis, and across it
                    let (along, across) = if xz { (q.x, q.y) } else { (q.y, q.x) };
                    let at = |t: f64| {
                        let a = std::f64::consts::PI * t.clamp(0.0, 1.0);
                        let rho = (along + 10.0 * a.cos()).hypot(across);
                        (rho <= r).then(|| 10.0 - 10.0 * a.sin() + bottom(rho))
                    };
                    // coarse, then fine beside the coarse best
                    let (mut want, mut tb) = (f64::INFINITY, 0.0);
                    for i in 0..=n {
                        let t = f64::from(i) / f64::from(n);
                        if let Some(v) = at(t)
                            && v < want
                        {
                            (want, tb) = (v, t);
                        }
                    }
                    for i in 0..=400 {
                        let t = tb + (f64::from(i) / 200.0 - 1.0) / f64::from(n);
                        if let Some(v) = at(t)
                            && v < want
                        {
                            (want, tb) = (v, t);
                        }
                    }
                    let got = dex.top_at(ix + iy * dex.nx);
                    // A column the rim only grazes is left out: there a 1 um
                    // chord shift moves the reach window itself (the chord
                    // law of every column atom, on the side that cuts less).
                    let a = std::f64::consts::PI * tb.clamp(0.0, 1.0);
                    let grazed = (along + 10.0 * a.cos()).hypot(across) > r - 0.05;
                    if want < 40.0 && !grazed {
                        assert!(got <= want + sag && got >= want - 2e-3, "{plane:?} ball={ball} {q:?}: {got} vs {want}");
                        cut += 1;
                    }
                }
            }
            assert!(cut > 300, "{plane:?} ball={ball}: {cut} columns");
            // At the bottom of the arc the cross-section is the tool's own profile.
            let k = dex.col(if xz { Point2::new(0.1, 0.5) } else { Point2::new(0.5, 0.1) }).expect("in the block");
            let q = dex.center(k % dex.nx, k / dex.nx);
            let across = if xz { q.y } else { q.x };
            assert!((dex.top_at(k) - bottom(across.abs())).abs() < sag, "{plane:?} ball={ball}: {} vs {}", dex.top_at(k), bottom(across.abs()));
        }
    }
}

/// A small deterministic generator for the sweep below (64-bit LCG).
struct Lcg(u64);

impl Lcg {
    fn in_range(&mut self, a: f64, b: f64) -> f64 {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        a + (b - a) * ((self.0 >> 11) as f64 / (1u64 << 53) as f64)
    }
}

#[test]
fn helical_arcs_near_the_tip_edges_miss_no_minimum() {
    // The arc search splits a piece at the face edge and the tangent
    // circle (`dexel_arc`, `Atom::Tip`). Here, columns are put where the
    // tool passes those two radii: beside the arc (the tool's distance
    // sweeps from the face edge through the tangent circle and out to the
    // flank) and near the arc's centre with the arc radius at an edge
    // (the distance stays near that edge for the whole turn). Each helix
    // climbs or descends. A column may never stand above the lowest
    // bottom a dense scan of the true arc finds: that would be a missed
    // minimum, a gouge under-reported.
    let mut g = Lcg(3371);
    let mut n = 0;
    for case in 0..480 {
        let ball = case % 2 == 0;
        let half = if case % 3 == 0 { g.in_range(0.5, 3.0) } else { g.in_range(3.0, 40.0) };
        let (w, c) = if ball { (0.0, g.in_range(0.1, 2.0)) } else { (g.in_range(0.1, 2.0), 0.0) };
        let a = half.to_radians();
        let rt = w + c * a.cos();
        let edge = if ball || case % 4 < 2 { rt } else { w };
        let near_centre = case % 5 < 2;
        let (rad, rho) = if near_centre {
            let rho = edge * g.in_range(0.01, 0.3);
            (edge + rho * g.in_range(-1.2, 1.2), rho)
        } else {
            let rad = g.in_range(0.4, 4.0) * edge.max(0.2);
            (rad, (rad + edge * g.in_range(-1.05, 1.05)).abs())
        };
        let r = (rt.max(rad + rho) * g.in_range(1.01, 1.4)).max(rt + 0.05);
        let span = g.in_range(0.5, 6.2);
        let ccw = case % 7 < 4;
        let dz = g.in_range(-4.0, 4.0) * span.min(1.0) * edge;
        let (s, e) = (g.in_range(-3.1, 3.1), if ccw { 1.0 } else { -1.0 });
        let from = p(rad * s.cos(), rad * s.sin(), 10.0);
        let to = p(rad * (s + e * span).cos(), rad * (s + e * span).sin(), 10.0 + dz);
        let qa = s + e * span * g.in_range(-0.1, 1.1);
        let q = Point2::new(rho * qa.cos(), rho * qa.sin());
        let moves = [arc(from, to, Point2::new(0.0, 0.0), ccw)];
        let op = if ball { tapered_ball(&moves, c, half, r) } else { flat_tip(&moves, w, half, r) };
        let cell = 1e-3;
        let mut dex = Dexel::block(q.x - 0.5 * cell, q.y - 0.5 * cell, q.x + 0.5 * cell, q.y + 0.5 * cell, 100.0, cell).expect("block");
        simulate(&mut dex, &[op]).expect("cut");
        let bottom = |rho: f64| if ball { ball_bottom(rho, c, half) } else { flat_bottom(rho, w, half) };
        let at = dex.center(0, 0);
        if let Some(want) = arc_scan(at, &moves[0], &bottom, r) {
            let got = dex.top_at(0);
            assert!(got <= want + 1e-9, "case {case} ball={ball}: the column stands at {got}, the arc reaches {want}");
            assert!(got >= want - 2e-3, "case {case} ball={ball}: {got} below the scan {want}");
            n += 1;
        }
    }
    assert!(n > 300, "{n} columns reached");
}
