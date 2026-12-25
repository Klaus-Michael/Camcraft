//! The typed pre-drilled entry point of a 2-D Pocket (#1449): a hole the
//! user states (`links.approach.predrilled_point`: X, Y, diameter, bottom
//! Z) with no drilling operation of the program behind it. The stock the
//! program ahead leaves does not show such a hole, so nothing here proves
//! it: it is taken on the user's explicit choice "the hole exists" only.
//!
//! - At the door ([`OpParams::typed_hole_refusal`], read when a command
//!   is created): the point is refused on a kind other than the 2-D
//!   Pocket, without pre-drilled entry, with a number that is not usable,
//!   and without the choice "the hole exists".
//! - At generation ([`with_typed`], [`deep_enough`]): the hole must be as
//!   wide as the tool plus [`CLEARANCE`] on each side, its centre must
//!   lie inside the region to cut, and it must be open to the deepest cut
//!   of the path. Each failure refuses the operation with the numbers; a
//!   typed point is never left out silently. A point whose plunge column
//!   enters a "Do not touch" keep-out is refused too ([`clear_of_avoid`]).
//!
//! A hole that passes joins the proved holes of the drills ahead, and the
//! path says by name that it rides the user's word. A tool that is not
//! centre-cutting does not take a typed hole: its plunge is safe only
//! where the hole really is, so it needs the proof of a drill ahead; the
//! asked entry stands, said by name ("pre-drilled only" then judges the
//! levels by the drilled holes alone). The verification of
//! the path is not changed: the stock simulation still shows solid at the
//! point, and its laws judge the plunge as they judge each other plunge.
//!
//! Provenance: machine-tool handbook practice (a start hole drilled
//! oversize for the end mill that plunges down it); the consent rule is
//! our own design. No vendor material consulted.

use crate::cl::{MoveKind, Toolpath};
use crate::geo2d::Region;
use crate::links::{Approach, HOLE_EXISTS, TypedHole};
use crate::machining2d::PreHole;
use crate::operation::OpParams;
use crate::verify::{AVOID_PAD, AvoidSpec};

use super::predrilled_entry::CLEARANCE;

/// The refusal of a typed entry point on a kind that does not read it.
pub const TYPED_HOLE_POCKET_ONLY: &str =
    "a typed pre-drilled entry point is read by the 2D Pocket only so far - remove the point for this operation kind";

/// The refusal of a typed entry point without pre-drilled entry.
pub const TYPED_HOLE_NEEDS_ENTRY: &str =
    "a typed pre-drilled entry point needs pre-drilled entry - turn pre-drilled entry on, or remove the point";

/// The refusal of a typed entry point on a 3+2 posed pocket.
pub const TYPED_HOLE_POSED: &str =
    "a typed pre-drilled entry point is not read on a 3+2 posed pocket yet - remove the point, or drill the hole in the program";

/// Why a typed entry point does not carry a tool that is not
/// centre-cutting down (#1449): such a tool plunges only down a hole that
/// a drilling operation ahead proves open.
pub const TYPED_HOLE_NOT_CENTER_CUTTING: &str = "the tool is not centre-cutting, and it goes straight down only a hole that a drilling operation ahead proves open, not one that rides the user's word";

/// The start of the note of [`super::predrilled_entry::proved_holes`]
/// that says no drill ahead made a hole. With a typed hole its "the asked
/// entry stands" is not true, so the note is left out.
const NO_DRILL_NOTE: &str = "entry: pre-drilled entry is on, but no drilling operation ahead";

impl OpParams {
    /// The door of the typed pre-drilled entry point (see the module law).
    pub(crate) fn typed_hole_refusal(&self) -> Option<String> {
        let a = &self.links()?.approach;
        let hole = a.typed_hole?;
        if !matches!(self, OpParams::Pocket { .. }) {
            return Some(TYPED_HOLE_POCKET_ONLY.into());
        }
        if !a.predrilled {
            return Some(TYPED_HOLE_NEEDS_ENTRY.into());
        }
        hole.refusal()
    }
}

/// The typed hole of `a`, when pre-drilled entry reads one.
fn typed(a: &Approach) -> Option<TypedHole> {
    a.typed_hole.filter(|_| a.predrilled)
}

/// The holes and notes of the drills ahead with the typed hole of `a`
/// added, for a tool of diameter `tool_d` in `region`. `Err` is the
/// refusal of the operation, with the numbers.
///
/// The typed point is stated in Setup `S` (world) coordinates; `region`
/// and the returned holes are in the generation frame. Under a pure WCS
/// yaw (`yaw`) the point is carried into that frame here, its one
/// geometric reader (#5781). The messages keep the user's own numbers.
pub(super) fn with_typed(
    mut holes: Vec<PreHole>,
    mut notes: Vec<String>,
    a: &Approach,
    tool_d: f64,
    region: &Region,
    posed: bool,
    yaw: Option<super::wcs_yaw::WcsYaw>,
) -> Result<(Vec<PreHole>, Vec<String>), String> {
    let Some(hole) = typed(a) else {
        return Ok((holes, notes));
    };
    // The door said this already; a path that did not come through the
    // door (a project file) gets the same answer here.
    if let Some(why) = hole.refusal().or_else(|| hole.fit_refusal(tool_d, CLEARANCE)) {
        return Err(why);
    }
    if posed {
        return Err(TYPED_HOLE_POSED.into());
    }
    let at = yaw.map_or(hole.at(), |yw| yw.enter_xy(hole.at()));
    if !region.contains(at) {
        return Err(format!(
            "the typed entry point at ({:.3}, {:.3}) lies outside the region this pocket cuts - move the point inside the pocket, or remove it",
            hole.x, hole.y
        ));
    }
    if !a.center_cutting {
        // A wrong word costs a centre-cutting tool one legal plunge; it
        // would feed a tool that cannot cut at its centre into solid, and
        // no check reads that plunge. Only a proved hole carries it down.
        // Under "pre-drilled only" the holes a drill proved still serve; the
        // generator refuses each level they do not, as without the point.
        notes.push(format!(
            "entry: the typed entry point at ({:.3}, {:.3}) is not used - {TYPED_HOLE_NOT_CENTER_CUTTING}; the asked entry stands",
            hole.x, hole.y
        ));
        return Ok((holes, notes));
    }
    notes.retain(|n| !n.starts_with(NO_DRILL_NOTE));
    notes.push(format!(
        "entry: the typed entry point at ({:.3}, {:.3}) - {:.3} mm across, open to Z {:.3} - rides the user's choice \"{}\"; no drilling operation ahead proves it",
        hole.x,
        hole.y,
        hole.diameter,
        hole.bottom_z,
        HOLE_EXISTS
    ));
    holes.push(PreHole { at, floor: hole.bottom_z });
    Ok((holes, notes))
}

/// [`super::predrilled_entry::say`], and then the descent note of the typed
/// hole in Setup `S` numbers. The planner names a hole where it planned it
/// (`W_gen`); under a WCS yaw that is the turned place, while the typed
/// note and the plunge itself are in `S` (#5781). Without a yaw both
/// frames are one and nothing is rewritten.
pub(super) fn say(path: &mut Toolpath, notes: Vec<String>, a: &Approach, yaw: Option<super::wcs_yaw::WcsYaw>) {
    super::predrilled_entry::say(path, notes);
    let (Some(hole), Some(yw)) = (typed(a), yaw) else {
        return;
    };
    let at = yw.enter_xy(hole.at());
    let planned = format!("down the pre-drilled hole at ({:.3}, {:.3}),", at.x, at.y);
    let typed_at = format!("down the pre-drilled hole at ({:.3}, {:.3}),", hole.x, hole.y);
    for n in &mut path.notes {
        if n.contains(&planned) {
            *n = n.replace(&planned, &typed_at);
        }
    }
}

/// The refusal of a typed hole that ends above the deepest cut of `path`
/// (a hole "at least as deep as the plunge"). `Ok` without a typed hole.
pub(super) fn deep_enough(a: &Approach, path: &Toolpath) -> Result<(), String> {
    let Some(hole) = typed(a) else {
        return Ok(());
    };
    let lowest = path
        .moves
        .iter()
        .filter(|m| m.kind != MoveKind::Rapid && m.to.z.is_finite())
        .map(|m| m.to.z)
        .fold(f64::INFINITY, f64::min);
    if !lowest.is_finite() {
        // No cut at all: nothing plunges, nothing to refuse.
        return Ok(());
    }
    hole.depth_refusal(lowest).map_or(Ok(()), Err)
}

/// The refusal of a typed hole whose plunge column - the cutter centre
/// at the point, for each tip height in `[z_lo, z_hi]` - enters the
/// "Do not touch" keep-out of `avoid`. The user's word that a hole
/// exists never carries the tool into a protected item. `Ok` without a
/// typed hole or without protection.
///
/// The typed point is stated in Setup `S` (world) coordinates while
/// `avoid` is in the active generation frame (`W_gen` under a pure WCS
/// yaw); carry the point with `yaw` to match, keeping `S` in the refusal.
pub(super) fn clear_of_avoid(
    a: &Approach,
    avoid: Option<&AvoidSpec>,
    z_lo: f64,
    z_hi: f64,
    yaw: Option<super::wcs_yaw::WcsYaw>,
) -> Result<(), String> {
    let (Some(hole), Some(spec)) = (typed(a), avoid) else {
        return Ok(());
    };
    let ko = spec.keepout_region(z_lo, z_hi, AVOID_PAD)?;
    let at = yaw.map_or(hole.at(), |yw| yw.enter_xy(hole.at()));
    if ko.contains(at) {
        return Err(format!(
            "the typed entry point at ({:.3}, {:.3}) lies inside the keep-out of 'Do not touch' {} - a plunge down it would come nearer than the protected clearance; move the point clear, or remove it",
            hole.x,
            hole.y,
            spec.names_list()
        ));
    }
    Ok(())
}

#[cfg(test)]
#[path = "predrilled_typed_tests.rs"]
mod tests;
