//! Turning Threading with a Groove tool (#5566): kernel generation and
//! revolved-form verification for helical oil grooves (coarse lead,
//! multi-start, flat and corner-radiused blades, gouge detection and
//! safety refusals).
//!
//! Gate map: covers camcraft_motion::turning::thread (`ThreadToolForm`,
//! `thread_planned_with_form_in`), camcraft_motion::turning::thread_law
//! (`thread_warnings_with_form`, `thread_warnings_with_form_excess`),
//! camcraft_motion::turning::revolve (`Floor::BladeCorner`),
//! camcraft_motion::turning::infeed (`ThreadInfeed::refusal`).

use camcraft_motion::cl::ThreadHand;
use camcraft_motion::geometry::{Point3, Triangle};
use camcraft_motion::turning::{
    thread_planned_with_form_in, thread_warnings, thread_warnings_with_form, InfeedMethod,
    ThreadInfeed, ThreadParams, ThreadToolForm,
};
use camcraft_motion::verify::Warning;

const TAU: f64 = std::f64::consts::TAU;
const MAJOR: f64 = 20.0;
const WIDTH: f64 = 3.0;
const DEPTH: f64 = 1.5;
const LEAD: f64 = 20.0;
const TOL: f64 = 0.05;

fn revolve(meridian: &[(f64, f64)]) -> Vec<Triangle> {
    let v = |j: usize, r: f64, z: f64| {
        let th = TAU * j as f64 / 24.0;
        Point3::new(r * th.cos(), r * th.sin(), z)
    };
    let mut facets = Vec::new();
    for seg in meridian.windows(2) {
        let ((ra, za), (rb, zb)) = (seg[0], seg[1]);
        for j in 0..24 {
            let (a1, a2, b1, b2) = (v(j, ra, za), v(j + 1, ra, za), v(j, rb, zb), v(j + 1, rb, zb));
            if ra <= 1e-12 {
                facets.push(Triangle::new(a1, b2, b1));
            } else if rb <= 1e-12 {
                facets.push(Triangle::new(a1, a2, b2));
            } else {
                facets.push(Triangle::new(a1, a2, b2));
                facets.push(Triangle::new(a1, b2, b1));
            }
        }
    }
    facets
}

/// Closed shaft with revolved rectangular grooves of `width` and `depth`
/// centered at each station in `centers`.
fn flat_groove_bar(width: f64, depth: f64, centers: &[f64]) -> Vec<Triangle> {
    let half = width * 0.5;
    let root = MAJOR - depth;
    let mut m = vec![(0.0, -20.0), (MAJOR, -20.0)];
    for &c in centers {
        m.push((MAJOR, c - half));
        m.push((root, c - half));
        m.push((root, c + half));
        m.push((MAJOR, c + half));
    }
    let end = centers.last().copied().unwrap_or(40.0) + 15.0;
    m.push((MAJOR, end));
    m.push((0.0, end));
    revolve(&m)
}

/// Closed shaft with revolved full-radius grooves of radius `r` and depth `depth`
/// centered at each station in `centers`.
fn round_groove_bar(r: f64, depth: f64, centers: &[f64]) -> Vec<Triangle> {
    let root = MAJOR - depth;
    let max_dx = (r * r - (r - depth).max(0.0).powi(2)).max(0.0).sqrt();
    let mut m = vec![(0.0, -20.0), (MAJOR, -20.0)];
    for &c in centers {
        m.push((MAJOR, c - max_dx));
        let steps = 24usize;
        for k in 0..=steps {
            let t = -1.0 + 2.0 * (k as f64) / (steps as f64);
            let dx = t * max_dx;
            let rad = root + r - (r * r - dx * dx).max(0.0).sqrt();
            m.push((rad.min(MAJOR), c + dx));
        }
        m.push((MAJOR, c + max_dx));
    }
    let end = centers.last().copied().unwrap_or(40.0) + 15.0;
    m.push((MAJOR, end));
    m.push((0.0, end));
    revolve(&m)
}

/// Closed shaft with revolved 60-degree V grooves centered at `centers`.
fn v_groove_bar(depth: f64, centers: &[f64]) -> Vec<Triangle> {
    let half = depth * (30.0_f64).to_radians().tan();
    let root = MAJOR - depth;
    let mut m = vec![(0.0, -20.0), (MAJOR, -20.0)];
    for &c in centers {
        m.push((MAJOR, c - half));
        m.push((root, c));
        m.push((MAJOR, c + half));
    }
    let end = centers.last().copied().unwrap_or(40.0) + 15.0;
    m.push((MAJOR, end));
    m.push((0.0, end));
    revolve(&m)
}

fn params(pitch: f64, depth: f64, width: f64, top_z: f64, bottom_z: f64) -> ThreadParams {
    ThreadParams {
        tolerance: TOL,
        clearance_z: top_z + 10.0,
        top_z,
        bottom_z,
        pitch,
        depth,
        infeed: 0.5,
        feed: 120.0,
        plunge_feed: 60.0,
        insert_width: width,
        form_angle: 0.0,
        hand: ThreadHand::Right,
    }
}

#[test]
fn groove_blade_cuts_20mm_lead_oil_groove_and_verifies_clean() {
    let bar = flat_groove_bar(WIDTH, DEPTH, &[10.0, 30.0, 50.0]);
    let p = params(LEAD, DEPTH, WIDTH, 55.0, 5.0);
    let form = ThreadToolForm::GrooveBlade { corner_r: 0.0 };
    let path = thread_planned_with_form_in(&bar, &p, form, &ThreadInfeed::default(), None)
        .expect("3 mm groove blade cuts 20 mm lead oil groove");
    assert_eq!(path.threads.len(), 1, "one single-start thread cycle");
    assert!((path.threads[0].lead - LEAD).abs() < 1e-6, "lead is 20 mm: {}", path.threads[0].lead);
    let warns = thread_warnings_with_form(&bar, &path, WIDTH, form, TOL);
    assert!(warns.is_empty(), "groove form verdict must be clean: {warns:?}");
    // A 60-degree V verdict on the same flat groove would see rest on the corners.
    let v_warns = thread_warnings(&bar, &path, WIDTH, 60.0, TOL);
    assert!(
        v_warns.iter().any(|w| matches!(w, Warning::Envelope { rest_mm, .. } if *rest_mm > 0.5)),
        "V-form verdict differs from flat groove blade: {v_warns:?}"
    );
}

#[test]
fn multi_start_coarse_lead_oil_groove_with_groove_blade() {
    let bar = flat_groove_bar(WIDTH, DEPTH, &[10.0, 20.0, 30.0, 40.0]);
    let p = params(10.0, DEPTH, WIDTH, 45.0, 5.0);
    let form = ThreadToolForm::GrooveBlade { corner_r: 0.0 };
    let plan = ThreadInfeed { starts: 2, ..ThreadInfeed::default() };
    let path = thread_planned_with_form_in(&bar, &p, form, &plan, None)
        .expect("2-start 20 mm lead oil groove generates");
    assert_eq!(path.threads.len(), 2, "two starts recorded");
    for rec in &path.threads {
        assert!((rec.lead - 20.0).abs() < 1e-6, "each start carries 20 mm lead: {}", rec.lead);
    }
    let warns = thread_warnings_with_form(&bar, &path, WIDTH, form, TOL);
    assert!(warns.is_empty(), "multi-start oil groove verdict must be clean: {warns:?}");
}

#[test]
fn corner_radiused_groove_blade_uses_real_corner_form() {
    let depth = 1.0;
    let bar = round_groove_bar(1.5, depth, &[10.0, 30.0, 50.0]);
    let p = params(LEAD, depth, WIDTH, 55.0, 5.0);
    let form = ThreadToolForm::GrooveBlade { corner_r: 1.5 };
    let path = thread_planned_with_form_in(&bar, &p, form, &ThreadInfeed::default(), None)
        .expect("full-radius 3 mm groove blade generates");
    let warns = thread_warnings_with_form(&bar, &path, WIDTH, form, TOL);
    assert!(warns.is_empty(), "full-radius groove blade matches rounded groove: {warns:?}");
    // A sharp flat blade of the same width gouges the rounded groove's walls.
    let flat_warns = thread_warnings_with_form(&bar, &path, WIDTH, ThreadToolForm::GrooveBlade { corner_r: 0.0 }, TOL);
    assert!(
        flat_warns.iter().any(|w| matches!(w, Warning::Envelope { gouge_mm, .. } if *gouge_mm > 0.2)),
        "flat blade must detect gouge on rounded groove: {flat_warns:?}"
    );
}

#[test]
fn groove_blade_gouges_narrower_or_v_groove() {
    let narrow = flat_groove_bar(1.5, DEPTH, &[10.0, 30.0, 50.0]);
    let p = params(LEAD, DEPTH, WIDTH, 55.0, 5.0);
    let form = ThreadToolForm::GrooveBlade { corner_r: 0.0 };
    let path = thread_planned_with_form_in(&narrow, &p, form, &ThreadInfeed::default(), None)
        .expect("path generates; verdict catches the gouge");
    let warns = thread_warnings_with_form(&narrow, &path, WIDTH, form, TOL);
    assert!(
        warns.iter().any(|w| matches!(w, Warning::Envelope { gouge_mm, .. } if *gouge_mm > 1.0)),
        "3 mm blade must gouge a 1.5 mm groove: {warns:?}"
    );

    let v_bar = v_groove_bar(DEPTH, &[10.0, 30.0, 50.0]);
    let v_path = thread_planned_with_form_in(&v_bar, &p, form, &ThreadInfeed::default(), None)
        .expect("path generates; verdict catches the V-wall gouge");
    let v_warns = thread_warnings_with_form(&v_bar, &v_path, WIDTH, form, TOL);
    assert!(
        v_warns.iter().any(|w| matches!(w, Warning::Envelope { gouge_mm, .. } if *gouge_mm > 1.0)),
        "3 mm flat blade must gouge a 60-degree V groove: {v_warns:?}"
    );
}

#[test]
fn groove_blade_refuses_flank_infeed_oversize_width_and_bad_corner() {
    let bar = flat_groove_bar(WIDTH, DEPTH, &[10.0, 30.0, 50.0]);
    let form = ThreadToolForm::GrooveBlade { corner_r: 0.0 };
    let p = params(LEAD, DEPTH, WIDTH, 55.0, 5.0);

    let flank = ThreadInfeed { method: InfeedMethod::Flank, flank_angle: 29.5, ..ThreadInfeed::default() };
    let err = thread_planned_with_form_in(&bar, &p, form, &flank, None).unwrap_err().to_string();
    assert!(err.contains("radial infeed"), "flank infeed refused for groove blade: {err}");

    let tight = params(2.5, DEPTH, WIDTH, 55.0, 5.0);
    let err = thread_planned_with_form_in(&bar, &tight, form, &ThreadInfeed::default(), None).unwrap_err().to_string();
    assert!(err.contains("grooving blade") && err.contains("pitch"), "blade wider than pitch refused: {err}");

    let bad_corner = ThreadToolForm::GrooveBlade { corner_r: 2.0 };
    let err = thread_planned_with_form_in(&bar, &p, bad_corner, &ThreadInfeed::default(), None).unwrap_err().to_string();
    assert!(err.contains("corner radius"), "oversize corner radius refused: {err}");
}

#[test]
fn blade_corner_scan_catches_interior_chord_gouge() {
    use camcraft_motion::turning::revolve::{lattice, scan, BandMove, Floor};
    let pts = vec![(0.0, 5.0), (0.875, 5.169_281_086), (1.0, 5.5)];
    let sg = vec![
        (0.0, 0.875, 5.0, (5.169_281_086 - 5.0) / 0.875),
        (0.875, 1.0, 5.169_281_086, (5.5 - 5.169_281_086) / 0.125),
    ];
    let mv = BandMove {
        a: 0.0,
        b: 0.0,
        tip: 5.0,
        at: 0,
        floor: Floor::BladeCorner { flat_half: 0.5, corner_r: 0.5 },
        half: 1.0,
    };
    let (win, lat) = lattice(&pts, &[mv]);
    let mv = BandMove {
        a: 0.0,
        b: 0.0,
        tip: 5.0,
        at: 0,
        floor: Floor::BladeCorner { flat_half: 0.5, corner_r: 0.5 },
        half: 1.0,
    };
    let (gouge, _rest) = scan(&sg, &[mv], win, &lat, (0.10, 0.10), 0.0, true, (None, 0.0));
    let g = gouge.expect("interior arc gouge past 0.10 tol must be caught");
    assert!(g.mm > 0.10, "expected the interior peak above 0.10, got {}", g.mm);
}
