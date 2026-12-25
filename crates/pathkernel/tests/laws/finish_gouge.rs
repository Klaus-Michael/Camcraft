//! #4895 step a6, law `finish_lap` (the lap area): no clearing cut leaves the lap area, at any leave
//! (`docs/decisions/4895-a6-leave-finish.md`, finding of the review of #7571). The test does not
//! depend on the leave or on the margin of the lower bound (0.0055): at a leave of at most 0.0055
//! that bound is 0 or below, and a cut that runs out of the lap must still be refused. A
//! plunge point is named only when a clearing cut is within the tool radius of it.

use super::boundary_field::{TOL, circle, p};
use super::finish_lap::{Clearing, LIFT, OUT_R, lap_region, run};
use camcraft_pathkernel::finish::{FINISH_UNCLEARED, FinishInput, LeadIn, LeadKind, LeadOut};
use camcraft_pathkernel::{KernelRegion, Loop, Point2, Region};
use std::f64::consts::{FRAC_PI_2, PI};

/// The leaves that the review of #7571 ran: 0.002, 0.005 and 0.0055 passed a cut through the wall.
const LEAVES: [f64; 7] = [0.002, 0.005, 0.0055, 0.006, 0.01, 0.2, 1.0];

fn at_leave(leave: f64, sweep: f64) -> FinishInput {
    FinishInput::new(leave, TOL, LeadIn::new(LeadKind::Arc, OUT_R, sweep).unwrap(), LeadOut::new(OUT_R, PI / 4.0, LIFT).unwrap(), 0.0).unwrap()
}

fn closed(c: &[Point2]) -> Vec<Point2> {
    c.iter().chain(c.first()).copied().collect()
}

/// Control 1 (lap R21, tool R4): the ring at R21 less the leave, its disc swept.
fn ring(leave: f64) -> Clearing {
    let c = circle(p(0.0, 0.0), 21.0 - leave);
    Clearing { cuts: vec![closed(&c)], swept: Region::new(vec![Loop::new(c).unwrap()]).unwrap(), places: vec![] }
}

fn c1() -> KernelRegion {
    lap_region(circle(p(0.0, 0.0), 25.0), vec![])
}

#[test]
fn finish_lap_a_cut_through_the_wall_is_refused_at_every_leave() {
    for leave in LEAVES {
        let input = at_leave(leave, PI / 4.0);
        // The clearing itself is right: the ring keeps the leave (a lead may still not fit at a tiny leave).
        if let Err(e) = run(&c1(), &ring(leave), &input) {
            assert_ne!(e.reason(), FINISH_UNCLEARED, "leave {leave}: the ring alone is uncleared: {}", e.text());
        }
        // One cut from the middle to 9 mm past the lap, and one that goes out and back.
        for cut in [vec![p(0.0, 0.0), p(30.0, 0.0)], vec![p(0.0, 0.0), p(30.0, 0.0), p(0.0, 1.0)]] {
            let mut c = ring(leave);
            c.cuts.push(cut);
            let e = run(&c1(), &c, &input).unwrap_err();
            assert_eq!(e.reason(), FINISH_UNCLEARED, "leave {leave}: {}", e.text());
            assert_eq!(e.reading(), Some(0.0), "leave {leave}: the cut is in the wall");
            assert!(e.bound().is_some_and(|b| b >= 0.0), "leave {leave}: no negative bound: {:?}", e.bound());
        }
    }
}

#[test]
fn finish_lap_a_cut_between_two_points_in_the_area_may_not_cross_an_island() {
    // Control 4 form: lap R21 outside, an island R10 (its lap R14); a cut from -18 to 18 on the X axis
    // starts and ends in the lap area and crosses the island.
    let lap = lap_region(circle(p(0.0, 0.0), 25.0), vec![circle(p(0.0, 0.0), 10.0)]);
    for leave in LEAVES {
        let (out, isl) = (circle(p(0.0, 0.0), 21.0 - leave), circle(p(0.0, 0.0), 14.0 + leave));
        let mut hole = isl.clone();
        hole.reverse();
        let swept = Region::new(vec![Loop::new(out.clone()).unwrap(), Loop::new(hole).unwrap()]).unwrap();
        let cuts = vec![closed(&out), closed(&isl), vec![p(-18.0, 0.0), p(18.0, 0.0)]];
        let c = Clearing { cuts, swept, places: vec![] };
        let e = run(&lap, &c, &at_leave(leave, PI / 4.0)).unwrap_err();
        assert_eq!((e.reason(), e.reading()), (FINISH_UNCLEARED, Some(0.0)), "leave {leave}: {}", e.text());
    }
}

#[test]
fn finish_lap_a_plunge_point_is_named_only_within_the_tool_radius_of_a_cut() {
    // One ring cut at R20.8 with its full disc swept: a lead in of 90 deg starts 4.04 mm from the only cut.
    let v = run(&c1(), &ring(0.2), &at_leave(0.2, FRAC_PI_2)).unwrap();
    let lap = &v.out().unwrap().laps[0];
    assert_eq!(lap.plunge(), None, "the plunge {:?} is in stock that no cut touched", lap.plunge());
    // A lead in of 45 deg starts 1.3 mm from the cut, in the swept disc: it is named.
    let v = run(&c1(), &ring(0.2), &at_leave(0.2, PI / 4.0)).unwrap();
    assert!(v.out().unwrap().laps[0].plunge().is_some());
}
