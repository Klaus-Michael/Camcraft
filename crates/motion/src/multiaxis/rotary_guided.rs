//! Rotary Guided (#6461, slice 1 of #6460): a 4-axis ball-nose finish
//! whose passes run from one end of the part to the other, steered by
//! picked guide chains. The guides set the pass DIRECTION only: they
//! never bound the area, and they need not lie on the model.
//!
//! The kernel reads each guide's azimuth against the axial station
//! about the STATED axis (`rotary_flow_unwrap`, the #2772 seam) and
//! builds one twist function `phi(v)` (`rotary_guided_twist`, the
//! axial blend). Pass `k` is `theta = phi(v) + theta_k`: all passes
//! are translates in theta, so they never pinch, spread or cross,
//! even where the helix changes hand. The offsets hold the stepover
//! between neighbouring pushed-out ball centres at every station
//! (`rotary_guided_family`); each station seeds from the radial drop
//! and is pushed out radially until the part keeps the ball radius
//! plus the chord margin. Each pass is split at air, chorded by the
//! shared walk, guarded against radius jumps and equator contact
//! (`rotary_guided_pass`), oriented by the #6288 cut-sense law, and
//! emitted one way with Lift links on the retract cylinder
//! (`rotary_flow_emit`) - or, as stated, both ways or with in-cut
//! spiral end links (`rotary_guided_link`, #6464). The swept-ball
//! proof covers every emitted move (`rotary_flow_guard::prove_path`).
//!
//! The area is the model's axial extent about the stated axis,
//! clipped by an optional axial window, and optionally contained by an
//! angular and a radial band (`rotary_guided_band`, #6466). A pass
//! stops before a steep end face it never comes back from, and before
//! the axis at a bare end, and the notes name the stops (#7176). The tool pose is radial only:
//! lead and lag are refused in this slice.
//!
//! Provenance: end-to-end helical finishing of rotors and screws from
//! public 4-axis CAM practice and machine-tool handbooks (helix lead,
//! one-way raster with retract links); the kernel is composed from
//! this codebase's own Rotary Flow parts. No vendor material
//! consulted.

use crate::cl::Toolpath;
use crate::finishing3d::scallop_stepover;
use crate::geometry::{Point3, Triangle};
use crate::machining2d::{ARC_FIT_TOL, GenError};
use crate::tools::Tool;

use super::axis::Axis;
use super::radial_drop::RadialDrop;
use super::retip::radial_at;
use super::rotary_flow::{RotaryFlowParams, RotaryLinkStyle};
use super::rotary_flow_checks::{shift_note_as, validate_axis, validate_facets_as, validate_numbers_as, validate_reach_as};
use super::rotary_flow_emit::Emitter;
use super::rotary_flow_guard::prove_path;
use super::rotary_flow_pass::{CHORD_CAP, boxes_of};
use super::rotary_flow_sense::SenseCtx;
use super::rotary_flow_unwrap::{self, TAU};
use super::rotary_guided_band::{Band, Tally};
use super::rotary_guided_extent::{radius_within, span};
use super::rotary_guided_family::{Field, family};
use super::rotary_guided_fold::fold_note;
use super::rotary_guided_link::{Linked, Loop, RotaryGuidedLinks, link_passes};
use super::rotary_guided_stop::stop_notes;
use super::rotary_guided_twist::{KIND, Twist, lead_words, read_guide};
use super::rotary_ladder::{Air, AirSpec};
use super::tilt::AxisControl;

// #7407: the public entry lives in `rotary_avoid`, beside its keep-out twin.
pub use super::rotary_avoid::rotary_guided;

/// The corner-lattice step for guide points (Rotary Flow's own DUST).
const DUST: f64 = 1e-6;
/// The default steepness limit: a guide's lead may not be shorter than
/// the lead of this helix angle (degrees) at the largest ball-centre
/// radius.
const STEEP_DEG: f64 = 80.0;
/// The default overlap agreement, degrees of helix angle at the
/// largest ball-centre radius.
const AGREE_DEG: f64 = 2.0;
/// The default pass cap.
pub const ROTARY_GUIDED_MAX_PASSES: usize = 4096;

/// The numbers of one Rotary Guided program. Heights read as
/// BALL-CENTRE radii about the stated axis, as Rotary Flow's do.
pub struct RotaryGuidedParams<'a> {
    /// The cutting tool: a ball nose, refused by name otherwise.
    pub tool: &'a Tool,
    /// The largest distance, mm, between neighbouring passes' ball
    /// centres measured normal to the pass, at every station. `None`
    /// uses the scallop law [`scallop_stepover`]`(ball_r, tolerance)`.
    pub stepover: Option<f64>,
    /// Scallop height and chord budget, mm.
    pub tolerance: f64,
    /// Ball-centre radius of the clearance cylinder.
    pub clearance: f64,
    /// Ball-centre radius of the pass-link cylinder; `None` links at
    /// clearance.
    pub retract: Option<f64>,
    pub feed: f64,
    pub plunge_feed: f64,
    /// `true` cuts every pass climb, `false` conventional (#6288).
    pub climb: bool,
    /// The lateral tool shift (#6037), mm; 0 is the radial program.
    pub lateral_shift: f64,
    /// An axial window `(lo, hi)`, mm along the axis from its origin,
    /// that clips the model's own axial extent.
    pub window: Option<(f64, f64)>,
    /// The setup stock, when stated: an end of the model it goes on
    /// past is a held end, said in the notes.
    pub stock: Option<&'a [Triangle]>,
    /// The shortest guide lead allowed, mm per turn. `None`: the lead
    /// of an 80-degree helix at the largest ball-centre radius.
    pub min_lead: Option<f64>,
    /// The overlap agreement, degrees of helix angle at the largest
    /// ball-centre radius. `None`: 2 degrees.
    pub agree_deg: Option<f64>,
    /// The most passes one program may plan. `None`:
    /// [`ROTARY_GUIDED_MAX_PASSES`].
    pub max_passes: Option<usize>,
    /// How each pass follows the last (#6464): one way (the default),
    /// both ways, or both ways with in-cut spiral end links.
    pub links: RotaryGuidedLinks,
    /// An angular band `(start, end)`, degrees: the pass offsets kept,
    /// measured from the guides' twist `phi(v)` (#6466). Both ends are
    /// passes. `None`: the whole turn.
    pub angular_band: Option<(f64, f64)>,
    /// A radial band `(inner, outer)`, mm: only the stretches of each
    /// pass whose ball-centre radius lies within it are cut, and a
    /// re-entry takes a Lift link (#6466). `None`: no limit.
    pub radial_band: Option<(f64, f64)>,
    /// The tangential lead where a Lift hop joins a pass (#6762, `Leads`).
    pub pass_lead: super::rotary_lead::RotaryLead,
}

impl RotaryGuidedParams<'_> {
    /// The shared numbers in the Rotary Flow shape the shared checks read.
    pub(super) fn flow(&self) -> RotaryFlowParams<'_> {
        RotaryFlowParams {
            tool: self.tool,
            stepover: self.stepover,
            tolerance: self.tolerance,
            clearance: self.clearance,
            retract: self.retract,
            feed: self.feed,
            plunge_feed: self.plunge_feed,
            climb: self.climb,
            link_style: RotaryLinkStyle::Lift,
            lateral_shift: self.lateral_shift,
            pass_lead: super::rotary_lead::RotaryLead::None,
            lean_about_axis: false,
        }
    }
}

/// The refusals of this kind's own numbers and of a tilted pose.
fn validate_own(p: &RotaryGuidedParams<'_>, c: &AxisControl) -> Result<(), GenError> {
    if c.lead_deg != 0.0 || c.lag_deg != 0.0 {
        return Err(GenError::Invalid(format!(
            "{KIND} poses the tool on the radial only: the axis control states {} degrees of lead \
             and {} degrees of side tilt - set both to 0 (a tilted tool carries the shank off the radial \
             the gouge proof covers)",
            c.lead_deg, c.lag_deg
        )));
    }
    if let Some((a, b)) = p.window
        && !(a.is_finite() && b.is_finite() && a < b)
    {
        return Err(GenError::Invalid(format!(
            "{KIND} needs a finite axial window with its start before its end, not {a} to {b} mm"
        )));
    }
    if let Some(l) = p.min_lead
        && !(l.is_finite() && l >= 0.0)
    {
        return Err(GenError::Invalid(format!("{KIND} needs a finite lead limit of 0 or more, not {l} mm")));
    }
    if let Some(g) = p.agree_deg
        && !(g.is_finite() && g > 0.0 && g < 90.0)
    {
        return Err(GenError::Invalid(format!(
            "{KIND} needs a guide agreement between 0 and 90 degrees, not {g}"
        )));
    }
    if p.max_passes == Some(0) {
        return Err(GenError::Invalid(format!("{KIND} needs a pass cap of at least 1")));
    }
    p.pass_lead.validate(KIND)
}

/// The Rotary Guided program over `facets` about the stated axis `ax`:
/// passes end to end, steered by the picked `guides` (3D polylines,
/// on or off the model), kept clear of `keep` (#7407, `rotary_avoid`);
/// `leave` the stock to leave `p.tool` is already grown by (0: none),
/// which the leads' column reads under each flat foot (#8018).
pub(super) fn guided(
    guides: &[Vec<Point3>],
    (facets, ax): (&[Triangle], &Axis),
    p: &RotaryGuidedParams<'_>,
    (c, keep): (&AxisControl, Option<&super::rotary_keepout::Keepout>),
    leave: f64,
) -> Result<Toolpath, GenError> {
    let all_air = || GenError::Empty(format!("{KIND} found no solid station under its passes - the area holds only air"));
    planned(guides, (facets, ax), p, (c, keep), (None, leave))?.ok_or_else(all_air)
}

/// [`guided`], each stretch held and cut on its stock spans as `air`
/// says (a stepdown level, #7471); `None` once no span met stock.
pub(super) fn planned(
    guides: &[Vec<Point3>],
    (facets, ax): (&[Triangle], &Axis),
    p: &RotaryGuidedParams<'_>,
    (c, keep): (&AxisControl, Option<&super::rotary_keepout::Keepout>),
    (air, leave): (Option<AirSpec<'_>>, f64),
) -> Result<Option<Toolpath>, GenError> {
    let flow = p.flow();
    let r = validate_numbers_as(KIND, &flow)?;
    validate_axis(ax)?;
    validate_own(p, c)?;
    let band = Band::read(p)?;
    if facets.is_empty() {
        return Err(GenError::Empty(format!("{KIND} found no model to machine")));
    }
    validate_facets_as(KIND, facets)?;
    if guides.is_empty() {
        return Err(GenError::Invalid(format!(
            "{KIND} needs at least one picked guide chain; got 0 - pick an edge or a sketch curve \
             that runs along the part"
        )));
    }
    let mut basis = rotary_flow_unwrap::basis(ax)?;
    basis.shift = p.lateral_shift;
    validate_reach_as(KIND, &flow, rotary_flow_unwrap::mesh_radius(ax, facets), r)?;
    let tol = ARC_FIT_TOL.min(p.tolerance);
    let Some((m_lo, m_hi)) = span(ax, facets) else {
        return Err(GenError::Empty(format!("{KIND} found no model to machine")));
    };
    let (lo, hi) = match p.window {
        Some((a, b)) => (m_lo.max(a), m_hi.min(b)),
        None => (m_lo, m_hi),
    };
    if (hi - lo).is_nan() || hi - lo <= tol {
        return Err(GenError::Invalid(format!(
            "{KIND}: the axial window misses the model - the model spans {m_lo:.3} to {m_hi:.3} mm \
             along the axis; state a window that overlaps it"
        )));
    }
    // The largest ball-centre radius over the area: a ball at the
    // area's largest mesh radius plus its own clears every facet, and
    // the push-out reaches it over the outermost vertex.
    let rho_max = radius_within(ax, facets, lo - r, hi + r) + r;
    band.refuse_beyond(rho_max, tol)?;
    let cell = (rotary_flow_unwrap::extent(facets) * DUST).max(1e-9);
    let eps2 = (4.0 * cell) * (4.0 * cell);
    let mut read = Vec::with_capacity(guides.len());
    for (ci, ch) in guides.iter().enumerate() {
        let pts = rotary_flow_unwrap::clean_chain_as(KIND, ch, ci, eps2)?;
        if let Some((j, q)) = pts.iter().enumerate().find(|(_, q)| radial_at(ax, **q).is_none()) {
            return Err(GenError::invalid_at(
                format!(
                    "{KIND}: guide chain {} point {} stands on the rotation axis line - it has no \
                     azimuth to steer by",
                    ci + 1,
                    j + 1
                ),
                *q,
            ));
        }
        let track = rotary_flow_unwrap::unwrap(ax, &basis, &pts);
        read.push(read_guide(ci + 1, &track, &pts, 4.0 * cell, 2.0 * r)?);
    }
    let w = 2.0 * r;
    let twist = Twist::build(read, w, rho_max, p.agree_deg.unwrap_or(AGREE_DEG).to_radians())?;
    let (steep_sin, steep_cos) = crate::det_trig::sin_cos(STEEP_DEG.to_radians());
    let min_lead = p.min_lead.unwrap_or(TAU * rho_max * steep_cos / steep_sin);
    twist.refuse_steep(w, min_lead, rho_max)?;
    let step = p.stepover.unwrap_or_else(|| scallop_stepover(r, p.tolerance));
    // The station grid, half a ball radius apart: refused above the
    // chord cap by name (every grid station is a chord station of
    // each pass), never an unbounded allocation.
    let n = ((hi - lo) / (0.5 * r)).ceil().max(1.0);
    if n.is_nan() || n > CHORD_CAP as f64 {
        return Err(GenError::Invalid(format!(
            "{KIND}: the {:.3} mm area needs {n} stations half the {r:.3} mm ball radius apart, \
             more than {CHORD_CAP} - use a larger ball or state a shorter axial window",
            hi - lo
        )));
    }
    let n = n as usize;
    let grid: Vec<f64> = (0..=n).map(|j| lo + (hi - lo) * j as f64 / n as f64).collect();
    let (kmin, kmax, flips) = twist.survey(&grid, w, lo, hi);
    let cap = p.max_passes.unwrap_or(ROTARY_GUIDED_MAX_PASSES);
    // The developed count at the largest radius (#6460): a floor the
    // surface count never undercuts by much - refused before any pass.
    let developed = ((band.span.to - band.span.from) * rho_max / (1.0 + (rho_max * kmin).powi(2)).sqrt() / step).ceil();
    if developed > cap as f64 {
        return Err(GenError::Invalid(format!(
            "{KIND}: the {step:.3} mm stepover asks for more than {cap} passes around the part \
             ({developed} at the largest ball-centre radius R {rho_max:.3} mm) - raise the \
             stepover or the tolerance, or state a larger pass cap"
        )));
    }
    let drop = RadialDrop::new(facets, ax, r)?.with_shift(p.lateral_shift)?;
    let field = Field::new(ax, &basis, facets, &drop, &twist, r, tol, grid);
    let fam = family(&field, step, cap, band.span)?;
    let boxes = boxes_of(facets);
    // The passes advance +theta: that is the uncut side of each pass.
    let sense = SenseCtx::new(ax, &basis, facets, &boxes, r, (1.0, 0.0), 1.0);
    let hop = p.retract.unwrap_or(p.clearance);
    let mut emit = Emitter::new(ax, &basis, c, r, p.clearance, p.feed, p.plunge_feed).named(KIND).keeping(keep);
    let mut tally = Tally::new();
    let air = air.map(|a| Air::new(ax, &basis, a, c));
    let lp = Loop {
        field: &field,
        model: (facets, &boxes),
        sense: &sense,
        links: p.links,
        climb: p.climb,
        hop,
        lead: (p.pass_lead, super::rotary_lead::Body::of(p.tool).leaving(leave)),
        tol,
        band: &band,
        keep,
        air: air.as_ref(),
    };
    let Linked { last, capped, lone, splits, top, notes: mut link_notes, stops, leads } = link_passes(&lp, &fam, &mut emit, &mut tally)?;
    let Some(l) = last else {
        // A keep-out or a band that left no pass is named; else no solid
        // station, or (a stepdown level) no span that meets stock.
        if air.is_none() {
            keep.filter(|k| k.stopped()).map_or(Ok(()), |k| Err(k.refuse_all(KIND)))?;
        }
        return band.refuse_none(&tally).map_or(Ok(None), Err);
    };
    // The exit feeds out along the last radial to clearance (#6323's
    // law): the last centre stands under stock never cut there.
    link_notes.extend(super::rotary_guided_link::exit(leads, &mut emit, l, p.clearance)?);
    let mut notes: Vec<String> = shift_note_as(KIND, p.lateral_shift).into_iter().collect();
    let gaps = band.span.gaps(&fam.offs);
    let spread = if fam.uniform {
        format!("evenly, {:.3} degrees apart", band.span.even(fam.offs.len()).to_degrees())
    } else {
        let (a, b) = gaps.iter().fold((f64::INFINITY, 0.0f64), |(a, b), &g| (a.min(g), b.max(g)));
        format!("unevenly, {:.3} to {:.3} degrees apart, to hold it on the flanks", a.to_degrees(), b.to_degrees())
    };
    notes.push(format!(
        "{KIND}: {} guide chain(s) steer {} passes end to end over axial stations {lo:.3} to \
         {hi:.3} mm, at a {step:.3} mm stepover between neighbouring ball centres, spaced {spread}; \
         the largest ball-centre radius is R {top:.3} mm",
        twist.guides.len(),
        fam.offs.len()
    ));
    notes.push(format!(
        "{KIND}: the twist runs from {} (shortest lead) to {} (longest lead); {}",
        lead_words(kmax),
        lead_words(kmin),
        p.links.sense_words(p.climb)
    ));
    for v in flips {
        notes.push(format!("{KIND}: the twist changes hand at axial station {v:.3} mm - the A axis reverses there"));
    }
    if (lo, hi) != (m_lo, m_hi) {
        notes.push(format!("{KIND}: the stated axial window clips the area to stations {lo:.3} to {hi:.3} mm"));
    }
    if let Some((s_lo, s_hi)) = p.stock.and_then(|s| span(ax, s)) {
        let reach = 2.0 * r + p.tolerance;
        for (end, beyond, kept) in [(m_lo, m_lo - s_lo, lo == m_lo), (m_hi, s_hi - m_hi, hi == m_hi)] {
            if kept && beyond > reach {
                notes.push(format!(
                    "{KIND}: the stock goes on {beyond:.3} mm past the model's end at axial station \
                     {end:.3} mm (a held end) - the passes stop at that end's plane and leave the \
                     end face"
                ));
            }
        }
    }
    notes.extend(band.notes(&tally, tol, fam.offs.len()));
    if splits > 0 {
        notes.push(format!("{KIND}: {splits} air gap(s) split passes - each gap takes a Lift link"));
    }
    notes.extend(stop_notes(&field, &stops));
    if lone > 0 {
        notes.push(format!("{KIND}: {lone} solid station(s) stood alone between air and were left uncut"));
    }
    notes.extend(fold_note(&field, &fam, step, p.tolerance, band.span.closed));
    if capped {
        notes.push(format!("{KIND}: a pass reached the chord depth cap at tolerance {tol} mm - check the guides"));
    }
    notes.extend(link_notes);
    let path = emit.finish(notes)?;
    prove_path(KIND, &path, facets, &boxes, r, tol * 0.25)?;
    Ok(Some(path))
}
