//! The pass family's emission of one Rotary Flow band: each pass linked
//! onto the one before it (the clearance hop between bands, the spiral
//! seam ramp or the Lift hop inside one) and cut. Under a radial
//! stepdown (#7470) each pass is held outside its level's floor
//! ([`Air::hold`]) and cut only on its spans that meet stock
//! ([`Air::spans`]); one span reaches the next by the Lift hop, never
//! by a feed across.
//!
//! Provenance: moved without a change of behaviour from `rotary_flow.rs`
//! (#7470, the 400-line law); the span split is our own (#7470).

use crate::geometry::{Point3, Triangle};
use crate::machining2d::GenError;

use super::axis::Axis;
use super::radial_drop::RadialDrop;
use super::rotary_flow_emit::Emitter;
use super::rotary_flow_ramp::{seam_link, SeamLink};
use super::rotary_flow_unwrap::{Basis, Unwrapped};
use super::rotary_ladder::Air;
use super::rotary_lead_drive::Leads;

/// What one band's family reads: the band, its walk and its links.
pub(super) struct Family<'x> {
    pub ax: &'x Axis,
    pub basis: &'x Basis,
    pub facets: &'x [Triangle],
    pub boxes: &'x [[f64; 6]],
    pub a: &'x Unwrapped,
    pub b: &'x Unwrapped,
    pub drop: &'x RadialDrop,
    pub start: usize,
    pub count: usize,
    pub cell: f64,
    pub r: f64,
    pub tol_chord: f64,
    /// The band, 0-based.
    pub k: usize,
    pub hop: f64,
    pub clearance: f64,
    /// The Spiral or SpiralLap link style: the seam ramp links passes.
    pub spiral: bool,
}

/// Where the program stands between bands.
pub(super) struct Cursor {
    pub opened: bool,
    pub prev_last: Option<Point3>,
}

impl Cursor {
    pub(super) fn last(&self) -> Result<Point3, GenError> {
        self.prev_last
            .ok_or_else(|| GenError::Invalid("Rotary Flow lost the last pass's end".into()))
    }
}

/// Emits the band's passes `band`, walked as `forward` says. With
/// `air`, each pass is cut on its stock spans only, and a span after
/// the first of its pass is reached by the Lift hop.
#[allow(clippy::too_many_arguments)] // one band's flat state
pub(super) fn emit_family(
    f: &Family<'_>,
    band: &[Vec<Point3>],
    forward: &[bool],
    emit: &mut Emitter<'_>,
    ld: &mut Leads<'_>,
    cur: &mut Cursor,
    notes: &mut Vec<String>,
    air: Option<&Air<'_>>,
) -> Result<(), GenError> {
    // A seam ramp joins whole passes: under a stepdown the spiral styles
    // are `rotary_flow_wind::emit_lap_wind`'s, never this span split.
    let spiral = f.spiral && air.is_none();
    let mut cut_in_band = false;
    for (e, centers) in band.iter().enumerate() {
        // Under a stepdown the pass is first held outside its level's
        // floor, then split on the held centres.
        let held;
        let spans: Vec<&[Point3]> = match air {
            None => vec![centers.as_slice()],
            Some(a) => {
                held = a.hold(centers);
                a.spans(&held)
            }
        };
        for (j, span) in spans.into_iter().enumerate() {
            if span.is_empty() {
                continue;
            }
            let band_start = match air {
                None => e == 0,
                Some(_) => !cut_in_band,
            };
            if !cur.opened {
                ld.open(emit, span)?;
                cur.opened = true;
            } else if j == 0 && band_start {
                // Between bands the hop is the clearance cylinder.
                let last = cur.last()?;
                ld.exit(emit, last)?;
                ld.link(emit, last, span, f.clearance)?;
            } else if j == 0 && spiral {
                seam(f, e, forward, emit, ld, cur, notes, span)?;
            } else {
                let last = cur.last()?;
                ld.retract(emit, last, f.hop)?;
                ld.link(emit, last, span, f.hop)?;
            }
            let n0 = emit.count();
            ld.pass(emit, span)?;
            if let Some(a) = air {
                a.record(span, n0, emit.count()); // #7574: the level's cut chords
            }
            cur.prev_last = span.last().copied();
            cut_in_band = true;
        }
    }
    Ok(())
}

/// The #5084 spiral link onto pass `e`: the seam ramp rides the band
/// surface (`rotary_flow_ramp`). A closed pair holds the lap-seam place;
/// an open one walks the straight diagonal. Where the ramp cannot
/// certify the way across, the Lift hop stands and the notes say so
/// (the GapLink ladder). The #5584 SpiralLap style forces this ramp on a
/// full band too.
#[allow(clippy::too_many_arguments)] // the family's own state, passed on
fn seam(
    f: &Family<'_>,
    e: usize,
    forward: &[bool],
    emit: &mut Emitter<'_>,
    ld: &mut Leads<'_>,
    cur: &Cursor,
    notes: &mut Vec<String>,
    centers: &[Point3],
) -> Result<(), GenError> {
    let last = cur.last()?;
    let i_prev = f.start + e - 1;
    match seam_link(
        f.ax, f.basis, f.facets, f.boxes, f.a, f.b, i_prev, f.count,
        (forward[e - 1], forward[e]), f.cell, f.r, f.tol_chord, f.drop,
    ) {
        SeamLink::Ramp {
            centers: ramp,
            depth_capped,
        } => {
            // The ramp's end and the next pass's first
            // station are one place (exact for the
            // diagonal, within the closure dust for the
            // tail ramp): the pass continues the chain.
            if depth_capped {
                notes.push(seam_depth_note(f, e));
            }
            emit.ramp(&ramp)?; // #7342: the joined pass's turn
        }
        SeamLink::Hop { why } => {
            notes.push(seam_hop_note(f, e, &why));
            ld.retract(emit, last, f.hop)?;
            ld.link(emit, last, centers, f.hop)?;
        }
    }
    Ok(())
}

/// The note of the seam after pass `e` (1-based) at the chord depth cap.
pub(super) fn seam_depth_note(f: &Family<'_>, e: usize) -> String {
    format!(
        "Rotary Flow: the spiral seam between passes {} and {} of band {} reached the chord depth cap at \
         tolerance {} mm - check the picks",
        e,
        e + 1,
        f.k + 1,
        f.tol_chord
    )
}

/// The note of the seam after pass `e` (1-based) that takes the hop.
pub(super) fn seam_hop_note(f: &Family<'_>, e: usize, why: &str) -> String {
    format!(
        "Rotary Flow: the spiral seam between passes {} and {} of band {} cannot stay on the surface ({why}) - \
         it takes the retract hop",
        e,
        e + 1,
        f.k + 1
    )
}
