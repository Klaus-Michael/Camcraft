//! The holes a pre-drilled pocket entry may plunge down (#1449, first
//! slice): the hole centres of the Drill operations ahead of the pocket
//! in its setup, each PROVED open in the stock the program ahead leaves
//! standing (the prior grid the drilling and thread laws read,
//! [`super::drill_prior`]) before the generator may see it. A hole is
//! handed over only when
//! - the drill's own diameter is at least the pocket tool's plus the
//!   clearance on each side ([`CLEARANCE`]) - checked on the drill's
//!   stated size, so a hole the grid's cells cannot resolve is never
//!   counted as wide enough;
//! - the grid holds no material over the tool's disc plus clearance
//!   above the depth the hole is counted to; that depth is the deeper of
//!   the grid's reading and the drill's point cone at the disc's radius
//!   (a drill-point cone counts only where it is wider than the disc).
//!
//! Anything else is named on the path and left out, so the pocket keeps
//! its asked helix or ramp there: an unproved hole is never air.
//!
//! "Pre-drilled only" (`Approach::predrilled_only`) keeps no asked entry:
//! with no proved hole the operation is refused here ([`only_refusal`])
//! with the reason each hole was left out, and the generator refuses each
//! level and each piece of the area that a proved hole does not serve.
//! The switch is refused at the door without pre-drilled entry, and on a
//! kind that does not read it ([`OpParams::predrilled_only_refusal`]).
//! The 3D Pocket reads the same proof ([`rough3d`], fifth slice) on its
//! plain ladder; its other ladders are named and keep their entry.
//!
//! Provenance: machine-tool handbook practice (a start hole drilled
//! oversize for the end mill that plunges down it; the 118-degree twist
//! drill point); the prior-grid proof is our own design. No vendor
//! material consulted.

use crate::cl::{MoveKind, Toolpath};
use crate::geo2d::Point2;
use crate::links::Approach;
use crate::machining2d::PreHole;
use crate::operation::OpParams;
use crate::rest::DrillAhead;
use crate::stock_sim::{Columns, Dexel};

/// Radial clearance (mm) a pre-drilled hole must give the tool on each
/// side: the hole's diameter must be at least the tool's plus twice this.
pub const CLEARANCE: f64 = 0.1;

/// A round-floor slot (#4741) is cut in centre-line rows that each dive
/// on their own: pre-drilled entry is not read there yet (#1449).
pub(super) const ROUND_FLOOR_NOTE: &str =
    "entry: pre-drilled entry is not read on a round-floor slot yet - each row keeps the asked entry";

/// Two hole centres closer than this (mm) are one hole.
const SAME_HOLE: f64 = 1e-3;

/// The point cone is full width only above `tip + r cot` (`need` is the radius of the disc that enters):
/// the one rule the generator's proof and the setup sheet's entry list both read (#8382).
pub(crate) fn cone_floor(tip: f64, need: f64, cot: f64) -> f64 {
    tip + need * cot
}

/// One drilled hole read off a drill's moves: its centre, the drill's
/// radius, the lowest point the tip reached, the point's cotangent.
struct Drilled {
    at: Point2,
    radius: f64,
    tip: f64,
    cot: f64,
}

/// Every hole the drills ahead made: the XY of each vertical cutting
/// descent, its deepest tip kept.
fn drilled(drills: &[DrillAhead]) -> Vec<Drilled> {
    let mut out: Vec<Drilled> = Vec::new();
    for d in drills {
        let cot = d.cone.unwrap_or(0.0).max(0.0);
        for m in d.moves.iter().filter(|m| m.kind != MoveKind::Rapid && m.arc.is_none()) {
            let vertical = (m.to.x - m.from.x).hypot(m.to.y - m.from.y) <= 1e-9;
            if !(vertical && m.to.z < m.from.z && m.to.x.is_finite() && m.to.y.is_finite() && m.to.z.is_finite()) {
                continue;
            }
            let at = Point2::new(m.to.x, m.to.y);
            // Keep each flat face at its own depth when a pointed cut goes deeper.
            match out.iter_mut().find(|h| {
                (h.at.x - at.x).hypot(h.at.y - at.y) <= SAME_HOLE && h.radius == d.radius && (h.cot == 0.0) == (cot == 0.0)
            }) {
                Some(h) => h.tip = h.tip.min(m.to.z),
                None => out.push(Drilled { at, radius: d.radius, tip: m.to.z, cot }),
            }
        }
    }
    out
}

/// The proved holes for a pocket tool of radius `tool_r`, and the notes
/// naming every hole left out. `prior` is the grid the program ahead
/// leaves (`None`: nothing ahead could be read - nothing is proved);
/// `posed` is a 3+2 frame, whose path the column grid does not read.
pub(super) fn proved_holes(drills: &[DrillAhead], tool_r: f64, prior: Option<&Dexel>, posed: bool) -> (Vec<PreHole>, Vec<String>) {
    let holes = drilled(drills);
    let mut notes = Vec::new();
    if holes.is_empty() {
        notes.push(
            "entry: pre-drilled entry is on, but no drilling operation ahead of this operation in its setup has made a hole - the asked entry stands"
                .to_string(),
        );
        return (Vec::new(), notes);
    }
    if posed {
        notes.push("entry: pre-drilled holes are not read on a 3+2 posed operation yet - the asked entry stands".to_string());
        return (Vec::new(), notes);
    }
    let need = tool_r + CLEARANCE;
    let mut out = Vec::new();
    for h in holes {
        let (x, y) = (h.at.x, h.at.y);
        if !(need.is_finite() && h.radius >= need - 1e-9) {
            notes.push(format!(
                "entry: the drilled hole at ({x:.3}, {y:.3}) is {:.3} mm across - under the {:.3} mm the {:.3} mm tool needs with {CLEARANCE:.3} mm clearance a side; not used",
                h.radius * 2.0,
                need * 2.0,
                tool_r * 2.0
            ));
            continue;
        }
        let Some(dex) = prior else {
            notes.push(format!(
                "entry: the drilled hole at ({x:.3}, {y:.3}) cannot be proved open - the stock the program ahead leaves cannot be read; not used"
            ));
            continue;
        };
        match crate::verify::prior_surface(&Columns::of_grid(dex), h.at, need) {
            Some(top) if top.is_finite() => {
                out.push(PreHole { at: h.at, floor: top.max(cone_floor(h.tip, need, h.cot)) });
            }
            _ => notes.push(format!(
                "entry: the drilled hole at ({x:.3}, {y:.3}) cannot be proved open - the stock grid is unreadable there; not used"
            )),
        }
    }
    (out, notes)
}

/// The proved holes for the 3D Pocket's plain ladder (#1449, fifth
/// slice), by [`proved_holes`]. `on` is the operation's choice. `unread`
/// names each ladder variant that does not read holes yet, with whether
/// the operation runs it: the first that runs is named on the path and
/// no hole is handed over, so that ladder keeps its asked entry.
/// `prior` is read only when the proof runs: off, or on a ladder that
/// does not read holes, the program ahead is never replayed.
pub(super) fn rough3d<'a>(
    on: bool,
    unread: &[(bool, &str)],
    drills: &[DrillAhead],
    tool_r: f64,
    prior: impl FnOnce() -> Option<&'a Dexel>,
    posed: bool,
) -> (Vec<PreHole>, Vec<String>) {
    if !on {
        return (Vec::new(), Vec::new());
    }
    if let Some((_, what)) = unread.iter().find(|(runs, _)| *runs) {
        return (Vec::new(), vec![format!("entry: pre-drilled entry is not read with {what} on the 3D Pocket yet - the asked entry stands")]);
    }
    proved_holes(drills, tool_r, prior(), posed)
}

/// The notes laid on the generated path, each once.
pub(super) fn say(path: &mut Toolpath, notes: Vec<String>) {
    for n in notes {
        if !path.notes.contains(&n) {
            path.notes.push(n);
        }
    }
}

/// The refusal of "pre-drilled only" on a kind that does not read it.
pub const PREDRILLED_ONLY_POCKET_ONLY: &str =
    "pre-drilled only is read by the 2D Pocket only so far - turn it off for this operation kind";

/// The refusal of "pre-drilled only" without pre-drilled entry.
pub const PREDRILLED_ONLY_NEEDS_ENTRY: &str =
    "pre-drilled only needs pre-drilled entry - turn pre-drilled entry on, or turn pre-drilled only off";

impl OpParams {
    /// "Pre-drilled only" where it would be a silently dropped choice:
    /// on a kind other than the 2-D Pocket, or without pre-drilled entry.
    pub(crate) fn predrilled_only_refusal(&self) -> Option<&'static str> {
        let a = &self.links()?.approach;
        if !a.predrilled_only {
            return None;
        }
        if !matches!(self, OpParams::Pocket { .. }) {
            return Some(PREDRILLED_ONLY_POCKET_ONLY);
        }
        (!a.predrilled).then_some(PREDRILLED_ONLY_NEEDS_ENTRY)
    }
}

/// The refusal of a pocket that asks "pre-drilled only" and has no proved
/// hole: the generator's refusal word, then every note of [`proved_holes`]
/// (why each hole was left out). `None` when the choice is off or a hole
/// is proved - the generator then judges each level and each piece.
pub(super) fn only_refusal(a: &Approach, holes: &[PreHole], notes: &[String]) -> Option<String> {
    if !(a.predrilled && a.predrilled_only) || !holes.is_empty() {
        return None;
    }
    let said: Vec<&str> = notes.iter().map(|n| n.strip_prefix("entry: ").unwrap_or(n)).collect();
    let said = said.join("; ").replace(" - the asked entry stands", "").replace("; not used", "");
    Some(format!("{} - no pre-drilled hole is proved open for this pocket: {said}", camcraft_motion::approach::PREDRILLED_ONLY_REFUSAL))
}

/// The 2-D Adaptive plan that does not read pre-drilled holes yet (#1449,
/// fourth slice), in the words of its note; `None` for the Spiral plan
/// without rest machining or "Do not touch" items, which is seated on a
/// proved hole (`machining2d::adaptive_predrilled`).
pub(super) fn adaptive_unread(rest: bool, trochoidal: bool, avoid: bool) -> Option<&'static str> {
    if rest {
        Some("on a rest machining pass")
    } else if trochoidal {
        Some("with the Trochoidal method")
    } else if avoid {
        Some("with \"Do not touch\" items")
    } else {
        None
    }
}

/// [`proved_holes`] for a 2-D Adaptive: the same proof, or - on a plan
/// that does not read holes (`unread`) - no hole and the note that says
/// so. A hole is never handed to a planner that would not seat on it.
pub(super) fn proved_for_adaptive(
    unread: Option<&str>,
    drills: &[DrillAhead],
    tool_r: f64,
    prior: Option<&Dexel>,
    posed: bool,
) -> (Vec<PreHole>, Vec<String>) {
    match unread {
        Some(plan) => {
            (Vec::new(), vec![format!("entry: pre-drilled entry is not read by the 2D Adaptive {plan} yet - the asked entry stands")])
        }
        None => proved_holes(drills, tool_r, prior, posed),
    }
}

#[cfg(test)]
#[path = "predrilled_entry_7441_tests.rs"]
mod credit_tests;
