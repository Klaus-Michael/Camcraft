//! #7472: with no stepdown, Rotary Parallel's program (moves, notes,
//! every field) is that of `main` before the stepdown, bit for bit -
//! proved inside ONE run, so it holds on every host whatever its
//! `sin`/`cos` return (the stored digest it replaces was bound to the
//! host's floating point: red on macOS arm64 with the kernel unchanged).
//!
//! **Why the references are faithful.** The stepdown changed the
//! no-stepdown path in two places only, both moves without an edit:
//! - the link, pose and note tail of `rotary_parallel_about` went into
//!   [`Laid::linked`], the plan's fields carried in [`Laid`];
//! - the grown-ball params of `rotary_parallel_leave_avoiding` went
//!   into `rotary_leave::grown_finish`.
//!
//! The head of `rotary_parallel_about` is now `rotary_parallel_laid`,
//! its lines unedited (only its signature and its return), and every
//! other line of the leave entry is main's. [`reference_about`] and
//! [`reference_leave`] are main's own bodies of those two functions
//! (origin/main c25314ad66: after #7493's "Do not touch" and #7207's
//! `extend_notes_to`), copied line
//! for line over the same pieces they called there; only the tail's
//! locals are read off the [`Laid`] the shared head returns, and the
//! band check that closes the leave entry is left out because every
//! case states no radial band (the reference asserts it). The entries under test
//! are compared with them on the Debug text of the whole program: an
//! `f64`'s Debug text is its shortest round-trip form, so equal text is
//! equal bits, `-0.0` included.
//!
//! Provenance: our own fixtures and our own kernel's code.

use crate::cl::{TiltedFrame, Toolpath};
use crate::finishing3d::{Finish3DParams, FinishPattern, GapLink};
use crate::geometry::{Point3, Triangle};
use crate::machining2d::GenError;
use crate::tools::ToolGeom;
use crate::verify::{AvoidItem, AvoidSpec, Cutter};

use super::super::super::axis::{self, Axis};
use super::super::super::radial::RadialHeights;
use super::super::super::rotary_leave::{check_leave, grown_keepout, with_leave};
use super::super::super::tilt::AxisControl;
use super::super::super::{rotary_avoid, rotary_leave, rotary_links};
use super::super::{posed, rotary_parallel_laid, to_world};

/// main's `rotary_parallel_about`: the shared head, then main's tail
/// verbatim.
#[allow(clippy::too_many_arguments)]
fn reference_about(
    facets: &[Triangle],
    stock: Option<&[Triangle]>,
    picked: Option<&[Triangle]>,
    ax: Axis,
    p: &Finish3DParams,
    c: &AxisControl,
    (radial, avoid): (RadialHeights, Option<&AvoidSpec>),
) -> Result<Toolpath, GenError> {
    let l = rotary_parallel_laid(facets, stock, picked, ax, p, c, radial)?;
    let (f, ax, local, base, window, clear, hop, r): (TiltedFrame, Axis, _, _, _, _, _, _) =
        (l.f, l.ax, l.local, l.base, l.window, l.clear, l.hop, l.r);
    let span = window.as_ref().map_or((f64::NEG_INFINITY, f64::INFINITY), |w| (w.lo, w.hi));
    let rho = rotary_links::local_rho_max(&local);
    let ramp = p.entry_ramp.then_some(rotary_links::Ramp { deg: p.ramp_angle, facets: &local, tol: p.tolerance, span });
    let relink = |b: &Toolpath| rotary_links::radial_relink(b, r, clear, hop, rho, p.feed, p.plunge_feed, ramp);
    let base = rotary_avoid::laid(avoid, (r, &f), base, relink).map_err(|e| to_world(e, &f, &ax, c, r))?;
    let mut out = posed(&f, &base, &ax, c, r)?;
    base.extend_notes_to(&mut out);
    for e in window.iter().flat_map(|w| &w.ends) {
        let at = f.to_world(Point3::new(e.station, 0.0, 0.0));
        out.notes.push(format!(
            "Rotary Parallel: the stock goes on {:.3} mm past the end of the model at ({:.3}, {:.3}, {:.3}) - that end face is left, and the tool stops at its plane",
            e.beyond, at.x, at.y, at.z
        ));
    }
    Ok(out)
}

/// main's `rotary_parallel_leave_avoiding`, line for line, its
/// `rotary_parallel_over_stated_avoiding` (a plain forward on main)
/// read as [`reference_about`]; every case states no radial band.
#[allow(clippy::too_many_arguments)]
fn reference_leave(
    facets: &[Triangle],
    stock: Option<&[Triangle]>,
    ax: Axis,
    p: &Finish3DParams,
    c: &AxisControl,
    (s, avoid): (f64, Option<&AvoidSpec>),
) -> Result<Toolpath, GenError> {
    const KIND: &str = "Rotary Parallel";
    let (picked, radial) = (None, RadialHeights::default());
    check_leave(KIND, s)?;
    if s == 0.0 {
        return reference_about(facets, stock, picked, ax, p, c, (radial, avoid));
    }
    crate::finishing3d::scallop_ceiling(p)?;
    let band = super::super::super::radial_band::band_window(&radial, KIND)?;
    assert!(band.is_none(), "the reference states no band");
    let r = p.tool_diameter * 0.5;
    let tolerance = match p.stepover {
        None if r > 0.0 => p.tolerance * r / (r + s),
        _ => p.tolerance,
    };
    let q = Finish3DParams { tool_diameter: p.tool_diameter + 2.0 * s, tolerance, ..*p };
    let lower = |v: f64| (v - s).max(0.0);
    let trimmed = RadialHeights { top: radial.top.map(lower), bottom: radial.bottom.map(lower), ..radial };
    let keep = avoid.map(|a| grown_keepout(a, s));
    with_leave(KIND, s, || reference_about(facets, stock, picked, ax, &q, c, (trimmed, keep.as_ref())))
}

/// A solid of revolution about +x from `(rho, x)` stations.
fn revolved(meridian: &[(f64, f64)], n: usize) -> Vec<Triangle> {
    let v = |j: usize, r: f64, x: f64| {
        let th = std::f64::consts::TAU * j as f64 / n as f64;
        Point3::new(x, r * th.cos(), r * th.sin())
    };
    let mut t = Vec::new();
    for seg in meridian.windows(2) {
        let ((ra, xa), (rb, xb)) = (seg[0], seg[1]);
        for j in 0..n {
            let (a1, a2, b1, b2) = (v(j, ra, xa), v(j + 1, ra, xa), v(j, rb, xb), v(j + 1, rb, xb));
            if ra <= 1e-12 {
                t.push(Triangle::new(a1, b2, b1));
            } else if rb <= 1e-12 {
                t.push(Triangle::new(a1, a2, b2));
            } else {
                t.push(Triangle::new(a1, a2, b2));
                t.push(Triangle::new(a1, b2, b1));
            }
        }
    }
    t
}

fn finish() -> Finish3DParams {
    Finish3DParams {
        gap_link: GapLink::Jump,
        pattern: FinishPattern::Waterline,
        stepover: Some(1.0),
        tool_diameter: 4.0,
        tolerance: 0.05,
        chord_tolerance: None,
        clearance_z: 20.0,
        retract_z: None,
        top_z: 7.0,
        bottom_z: -7.0,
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

/// The stepped bar's d8 neck skin over stations 7..11 on its +z side,
/// protected with the real 4 mm ball at 0.3 mm (plus `s`, as the app's
/// spec carries the allowance).
fn neck_patch(bar: &[Triangle], s: f64) -> AvoidSpec {
    let tris: Vec<Triangle> = bar
        .iter()
        .filter(|t| {
            let g = Point3::new((t.a.x + t.b.x + t.c.x) / 3.0, (t.a.y + t.b.y + t.c.y) / 3.0, (t.a.z + t.b.z + t.c.z) / 3.0);
            g.x > 7.0 && g.x < 11.0 && g.y.hypot(g.z) > 3.5 && g.y.atan2(g.z).abs() < 0.5
        })
        .copied()
        .collect();
    assert!(!tris.is_empty(), "the patch has facets");
    let g = ToolGeom { radius: 2.0, nose_radius: 0.0, flute_len: 20.0, shank_radius: 2.0, shank_len: 20.0, holder_radius: 8.0, holder_len: 20.0 };
    AvoidSpec { items: vec![AvoidItem { label: "neck".into(), tris, edges: Vec::new() }], cutter: Cutter { corner_r: 2.0, ..Cutter::flat(&g) }, clearance: 0.3 + s }
}

/// One run: the stock, the params, the pose law, the stock to leave
/// and the "Do not touch" items.
type Case<'a> = (Option<&'a [Triangle]>, &'a Finish3DParams, &'a AxisControl, f64, Option<&'a AvoidSpec>);

#[test]
fn with_no_stepdown_the_moves_are_those_of_main() {
    let p = finish();
    let quiet = AxisControl::default();
    let lag = AxisControl { lag_deg: 3.0, ..AxisControl::default() };
    let ramp = Finish3DParams { entry_ramp: true, ..p };
    let fine = Finish3DParams { stepover: None, ..p };
    let bar = revolved(&[(0.0, 0.0), (6.0, 0.0), (6.0, 4.0), (4.0, 6.0), (4.0, 12.0), (0.0, 12.0)], 48);
    let blank = revolved(&[(0.0, 0.0), (8.0, 0.0), (8.0, 12.0), (0.0, 12.0)], 48);
    let ax = axis::fit(&bar).expect("the laid bar's axis");
    let (keep0, keep3) = (neck_patch(&bar, 0.0), neck_patch(&bar, 0.3));
    let cases: [Case<'_>; 8] = [
        (None, &p, &quiet, 0.0, None),
        (Some(&blank), &p, &quiet, 0.0, None),
        (Some(&blank), &p, &quiet, 0.3, None),
        (Some(&blank), &p, &lag, 0.3, None),
        (Some(&blank), &ramp, &quiet, 0.0, None),
        (Some(&blank), &fine, &quiet, 0.3, None),
        (Some(&blank), &p, &quiet, 0.0, Some(&keep0)),
        (Some(&blank), &p, &quiet, 0.3, Some(&keep3)),
    ];
    for (k, (stock, q, c, s, avoid)) in cases.into_iter().enumerate() {
        let want = reference_leave(&bar, stock, ax, q, c, (s, avoid)).expect("main's one pass plans");
        let got = rotary_leave::rotary_parallel_leave_avoiding(&bar, stock, None, ax, q, c, RadialHeights::default(), (s, avoid))
            .expect("the one pass plans");
        assert!(!got.moves.is_empty(), "case {k}: the one pass cuts");
        assert_eq!(format!("{got:?}"), format!("{want:?}"), "case {k}: the no-stepdown program is main's, bit for bit");
    }
}

#[test]
fn the_keep_out_cases_do_trim_the_one_pass() {
    // The "Do not touch" cases above are not the plain pass again: the
    // patch trims it, so they read the keep-out through `Laid::linked`.
    let (p, c) = (finish(), AxisControl::default());
    let bar = revolved(&[(0.0, 0.0), (6.0, 0.0), (6.0, 4.0), (4.0, 6.0), (4.0, 12.0), (0.0, 12.0)], 48);
    let blank = revolved(&[(0.0, 0.0), (8.0, 0.0), (8.0, 12.0), (0.0, 12.0)], 48);
    let ax = axis::fit(&bar).expect("the laid bar's axis");
    let keep = neck_patch(&bar, 0.0);
    let run = |a: Option<&AvoidSpec>| {
        rotary_leave::rotary_parallel_leave_avoiding(&bar, Some(&blank), None, ax, &p, &c, RadialHeights::default(), (0.0, a))
            .expect("the one pass plans")
    };
    assert_ne!(format!("{:?}", run(Some(&keep)).moves), format!("{:?}", run(None).moves), "the patch trims the pass");
}
