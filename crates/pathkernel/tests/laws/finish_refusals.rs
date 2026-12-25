//! #4895 step a6, law `finish_lap` (the refusals): each refusal of the finish stage
//! (`docs/design/path-kernel-k0-rev3.md` 4.5 and 8.1, `docs/decisions/4895-leave-bound.md`,
//! `docs/decisions/4895-a6-leave-finish.md`) is forced by name, with its place and, for a reading,
//! the reading and the bound. The leave bounds are sharp: the rest on the lap is at most the leave
//! plus 0.005 (0.205), each clearing cut keeps at least the leave minus 0.0055 (0.1945: 0.0005 and
//! the arc flattening 0.005 of the region, number 1 of the decision, recommended), and in a
//! convex corner place the rest is at most the corner rest bound plus 0.005. A rest between two
//! reads is found (the reads of a long edge are not only at its ends). No refusal text holds a
//! number that is not finite.

use super::boundary_field::{STEP, TOL, circle, control2, field_of, p, pick, pocket};
use super::finish_lap::{Clearing, LIFT, OUT_R, center, input, lap_region, loops_of, run, spiral_clearing, t_pocket};
use camcraft_pathkernel::finish::{
    BAD_FINISH_CUT, BAD_FINISH_INPUT, FINISH_GEOMETRY, FINISH_NO_LEAD, FINISH_NOT_PLANAR, FINISH_OVERLAP_LONG, FINISH_PLACE_NOT_A_CORNER, FINISH_SWEPT_NOT_CUT,
    FINISH_TOO_LONG, FINISH_UNCLEARED, FinishInput, FinishRefusal, LEAVE_LOW_MARGIN, LeadIn, LeadKind, LeadOut, finish,
};
use camcraft_pathkernel::{Chain, KernelRegion, Loop, Point2, Region, Selection, Stage, ToolShape, WorkPlane, chain_region};
use std::f64::consts::{FRAC_PI_2, PI};

fn c1() -> KernelRegion {
    lap_region(circle(p(0.0, 0.0), 25.0), vec![])
}

/// A clearing of control 1 that cuts one circle of radius `rad` and sweeps its disc.
fn ring(rad: f64) -> Clearing {
    let c = circle(p(0.0, 0.0), rad);
    let cut = c.iter().chain(c.first()).copied().collect();
    Clearing { cuts: vec![cut], swept: Region::new(vec![Loop::new(c).unwrap()]).unwrap(), places: vec![] }
}

fn arc_in() -> FinishInput {
    input(LeadKind::Arc, OUT_R, PI / 4.0, LIFT, 0.0)
}

fn refused(lap: &KernelRegion, c: &Clearing, i: &FinishInput) -> FinishRefusal {
    let e = run(lap, c, i).unwrap_err();
    let t = e.text();
    assert!(!t.contains("inf") && !t.contains("NaN"), "only finite numbers: {t}");
    e
}

fn radius(q: Point2) -> f64 {
    q.x.hypot(q.y)
}

#[test]
fn finish_lap_the_rest_on_the_lap_is_at_most_the_leave_plus_0_005() {
    let r = run(&c1(), &ring(20.797), &arc_in()).unwrap();
    let rest = r.out().unwrap().reading.rest;
    assert!(rest > 0.2 && rest <= 0.205, "rest {rest}");
    let e = refused(&c1(), &ring(20.79), &arc_in());
    assert_eq!((e.refusal().stage(), e.reason()), (Stage::Finish, FINISH_UNCLEARED));
    let (w, b, at) = (e.reading().unwrap(), e.bound().unwrap(), e.refusal().place().unwrap());
    assert!(w > 0.205 && w < 0.211 && (b - 0.205).abs() < 1e-12, "reading {w} bound {b}");
    assert!((radius(at) - 21.0).abs() < 0.001, "the place is on the lap: {at:?}");
}

#[test]
fn finish_lap_each_clearing_cut_keeps_at_least_the_leave_less_0_0055() {
    assert!((LEAVE_LOW_MARGIN - 0.0055).abs() < 1e-12, "the margin {LEAVE_LOW_MARGIN}");
    let kept = |rad: f64| run(&c1(), &ring(rad), &arc_in()).unwrap().out().unwrap().reading.kept;
    let k = kept(20.8);
    assert!((0.1995..=0.2).contains(&k), "kept {k}");
    // Between the leave less 0.0005 and the leave less 0.0055: kept (the chord band of a round).
    let k = kept(20.8045);
    assert!(k > 0.1945 && k < 0.1995, "kept {k}");
    // Just below the margin: refused, with the reading and the bound.
    let e = refused(&c1(), &ring(20.806), &arc_in());
    assert_eq!(e.reason(), FINISH_UNCLEARED);
    let (w, b, at) = (e.reading().unwrap(), e.bound().unwrap(), e.refusal().place().unwrap());
    assert!(w < 0.1945 && w > 0.193 && (b - 0.1945).abs() < 1e-12, "reading {w} bound {b}");
    assert!((radius(at) - 20.806).abs() < 0.001, "the place is on the cut: {at:?}");
    // A cut outside the lap: the clearing went through the leave.
    let mut out = ring(20.8);
    out.cuts.push(vec![p(30.0, 0.0), p(31.0, 0.0)]);
    let e = refused(&c1(), &out, &arc_in());
    assert_eq!((e.reason(), e.reading(), e.refusal().place()), (FINISH_UNCLEARED, Some(0.0), Some(p(30.0, 0.0))));
}

#[test]
fn finish_lap_a_corner_place_allows_its_corner_rest_bound_and_no_more() {
    let lap = lap_region(t_pocket(), vec![]);
    // Without the places, the corner rest of 1.111 is refused against 0.205.
    let mut c = spiral_clearing(&control2(), p(0.0, 28.0), 2.0, FRAC_PI_2);
    c.places.clear();
    let e = refused(&lap, &c, &input(LeadKind::S, OUT_R, PI / 4.0, LIFT, 0.0));
    let w = e.reading().unwrap();
    assert!(e.reason() == FINISH_UNCLEARED && (w - 1.1113).abs() < 0.005 && (e.bound().unwrap() - 0.205).abs() < 1e-12, "{}", e.text());
    // A clearing rounded R3 in the places of an R2 round: (0.2 + 3) / sin 45 - 3 = 1.525 > 1.116.
    let mut c3 = spiral_clearing(&control2(), p(0.0, 28.0), 3.0, FRAC_PI_2);
    c3.places = field_of(&control2(), &pick(&control2(), p(0.0, 28.0), 3.0), None, 2.0, STEP).places().to_vec();
    let e = refused(&lap, &c3, &input(LeadKind::S, OUT_R, PI / 4.0, LIFT, 0.0));
    let (w, b) = (e.reading().unwrap(), e.bound().unwrap());
    assert!(e.reason() == FINISH_UNCLEARED && w > 1.4 && (b - (2.2 / (PI / 4.0).sin() - 2.0 + 0.005)).abs() < 1e-6, "{}", e.text());
}

#[test]
fn finish_lap_a_rest_between_the_reads_of_a_long_edge_is_found() {
    // A rounded rectangle: its lap has one straight bottom edge from x -30 to 30, with no vertex between.
    let mut outer = Vec::new();
    for (cx, cy, a0) in [(30.0, -15.0, -FRAC_PI_2), (30.0, 15.0, 0.0), (-30.0, 15.0, FRAC_PI_2), (-30.0, -15.0, PI)] {
        outer.extend((0..=90).map(|j| a0 + FRAC_PI_2 * f64::from(j) / 90.0).map(|a| p(cx + 10.0 * a.cos(), cy + 10.0 * a.sin())));
    }
    let (lap, clear) = (lap_region(outer.clone(), vec![]), pocket(outer, vec![]));
    let mut lp = center(&clear).loops()[0].points().to_vec();
    let low = lp.iter().map(|q| q.y).fold(f64::INFINITY, f64::min);
    let i = (0..lp.len()).find(|&i| lp[i].y - low < 1e-6 && lp[(i + 1) % lp.len()].y - low < 1e-6).unwrap();
    // The clearing bulges 1.0 inward at the middle of that edge: the rest there is about 1.2.
    lp.insert(i + 1, p(0.5 * (lp[i].x + lp[(i + 1) % lp.len()].x), low + 1.0));
    let c = Clearing { cuts: vec![lp.iter().chain(lp.first()).copied().collect()], swept: Region::new(vec![Loop::new(lp).unwrap()]).unwrap(), places: vec![] };
    let e = refused(&lap, &c, &arc_in());
    let (w, at) = (e.reading().unwrap(), e.refusal().place().unwrap());
    assert!(e.reason() == FINISH_UNCLEARED && w > 1.0 && at.x.abs() < 1.0 && (at.y + 21.0).abs() < 0.01, "{}", e.text());
}

#[test]
fn finish_lap_no_lead_in_cleared_material_is_finish_no_lead() {
    // A lead of R30 runs out of a lap of R21 on each edge.
    let big = FinishInput::new(0.2, TOL, LeadIn::new(LeadKind::Arc, 30.0, PI).unwrap(), LeadOut::new(OUT_R, PI / 4.0, LIFT).unwrap(), 0.0).unwrap();
    let e = refused(&c1(), &ring(20.8), &big);
    assert_eq!((e.refusal().stage(), e.reason()), (Stage::Finish, FINISH_NO_LEAD));
    assert!((radius(e.refusal().place().unwrap()) - 21.0).abs() < 0.001);
    // Only the wall ring is cut and nothing is swept: a lead of 90 deg reaches 5 mm into uncut stock.
    let bare = Clearing { swept: Region::empty(), ..ring(20.8) };
    assert_eq!(refused(&c1(), &bare, &input(LeadKind::Arc, OUT_R, FRAC_PI_2, LIFT, 0.0)).reason(), FINISH_NO_LEAD);
    // A lead of 5 deg stays within the leave of the ring: it fits, with no plunge point.
    let v = run(&c1(), &bare, &input(LeadKind::Arc, OUT_R, PI / 36.0, LIFT, 0.0)).unwrap();
    assert_eq!(v.out().unwrap().laps[0].plunge(), None);
}

#[test]
fn finish_lap_the_swept_region_must_lie_on_the_cuts() {
    let c = Clearing { swept: Region::new(vec![Loop::new(circle(p(0.0, 0.0), 20.0)).unwrap()]).unwrap(), ..ring(20.8) };
    let e = refused(&c1(), &c, &arc_in());
    assert_eq!(e.reason(), FINISH_SWEPT_NOT_CUT);
    assert!((radius(e.refusal().place().unwrap()) - 20.0).abs() < 0.01, "{}", e.text());
}

#[test]
fn finish_lap_refuses_places_off_the_lap_corners_and_an_overlap_as_long_as_the_lap() {
    let f = field_of(&control2(), &pick(&control2(), p(0.0, 28.0), 3.0), None, 2.0, STEP);
    let c = Clearing { places: f.places().to_vec(), ..ring(20.8) };
    let e = refused(&c1(), &c, &arc_in());
    assert_eq!(e.reason(), FINISH_PLACE_NOT_A_CORNER);
    assert!(f.places().iter().any(|pl| Some(pl.vertex()) == e.refusal().place()));
    let perimeter: f64 = loops_of(center(&c1()))[0].windows(2).map(|w| (w[1].x - w[0].x).hypot(w[1].y - w[0].y)).sum();
    let e = refused(&c1(), &ring(20.8), &input(LeadKind::Arc, OUT_R, PI / 4.0, LIFT, perimeter));
    assert_eq!(e.reason(), FINISH_OVERLAP_LONG);
    assert!(run(&c1(), &ring(20.8), &input(LeadKind::Arc, OUT_R, PI / 4.0, LIFT, perimeter - 1.0)).is_ok());
}

#[test]
fn finish_lap_bad_inputs_and_cuts_are_refused_by_name() {
    let (nan, inf, huge) = (f64::NAN, f64::INFINITY, 1e13);
    for (r, s) in [(0.0, 1.0), (-1.0, 1.0), (nan, 1.0), (inf, 1.0), (huge, 1.0), (5.0, 0.0), (5.0, -0.1), (5.0, 3.2), (5.0, nan)] {
        assert_eq!(LeadIn::new(LeadKind::S, r, s).unwrap_err().reason(), BAD_FINISH_INPUT, "lead in {r} {s}");
        assert_eq!(LeadOut::new(r, s, 0.5).unwrap_err().reason(), BAD_FINISH_INPUT, "lead out {r} {s}");
    }
    for lift in [-0.1, nan, inf, huge] {
        assert_eq!(LeadOut::new(5.0, 1.0, lift).unwrap_err().reason(), BAD_FINISH_INPUT, "lift {lift}");
    }
    let (li, lo) = (LeadIn::new(LeadKind::Arc, 5.0, 1.0).unwrap(), LeadOut::new(5.0, 1.0, 0.5).unwrap());
    for (leave, tol, overlap) in [(-0.1, TOL, 0.0), (nan, TOL, 0.0), (huge, TOL, 0.0), (0.2, 0.0, 0.0), (0.2, nan, 0.0), (0.2, TOL, -1.0), (0.2, TOL, inf)] {
        let e = FinishInput::new(leave, tol, li, lo, overlap).unwrap_err();
        assert_eq!((e.stage(), e.reason()), (Stage::Recipe, BAD_FINISH_INPUT), "{leave} {tol} {overlap}");
    }
    for bad in [p(nan, 0.0), p(0.0, huge), p(inf, 0.0)] {
        let c = Clearing { cuts: vec![vec![p(0.0, 0.0), bad]], ..ring(20.8) };
        assert_eq!(refused(&c1(), &c, &arc_in()).reason(), BAD_FINISH_CUT);
    }
    // The work bound, counted before any read.
    let c = Clearing { cuts: vec![vec![p(0.0, 0.0); 4_000_001]], ..ring(20.8) };
    assert_eq!(refused(&c1(), &c, &arc_in()).reason(), FINISH_TOO_LONG);
    // A lead of R 1e12 has points past the range of the geometry.
    let giant = FinishInput::new(0.2, TOL, LeadIn::new(LeadKind::Arc, 1e12, PI).unwrap(), lo, 0.0).unwrap();
    assert_eq!(refused(&c1(), &ring(20.8), &giant).reason(), FINISH_GEOMETRY);
    let chains = chain_region(
        &Selection::new(vec![Chain::open(vec![p(0.0, 0.0), p(10.0, 0.0)]).unwrap()]).unwrap(),
        WorkPlane::setup_xy(0.0).unwrap(),
        ToolShape::disc(1.0, 0.0, true, 10.0).unwrap(),
        Region::empty(),
    )
    .unwrap();
    assert_eq!(refused(&chains, &ring(20.8), &arc_in()).reason(), FINISH_NOT_PLANAR);
}

#[test]
fn finish_lap_with_no_clearing_is_uncleared_with_no_reading() {
    let none = Clearing { cuts: vec![], swept: Region::empty(), places: vec![] };
    let e = refused(&c1(), &none, &arc_in());
    assert_eq!((e.reason(), e.reading()), (FINISH_UNCLEARED, None));
    assert!(e.text().contains("no clearing cut near"), "{}", e.text());
}

#[test]
fn finish_lap_is_pure() {
    let c = ring(20.8);
    assert_eq!(run(&c1(), &c, &arc_in()), run(&c1(), &c, &arc_in()));
    assert_eq!(finish(&c1(), &c.swept, &c.cuts, &[], &arc_in()), run(&c1(), &c, &arc_in()));
}
