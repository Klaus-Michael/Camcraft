//! Laws of the line parts of a finish lap (#7800) on the output of the fit
//! stage (`fit::fit_lap`): a line part replaces only proved points that lie
//! on the segment it writes, and only points at the depth of its run. The
//! lap is the stadium of `finish_tests`, with its leads.

use super::finish_tests::{FLOOR, changed_lap, emit, lap_parts, p, plan_at, run, runs, stadium, start};
use super::*;
use camcraft_pathkernel::PlanePoint;
use camcraft_pathkernel::fit::FitPart;
use camcraft_pathkernel::plan::{FINISH_LINE_NOT_FLAT, FinishRun, FinishStep};

/// The index of the stadium point at (20, `y`) on its first wall.
fn wall_point(pts: &[PlanePoint], y: f64) -> usize {
    pts.iter().position(|q| (q.at().x - 20.0).abs() < 1e-12 && (q.at().y - y).abs() < 1e-12).unwrap()
}

/// Law (refusal `FINISH_LINE_FIT`, #7800): stage 8 makes one line part of
/// chords that run out past the end of the line and back along it (`fit_lap`
/// tests straightness only), here ..., 9, 12, 10 on the first wall: the
/// line (20, 0) to (20, 10) does not cut the 2 mm out to (20, 12), so the lap
/// is refused by name, or else written with a move out to (20, 12); it is
/// never written as the line alone. The same for chords out before its
/// start: ..., 0, -3, 1 (the point at (20, 0.5) moved to (20, -3)).
#[test]
fn a_line_part_that_does_not_cover_its_proved_points_is_refused_by_name() {
    for (y, out) in [(9.5, 12.0), (0.5, -3.0)] {
        let mut pts = stadium();
        let k = wall_point(&pts, y);
        pts[k] = PlanePoint::flat(p(20.0, out)).unwrap();
        let parts = lap_parts(&pts);
        let wall = FitPart::Line(p(20.0, 0.0), p(20.0, 10.0));
        assert_eq!(parts.first(), Some(&wall), "stage 8 makes one line of the wall with the point at {out}: {parts:?}");
        match emit(&plan_at(start(), changed_lap(pts, parts))) {
            Err(r) => assert_eq!((r.reason(), r.step()), (FINISH_LINE_FIT, Some(1)), "point at {out}"),
            Ok(o) => {
                let reach = o.path.moves.iter().any(|m| (m.to.x - 20.0).abs() < 1e-6 && (m.to.y - out).abs() < 1e-6);
                assert!(reach, "the lap with the point at {out} is written without the move out to it");
            }
        }
    }
}

/// Law (refusal `FINISH_LINE_NOT_FLAT`, #7800): stage 8 makes one line part
/// of a wall whose middle point (20, 5) is 0.5 over the others (`fit_lap`
/// reads the plane only); the converter checks a line in the plane only, so
/// the run refuses it by name, and the wall is never one flat G1 move under
/// the proved lift.
#[test]
fn a_line_part_over_a_raised_proved_point_is_refused_by_name() {
    const LIFT: f64 = 0.5;
    let mut pts = stadium();
    let k = wall_point(&pts, 5.0);
    pts[k] = PlanePoint::new(p(20.0, 5.0), LIFT).unwrap();
    let parts = lap_parts(&pts);
    assert!(parts.first().is_some_and(FitPart::is_line), "stage 8 makes a line of the raised wall: {parts:?}");
    match FinishRun::with_parts(pts, parts) {
        Err(r) => assert_eq!(r.reason(), FINISH_LINE_NOT_FLAT),
        Ok(lap) => {
            let [a, _, c] = runs();
            let written = emit(&plan_at(start(), FinishStep::new(run(a), lap, run(c)).unwrap()));
            let at = |m: &crate::cl::Move| (m.to.x - 20.0).abs() < 1e-6 && (m.to.y - 5.0).abs() < 1e-6 && (m.to.z - (FLOOR + LIFT)).abs() < 1e-6;
            let lifted = written.as_ref().is_ok_and(|o| o.path.moves.iter().any(at));
            assert!(written.is_err() || lifted, "the raised wall is written as a flat move: {:?}", written.map(|o| o.path.moves.len()));
        }
    }
}

/// Law (refusal `FINISH_LINE_NOT_FLAT`, #7800): the same both ways: in a lap
/// at depth 0.3, stage 8 makes one line part of a wall whose middle point
/// (20, 5) is lowered to 0.2, and the run refuses it by name.
#[test]
fn a_line_part_over_a_lowered_proved_point_is_refused_by_name() {
    let mut pts: Vec<PlanePoint> = stadium().into_iter().map(|q| PlanePoint::new(q.at(), 0.3).unwrap()).collect();
    let k = wall_point(&pts, 5.0);
    pts[k] = PlanePoint::new(p(20.0, 5.0), 0.2).unwrap();
    let parts = lap_parts(&pts);
    assert!(parts.first().is_some_and(FitPart::is_line), "stage 8 makes a line of the lowered wall: {parts:?}");
    let r = FinishRun::with_parts(pts, parts).map(|_| ()).map_err(|e| e.reason());
    assert_eq!(r.unwrap_err(), FINISH_LINE_NOT_FLAT);
}
