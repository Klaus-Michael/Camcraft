//! The #7388 edge rings' unit pins: which edges a band rings, and that
//! the rings only add a revolution at each end - the wind between them
//! is the bare wind, station for station.

use super::super::rotary_flow_pass::boxes_of;
use super::super::rotary_flow_unwrap::basis;
use super::rotary_flow_spiral_tests::{ax, cylinder, ring};
use super::*;

/// No ring on either edge: the bare wind the module's other pins read.
pub(super) const NO_RINGS: EdgeRings = EdgeRings { entry: false, exit: false };

#[test]
fn only_a_two_edge_band_rings_and_a_later_band_rings_its_exit_only() {
    assert_eq!(EdgeRings::of(false, 0), EdgeRings { entry: true, exit: true });
    assert_eq!(EdgeRings::of(false, 1), EdgeRings { entry: false, exit: true });
    assert_eq!(EdgeRings::of(true, 0), NO_RINGS);
    // The band note names the rings walked: its revolution count is the
    // wind's own, and each ring turns the part once more.
    assert_eq!(EdgeRings::of(false, 0).words(), ", closed by a ring on each edge");
    assert_eq!(EdgeRings::of(false, 1).words(), ", closed by a ring on its exit edge");
    assert_eq!(NO_RINGS.words(), "");
}

#[test]
fn the_rings_ride_each_guide_and_leave_the_wind_unchanged() {
    let b = basis(&ax()).expect("the pin's basis");
    let facets = cylinder(48, 10.0, 2.0, 10.0);
    let boxes = boxes_of(&facets);
    let drop = RadialDrop::new(&facets, &ax(), 1.0).expect("the radial drop builds");
    let (a, e) = (ring(24, 10.0, 2.0), ring(24, 10.0, 10.0));
    for mirror in [false, true] {
        let wind = |rings| {
            spiral_band(&ax(), &b, &facets, &boxes, &a, &e, &drop, 0, 4, 4, 1e-6, 1.0, 0.01, mirror, rings)
                .expect("the full band's spiral walks")
                .centers
        };
        let (bare, ringed) = (wind(NO_RINGS), wind(EdgeRings::of(false, 0)));
        // The bare wind past its entry station is one unbroken run of
        // the ringed one, bit for bit: the rings are the only stations
        // added. (The walk does not repeat a handover station, so the
        // entry station itself is the entry ring's own last one.)
        let tail = &bare[1..];
        let at = ringed
            .windows(tail.len())
            .position(|w| w == tail)
            .expect("the bare wind is not a run of the ringed one - the interior moved");
        let (entry, exit) = (&ringed[..at], &ringed[at + tail.len()..]);
        let d = entry[entry.len() - 1] - bare[0];
        assert!(d.dot(d).sqrt() < 1e-9, "the entry ring does not end on the wind's entry station");
        // Each ring stands on its own guide's station and turns a whole
        // revolution about the axis.
        for (what, ring, v) in [("entry", entry, 2.0), ("exit", exit, 10.0)] {
            assert!(ring.len() > 4, "the {what} ring holds {} stations", ring.len());
            for &p in ring {
                let (pv, _, _) = cyl_of(&ax(), &b, p);
                assert!((pv - v).abs() < 1e-6, "an {what} ring station stands at {pv}, not {v}");
            }
        }
        let turn = |p: &[Point3]| {
            p.windows(2)
                .map(|w| {
                    let d = (w[1].y.atan2(w[1].x) - w[0].y.atan2(w[0].x)).rem_euclid(TAU);
                    if d > std::f64::consts::PI { d - TAU } else { d }
                })
                .sum::<f64>()
        };
        // The entry ring ends where the wind starts; the exit ring
        // starts where the wind ends: each walks the whole turn.
        let entry_run = entry.to_vec();
        let mut exit_run = vec![*bare.last().expect("a wind")];
        exit_run.extend_from_slice(exit);
        for (what, run) in [("entry", entry_run), ("exit", exit_run)] {
            let w = turn(&run).abs();
            assert!((w - TAU).abs() < 1e-6, "the {what} ring turned {w} rad, not one revolution");
        }
    }
}

#[test]
fn a_ring_crosses_a_seam_gap_to_and_from_the_wind() {
    // The gapped pair of `a_seam_gap_crosses_the_short_way_without_a_wrap`:
    // each guide misses its closing arc, so the band stands open by
    // TAU/24 at R 10 (2.6 mm). The entry ring ends at place 1 and the wind
    // starts at place 0, the wind ends at place 1 and the exit ring starts
    // at place 0: each handover crosses the gap on the surface, the short
    // way forward. A direct join would chord the gap in one step.
    let b = basis(&ax()).expect("the pin's basis");
    let facets = cylinder(48, 10.0, 2.0, 6.0);
    let boxes = boxes_of(&facets);
    let drop = RadialDrop::new(&facets, &ax(), 1.0).expect("the radial drop builds");
    let open = |v: f64| {
        let mut g = ring(24, 10.0, v);
        for x in [&mut g.th, &mut g.v, &mut g.rho, &mut g.u] {
            x.truncate(24);
        }
        g
    };
    let (a, e) = (open(2.0), open(6.0));
    let (r, tol) = (1.0, 0.01);
    let c = spiral_band(&ax(), &b, &facets, &boxes, &a, &e, &drop, 0, 4, 4, 1e-6, r, tol, false, EdgeRings::of(false, 0))
        .expect("the gapped band's ringed spiral walks")
        .centers;
    let st = |leg, t, u| station_at(&ax(), &b, &facets, &boxes, &a, &e, &drop, leg, t, u, false, r, tol).expect("a station");
    // The first station at `p` from index `from` on: a join's far end is
    // read after its near end (the wind's start is also the entry ring's
    // own first station).
    let find = |p: Point3, from: usize, what: &str| {
        c.iter()
            .skip(from)
            .position(|q| {
                let d = *q - p;
                d.dot(d).sqrt() < 1e-9
            })
            .map(|k| k + from)
            .unwrap_or_else(|| panic!("{what} is not a station of the ringed spiral"))
    };
    let ring_end = find(st(Leg::Entry, 0.0, 1.0), 1, "the entry ring's end");
    let wind_end = find(st(Leg::Rev(3), 1.0, 1.0), ring_end, "the wind's end");
    let joins = [
        ("entry", ring_end, find(st(Leg::Rev(0), 0.0, 0.0), ring_end, "the wind's start")),
        ("exit", wind_end, find(st(Leg::Exit, 1.0, 0.0), wind_end, "the exit ring's start")),
    ];
    for (what, i, j) in joins {
        assert!(j > i + 1, "the {what} handover joins in {} step(s) - no crossing", j.saturating_sub(i));
        let mut dir = 0.0f64;
        for w in c[i..=j].windows(2) {
            let (_, t0, r0) = cyl_of(&ax(), &b, w[0]);
            let (_, t1, _) = cyl_of(&ax(), &b, w[1]);
            let rho = r0.expect("off the axis");
            let d = w[1] - w[0];
            let half = 0.5 * d.dot(d).sqrt();
            // The chord law: each step's sag off the centre circle stays
            // within the walk's tolerance.
            let sag = rho - (rho * rho - half * half).max(0.0).sqrt();
            assert!(sag <= tol + 1e-9, "a {what} crossing step sags {sag:.4} mm off the surface");
            let mut dt = (t1 - t0).rem_euclid(TAU);
            if dt > std::f64::consts::PI {
                dt -= TAU;
            }
            assert!(dt * dir >= 0.0, "the {what} crossing turned back");
            if dt.abs() > 1e-12 {
                dir = dt.signum();
            }
        }
    }
}
