//! Threading tool forms, parameters, and pre-slice cutter/helix doors
//! (split from `thread.rs` to stay under the 400-line limit).
//!
//! Provenance: `thread`'s (machine-tool handbook threading and our own
//! helix/pitch doors). No vendor strategy consulted.

use crate::cl::ThreadHand;
use crate::geometry::Triangle;
use crate::machining2d::GenError;

/// The cutting profile of the tool running a Threading pattern (#5566).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ThreadToolForm {
    /// V-form threading insert with the flanks' included angle (degrees).
    VInsert { form_angle: f64 },
    /// Rectangular or corner-radiused grooving blade (vertical flanks).
    GrooveBlade { corner_r: f64 },
}

/// Thread cutting: a V-form insert (or grooving blade, #5566), a modeled
/// thread's pitch and depth, and the infeed ladder that grows one groove
/// from the blank.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ThreadParams {
    pub tolerance: f64,
    pub clearance_z: f64,
    pub top_z: f64,
    pub bottom_z: f64,
    pub pitch: f64,
    pub depth: f64,
    pub infeed: f64,
    pub feed: f64,
    pub plunge_feed: f64,
    /// The insert's V opening width at its crest line.
    pub insert_width: f64,
    /// The flanks' INCLUDED angle, degrees.
    pub form_angle: f64,
    /// The hand the helix winds (issue #629); the passes always run
    /// toward the chuck (-Z), so this alone sets the arcs' sense.
    pub hand: ThreadHand,
}

/// The refusal for a model whose thread is HELICAL (issue #3023), or
/// `None`. The phase law reads a modelled thread as a revolved V
/// section; a helical one has no such section (and a STEP helix may
/// not even slice), so it is refused by name before the axis fit and
/// the slice can refuse it for a reason that names something else.
pub fn helical_refusal(facets: &[Triangle]) -> Option<GenError> {
    let hx = crate::multiaxis::axis_helix::helix(facets)?;
    let hand = if hx.pitch >= 0.0 { "right" } else { "left" };
    Some(GenError::Invalid(format!(
        "the model's thread is HELICAL (about a {:.2} pitch, {hand}-hand helix about the \
         bar's axis) - Threading does not read a helical thread yet; it reads a \
         modelled thread as a revolved V section. Model the thread as revolved V \
         grooves at its pitch (no helix) for this operation",
        hx.pitch.abs()
    )))
}

/// Whether a threading insert `insert_width` wide fits the groove of
/// a thread of `pitch` (#6383): flanks wider than the turn's own
/// spacing would stand in the neighbouring groove's steel. The one
/// predicate that Generate ([`super::thread::thread_planned_in`]) and the
/// edit-time advice both ask, so the two cannot disagree. It reads three
/// plain numbers and needs no model. A NaN anywhere answers `false`
/// (refused), never a silent fit.
#[must_use]
pub fn insert_fits_pitch(insert_width: f64, pitch: f64, tolerance: f64) -> bool {
    insert_width < pitch - 2.0 * tolerance
}

/// The refusal text of [`insert_fits_pitch`], shared by Generate and
/// the edit-time advice (#6383).
#[must_use]
pub fn insert_pitch_refusal(insert_width: f64, pitch: f64) -> String {
    format!(
        "a {insert_width:.3} wide insert does not fit a {pitch:.3} pitch - the V is wider than the \
         groove it was asked to cut; its flanks would stand in the neighbouring \
         turn. Grind narrower steel for a single-point thread"
    )
}
