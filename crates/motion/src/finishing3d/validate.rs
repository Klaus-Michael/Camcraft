//! Split from `finishing3d/params.rs` for the 400-line law; validation
//! and spacing laws only.
//!
//! Provenance: standard ball-end cusp geometry; no vendor material consulted.

use crate::geometry::Triangle;
use crate::machining2d::GenError;

use super::params::Finish3DParams;

/// The stepdown the scallop law prescribes: the small-cusp height
/// `Δz²/(8 r cos²α) ≈ tol` for `α ≤ 45°` gives `Δz = 2√(r·tol)`. At the
/// 45° worst case the rings are `√2·Δz = √(8·r·tol)` apart along the
/// wall, the auto stepover's spacing, so they leave the same cusp a
/// little ABOVE `tol` by the exact law (#5907, see `scallop_stepover`;
/// `1.056·tol` at `tol/r = 0.1`); steeper walls leave less.
/// This is the ladder's CEILING (M13.9): `ladder::levels` reads the
/// part's own slopes and tightens below it on ground shallower than
/// 45°, never above it. Non-finite or non-positive inputs collapse to
/// 0.0, which the caller's level law turns into a clean refusal.
#[must_use]
pub fn scallop_stepdown(r: f64, tol: f64) -> f64 {
    if !(r.is_finite() && tol.is_finite()) || r <= 0.0 || tol <= 0.0 {
        return 0.0;
    }
    2.0 * (r * tol).sqrt()
}

/// The raster stepover the same scallop law prescribes sideways: two
/// Z-following ball paths whose tangent centers are `s·sec α` apart in
/// the plane normal to the pass leave a cusp `≈ (s·sec α)²/(8r)` on a
/// facet tilted `α` from horizontal, so `s = √(8·r·tol)·cos α` puts
/// the cusp near `tol`. The caller multiplies by the model's smallest
/// shallow `m_z` - one law, the tilt's worst case. Non-positive or
/// non-finite inputs collapse to 0.0 like the stepdown's.
///
/// #5907: this is the small-cusp form, and the cusp it leaves is a
/// little ABOVE `tol`, never below. The exact cusp of two balls `s`
/// apart on a flat floor is `h = r − √(r² − s²/4)`; with this `s` it is
/// `1.005·tol` at `tol/r = 0.01`, `1.056·tol` at `0.1` and `1.172·tol`
/// at `0.25`, and it nears `2·tol` as `tol` nears the `r/2` ceiling of
/// `scallop_ceiling` (`h/tol = (1 − √(1 − 2·tol/r))·r/tol`). The error
/// leaves material on a flat floor, it never gouges. The exact stepover
/// `2·√(tol·(2r − tol))` would change every posted 3D finishing
/// program, so it waits for the maintainer
/// (docs/decisions/5907-scallop-cusp-doc.md); the test `scallop_cusp`
/// pins the numbers above.
#[must_use]
pub fn scallop_stepover(r: f64, tol: f64) -> f64 {
    if !(r.is_finite() && tol.is_finite()) || r <= 0.0 || tol <= 0.0 {
        return 0.0;
    }
    (8.0 * r * tol).sqrt()
}

/// Where a raster line spacing comes from (#6371): the stated stepover
/// (an override) or the cusp height through the scallop law.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpacingSource {
    /// The operation states a stepover; the cusp height is not read.
    Override,
    /// No stepover is stated; the scallop law reads the cusp height.
    CuspHeight,
}

/// The one rule for a raster pass's line spacing: the stated stepover
/// wins, else `scallop_stepover(r, cusp_tol) * mz_min`. The generator
/// and the page's source note both call it, so the note cannot name a
/// source the path does not use.
#[must_use]
pub fn line_spacing(stated: Option<f64>, r: f64, cusp_tol: f64, mz_min: f64) -> (SpacingSource, f64) {
    match stated {
        Some(s) => (SpacingSource::Override, s),
        None => (SpacingSource::CuspHeight, scallop_stepover(r, cusp_tol) * mz_min),
    }
}

/// The scallop law's reach ceiling (M13.9, #37): the spacing at which
/// the cusp formula `h = r − √(r² − (s/2)²)` stops describing a cusp.
/// At `s = 2r` the two balls only touch and `h = r`; past it they never
/// meet and the strip between them is uncut ground, not a scallop. So
/// a stated `stepover` or `steep_stepover` at or past the ball
/// diameter is refused by name, never generated into a path whose
/// verdict would read a "cusp" a full radius tall. The tolerance has
/// the same ceiling through the auto law: `√(8·r·tol)` - the small-cusp
/// form of the formula above - reaches `2r` at `tol = r/2`, so a
/// tolerance at or past half the ball radius is refused too (the
/// exact formula never lets a cusp reach that tall short of `s = √3·r`;
/// such a "tolerance" is no finishing promise). Inputs below the
/// ceiling are untouched: no clamp, no rounding.
pub(crate) fn scallop_ceiling(p: &Finish3DParams) -> Result<(), GenError> {
    scallop_ceiling_of(p.tool_diameter, p.stepover, p.steep_stepover, p.tolerance)
}

/// [`scallop_ceiling`] on the bare numbers, so the page's spacing note
/// asks the same check the generator runs (#6371).
fn scallop_ceiling_of(d: f64, stepover: Option<f64>, steep_stepover: Option<f64>, tolerance: f64) -> Result<(), GenError> {
    for (name, s) in [("stepover", stepover), ("steep stepover", steep_stepover)] {
        if let Some(s) = s
            && s >= d
        {
            return Err(GenError::Invalid(format!(
                "3D finish {name} {s} mm reaches the scallop ceiling: passes a ball diameter ({d} mm) apart leave uncut ground, not a cusp"
            )));
        }
    }
    if tolerance >= d / 4.0 {
        return Err(GenError::Invalid(format!(
            "3D finish tolerance {} mm reaches the scallop ceiling: at half the ball radius ({} mm) the scallop stepover is a full ball diameter",
            tolerance,
            d / 4.0
        )));
    }
    Ok(())
}

/// The numbers a line spacing needs: a finite positive ball diameter and
/// cusp height, and a stated stepover that is finite and positive.
fn spacing_numbers_ok(d: f64, tolerance: f64, stepover: Option<f64>) -> bool {
    d.is_finite() && d > 0.0 && tolerance.is_finite() && tolerance > 0.0 && stepover.is_none_or(|s| s.is_finite() && s > 0.0)
}

/// Whether the generator accepts this spacing's numbers (#6371): the
/// same finite-positive terms and scallop ceiling that [`validate`]
/// runs, the steep stepover included (it is checked for every pattern).
/// The page shows a spacing figure only when this holds.
#[must_use]
pub fn spacing_accepted(tool_diameter: f64, cusp_height: f64, stepover: Option<f64>, steep_stepover: Option<f64>) -> bool {
    spacing_numbers_ok(tool_diameter, cusp_height, stepover)
        && steep_stepover.is_none_or(|s| s.is_finite() && s > 0.0)
        && scallop_ceiling_of(tool_diameter, stepover, steep_stepover, cusp_height).is_ok()
}

/// The chord budget the fitted lines and arcs ride, mm (#4627). A
/// stated `chord_tolerance` is the largest fit error a fitted line or
/// arc may leave against the model, the 2D tolerance's grammar - but
/// never coarser than the quarter-cusp envelope: the return is
/// `min(stated, tolerance * 0.25)` (#5073), so no caller - the ring
/// fits, the shadow march, the raster, the polar family, morph, drape
/// or flow - can ride a stated chord past the cap the ring arc fit
/// and the march's chord bisection have always taken. A stated FINER
/// chord takes effect: the cap only ceilings, it never coarsens.
/// Absent - every file before #4627 and every op at Auto - rides the
/// cusp height's own split of today: a quarter of it, so the emitted
/// moves do not move. A non-finite or non-positive stated value loses
/// to the derived one here; `validate` refuses it by name first, this
/// is the belt.
#[must_use]
pub fn chord_budget(p: &Finish3DParams) -> f64 {
    let stated = match p.chord_tolerance {
        Some(c) if c.is_finite() && c > 0.0 => c,
        _ => p.tolerance * 0.25,
    };
    stated.min(p.tolerance * 0.25)
}

/// The most a march may give a chord at its middle, mm: half of the stock
/// simulation's `DEV_TOL` (0.01 mm).
///
/// The march tests a chord at its middle. A convex fold beside the middle
/// can stand up to twice as deep in the chord, and the program check holds
/// a cut deeper than `DEV_TOL`. So half of it is the simulator's law, not
/// the finish promise: it caps a stated #4627 chord tolerance too.
pub const MARCH_CHORD_CAP: f64 = 0.005;

/// The chord budget of every curve that walks the march (`march.rs`), mm:
/// [`chord_budget`], never more than [`MARCH_CHORD_CAP`]. Each family
/// reads it here (#8191): the raster alone had the cap, and the program
/// check held the radial, spiral, contour and flow curves for chords that
/// their own budget allowed. At a tolerance of 0.02 mm or finer the
/// quarter is under the cap, and the two budgets are the same number.
#[must_use]
pub fn march_chord_budget(p: &Finish3DParams) -> f64 {
    chord_budget(p).min(MARCH_CHORD_CAP)
}

/// The adaptive march's refinement floor, mm: `delta0/4096` by its
/// own right (the quarter-chord bisection has to stop SOMEWHERE),
/// raised - never lowered - by an explicit `min_step`. A NaN floor
/// loses to the auto floor by `f64::max`'s own law, so a nonsense
/// number can never freeze the march; an over-tall floor simply
/// turns refinement off, which is legal coarse ground.
#[must_use]
pub(super) fn refinement_floor(delta0: f64, min_step: Option<f64>) -> f64 {
    let auto = delta0 / 4096.0;
    match min_step {
        Some(s) => auto.max(s),
        None => auto,
    }
}

/// Unit directions of the convex scan. The count follows the
/// disk-chord law: the scan's worst miss is a disk sagitta at most
/// `r(1 − cos(π/N))`, held under `tol/2` (the other half of the
/// budget belongs to the stepdown scallop).
pub(super) fn dirs(r: f64, tol: f64) -> Vec<(f64, f64)> {
    let want = std::f64::consts::PI * (2.0 * r / tol).sqrt();
    let n = (want.ceil() as usize).clamp(128, 16384);
    (0..n)
        .map(|k| {
            let a = std::f64::consts::TAU * k as f64 / n as f64;
            (a.cos(), a.sin())
        })
        .collect()
}

/// The shared numeric gate every 3D finish reads before touching
/// geometry. Messages say "3D finish", not one strategy's name - the
/// check belongs to both.
pub(super) fn validate(p: &Finish3DParams, facets: &[Triangle]) -> Result<(), GenError> {
    if !(spacing_numbers_ok(p.tool_diameter, p.tolerance, p.stepover)
        && p.feed.is_finite()
        && p.feed > 0.0
        && p.plunge_feed.is_finite()
        && p.plunge_feed > 0.0
        && p.clearance_z.is_finite()
        && p.top_z.is_finite()
        && p.bottom_z.is_finite()
        && p.steep_stepover.is_none_or(|s| s.is_finite() && s > 0.0)
        // #4627: the stated chord tolerance is its own number, so it
        // carries its own finite-positive check; absent rides the
        // cusp height's quarter split and needs none.
        && p.chord_tolerance.is_none_or(|c| c.is_finite() && c > 0.0)
        && p.pencil_reference.is_none_or(|d| d.is_finite() && d > 0.0)
        && p.retract_z.is_none_or(|rz| rz.is_finite())
        && p.min_step.is_none_or(|s| s.is_finite() && s > 0.0)
        // The ramp angle is refused OUTSIDE (0, 90) even while
        // `ramp` is off - an unreachable promise is not an inert
        // number, it is a lie waiting for the checkbox.
        && (0.0..90.0).contains(&p.ramp_angle))
    {
        return Err(GenError::Invalid(
            "3D finish needs finite positive tool, tolerance, feeds, heights and surface-finish numbers".into(),
        ));
    }
    scallop_ceiling(p)?;
    if facets.is_empty() {
        return Err(GenError::Empty("model has no facets".into()));
    }
    for f in facets {
        if !(f.a.is_finite() && f.b.is_finite() && f.c.is_finite()) {
            return Err(GenError::Invalid("model has a non-finite facet".into()));
        }
    }
    Ok(())
}
