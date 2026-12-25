//! #8197: a held leaning flat end mill dips its square rim into a flat
//! face. The posed sweep read how deep the part stands in the cutter, and a
//! 90 degree rim that leans by `t` and dips `d` holds no part point deeper
//! than `d sin 45 / cos(45 - t)`: a dip of up to 1.41 times the tolerance
//! read clean. The dip itself is judged now, on the rim and on a corner
//! radius smaller than the dip.
//!
//! Provenance: the lowest point of a torus corner (radius `cr`, ring radius
//! `R - cr`) whose axis leans by `t` stands `cr cos t - (R - cr) sin t - cr`
//! from the tip (elementary geometry); our own fixture, the closed box of
//! `posed_flat_gouge`.
//!
//! Gate map (#8197): covers camcraft_sim::verify (finish, posed_gouge, posed_dip).

use camcraft_sim::cl::{angles_to_axis, Move, MoveKind, Toolpath};
use camcraft_sim::geo2d::{Loop, Point2, Region};
use camcraft_sim::geometry::{Point3, Triangle};
use camcraft_sim::verify::{verify, Cutter, Mode, ToolGeom, VerifyContext, Warning};

const R: f64 = 3.0;
const HALF: f64 = 30.0;
/// The allowance of the cut (the finish tolerance).
const TOL: f64 = 0.05;
const LEANS: [f64; 5] = [5.0, 15.0, 30.0, 45.0, 60.0];

fn region() -> Region {
    let l = Loop::new(vec![
        Point2::new(-HALF, -HALF),
        Point2::new(HALF, -HALF),
        Point2::new(HALF, HALF),
        Point2::new(-HALF, HALF),
    ]);
    match l.and_then(|l| Region::new(vec![l])) {
        Ok(r) => r,
        Err(e) => panic!("region: {e:?}"),
    }
}

/// A closed box, outward wound (12 triangles).
fn solid_box(lo: [f64; 3], hi: [f64; 3]) -> Vec<Triangle> {
    let p = |i: usize| {
        Point3::new(
            if i & 1 == 0 { lo[0] } else { hi[0] },
            if i & 2 == 0 { lo[1] } else { hi[1] },
            if i & 4 == 0 { lo[2] } else { hi[2] },
        )
    };
    let quads = [[0, 4, 6, 2], [1, 3, 7, 5], [0, 1, 5, 4], [2, 6, 7, 3], [0, 2, 3, 1], [4, 5, 7, 6]];
    quads
        .iter()
        .flat_map(|q| [Triangle::new(p(q[0]), p(q[1]), p(q[2])), Triangle::new(p(q[0]), p(q[2]), p(q[3]))])
        .collect()
}

/// A rapid in, a plunge to the origin and two feeds of `step` along X, all
/// at the held letters `[lean, 0, 0]`.
fn held_path(lean: f64, step: f64) -> Toolpath {
    let at = |x: f64, z: f64| Point3::new(x, 0.0, z);
    let mut moves = vec![
        Move::new(MoveKind::Rapid, at(0.0, 25.0), at(0.0, 25.0), None),
        Move::new(MoveKind::Rapid, at(0.0, 25.0), at(0.0, 0.0), None),
        Move::new(MoveKind::Plunge, at(0.0, 0.0), at(0.0, 0.0), Some(300.0)),
        Move::new(MoveKind::Feed, at(0.0, 0.0), at(step, 0.0), Some(1200.0)),
        Move::new(MoveKind::Feed, at(step, 0.0), at(2.0 * step, 0.0), Some(1200.0)),
    ];
    for m in &mut moves {
        m.axis = angles_to_axis([lean, 0.0, 0.0]);
    }
    Toolpath { moves, cycles: Vec::new(), notes: Vec::new(), lost: Vec::new(), comps: Vec::new(), threads: Vec::new(), probes: Vec::new(), breaks: Vec::new(), plasma: None, skipped: 0 }
}

fn judge(path: &Toolpath, facets: &[Triangle], corner_r: f64) -> Vec<Warning> {
    let wall = region();
    let tool = ToolGeom { radius: R, nose_radius: 0.0, flute_len: 15.0, shank_radius: R, shank_len: 40.0, holder_radius: 22.0, holder_len: 35.0 };
    let cx = VerifyContext {
        region: &wall,
        model: Some(facets),
        tool: &tool,
        mode: Mode::Envelope,
        stock_top_z: 0.0,
        clearance_z: 25.0,
        gouge_tol: 0.01,
        z_tol: 1e-6,
        finish_tol: Some(TOL),
        cutter: Some(Cutter { corner_r, ..Cutter::flat(&tool) }),
        ..Default::default()
    };
    let warns = verify(path, &cx);
    assert!(!warns.iter().any(|w| matches!(w, Warning::EnvelopeUnjudged { .. })), "the pose is judged, not skipped: {warns:?}");
    warns
}

fn gouges(w: &[Warning]) -> bool {
    w.iter().any(|w| matches!(w, Warning::Gouge { .. }))
}

/// The height of the lowest point of the cutter over its tip.
fn low_point(lean: f64, cr: f64) -> f64 {
    let t = lean.to_radians();
    cr * t.cos() - (R - cr) * t.sin() - cr
}

/// The cutter held at `lean` with its lowest point `dip` under the top of
/// a wide plate.
fn over_plate(lean: f64, cr: f64, dip: f64, step: f64) -> bool {
    let plate = solid_box([-HALF, -HALF, -10.0], [HALF, HALF, low_point(lean, cr) + dip]);
    gouges(&judge(&held_path(lean, step), &plate, cr))
}

#[test]
fn a_held_leaning_flat_end_reads_a_rim_dip_past_the_tolerance() {
    // The case of the issue: 45 degrees, 1.2 x the tolerance.
    assert!(over_plate(45.0, 0.0, 1.2 * TOL, 0.001), "a rim dip of 1.2 x tol at 45 degrees is a gouge");
    // Each lean of its table, just past the tolerance; a long feed too.
    for lean in LEANS {
        for step in [0.001, 5.0] {
            assert!(over_plate(lean, 0.0, 1.01 * TOL, step), "lean {lean} step {step}: 1.01 x tol is a gouge");
        }
    }
}

#[test]
fn a_held_leaning_flat_end_inside_the_tolerance_reads_clean() {
    for lean in LEANS {
        for part in [0.0, 0.5, 0.99, 1.0] {
            for step in [0.001, 5.0] {
                assert!(!over_plate(lean, 0.0, part * TOL, step), "lean {lean} step {step}: {part} x tol is no gouge");
            }
        }
    }
}

#[test]
fn a_bull_nose_corner_smaller_than_the_dip_is_judged_on_its_dip() {
    for cr in [0.02, 0.2, 1.0] {
        for lean in LEANS {
            assert!(over_plate(lean, cr, 1.01 * TOL, 0.001), "corner {cr} lean {lean}: 1.01 x tol is a gouge");
            assert!(over_plate(lean, cr, 1.2 * TOL, 0.001), "corner {cr} lean {lean}: 1.2 x tol is a gouge");
            assert!(!over_plate(lean, cr, 0.99 * TOL, 0.001), "corner {cr} lean {lean}: 0.99 x tol is no gouge");
        }
    }
}

/// The flank of the leaning cutter against a block whose side is parallel
/// to the tool axis, `cut` deep; the rim hangs under the block and the
/// flute stands over it. The block runs from `low` up the axis to 9 mm, and
/// its top climbs by `rise` away from the cutter.
fn flank_cut(lean: f64, cut: f64, low: f64, rise: f64) -> bool {
    // The axis is (0, -sin t, cos t); the side's outward normal is square
    // to it, (0, -cos t, -sin t), and the flank stands R along its reverse.
    let t = lean.to_radians();
    let (ax, n) = ([-t.sin(), t.cos()], [-t.cos(), -t.sin()]);
    let p = |x: f64, up: f64, inward: f64| {
        let s = R - cut + inward;
        let up = if up == 9.0 && inward == 10.0 { up + rise } else { up };
        Point3::new(x, up * ax[0] - s * n[0], up * ax[1] - s * n[1])
    };
    // A box in the frame (x, up the axis, into the block). That frame is
    // left-handed, so two corners trade places to keep the winding outward.
    let b = solid_box([-HALF, low, 0.0], [HALF, 9.0, 10.0]);
    let block: Vec<Triangle> = b
        .iter()
        .map(|t| Triangle::new(p(t.a.x, t.a.y, t.a.z), p(t.c.x, t.c.y, t.c.z), p(t.b.x, t.b.y, t.b.z)))
        .collect();
    gouges(&judge(&held_path(lean, 0.5), &block, 0.0))
}

#[test]
fn a_swarf_flank_inside_the_tolerance_is_not_read_as_a_rim_dip() {
    // The flank passes over the block's top and bottom edges: the cutter
    // stands far under the plane of those faces, but not inside the block.
    for lean in LEANS {
        assert!(!flank_cut(lean, 0.0, 3.0, 0.0), "lean {lean}: a flank on the side is no gouge");
        assert!(!flank_cut(lean, 0.9 * TOL, 3.0, 0.0), "lean {lean}: a flank 0.9 x tol deep is no gouge");
        assert!(flank_cut(lean, 1.1 * TOL, 3.0, 0.0), "lean {lean}: a flank 1.1 x tol deep is a gouge");
    }
}

#[test]
fn a_rim_that_ends_inside_a_tall_wall_is_judged_on_the_near_face() {
    // The wall runs past the tip and its top climbs away from the cutter: the
    // rim point against that top stands 9 mm under its plane, inside the wall,
    // but only as deep as the flank cuts the side.
    for lean in LEANS {
        assert!(!flank_cut(lean, 0.9 * TOL, -5.0, 3.0), "lean {lean}: a flank 0.9 x tol deep in a tall wall is no gouge");
        assert!(flank_cut(lean, 1.1 * TOL, -5.0, 3.0), "lean {lean}: a flank 1.1 x tol deep in a tall wall is a gouge");
    }
}
