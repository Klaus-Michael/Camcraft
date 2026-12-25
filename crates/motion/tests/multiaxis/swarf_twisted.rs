//! The twisted-ruling law of the swarf kinds (#5793): a blade lofted
//! with straight rulings between a rectangle and the same rectangle
//! turned about Z. Each side is a hyperbolic paraboloid - ruled, not
//! developable: no principal curvature vanishes, and the ruling is an
//! asymptotic direction. Before #5793 the field analysis refused it as
//! "no ruling to follow". What is measured here: the field reads the
//! standing ruling of each side facet; swarf poses the tool on it; the
//! FLANK of every posed cut is in air to the tolerance, at the move
//! ends and BETWEEN them, by sweeps this suite runs itself
//! (`swarf_twisted_sweep`; not the stamp's proof and not the guard's);
//! the twist is said in the notes; and a twist no lift can clear
//! refuses by name.
//!
//! Provenance: the fixture is the reported part's blade (made-up
//! dimensions), built in code as four bilinear patches and a cap. The
//! flank error of a cylinder on a non-developable ruled surface is the
//! published flank-milling analysis (Liu, Computer-Aided Design 27,
//! 1995). Written from our own design notes only.
//!
//! Gate map (M4.4): covers camcraft_motion::multiaxis (ruling, twist,
//! stamp_twist, swarf).
//! Lane shape (M4.4): the swarfed blade runs well under a minute in
//! debug (the stamp and the guard each sweep every posed move); the
//! other tests run in seconds.

use camcraft_motion::finishing3d::{Finish3DParams, FinishPattern, GapLink};
use camcraft_motion::geometry::{Point3, Triangle};
use camcraft_motion::machining2d::GenError;
use camcraft_motion::multiaxis::{ruling, swarf5d, AxisControl};

use super::ruling::STACK;
use super::swarf_twisted_sweep::{sweep, sweep_between};

pub(super) const R: f64 = 3.0;
const TOL: f64 = 0.05;
const Z0: f64 = 10.0;

pub(super) fn p3(x: f64, y: f64, z: f64) -> Point3 {
    Point3::new(x, y, z)
}

fn finish(top_z: f64, bottom_z: f64) -> Finish3DParams {
    Finish3DParams {
        gap_link: GapLink::Jump,
        pattern: FinishPattern::Waterline,
        stepover: None,
        tool_diameter: 2.0 * R,
        tolerance: TOL,
        chord_tolerance: None,
        clearance_z: top_z + 20.0,
        retract_z: None,
        top_z,
        bottom_z,
        feed: 800.0,
        plunge_feed: 200.0,
        climb: true,
        ramp: false,
        min_step: None,
        ramp_angle: 45.0,
        entry_ramp: false,
        steep_stepover: None,
        pencil_reference: None,
        waterlines: true,
    }
}

/// The blade: a `2*hx` by `2*hy` rectangle at `Z0`, the same rectangle
/// turned `turn_deg` about Z at `Z0 + height`, joined by straight
/// rulings, with a flat cap. Returns the facets and, per facet, the
/// exact ruling through its centroid (`None` on the cap).
fn blade(hx: f64, hy: f64, height: f64, turn_deg: f64, step: f64) -> (Vec<Triangle>, Vec<Option<Point3>>) {
    let (sn, cs) = turn_deg.to_radians().sin_cos();
    let corners = [(-hx, -hy), (hx, -hy), (hx, hy), (-hx, hy)];
    let top = |x: f64, y: f64| (cs * x - sn * y, sn * x + cs * y);
    let nv = (height / step).ceil().max(2.0) as usize;
    let (mut facets, mut exact) = (Vec::new(), Vec::new());
    for k in 0..4 {
        let (a, b) = (corners[k], corners[(k + 1) % 4]);
        let len = ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2)).sqrt();
        let nu = (len / step).ceil().max(2.0) as usize;
        let at = |u: f64, v: f64| {
            let (bx, by) = (a.0 + (b.0 - a.0) * u, a.1 + (b.1 - a.1) * u);
            let (tx, ty) = top(bx, by);
            p3(bx + (tx - bx) * v, by + (ty - by) * v, Z0 + height * v)
        };
        let line = |u: f64| {
            let d = at(u, 1.0) - at(u, 0.0);
            let l = d.dot(d).sqrt();
            p3(d.x / l, d.y / l, d.z / l)
        };
        for i in 0..nu {
            for j in 0..nv {
                let (u0, u1) = (i as f64 / nu as f64, (i + 1) as f64 / nu as f64);
                let (v0, v1) = (j as f64 / nv as f64, (j + 1) as f64 / nv as f64);
                let (q00, q10, q11, q01) = (at(u0, v0), at(u1, v0), at(u1, v1), at(u0, v1));
                facets.push(Triangle::new(q00, q10, q11));
                exact.push(Some(line((u0 + 2.0 * u1) / 3.0)));
                facets.push(Triangle::new(q00, q11, q01));
                exact.push(Some(line((2.0 * u0 + u1) / 3.0)));
            }
        }
    }
    let (nx, ny) = ((2.0 * hx / step).ceil().max(2.0) as usize, (2.0 * hy / step).ceil().max(2.0) as usize);
    let cap = |i: usize, j: usize| {
        let (x, y) = top(-hx + 2.0 * hx * i as f64 / nx as f64, -hy + 2.0 * hy * j as f64 / ny as f64);
        p3(x, y, Z0 + height)
    };
    for i in 0..nx {
        for j in 0..ny {
            let (a, b, c, d) = (cap(i, j), cap(i + 1, j), cap(i + 1, j + 1), cap(i, j + 1));
            facets.push(Triangle::new(a, b, c));
            exact.push(None);
            facets.push(Triangle::new(a, c, d));
            exact.push(None);
        }
    }
    (facets, exact)
}

fn err_text(e: GenError) -> String {
    match e {
        GenError::Invalid(s) | GenError::Empty(s) | GenError::Model(s) => s,
        GenError::At { msg, .. } | GenError::Ghosted { msg, .. } | GenError::Field { msg, .. } => msg,
        GenError::Geo(g) => g.to_string(),
        GenError::Cancelled => GenError::Cancelled.to_string(),
    }
}

pub(super) fn deg_between(a: Point3, b: Point3) -> f64 {
    let (la, lb) = (a.dot(a).sqrt(), b.dot(b).sqrt());
    (a.dot(b) / (la * lb)).clamp(-1.0, 1.0).acos().to_degrees()
}

/// A circular tube about the X axis: the developable blade of the
/// ruling suite.
fn tube_about(n_circ: usize, n_x: usize, radius: f64, x_len: f64) -> Vec<Triangle> {
    let v = |j: usize, i: usize| {
        let th = std::f64::consts::TAU * j as f64 / n_circ as f64;
        p3(-x_len + 2.0 * x_len * i as f64 / n_x as f64, radius * th.cos(), radius * th.sin())
    };
    let mut t = Vec::new();
    for j in 0..n_circ {
        for i in 0..n_x {
            let (a, b, c, d) = (v(j, i), v(j + 1, i), v(j + 1, i + 1), v(j, i + 1));
            t.push(Triangle::new(a, b, c));
            t.push(Triangle::new(a, c, d));
        }
    }
    t
}

#[test]
fn a_twisted_blade_reads_the_ruling_that_stands_with_each_side() {
    let (facets, exact) = blade(30.0, 3.0, 40.0, 30.0, 2.0);
    let f = ruling::analyze(&facets).expect("a blade with straight rulings is a ruled surface");
    assert_eq!(f.twist.len(), facets.len(), "one twisted verdict per facet");
    assert!(f.ruled.iter().all(|&b| !b), "a saddle facet claimed a developable ruling");
    let (mut sides, mut held, mut worst) = (0usize, 0usize, 0.0f64);
    for (tw, ex) in f.twist.iter().zip(&exact) {
        let Some(ex) = ex else {
            assert!(tw.is_none(), "the flat cap claimed a twisted ruling");
            continue;
        };
        sides += 1;
        let Some(d) = tw else { continue };
        held += 1;
        assert!(d[2] > 0.0, "a standing ruling points up, got {d:?}");
        worst = worst.max(deg_between(p3(d[0], d[1], d[2]), *ex));
    }
    assert!(held * 10 >= sides * 8, "only {held}/{sides} side facets hold the ruling");
    assert!(worst < 8.0, "a read ruling stands {worst:.1} deg off the true one");
    // The middle of a long side: the normal turns 30 deg over 60 mm of
    // the level line, and by the same Gaussian curvature about the
    // standing one - a rate near 0.5 deg/mm, and a flank error that a
    // 0.05 mm tolerance cannot carry over the blade's height.
    let rate = f.twist_rate.to_degrees();
    assert!((0.2..1.2).contains(&rate), "twist rate {rate:.3} deg/mm");
    assert!(f.flank_error(R, 40.0) > TOL, "flank error {}", f.flank_error(R, 40.0));
}


#[test]
fn a_twisted_blade_is_swarfed_with_every_flank_in_air() {
    // The reported blade at half size (debug lane): the same 30 deg
    // turn over half the height, so twice the twist rate.
    let (facets, exact) = blade(15.0, 3.0, 20.0, 30.0, 1.5);
    let p = finish(Z0 + 20.0, Z0);
    let c = AxisControl { lead_deg: 0.0, lag_deg: 0.0, max_tilt_deg: Some(60.0) };
    let got = match swarf5d(&facets, &p, &c, &STACK) {
        Ok(t) => t,
        Err(e) => panic!("the twisted blade was refused: {}", err_text(e)),
    };
    assert!(got.all_finite());
    assert!(
        got.notes.iter().any(|n| n.contains("twisted") && n.contains("deg/mm")),
        "the twist was not said: {:?}",
        got.notes
    );
    let s = sweep(&facets, &exact, &got, TOL, 7, 40.0);
    eprintln!(
        "posed {}, swept {}, on the ruling {}, deepest flank {:.4} mm, notes {:?}",
        s.posed, s.swept, s.on_ruling, s.deepest, got.notes
    );
    assert!(s.posed > 200, "only {} posed cuts over a whole blade", s.posed);
    assert!(s.on_ruling * 10 > s.swept * 8, "only {} of {} swept poses lie with the ruling", s.on_ruling, s.swept);
    // Between the move ends (#6232 on this blade): two proved end poses
    // say nothing of the poses the control holds on the way. With the
    // stations alone proved, the guard refused this blade: an entry
    // plunge that came down off the plan's line stood 0.023 mm past the
    // tolerance, and so did turns of 1 to 6 degrees between two proved
    // poses a millimetre or less apart. The stamp now proves the
    // way to each pose; this reads the posted program itself, over the
    // blade's height and a ball above it.
    let b = sweep_between(&facets, &got, TOL, 5, 24.0);
    eprintln!("between the ends: swept {}, widest turn {:.1} deg, deepest flank {:.4} mm", b.swept, b.widest, b.deepest);
    assert!(b.swept > 100, "only {} posed cuts swept between their ends", b.swept);
    assert!(b.widest > 1.0, "no swept cut turns its pose: the sweep between the ends read nothing");
}

#[test]
fn a_twist_too_fast_for_the_flank_refuses_by_name() {
    // The Prime Directive on a twist the flank cannot carry: the same
    // blade turned 60 degrees over its 20 mm (the normal turns near
    // 2.6 deg/mm). At the blade's ends no lift of the ladder proves the
    // flank in air, and the program is refused by name - nothing is
    // posed, and the refusal says where and why.
    let (facets, _) = blade(15.0, 3.0, 20.0, 60.0, 1.5);
    let f = ruling::analyze(&facets).expect("a blade with straight rulings is a ruled surface");
    assert!(f.twist.iter().flatten().count() * 10 > facets.len() * 8, "the field read no twisted ruling");
    assert!(f.flank_error(R, 20.0) > 10.0 * TOL, "flank error {}", f.flank_error(R, 20.0));
    let p = finish(Z0 + 20.0, Z0);
    match swarf5d(&facets, &p, &AxisControl::default(), &STACK) {
        Ok(t) => panic!("a flank that cannot lie on this blade was posed ({} moves)", t.moves.len()),
        Err(e) => {
            let s = err_text(e);
            assert!(
                s.contains("twisted") && s.contains("refused") && s.contains("swarf pose at move"),
                "the refusal does not name the twist: {s}"
            );
        }
    }
}

#[test]
fn a_developable_blade_holds_no_twisted_ruling() {
    // The tube of the ruling suite: one principal curvature vanishes,
    // the field is the developable one, as before - the twisted law
    // claims nothing on it.
    let f = ruling::analyze(&tube_about(32, 8, 12.0, 30.0)).expect("a tube about X is a ruled surface");
    assert!((f.ux - 1.0).abs() < 1e-9 && f.uy.abs() < 1e-9, "got ({}, {})", f.ux, f.uy);
    assert!(f.twist.is_empty() && f.twist_rate == 0.0 && f.flank_error(R, 40.0) == 0.0);
}
