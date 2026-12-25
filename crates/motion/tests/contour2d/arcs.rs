//! Arc moves end to end: the fitter recovers circles from fine
//! tessellation and leaves coarse polygons alone, leads post as single
//! arc moves, chords stay inside the sagitta law's word, and paths with
//! arcs still chain and stay finite.
//!
//! Gate map (M4.4): covers motion::machining2d (contour, fit_arcs, fit_arcs_sided).

use camcraft_motion::cl::{Move, MoveKind};
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::geometry::Point3;
use camcraft_motion::machining2d::{ContourParams, Lead, Seg, Side, contour, fit_arcs, fit_arcs_sided};

fn p2(x: f64, y: f64) -> Point2 {
    Point2::new(x, y)
}

fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Region {
    Region::new(vec![Loop::new(vec![
        p2(x0, y0),
        p2(x1, y0),
        p2(x1, y1),
        p2(x0, y1),
    ])
    .unwrap()])
    .unwrap()
}

/// A ccw circle closed by repeating its first point - the shape a rim
/// walk carries, which is what the fitter sees.
fn ring(c: Point2, r: f64, n: usize) -> Vec<Point2> {
    (0..=n)
        .map(|k| {
            let t = std::f64::consts::TAU * k as f64 / n as f64;
            p2(c.x + r * t.cos(), c.y + r * t.sin())
        })
        .collect()
}

fn contour_params(lead: Lead) -> ContourParams {
    ContourParams {
        tool_diameter: 6.0,
        stock_to_leave: 0.0,
        clearance_z: 5.0,
        retract_z: 2.0,
        top_z: 0.0,
        bottom_z: -2.0,
        stepdown: 2.0,
        feed: 500.0,
        plunge_feed: 100.0,
        climb: true,
        side: Side::Auto,
        lead,
        tolerance: 0.01,
        tab_count: 0,
        tab_width: 0.0,
        tab_height: 0.0,
        entry: camcraft_motion::machining3d::Entry3D::Plunge,
        helix_radius: 1.0,
        blend_turns: false, blend_radius: None,
        links: camcraft_motion::links::Links::PLANAR,
        picks: Default::default(),
        stock_footprint: None,
        stock_solid: None,
    }
}

#[test]
fn fitted_arcs_recover_a_bore_rim() {
    // A 128-gon on a 12 mm radius sits within 0.002 mm of its circle:
    // the polygonal rim is a tessellation artifact, and the fitter must
    // answer with arcs and nothing else.
    let segs = fit_arcs(&ring(p2(0.0, 0.0), 12.0, 128), 0.01);
    let arcs = segs.iter().filter(|s| matches!(s, Seg::Arc { .. })).count();
    let stray = segs
        .iter()
        .filter(|s| matches!(s, Seg::Line(v) if v.len() > 1))
        .count();
    assert!((1..=4).contains(&arcs), "a fine closed rim is a couple of arcs, got {segs:?}");
    assert_eq!(stray, 0, "no multi-point Line runs survive a fitted ring");

    // A 16-gon on the same radius: 0.23 mm off its circle at tolerance
    // 0.01 - the fitter invents geometry that is not there never.
    let coarse = fit_arcs(&ring(p2(0.0, 0.0), 12.0, 16), 0.01);
    assert!(
        coarse.iter().all(|s| matches!(s, Seg::Line(_))),
        "a coarse polygon stays the honest chord walk it always was: {coarse:?}"
    );
}

#[test]
fn arc_lead_emits_one_arc_move() {
    // The square's offset path is straight runs plus the round-join
    // corners - and the corners ARE circles, tessellated: the fitter
    // recovers them (one arc per corner per level) and invents nothing
    // for the straights. So the only arcs Lead::Arc adds beyond that
    // baseline are the leads themselves, one move each.
    let r = rect(0.0, 0.0, 40.0, 20.0);
    let plain = contour(&r, &contour_params(Lead::None)).unwrap();
    // #7026: the seam sits inside one corner round, which posts as two
    // arcs on its circle (one each side of the seam), never as a chord.
    assert_eq!(
        plain.arc_count(),
        5,
        "four r = 3 corner rounds, one level (-2; #2004: no air level at Top Z 0), the seam's round in two - recovered, not invented"
    );
    let led = contour(&r, &contour_params(Lead::Arc { radius: 3.0 })).unwrap();
    assert!(led.arc_count() >= 2, "each pass lands and leaves on an arc");
    for m in led.moves.iter().filter(|m| m.arc.is_some()) {
        assert_eq!(m.kind, MoveKind::Feed, "an arc is always feed motion");
        // The helical law (M2.1) belongs to the roughing entries; the
        // 2.5-D generators' arcs - leads, rings, corners - stay planar.
        assert_eq!(m.from.z, m.to.z, "a 2.5-D generator's arc is planar");
        let c = m.arc.unwrap();
        let ra = ((m.from.x - c.center.x).powi(2) + (m.from.y - c.center.y).powi(2)).sqrt();
        let rb = ((m.to.x - c.center.x).powi(2) + (m.to.y - c.center.y).powi(2)).sqrt();
        // The center stands on the 1 um lattice (cl.rs::ArcMove), the
        // endpoints are exact, so "on one circle" holds to the lattice
        // chord-ratio, not to bit equality: <= 1e-6 mm apart at worst.
        assert!((ra - rb).abs() <= 1e-5, "arc endpoints must share their circle: {ra} vs {rb}");
    }
}

#[test]
fn tangential_leads_post_as_half_sweeps() {
    // Same baseline as the arc lead test: 5 recovered corner arcs for
    // the one level (#2004: no air level at Top Z 0; #7026: the seam's
    // round in two). A tangential lead adds exactly one posted arc
    // move per entry and exit - and each of those is a half circle,
    // endpoints antipodal about the center (which no corner round
    // ever is), so the sweep law is counted, not assumed.
    let r = rect(0.0, 0.0, 40.0, 20.0);
    let led = contour(&r, &contour_params(Lead::Tangential { radius: 3.0 })).unwrap();
    assert_eq!(led.arc_count(), 5 + 2, "two lead joins, one level");
    let halves = led.moves.iter().filter(|m| {
        m.arc.is_some_and(|c| {
            (m.from.x + m.to.x - 2.0 * c.center.x).abs() < 1e-6
                && (m.from.y + m.to.y - 2.0 * c.center.y).abs() < 1e-6
        })
    }).count();
    // The lead-ins are the half circles; this rim's seam sits on a
    // corner round, where the walk's end and start tangents differ, so
    // each lead-out is re-solved to close on its lead-in's plunge point
    // (the seam law - two half arcs tangent to two tangents otherwise
    // cross out in the air): tangent at the wall, ending where the
    // level entered, a hair off a half sweep.
    assert_eq!(halves, 1, "the lead-in is the only antipodal arc");
    let plunges: Vec<_> = led.moves.iter().filter(|m| m.kind == MoveKind::Plunge).map(|m| (m.to.x, m.to.y)).collect();
    let closing = led
        .moves
        .iter()
        .filter(|m| m.arc.is_some() && plunges.iter().any(|&(x, y)| m.to.x == x && m.to.y == y))
        .count();
    assert_eq!(closing, 1, "the lead-out ends on the plunge point it entered at");
    assert!(led.is_chained() && led.all_finite());
}

#[test]
fn arc_moves_chain_end_to_end() {
    // Plate with a round bore, arcs from both leads and the fitted rim:
    // the chain invariant is exact, not approximate - every arc's `to`
    // is the next move's `from`, vertex for vertex.
    let mut loops = rect(0.0, 0.0, 40.0, 20.0).loops().to_vec();
    let pts: Vec<Point2> = ring(p2(20.0, 10.0), 6.0, 128)[..128].to_vec();
    loops.push(Loop::new(pts).unwrap());
    let region = Region::new(loops).unwrap();
    let t = contour(&region, &contour_params(Lead::Arc { radius: 3.0 })).unwrap();
    assert!(t.has_arcs());
    assert!(t.is_chained(), "move.to must equal the next move.from exactly");
    assert!(t.all_finite());
}

#[test]
fn arc_chords_stay_inside_gouge_tolerance() {
    // The sagitta law is a promise, so measure it being kept: a quarter
    // of r = 25 flattened at 0.01 - chord midpoints fall at most that
    // far inside the circle, endpoints are exact, and the chords chain.
    let m = Move::new(MoveKind::Feed, Point3::new(0.0, 25.0, -1.0), Point3::new(25.0, 0.0, -1.0), Some(500.0))
        .with_arc(p2(0.0, 0.0), false);
    let cs = m.chords(0.01);
    assert!(cs.len() >= 4, "a quarter arc at this tolerance fans into many chords");
    assert_eq!(cs.first().unwrap().0, p2(0.0, 25.0));
    assert_eq!(cs.last().unwrap().1, p2(25.0, 0.0));
    assert!(cs.windows(2).all(|w| w[0].1 == w[1].0), "chords chain");
    for (a, b) in &cs {
        for p in [a, b] {
            let r = (p.x * p.x + p.y * p.y).sqrt();
            assert!((r - 25.0).abs() <= 1e-9, "endpoints ride the circle: {r}");
        }
        let (mx, my) = ((a.x + b.x) * 0.5, (a.y + b.y) * 0.5);
        let rad = (mx * mx + my * my).sqrt();
        assert!(25.0 - rad <= 0.01 + 1e-9, "sagitta past tolerance: {}", 25.0 - rad);
    }
    // Degenerate asks stay honest: a zero or NAN tolerance falls back to
    // the law's default, never a hang, never an empty result.
    assert_eq!(m.chords(0.0).len(), cs.len(), "tol 0 uses the default, not infinity");
    assert_eq!(m.chords(f64::NAN).len(), cs.len(), "NAN tol likewise");
}

/// Every vertex an arc of `segs` replaced, from `pts` (the fitter's
/// input, whose first point is where the walk starts), paired with the
/// arc's centre and its radius at the arc's end.
fn arc_vertices(pts: &[Point2], segs: &[Seg]) -> Vec<(Point2, Point2, f64)> {
    let mut out = Vec::new();
    let mut at = 0usize;
    for s in segs {
        match s {
            Seg::Line(qs) => at += qs.len(),
            Seg::Arc { center, to, .. } => {
                let end = (at + 1..pts.len()).find(|&k| pts[k] == *to).expect("an arc ends on an input vertex");
                let r = ((to.x - center.x).powi(2) + (to.y - center.y).powi(2)).sqrt();
                for p in &pts[at..=end] {
                    out.push((*p, *center, r));
                }
                at = end;
            }
        }
    }
    out
}

#[test]
fn a_fitted_arc_keeps_every_vertex_within_half_the_tolerance() {
    // #689: a vertex off the fitted circle is a point the plan verified
    // that the arc passes beside - toward the part as often as away -
    // and the gouge verdict forgives exactly `tol` against a mesh whose
    // chords already spend part of it. A rim whose odd vertices stand
    // 0.008 mm out (inside the old full budget, past the half share)
    // must never come back as an arc that strays 0.008 from them.
    let tol = 0.01;
    let mut pts = ring(p2(0.0, 0.0), 35.0, 400);
    for (k, p) in pts.iter_mut().enumerate() {
        if k % 2 == 1 {
            let r = (p.x * p.x + p.y * p.y).sqrt();
            *p = p2(p.x * (r + 0.008) / r, p.y * (r + 0.008) / r);
        }
    }
    let segs = fit_arcs(&pts, tol);
    for (p, c, r) in arc_vertices(&pts, &segs) {
        let d = (((p.x - c.x).powi(2) + (p.y - c.y).powi(2)).sqrt() - r).abs();
        assert!(d <= tol * 0.5 + 1e-6, "vertex ({}, {}) stands {d} mm off its arc", p.x, p.y);
    }
    // An honest rim still fits whole: the share costs true circles nothing.
    let clean = fit_arcs(&ring(p2(0.0, 0.0), 35.0, 400), tol);
    assert!(clean.iter().all(|s| matches!(s, Seg::Arc { .. })), "a true circle is arcs only: {clean:?}");
}

#[test]
fn a_closed_rim_fits_whole_in_either_direction() {
    // #689: a closing ring's turning direction came from an anchor
    // triple that read a regular rim backwards, so the fit failed its
    // first step and the ring's last chord walked as a line - which the
    // Ø25 hole's lead-out on Milling-test.step then crossed. Both
    // windings now close on arcs alone, the last one ending on the seam.
    for ccw in [true, false] {
        let mut pts = ring(p2(3.0, -2.0), 7.5, 113);
        if !ccw {
            pts.reverse();
        }
        let segs = fit_arcs(&pts, 0.01);
        assert!(
            segs.iter().all(|s| matches!(s, Seg::Arc { ccw: c, .. } if *c == ccw)),
            "a closed rim is arcs only, turning its own way (ccw {ccw}): {segs:?}"
        );
        assert!(matches!(segs.last(), Some(Seg::Arc { to, .. }) if Some(to) == pts.last()), "the last arc closes on the seam");
    }
}

/// The worst amount any vertex of a fitted run stands on the part side
/// of its arc (#1579): `part_in` when the part is on the centre's side.
fn worst_part_side(pts: &[Point2], segs: &[Seg], part_in: bool) -> f64 {
    let mut worst = f64::NEG_INFINITY;
    let mut i = 0usize;
    for seg in segs {
        match seg {
            Seg::Line(qs) => i += qs.len(),
            Seg::Arc { center, to, .. } => {
                let j = (i + 1..pts.len()).find(|&j| pts[j] == *to).expect("arc ends on a vertex");
                let r = (pts[i].x - center.x).hypot(pts[i].y - center.y);
                for p in &pts[i..=j] {
                    let s = (p.x - center.x).hypot(p.y - center.y) - r;
                    worst = worst.max(if part_in { s } else { -s });
                }
                i = j;
            }
        }
    }
    worst
}

#[test]
fn a_sided_fit_never_passes_a_vertex_on_the_part_side() {
    // #1579: a boss wall tessellated with a radial wobble of 0.04 mm (the
    // offset of a faceted cylinder rides that much in and out). At tol
    // 0.1 the two-sided fit may pass a vertex up to 0.05 on the part's
    // side - the verifier's 0.01 allowance convicts that as a gouge. The
    // sided fit keeps every vertex on the air side, in both directions.
    let wobble: Vec<Point2> = ring(p2(0.0, 0.0), 17.0, 96)
        .iter()
        .enumerate()
        .map(|(k, p)| if k % 2 == 1 { p2(p.x * (1.0 - 0.04 / 17.0), p.y * (1.0 - 0.04 / 17.0)) } else { *p })
        .collect();
    let mut cw = wobble.clone();
    cw.reverse();
    // Around a boss the part is on the centre's side either way: the
    // climb walk (cw) has the air on its left, the conventional one (ccw)
    // on its right.
    for (walk, air_left) in [(&cw, true), (&wobble, false)] {
        let two = fit_arcs(walk, 0.1);
        assert!(worst_part_side(walk, &two, true) > 0.01, "the two-sided fit shows the defect");
        let one = fit_arcs_sided(walk, 0.1, Some(air_left));
        assert!(one.iter().any(|s| matches!(s, Seg::Arc { .. })), "air_left={air_left}: still fits arcs");
        let w = worst_part_side(walk, &one, true);
        eprintln!("air_left={air_left}: worst part-side excursion {w} mm (two-sided {})", worst_part_side(walk, &two, true));
        // The fit forgives 1e-3 mm (`ARC_SIDE_SLACK`), ten times under the
        // verifier's 0.01 gouge allowance.
        assert!(w <= 1e-3 + 1e-9, "air_left={air_left}: a vertex stands {w} mm on the part side");
    }
}

/// Build an open circular arc of `n` chords from `a0` to `a1` (rad), optionally
/// injecting `extra` right after index `insert_at`.
fn arc_walk(c: Point2, r: f64, a0: f64, a1: f64, n: usize, insert_at: Option<(usize, &[Point2])>) -> Vec<Point2> {
    let mut pts = Vec::with_capacity(n + 4);
    for k in 0..=n {
        let t = a0 + (a1 - a0) * (k as f64 / n as f64);
        pts.push(p2(c.x + r * t.cos(), c.y + r * t.sin()));
        if let Some((idx, extra)) = insert_at && k == idx {
            pts.extend_from_slice(extra);
        }
    }
    pts
}

#[test]
fn sub_lattice_micro_backstep_does_not_split_a_fitted_arc() {
    // #5309: Clipper2 1 nm quantization produced a 1 nm backward tangent step
    // (-43.442831, 100.264762) -> (-43.442830, 100.264762) on fig8's waist arc
    // on macOS arm64; `rem_euclid(2*PI)` wrapped -1.4e-8 rad to ~2*PI and split
    // the arc into [Arc, 0-length Feed, Arc].
    let c = p2(-20.875_355, 108.400_522);
    let r = 24.0;
    let a0 = (88.214 - c.y).atan2(-33.843 - c.x);
    let a1 = (105.985 - c.y).atan2(-44.746 - c.x);
    let base = arc_walk(c, r, a0, a1, 96, None);
    let jog = p2(base[64].x + 1e-6, base[64].y);
    let with_jog = arc_walk(c, r, a0, a1, 96, Some((64, &[jog])));
    let segs_base = fit_arcs(&base, 0.01);
    assert_eq!(segs_base.len(), 1, "clean waist walk is one arc: {segs_base:?}");
    assert_eq!(fit_arcs(&with_jog, 0.01), segs_base, "1 nm backward jog must keep one arc");

    // Sided fit, CCW/CW, and crossing the atan2 +/-PI branch cut stay whole.
    for ccw in [true, false] {
        let (s0, s1) = if ccw { (2.4, 3.8) } else { (3.8, 2.4) };
        let clean = arc_walk(p2(5.0, -3.0), 20.0, s0, s1, 80, None);
        let p = clean[42];
        let (rx, ry) = (p.x - 5.0, p.y + 3.0);
        let m = rx.hypot(ry);
        let (tx, ty) = if ccw { (-ry / m, rx / m) } else { (ry / m, -rx / m) };
        let back = p2(p.x - 2e-6 * tx, p.y - 2e-6 * ty);
        let jogged = arc_walk(p2(5.0, -3.0), 20.0, s0, s1, 80, Some((42, &[back])));
        assert_eq!(fit_arcs(&jogged, 0.01), fit_arcs(&clean, 0.01), "ccw={ccw} across +/-PI");
        assert_eq!(fit_arcs_sided(&jogged, 0.01, Some(true)), fit_arcs_sided(&clean, 0.01, Some(true)), "sided ccw={ccw}");
    }
}

#[test]
fn real_backtrack_or_ratchet_past_micro_budget_still_breaks_arc_fit() {
    // #5309 safety pin: real reversals, cumulative ratchets past 5 nm, and
    // backsteps past `tol * 1e-2` must still break the arc fit.
    let (c, r) = (p2(0.0, 0.0), 20.0);
    let clean = arc_walk(c, r, 0.2, 1.4, 60, None);
    let ang = clean[30].y.atan2(clean[30].x);
    let at_delta = |ds: f64| p2(r * (ang - ds / r).cos(), r * (ang - ds / r).sin());
    let big_back = arc_walk(c, r, 0.2, 1.4, 60, Some((30, &[at_delta(1e-4)])));
    assert!(fit_arcs(&big_back, 0.01).len() > 1, "100 nm backtrack must break the arc");
    let ratchet: Vec<Point2> = (1..=8).map(|k| at_delta(k as f64 * 1e-6)).collect();
    let ratcheted = arc_walk(c, r, 0.2, 1.4, 60, Some((30, &ratchet)));
    assert!(fit_arcs(&ratcheted, 0.01).len() > 1, "cumulative 8 nm retreat must break the arc");
    let tiny_clean = arc_walk(c, 1.0, 0.2, 1.4, 120, None);
    let tang = tiny_clean[60].y.atan2(tiny_clean[60].x) - 2e-6;
    let tiny_back = arc_walk(c, 1.0, 0.2, 1.4, 120, Some((60, &[p2(tang.cos(), tang.sin())])));
    assert_eq!(fit_arcs(&tiny_clean, 1e-4).len(), 1);
    assert!(fit_arcs(&tiny_back, 1e-4).len() > 1, "2 nm backstep must fail at tol=1e-4");
}
