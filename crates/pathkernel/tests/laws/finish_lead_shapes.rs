//! #8182, law `finish_lap` (the lead shapes of 2D Contour): the lead kinds
//! `Along` (one straight line along the lap, in from behind its start and
//! out ahead of its end), `Half` (a tangent half circle in and out) and
//! `Plunge` (no lead: the lap's own start and end). Each stays in cleared
//! material, or the stage refuses it by name; a lead that starts in the
//! leave names no plunge. Lead shapes as in machine-tool handbooks (Smid,
//! CNC Programming Handbook, 2003, ch. 26 and 28); the decision is
//! `docs/decisions/8182-v2-contour-leads.md`.

use super::boundary_field::{TOL, circle, p};
use super::finish_lap::{Clearing, LIFT, lap_region, run};
use camcraft_pathkernel::finish::{BAD_FINISH_INPUT, FINISH_NO_LINE_LEAD, FinishInput, LEAD_OUT_SWEEP, LeadIn, LeadKind, LeadOut, straight};
use camcraft_pathkernel::{Loop, Point2, Region, Stage};

/// Control 1 (the lap of R21 in a wall of R25) after a ring of `r` that sweeps its disc.
fn lap_and_ring(r: f64) -> (camcraft_pathkernel::KernelRegion, Clearing) {
    let c = circle(p(0.0, 0.0), r);
    let cut = c.iter().chain(c.first()).copied().collect();
    let ring = Clearing { cuts: vec![cut], swept: Region::new(vec![Loop::new(c).unwrap()]).unwrap(), places: vec![] };
    (lap_region(circle(p(0.0, 0.0), 25.0), vec![]), ring)
}

fn input(lead_in: LeadIn, size: f64) -> FinishInput {
    FinishInput::new(0.2, TOL, lead_in, LeadOut::of(lead_in.kind(), size, LEAD_OUT_SWEEP, LIFT).unwrap(), 0.0).unwrap()
}

fn dist(a: Point2, b: Point2) -> f64 {
    (a.x - b.x).hypot(a.y - b.y)
}

#[test]
fn finish_lap_an_along_lead_is_one_line_on_the_lap_direction_or_is_refused_by_name() {
    let (lap, ring) = lap_and_ring(20.8);
    // Along R21, 0.15 mm off the tangent stays within the tolerance of the lap area.
    let v = run(&lap, &ring, &input(LeadIn::along(0.15).unwrap(), 0.15)).unwrap();
    let l = &v.out().unwrap().laps[0];
    let (lead_in, pts, lead_out) = (l.lead_in(), l.lap(), l.lead_out());
    assert_eq!((lead_in.len(), lead_out.len()), (2, 2), "one line in, one line out");
    let (start, seam) = (lead_in[0], lead_in[1]);
    assert!(dist(seam, pts[0]) < 1e-12 && (dist(start, seam) - 0.15).abs() < 1e-9, "{start:?} {seam:?}");
    let (t, d) = (Point2::new(pts[1].x - seam.x, pts[1].y - seam.y), Point2::new(seam.x - start.x, seam.y - start.y));
    assert!((t.x * d.y - t.y * d.x).abs() <= 1e-9 * t.x.hypot(t.y), "along the first edge");
    assert!(l.plunge().is_none(), "it starts on the lap, in the leave: no plunge is named");
    let ((end, z0), (away, z1)) = (lead_out[0], lead_out[1]);
    assert!((dist(end, away) - 0.15).abs() < 1e-9 && (z0, z1) == (0.0, LIFT), "the lead out rises by the lift");
    // 5 mm along a round lap leaves the lap area.
    let e = run(&lap, &ring, &input(LeadIn::along(5.0).unwrap(), 5.0)).unwrap_err();
    assert_eq!((e.refusal().stage(), e.reason()), (Stage::Finish, FINISH_NO_LINE_LEAD));
}

#[test]
fn finish_lap_a_half_lead_is_a_tangent_half_circle_in_and_out_from_the_cleared_side() {
    let (lap, ring) = lap_and_ring(20.8);
    let v = run(&lap, &ring, &input(LeadIn::half(3.0).unwrap(), 3.0)).unwrap();
    let l = &v.out().unwrap().laps[0];
    let (start, seam) = (l.lead_in()[0], l.lap()[0]);
    assert!((dist(start, seam) - 6.0).abs() < 1e-6 && (start.x.hypot(start.y) - 15.0).abs() < 0.01, "a half circle from R15: {start:?}");
    let away = l.lead_out().last().unwrap().0;
    assert!((away.x.hypot(away.y) - 15.0).abs() < 0.01, "the lead out ends at R15: {away:?}");
    let centre = Point2::new(0.5 * (start.x + seam.x), 0.5 * (start.y + seam.y));
    assert!(l.lead_in().iter().all(|q| (dist(*q, centre) - 3.0).abs() < 1e-6), "on one circle of R3, its diameter from the lap");
}

#[test]
fn finish_lap_no_lead_is_the_lap_alone_and_names_a_plunge_only_in_cleared_material() {
    let (lap, ring) = lap_and_ring(20.8);
    let v = run(&lap, &ring, &input(LeadIn::plunge(), 0.0)).unwrap();
    let l = &v.out().unwrap().laps[0];
    assert_eq!(l.lead_in(), &[l.lap()[0]], "no lead in");
    assert_eq!(l.lead_out(), &[(*l.lap().last().unwrap(), 0.0)], "no lead out, no lift");
    assert!(l.plunge().is_none(), "the lap start is in the leave");
}

#[test]
fn finish_lap_each_lead_out_matches_its_lead_in_and_a_bad_size_is_refused() {
    for kind in [LeadKind::Line, LeadKind::Along, LeadKind::Half, LeadKind::Arc, LeadKind::S] {
        for bad in [0.0, -1.0, f64::NAN, 2e12] {
            assert_eq!(LeadOut::of(kind, bad, LEAD_OUT_SWEEP, LIFT).unwrap_err().reason(), BAD_FINISH_INPUT, "{kind:?} {bad}");
        }
    }
    for bad in [0.0, -1.0, f64::NAN, 2e12] {
        assert_eq!(LeadIn::along(bad).unwrap_err().reason(), BAD_FINISH_INPUT, "along {bad}");
        assert_eq!(LeadIn::half(bad).unwrap_err().reason(), BAD_FINISH_INPUT, "half {bad}");
    }
    assert!(LeadOut::of(LeadKind::Plunge, 0.0, LEAD_OUT_SWEEP, LIFT).is_ok(), "no lead has no size");
    let straights: Vec<LeadKind> = [LeadKind::Arc, LeadKind::S, LeadKind::Line, LeadKind::Along, LeadKind::Half, LeadKind::Plunge].into_iter().filter(|k| straight(*k)).collect();
    assert_eq!(straights, [LeadKind::Line, LeadKind::Along, LeadKind::Plunge]);
}
