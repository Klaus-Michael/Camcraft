//! Kernel pins of a level held as one curve (#8033): the held chords stay
//! on the floor cylinder where the finishing curve's own chords are long,
//! the retrace test calls air only what the level above wrote bit for
//! bit, no fitted arc spans the place where the hold starts or ends, and
//! the count of what is ridden.

use std::cell::Cell;

use super::super::axis::Axis;
use super::super::rotary_flow_helix::fit;
use super::super::rotary_flow_unwrap::{basis, Basis};
use super::super::rotary_ladder::AirSpec;
use super::super::tilt::AxisControl;
use super::*;

const R: f64 = 2.0;
const TOL: f64 = 0.01;

fn ax() -> Axis {
    Axis { origin: Point3::ZERO, dir: Point3::new(0.0, 0.0, 1.0) }
}

/// Runs `f` on the air of a level held outside `floor`, below a level
/// held outside `above`, in a stock no move clears.
fn with<T>(floor: Option<f64>, above: Option<f64>, f: impl FnOnce(&Air<'_>, &Cell<usize>) -> T) -> T {
    let (ax, skipped) = (ax(), Cell::new(0));
    let b: Basis = basis(&ax).expect("a frame");
    let quiet = AxisControl { lead_deg: 0.0, lag_deg: 0.0, max_tilt_deg: None };
    f(&Air::new(&ax, &b, AirSpec::cylinder(f64::INFINITY, R, floor, above, &skipped), &quiet), &skipped)
}

/// Ball centres round a hexagon of corner radius 12 (flats 10.39 off the
/// axis), rising 1 mm a turn, `per` chords a side.
fn hex(per: usize) -> Vec<Point3> {
    let at = |k: usize| std::f64::consts::TAU * (k % 6) as f64 / 6.0;
    let mut out = Vec::new();
    for k in 0..12 {
        let (a, b) = (at(k), at(k + 1));
        for i in 0..per {
            let t = i as f64 / per as f64;
            let z = (k as f64 + t) / 6.0;
            out.push(Point3::new(12.0 * (a.cos() * (1.0 - t) + b.cos() * t), 12.0 * (a.sin() * (1.0 - t) + b.sin() * t), z));
        }
    }
    out
}

fn bits(a: Point3, b: Point3) -> [u64; 6] {
    [a.x, a.y, a.z, b.x, b.y, b.z].map(f64::to_bits)
}

#[test]
fn a_long_chord_is_held_in_its_middle_too() {
    // One chord a side: both ends stand on the corners, outside the floor,
    // and only the middle passes under it.
    let raw = hex(1);
    let floor = 9.0;
    with(Some(floor), None, |a, _| {
        assert_eq!(a.hold(&raw).len(), raw.len(), "the stations' own hold moves none of them");
        let held = a.hold_wind(&raw, TOL).expect("held");
        for w in held.windows(2) {
            let d = chord_to_axis(&ax(), w[0], w[1]);
            assert!(d >= floor + R - TOL, "a held chord passes {:.4} under the floor", floor + R - d);
        }
        // The finishing curve's stations are all still on it.
        assert!(raw.iter().all(|p| held.iter().any(|q| bits(*p, *p) == bits(*q, *q))));
    });
    with(None, None, |a, _| assert_eq!(a.hold_wind(&raw, TOL).expect("held").len(), raw.len(), "no floor, no change"));
}

#[test]
fn a_retraced_chord_is_the_level_above_s_own_bit_for_bit() {
    let floors = [Some(9.6), Some(9.2), Some(8.8), Some(8.45), None];
    for per in [1, 2, 7, 40] {
        let raw = hex(per);
        for w in floors.windows(2) {
            let above = with(w[0], None, |a, _| a.hold_wind(&raw, TOL).expect("held"));
            let own: std::collections::HashSet<_> = above.windows(2).map(|c| bits(c[0], c[1])).collect();
            with(w[1], w[0], |a, _| {
                let held = a.hold_wind(&raw, TOL).expect("held");
                let air: Vec<_> = held.windows(2).filter(|c| a.is_wind_air(c[0], c[1], TOL)).collect();
                for c in &air {
                    assert!(own.contains(&bits(c[0], c[1])), "{per} a side, {w:?}: a chord called cut above is not the level above's");
                }
                assert!(per < 40 || !air.is_empty(), "{per} a side, {w:?}: the corners are cut above");
            });
        }
    }
}

#[test]
fn no_fitted_arc_spans_the_start_or_the_end_of_the_hold() {
    let (raw, floor) = (hex(40), 9.0);
    let held = with(Some(floor), None, |a, _| a.hold_wind(&raw, TOL).expect("held"));
    let rho = |p: Point3| p.x.hypot(p.y);
    let (mut from, mut arcs) = (0, 0);
    for step in fit(&ax(), &held, TOL, R) {
        if step.arc.is_some() {
            arcs += 1;
            for p in &held[from..=step.to] {
                assert!((rho(*p) - rho(held[from])).abs() <= 0.25 * TOL + 1e-12, "an arc spans stations of two radii");
            }
            assert!(rho(held[from]) >= floor + R - TOL, "an arc rides under the floor");
        }
        from = step.to;
    }
    assert!(arcs > 10, "the floor cylinder is one radius: {arcs} arcs");
}

#[test]
fn the_ends_are_left_off_and_the_middle_is_ridden() {
    // The level above, held outside 9.3, cut the corners.
    let raw = hex(12);
    with(Some(9.0), Some(9.3), |a, skipped| {
        let held = a.hold_wind(&raw, TOL).expect("held");
        let (kept, ride) = a.trim(&held, TOL).expect("it cuts");
        let air = |w: &[Point3]| a.is_wind_air(w[0], w[1], TOL);
        assert!(!air(&kept[..2]) && !air(&kept[kept.len() - 2..]), "it starts and ends in the cut");
        assert_eq!(skipped.get(), held.len() - kept.len());
        assert!(skipped.get() > 0, "it starts on a corner the level above cut");
        assert_eq!((ride.all.0, ride.air.0), (kept.len() - 1, kept.windows(2).filter(|w| air(w)).count()));
        assert!(ride.air.0 > 0 && ride.air.1 < ride.all.1);
        assert!(a.ride_note(&ride).is_some_and(|n| n.contains("outside 9.000 mm") && n.contains("no stock is left")));
        assert_eq!(a.ride_note(&Ride { air: (0, 0.0), ..ride }), None);
    });
}

#[test]
fn a_curve_across_the_axis_is_refused_by_name() {
    let raw = [Point3::new(12.0, 0.0, 0.0), Point3::new(-12.0, 0.0, 0.0)];
    let e = with(Some(9.0), None, |a, _| a.hold_wind(&raw, TOL)).unwrap_err();
    assert!(e.to_string().contains("crosses the rotation axis"), "{e}");
}

/// Ball centres at azimuth 0, from radius `r0` to `r1` in `n` chords,
/// rising `dz` along the axis on each.
fn run(r0: f64, r1: f64, n: usize, dz: f64) -> Vec<Point3> {
    (0..=n).map(|i| Point3::new(r0 + (r1 - r0) * i as f64 / n as f64, 0.0, dz * i as f64)).collect()
}

#[test]
fn a_dive_is_counted_only_where_it_goes_under_the_hold_above() {
    // The level above held centres outside 9 + r = 11.
    with(Some(8.0), Some(9.0), |a, _| {
        assert_eq!(a.dives(&run(12.0, 8.0, 8, 0.0), TOL), 1, "a radial run from 12 to 8 goes under 11");
        assert_eq!(a.dives(&run(14.0, 11.5, 8, 0.0), TOL), 0, "a radial run that stays outside 11 meets no new stock");
        // 0.4 mm in and 0.3 mm along each chord: 80 % radial.
        assert_eq!(a.dives(&run(13.0, 9.0, 10, 0.3), TOL), 1, "a sloped wall dives too");
        assert_eq!(a.dives(&run(13.0, 9.0, 10, 1.0), TOL), 0, "a run more along the axis than in is no dive");
        let ring: Vec<Point3> = (0..=48).map(|i| Point3::new(9.0 * (0.1 * i as f64).cos(), 9.0 * (0.1 * i as f64).sin(), 0.0)).collect();
        assert_eq!(a.dives(&ring, TOL), 0, "a ring under the hold does not dive");
        let two = [run(12.0, 8.0, 4, 0.0), run(8.0, 12.0, 4, 0.0)].concat();
        assert!(a.dive_note(a.dives(&two, TOL)).is_some_and(|n| n.contains("at 1 place(s)") && n.contains(DIVE_WORDS)), "in and out is one place");
    });
    with(Some(8.0), None, |a, _| assert_eq!(a.dives(&run(12.0, 8.0, 8, 0.0), TOL), 0, "the first level has no level above"));
}

#[test]
fn a_dive_under_a_lead_is_counted_too() {
    let (ax, skipped) = (ax(), Cell::new(0));
    let b: Basis = basis(&ax).expect("a frame");
    let lead = AxisControl { lead_deg: 3.0, lag_deg: 0.0, max_tilt_deg: None };
    let a = Air::new(&ax, &b, AirSpec::cylinder(f64::INFINITY, R, Some(8.0), Some(9.0), &skipped), &lead);
    assert!(a.above_need().is_none(), "a lead reads no retrace");
    assert_eq!(a.dives(&run(12.0, 8.0, 8, 0.0), TOL), 1);
}

#[test]
fn a_repeated_station_under_the_hold_is_no_second_place() {
    // The spiral lap repeats a station where two seams meet. In to radius
    // 8, across the groove floor to a station that stands twice: one dive,
    // and the zero chord at the bottom is not a run of its own.
    let floor = [Point3::new(8.0, 0.0, 0.0), Point3::new(0.0, 8.0, 0.0), Point3::new(0.0, 8.0, 0.0)];
    let raw = [run(12.0, 8.0, 4, 0.0), floor.to_vec()].concat();
    with(Some(8.0), Some(9.0), |a, _| assert_eq!(a.dives(&raw, TOL), 1, "a zero chord neither ends nor starts a run"));
}
