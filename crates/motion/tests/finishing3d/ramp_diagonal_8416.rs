//! #8416: 3D Finish Ramp must not certify a diagonal link that cuts into
//! the part up to `tolerance` below the surface. On a 20 x 14 x 2 mm plate
//! with a 1 mm ridge (20-degree sides) along X, a 6.35 mm ball at stepover
//! 1.1 and tolerance 0.05 previously accepted diagonal links crossing the
//! crest 0.02-0.03 mm into the ridge. Every feed move must stay clear of
//! every facet (falling back to the hop where the diagonal would dip).
//!
//! Provenance: the issue's own ridge geometry; no vendor material.

use camcraft_motion::cl::MoveKind;
use camcraft_motion::finishing3d::{parallel, Finish3DParams, FinishPattern, GapLink};
use camcraft_motion::geometry::{Point3, Triangle};
use camcraft_motion::stock_sim::dist_seg_tri;

const D: f64 = 6.35;
const R: f64 = D * 0.5;

fn p3(x: f64, y: f64, z: f64) -> Point3 {
    Point3::new(x, y, z)
}

/// A 20 x 14 x 2 mm plate with a 1 mm high ridge (20-degree sides) along X,
/// crest at `y = crest`, closed and outward-oriented.
fn ridge_plate(crest: f64) -> Vec<Triangle> {
    let half = 1.0 / 20.0_f64.to_radians().tan();
    let prof = [
        (0.0, 0.0),
        (14.0, 0.0),
        (14.0, 2.0),
        (crest + half, 2.0),
        (crest, 3.0),
        (crest - half, 2.0),
        (0.0, 2.0),
    ];
    let mut tris = Vec::new();
    // Side walls along X = 0..20.
    for i in 0..prof.len() {
        let (y0, z0) = prof[i];
        let (y1, z1) = prof[(i + 1) % prof.len()];
        let (a, b, c, d) = (p3(0.0, y0, z0), p3(0.0, y1, z1), p3(20.0, y1, z1), p3(20.0, y0, z0));
        tris.push(Triangle::new(a, b, c));
        tris.push(Triangle::new(a, c, d));
    }
    // End caps: split into the base rectangle (y 0..14, z 0..2) and the ridge triangle.
    let cap_tris = [
        ((0.0, 0.0), (14.0, 0.0), (14.0, 2.0)),
        ((0.0, 0.0), (14.0, 2.0), (0.0, 2.0)),
        ((crest - half, 2.0), (crest + half, 2.0), (crest, 3.0)),
    ];
    for (a, b, c) in cap_tris {
        tris.push(Triangle::new(p3(20.0, a.0, a.1), p3(20.0, b.0, b.1), p3(20.0, c.0, c.1)));
        tris.push(Triangle::new(p3(0.0, a.0, a.1), p3(0.0, c.0, c.1), p3(0.0, b.0, b.1)));
    }
    tris
}

fn ramp_params(tolerance: f64) -> Finish3DParams {
    Finish3DParams {
        gap_link: GapLink::Jump,
        pattern: FinishPattern::Ramp,
        stepover: Some(1.1),
        tool_diameter: D,
        tolerance,
        chord_tolerance: None,
        clearance_z: 10.0,
        retract_z: Some(8.0),
        top_z: 3.0,
        bottom_z: 0.0,
        feed: 1500.0,
        plunge_feed: 300.0,
        climb: true,
        ramp: true,
        min_step: None,
        ramp_angle: 45.0,
        entry_ramp: true,
        steep_stepover: None,
        pencil_reference: None,
        waterlines: false,
    }
}

#[test]
fn ramp_diagonal_links_never_cut_into_the_ridge_below_the_surface() {
    for crest in [6.9, 7.4] {
        let mesh = ridge_plate(crest);
        let path = parallel(&mesh, &ramp_params(0.05)).expect("ramp path generates");
        let mut worst_dip = 0.0_f64;
        let mut worst_move = None;
        for (i, m) in path.moves.iter().enumerate() {
            if m.kind != MoveKind::Feed {
                continue;
            }
            let a = p3(m.from.x, m.from.y, m.from.z + R);
            let b = p3(m.to.x, m.to.y, m.to.z + R);
            for t in &mesh {
                let dip = R - dist_seg_tri(a, b, t);
                if dip > worst_dip {
                    worst_dip = dip;
                    worst_move = Some((i, m.from, m.to));
                }
            }
        }
        // Before #8416, diagonal links dipped 0.02-0.03 mm into the ridge.
        // Allow only micron-scale chord/lattice tolerance on cutting rows (well under 0.005 mm).
        assert!(
            worst_dip < 0.005,
            "crest {crest}: feed move dipped {worst_dip:.5} mm into the ridge at {worst_move:?}"
        );
    }
}

/// A 20 x 14 x 2 mm flat plate (no ridge), closed and outward-oriented.
fn flat_plate() -> Vec<Triangle> {
    plate_with_optional_ridge(None)
}

/// A 20 x 14 x 2 mm plate, optionally with a tiny ridge `(crest_y, half_w, height)` along X.
fn plate_with_optional_ridge(ridge: Option<(f64, f64, f64)>) -> Vec<Triangle> {
    let mut prof = vec![(0.0, 0.0), (14.0, 0.0), (14.0, 2.0)];
    if let Some((crest, half, h)) = ridge {
        prof.extend([(crest + half, 2.0), (crest, 2.0 + h), (crest - half, 2.0)]);
    }
    prof.push((0.0, 2.0));
    let mut tris = Vec::new();
    for i in 0..prof.len() {
        let (y0, z0) = prof[i];
        let (y1, z1) = prof[(i + 1) % prof.len()];
        let (a, b, c, d) = (p3(0.0, y0, z0), p3(0.0, y1, z1), p3(20.0, y1, z1), p3(20.0, y0, z0));
        tris.push(Triangle::new(a, b, c));
        tris.push(Triangle::new(a, c, d));
    }
    // End caps: base rectangle plus optional ridge triangle.
    let mut cap_tris = vec![
        ((0.0, 0.0), (14.0, 0.0), (14.0, 2.0)),
        ((0.0, 0.0), (14.0, 2.0), (0.0, 2.0)),
    ];
    if let Some((crest, half, h)) = ridge {
        cap_tris.push(((crest - half, 2.0), (crest + half, 2.0), (crest, 2.0 + h)));
    }
    for (a, b, c) in cap_tris {
        tris.push(Triangle::new(p3(20.0, a.0, a.1), p3(20.0, b.0, b.1), p3(20.0, c.0, c.1)));
        tris.push(Triangle::new(p3(0.0, a.0, a.1), p3(0.0, c.0, c.1), p3(0.0, b.0, b.1)));
    }
    tris
}

fn worst_feed_dip(mesh: &[Triangle], path: &camcraft_motion::cl::Toolpath) -> (f64, Option<(usize, Point3, Point3)>) {
    let mut worst_dip = 0.0_f64;
    let mut worst_move = None;
    for (i, m) in path.moves.iter().enumerate() {
        if m.kind != MoveKind::Feed {
            continue;
        }
        let a = p3(m.from.x, m.from.y, m.from.z + R);
        let b = p3(m.to.x, m.to.y, m.to.z + R);
        for t in mesh {
            let dip = R - dist_seg_tri(a, b, t);
            if dip > worst_dip {
                worst_dip = dip;
                worst_move = Some((i, m.from, m.to));
            }
        }
    }
    (worst_dip, worst_move)
}

#[test]
fn ramp_diagonal_link_stays_on_flat_floor() {
    let mesh = flat_plate();
    let path = parallel(&mesh, &ramp_params(0.05)).expect("flat ramp path generates");
    let plunges = path.moves.iter().filter(|m| m.kind == MoveKind::Plunge).count();
    let inter_row_feeds = path
        .moves
        .iter()
        .filter(|m| m.kind == MoveKind::Feed && (m.to.y - m.from.y).abs() > 0.5)
        .count();
    assert_eq!(plunges, 1, "flat floor must keep every inter-row link down without hopping");
    assert!(inter_row_feeds >= 1, "flat floor must contain inter-row diagonal/feed links");
    let (dip, mv) = worst_feed_dip(&mesh, &path);
    assert!(dip < 1e-6, "flat floor feed move dipped {dip:.8} mm at {mv:?}");
}

#[test]
fn narrow_ridge_between_probes_is_refused_by_exact_sweep() {
    let tol = 0.5;
    let mut params = ramp_params(tol);
    params.stepover = Some(0.5);
    // Find the first inter-row link on the flat plate so the ridge crest sits
    // squarely between two adjacent diagonal_ok probes (`eps = tol * 0.25`).
    let flat_path = parallel(&flat_plate(), &params).expect("flat reference path generates");
    let link = flat_path
        .moves
        .iter()
        .find(|m| m.kind == MoveKind::Feed && (m.to.y - m.from.y).abs() > 0.1)
        .expect("flat reference has an inter-row link");
    let d = (link.to.x - link.from.x).hypot(link.to.y - link.from.y);
    let n = (d / (tol * 0.25)).ceil() as i64;
    assert!(n >= 3, "link must have at least two interior probes, got n={n}");
    // Midpoint between probe k=1 and probe k=2.
    let t_mid = 1.5 / n as f64;
    let crest = link.from.y + (link.to.y - link.from.y) * t_mid;
    // With tol = 0.5 (eps = 0.125, half-step <= 0.0625) and R = 3.175, the ball
    // sagitta over a half-step is ~0.0006 mm. A 0.0004 mm ridge (4000 * TOUCH_EPS)
    // leaves every probe untouched on the flat floor, so only straight_ok catches it.
    let mesh = plate_with_optional_ridge(Some((crest, 0.001, 0.0004)));
    let path = parallel(&mesh, &params).expect("narrow-ridge ramp path generates");
    let (dip, mv) = worst_feed_dip(&mesh, &path);
    assert!(
        dip < 1e-6,
        "crest {crest:.6} between probes: feed move dipped {dip:.6} mm into the ridge at {mv:?}"
    );
    let plunges = path.moves.iter().filter(|m| m.kind == MoveKind::Plunge).count();
    assert!(plunges >= 2, "narrow ridge between probes must force a hop (got {plunges} plunge(s))");
}
