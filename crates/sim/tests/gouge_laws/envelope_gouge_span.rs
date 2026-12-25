//! #5771: the envelope law's gouge half does not depend on the span of the
//! part. The gouge reading is the exact distance of the model triangles to
//! the ball centres, so the lattice has no part in it; the cell of the
//! lattice grows with the span (span / 1023), and its sagitta
//! `cell^2 / (2r)` is the error of the SAMPLED readings (rest, scallop)
//! only. A ball sunk the same depth into a narrow plate and into a wide
//! plate must give the same verdict.
//!
//! Provenance: our own fixtures; a ball whose tip stands `d` under a flat
//! face has its centre `r - d` from the face (elementary geometry). No
//! vendor material.
//!
//! Gate map (#5771): covers camcraft_sim::verify (finish) and
//! camcraft_sim::stock_sim (scan).

use camcraft_sim::cl::{Move, MoveKind, Toolpath};
use camcraft_sim::geo2d::{Loop, Point2, Region};
use camcraft_sim::geometry::{Point3, Triangle};
use camcraft_sim::stock_sim::envelope_scan;
use camcraft_sim::verify::{verify, Mode, ToolGeom, VerifyContext, Warning};

/// The ball radius and the finish tolerance of the issue's counterexample, mm.
const R: f64 = 0.5;
const TOL: f64 = 0.01;
/// Half the side of the narrow plate and of the wide plate, mm.
const NARROW: f64 = 20.0;
const WIDE: f64 = 245.0;

/// A flat square plate of half side `half`, top at Z 0.
fn plate(half: f64) -> Vec<Triangle> {
    let p = |x: f64, y: f64| Point3::new(x, y, 0.0);
    vec![Triangle::new(p(-half, -half), p(half, -half), p(half, half)), Triangle::new(p(-half, -half), p(half, half), p(-half, half))]
}

/// Three short passes at the middle of the plate, the ball tip `d` mm
/// under the face: the same moves for each plate.
fn sunk_passes(d: f64) -> Toolpath {
    let moves = [-0.1, 0.0, 0.1]
        .iter()
        .map(|&y| Move::new(MoveKind::Feed, Point3::new(-2.0, y, -d), Point3::new(2.0, y, -d), Some(600.0)))
        .collect();
    Toolpath { moves, cycles: Vec::new(), notes: Vec::new(), comps: Vec::new(), threads: Vec::new(), probes: Vec::new(), breaks: Vec::new(), plasma: None, skipped: 0, lost: Vec::new() }
}

/// The lattice cell of the scan on a plate of half side `half`.
fn cell(half: f64) -> f64 {
    match envelope_scan(&plate(half), &sunk_passes(0.0).moves, R, TOL) {
        Ok(rep) => rep.cell,
        Err(e) => panic!("the scan measures the plate: {e:?}"),
    }
}

/// The gouge reading of the envelope verdict, `None` when the law is silent.
fn envelope_gouge(half: f64, d: f64, mode: Mode, excess: f64) -> Option<f64> {
    let facets = plate(half);
    let wall = match Loop::new(vec![Point2::new(-half, -half), Point2::new(half, -half), Point2::new(half, half), Point2::new(-half, half)])
        .and_then(|l| Region::new(vec![l]))
    {
        Ok(r) => r,
        Err(e) => panic!("region: {e:?}"),
    };
    let ball = ToolGeom { radius: R, nose_radius: 0.0, flute_len: 5.0, shank_radius: R, shank_len: 20.0, holder_radius: 3.0, holder_len: 10.0 };
    let cx = VerifyContext {
        region: &wall,
        model: Some(&facets),
        tool: &ball,
        mode,
        stock_top_z: 0.0,
        clearance_z: 20.0,
        gouge_tol: TOL,
        z_tol: 1e-6,
        finish_tol: Some(TOL),
        model_excess: excess,
        ..Default::default()
    };
    verify(&sunk_passes(d), &cx).iter().find_map(|w| match w {
        Warning::Envelope { gouge_mm, .. } => Some(*gouge_mm),
        _ => None,
    })
}

#[test]
fn the_same_ball_penetration_is_a_gouge_on_a_narrow_part_and_on_a_wide_part() {
    // The fixture: the wide plate's cell is the span's, and its sagitta
    // under this ball is far over the tolerance. The narrow plate keeps
    // the r/8 cell.
    let (narrow, wide) = (cell(NARROW), cell(WIDE));
    assert!((narrow - R / 8.0).abs() < 1e-12, "the narrow plate keeps the r/8 cell: {narrow}");
    assert!(wide > 0.478 && wide * wide / (2.0 * R) > 0.22, "the wide plate's cell hides {} mm", wide * wide / (2.0 * R));
    for mode in [Mode::Envelope, Mode::Rotary] {
        // The issue's counterexample (0.20 mm), and a depth just over
        // the tolerance that the narrow plate's own cell term hid too.
        for d in [0.20, 0.012] {
            let n = envelope_gouge(NARROW, d, mode, 0.0);
            let w = envelope_gouge(WIDE, d, mode, 0.0);
            assert!(n.is_some_and(|g| (g - d).abs() < 1e-9), "{mode:?}, {d} mm, narrow plate: {n:?}");
            assert!(w.is_some_and(|g| (g - d).abs() < 1e-9), "{mode:?}, {d} mm, wide plate: {w:?}");
        }
        // Inside the tolerance, and on the face: silent on both plates.
        for d in [0.009, 0.0] {
            assert_eq!(envelope_gouge(NARROW, d, mode, 0.0), None, "{mode:?}, {d} mm, narrow plate");
            assert_eq!(envelope_gouge(WIDE, d, mode, 0.0), None, "{mode:?}, {d} mm, wide plate");
        }
    }
}

#[test]
fn the_mesh_accuracy_allowance_reads_the_same_on_a_narrow_part_and_on_a_wide_part() {
    // #864: a model 0.004 mm coarser than the importer promises gives
    // that much of the tolerance back. The gouge gate is then 0.006 mm on
    // each plate, with no term of the lattice.
    let excess = 0.004;
    for mode in [Mode::Envelope, Mode::Rotary] {
        for half in [NARROW, WIDE] {
            assert_eq!(envelope_gouge(half, 0.005, mode, excess), None, "{mode:?}, half side {half}: inside the tightened gate");
            let g = envelope_gouge(half, 0.007, mode, excess);
            assert!(g.is_some_and(|g| (g - 0.007).abs() < 1e-9), "{mode:?}, half side {half}: past the tightened gate, {g:?}");
            assert_eq!(envelope_gouge(half, 0.007, mode, 0.0), None, "{mode:?}, half side {half}: inside the plain tolerance");
        }
    }
}
