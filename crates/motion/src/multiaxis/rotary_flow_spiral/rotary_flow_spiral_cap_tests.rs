//! The rotary_flow_spiral module's chord-budget tests (#7272): each
//! revolution and each seam crossing walks against its own chord cap,
//! a wind under the old one-budget cap is station for station the
//! same, and the append keeps the order and the depth-cap flag. A
//! sibling of `rotary_flow_spiral_tests` (near its 400 lines), whose
//! fixtures it reads.

use super::super::rotary_flow_pass::{CHORD_CAP, boxes_of};
use super::super::rotary_flow_unwrap::basis;
use super::rotary_flow_spiral_ring_tests::NO_RINGS;
use super::rotary_flow_spiral_tests::{ax, cylinder, ring};
use super::*;

/// The track without its closing vertex: the band stands open by one
/// knot span, so each handover is a seam crossing.
fn open(mut t: Unwrapped) -> Unwrapped {
    let n = t.th.len() - 1;
    t.th.truncate(n);
    t.v.truncate(n);
    t.rho.truncate(n);
    t.u.truncate(n);
    t
}

/// The wind as it was walked before #7272: every revolution walks into
/// ONE record, so the chord cap read the whole wind. Closed bands only:
/// each handover stands inside the dust, so no seam crossing occurs.
#[allow(clippy::too_many_arguments)] // the spiral's own flat read
fn one_budget_wind(
    facets: &[Triangle],
    boxes: &[[f64; 6]],
    a: &Unwrapped,
    e: &Unwrapped,
    drop: &RadialDrop,
    revs: usize,
    mirror: bool,
) -> Result<PassOut, GenError> {
    let (ax, b) = (ax(), basis(&ax()).expect("the pin's basis"));
    let (spans, r, tol, cell) = (revs as f64, 1.0, 0.01, 1e-6);
    let mut knots: Vec<f64> = a.u.iter().chain(e.u.iter()).copied().collect();
    knots.sort_by(|x, y| x.total_cmp(y));
    knots.dedup_by(|x, y| (*x - *y).abs() < 1e-12);
    if (knots[knots.len() - 1] - 1.0).abs() > 1e-9 {
        knots.push(1.0);
    }
    if mirror {
        knots = knots.iter().rev().map(|x| 1.0 - x).collect();
    }
    let st = |m: usize, u: f64| station_at(&ax, &b, facets, boxes, a, e, drop, Leg::Rev(m), (m as f64 + u) / spans, u, mirror, r, tol);
    let mut out = own_budget();
    let mut last = st(0, 0.0)?;
    out.centers.push(last);
    for m in 0..revs {
        let at = |u: f64| st(m, u);
        let walk = Walk { at: &at, facets, boxes, r, tol, what: "the old wind", kind: "Rotary Flow" };
        for span in 0..knots.len() - 1 {
            let (u0, u1) = (knots[span], knots[span + 1]);
            let p0 = if span == 0 { last } else { at(u0)? };
            walk.flatten(u0, p0, u1, at(u1)?, 0, &mut out)?;
        }
        if m + 1 < revs {
            let start = st(m + 1, 0.0)?;
            let d = start - at(1.0)?;
            assert!(d.dot(d).sqrt() <= 4.0 * cell, "the reference wind is for closed bands only");
            last = start;
        }
    }
    Ok(out)
}

#[test]
fn the_chord_cap_guards_each_revolution_not_the_whole_wind() {
    // Rings of CHORD_CAP / 4 knots: each revolution walks each knot, so
    // five revolutions state more than CHORD_CAP stations in all, while
    // each revolution stays far under the cap - the budget of the pass
    // family, one pass per revolution. The rings are open by one knot
    // span, so each handover is a seam crossing: a crossing that walks
    // against the whole wind is refused after revolution 3.
    let b = basis(&ax()).unwrap();
    let facets = cylinder(48, 10.0, 2.0, 7.0);
    let boxes = boxes_of(&facets);
    let drop = RadialDrop::new(&facets, &ax(), 1.0).expect("the radial drop builds");
    let n = CHORD_CAP / 4;
    let (a, e) = (open(ring(n, 10.0, 2.0)), open(ring(n, 10.0, 7.0)));
    let out = spiral_band(&ax(), &b, &facets, &boxes, &a, &e, &drop, 0, 5, 5, 1e-6, 1.0, 0.01, false, NO_RINGS)
        .expect("a wind whose revolutions each fit the chord cap walks");
    assert!(
        out.centers.len() > CHORD_CAP,
        "the wind held {} stations",
        out.centers.len()
    );
    // One revolution past the cap on its own is still refused by name:
    // the cap still stops a runaway walk.
    let (a, e) = (ring(CHORD_CAP + 8, 10.0, 2.0), ring(CHORD_CAP + 8, 10.0, 7.0));
    let err = spiral_band(&ax(), &b, &facets, &boxes, &a, &e, &drop, 0, 1, 1, 1e-6, 1.0, 0.01, false, NO_RINGS)
        .err()
        .expect("one revolution past the cap is refused");
    let msg = format!("{err}");
    assert!(
        msg.contains(&format!("the spiral needs more than {CHORD_CAP} chord stations")),
        "{msg}"
    );
}

#[test]
fn a_wind_under_the_old_cap_is_station_for_station_the_same() {
    // Each revolution's own budget changes no station: the walk pushes
    // the same stations in the same order. Three closed winds under the
    // old one-budget cap - a small one, the same mirrored, and one of
    // about 13,000 stations near the cap - against the old walk.
    let b = basis(&ax()).unwrap();
    let facets = cylinder(48, 10.0, 2.0, 7.0);
    let boxes = boxes_of(&facets);
    let drop = RadialDrop::new(&facets, &ax(), 1.0).expect("the radial drop builds");
    for (n, mirror) in [(24, false), (24, true), (CHORD_CAP / 5, false)] {
        let (a, e) = (ring(n, 10.0, 2.0), ring(n, 10.0, 7.0));
        let new = spiral_band(&ax(), &b, &facets, &boxes, &a, &e, &drop, 0, 4, 4, 1e-6, 1.0, 0.01, mirror, NO_RINGS)
            .expect("the wind walks");
        let old = one_budget_wind(&facets, &boxes, &a, &e, &drop, 4, mirror)
            .expect("the wind is under the old cap");
        assert!(old.centers.len() < CHORD_CAP, "the fixture must fit the old cap");
        assert_eq!(new.centers.len(), old.centers.len(), "{n} knots, mirror {mirror}: the count moved");
        for (k, (p, q)) in new.centers.iter().zip(&old.centers).enumerate() {
            let same = [(p.x, q.x), (p.y, q.y), (p.z, q.z)].iter().all(|(s, t)| s.to_bits() == t.to_bits());
            assert!(same, "{n} knots, mirror {mirror}: station {k} moved: {p:?} against {q:?}");
        }
        assert_eq!(new.depth_capped, old.depth_capped);
    }
}

#[test]
fn a_walks_append_keeps_its_order_and_its_depth_cap_flag() {
    // A span accepted at the depth cap in one walk is said in the
    // band's notes: the append carries the flag, and a later clean walk
    // does not clear it.
    let p = |k: u32| Point3::new(f64::from(k), 0.0, 0.0);
    let mut out = own_budget();
    out.centers.push(p(0));
    let mut capped = own_budget();
    capped.centers.extend([p(1), p(2)]);
    capped.depth_capped = true;
    append_walk(&mut out, capped);
    let mut clean = own_budget();
    clean.centers.push(p(3));
    append_walk(&mut out, clean);
    let xs: Vec<f64> = out.centers.iter().map(|c| c.x).collect();
    assert_eq!(xs, [0.0, 1.0, 2.0, 3.0], "the walks append in their order");
    assert!(out.depth_capped, "the depth-cap flag of one walk is carried to the band");
}
