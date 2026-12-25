//! #7779, law `finish_lap` (the straight lead): the lead kind `Line` of the finish stage is one
//! straight line square to the lap at its start, from the cleared side, of the length asked, and
//! its lead out is one straight line square to the lap at its end that rises by the lift. It stays
//! in cleared material, or the stage refuses it by name (`FINISH_NO_LINE_LEAD`). Cutter
//! compensation starts and cancels on a linear move (RS-274, ISO 6983); the decision is
//! `docs/decisions/7779-v2-contour-comp.md`.

use super::boundary_field::{TOL, circle, p};
use super::finish_lap::{Clearing, LIFT, lap_region, run};
use camcraft_pathkernel::finish::{BAD_FINISH_INPUT, FINISH_NO_LINE_LEAD, FinishInput, LeadIn, LeadOut};
use camcraft_pathkernel::{Loop, Point2, Region, Stage};

/// Control 1 (the lap of R21 in a wall of R25) after a ring of R20.8 that sweeps its disc.
fn lap_and_ring() -> (camcraft_pathkernel::KernelRegion, Clearing) {
    let c = circle(p(0.0, 0.0), 20.8);
    let cut = c.iter().chain(c.first()).copied().collect();
    let ring = Clearing { cuts: vec![cut], swept: Region::new(vec![Loop::new(c).unwrap()]).unwrap(), places: vec![] };
    (lap_region(circle(p(0.0, 0.0), 25.0), vec![]), ring)
}

fn line(length: f64) -> FinishInput {
    FinishInput::new(0.2, TOL, LeadIn::line(length).unwrap(), LeadOut::line(length, LIFT).unwrap(), 0.0).unwrap()
}

fn sub(a: Point2, b: Point2) -> Point2 {
    Point2::new(a.x - b.x, a.y - b.y)
}

#[test]
fn finish_lap_a_straight_lead_is_one_line_square_to_the_lap_from_the_cleared_side() {
    let (lap, ring) = lap_and_ring();
    let v = run(&lap, &ring, &line(5.0)).unwrap();
    let l = &v.out().unwrap().laps[0];
    let (lead_in, pts, lead_out) = (l.lead_in(), l.lap(), l.lead_out());
    assert_eq!((lead_in.len(), lead_out.len()), (2, 2), "one line in, one line out");
    let (start, seam, next) = (lead_in[0], lead_in[1], pts[1]);
    assert!(sub(seam, pts[0]).x.hypot(sub(seam, pts[0]).y) < 1e-12, "the lead in ends at the lap start");
    let (d, t) = (sub(seam, start), sub(next, seam));
    assert!((d.x.hypot(d.y) - 5.0).abs() < 1e-9, "the length asked: {d:?}");
    assert!((d.x * t.x + d.y * t.y).abs() <= 1e-9 * t.x.hypot(t.y), "square to the first edge");
    assert!((start.x.hypot(start.y) - 16.0).abs() < 0.01, "from the cleared side: {start:?}");
    let ((end, z0), (away, z1)) = (lead_out[0], lead_out[1]);
    let (o, back) = (sub(away, end), sub(end, pts[pts.len() - 2]));
    assert!((o.x.hypot(o.y) - 5.0).abs() < 1e-9 && (z0, z1) == (0.0, LIFT), "the lead out: {o:?} {z0} {z1}");
    assert!((o.x * back.x + o.y * back.y).abs() <= 1e-9 * back.x.hypot(back.y), "square to the last edge");
    assert!(away.x.hypot(away.y) < 20.8, "the lead out ends in cleared material: {away:?}");
}

#[test]
fn finish_lap_a_straight_lead_that_leaves_cleared_material_is_refused_by_name() {
    let (lap, ring) = lap_and_ring();
    // 45 mm from the lap of R21 crosses the centre and ends at R24, past the ring.
    let e = run(&lap, &ring, &line(45.0)).unwrap_err();
    assert_eq!((e.refusal().stage(), e.reason()), (Stage::Finish, FINISH_NO_LINE_LEAD));
    for bad in [0.0, -1.0, f64::NAN, 2e12] {
        assert_eq!(LeadIn::line(bad).unwrap_err().reason(), BAD_FINISH_INPUT, "lead in {bad}");
        assert_eq!(LeadOut::line(bad, LIFT).unwrap_err().reason(), BAD_FINISH_INPUT, "lead out {bad}");
    }
}
