//! The entry of each level of the V2 2D Contour (#8183): a helix or a ramp
//! that the kernel entry stage plans onto the start of the lead in of the
//! first lap and proves in the material that the earlier passes cleared, as
//! moves; the Plunge keeps the plunge of #7774. Provenance: our own design
//! record `docs/decisions/8183-v2-contour-entry.md`; helical and ramp
//! entries as in public machining handbooks (Machinery's Handbook, milling
//! entry practice); G1 of RS-274 / ISO 6983.

use crate::cl::{MoveKind, PathBuilder};
use crate::entry::Entry3D;
use crate::geometry::Point3;
use crate::links::DEFAULT_RAMP_ANGLE;
use camcraft_pathkernel::entry::{ArcChoice, Entry, EntryChoice, EntryKind, EntryStage, Heights, MaterialChoice};
use camcraft_pathkernel::recipe_contour::ContourPlan;
use camcraft_pathkernel::{Refusal, Stage, Verdict};

use super::super::contour_params::ContourParams;
use super::super::face::GenError;
use super::{links, refuse};

/// The reason why the arc entry and the arc level transition stay refused.
pub(super) const NO_ARC: &str = "no kernel stage proves an arc ramp";

/// The entry that the operation asks for one level: the entry stage of the
/// level and the user's choice.
pub(super) struct Asked {
    pub stage: EntryStage,
    pub choice: EntryChoice,
}

/// The descent angle (degrees) of a helix of radius `r` that drops `pitch`
/// in one turn.
fn helix_angle(pitch: f64, r: f64) -> f64 {
    (pitch / (std::f64::consts::TAU * r)).atan().to_degrees()
}

/// The entry asked for the level at `z` under the material top `above`
/// (the stock top over the first level, the level before over each other):
/// the entry of `cp` on the first level, the level transition on each
/// other. None for the Plunge, which keeps the plunge in cleared material.
/// Each value that the kernel refuses is refused by name, never replaced.
pub(super) fn asked(cp: &ContourParams, first: bool, above: f64, z: f64) -> Result<Option<Asked>, GenError> {
    let kind = if first { cp.entry } else { cp.links.arm(cp.entry) };
    let (asked, what) = match kind {
        Entry3D::Plunge => return Ok(None),
        Entry3D::Arc => return Err(refuse(&format!("does not plan an arc entry yet: {NO_ARC}"))),
        Entry3D::Ramp => (EntryKind::Ramp, "ramp"),
        Entry3D::Helix => (EntryKind::Helix, "helix"),
    };
    let named = |r: Refusal| refuse(&format!("cannot plan the {what} entry at Z{z:.3}: {r}"));
    let drop = above - z;
    let radius = (asked == EntryKind::Helix && cp.helix_radius > 0.0).then_some(cp.helix_radius);
    // As the old planner reads them: a ramp transition descends at the ramp
    // angle and the first entry at the default; a helix after the first
    // level drops the typed pitch, else one turn for each tool diameter of
    // drop (one turn at least). The radius is the typed one, or the
    // kernel's half of the tool radius.
    let angle = match asked {
        EntryKind::Ramp if !first && cp.links.transition == Some(Entry3D::Ramp) => cp.links.ramp_angle,
        EntryKind::Ramp => DEFAULT_RAMP_ANGLE,
        _ => {
            let pitch = if !first && cp.links.helix_pitch > 0.0 { cp.links.helix_pitch } else { drop / (drop / cp.tool_diameter).ceil().max(1.0) };
            helix_angle(pitch, radius.unwrap_or(0.25 * cp.tool_diameter))
        }
    };
    let choice = EntryChoice::new(asked, 0.0, Vec::new()).map_err(named)?.with_material(MaterialChoice::new(angle, radius).map_err(named)?);
    let heights = Heights::new(drop, 0.0, drop.max(cp.retract_z - z)).map_err(named)?;
    let stage = EntryStage::new(heights, ArcChoice::new(0.5 * cp.tool_diameter, 90.0).map_err(named)?, cp.tolerance).map_err(named)?;
    Ok(Some(Asked { stage, choice }))
}

/// The plan's verdict, refused by name when the entry stage fell back to
/// another kind than the asked one at the level at `z`.
pub(super) fn verdict(v: Verdict<ContourPlan>, z: f64) -> Result<Verdict<ContourPlan>, GenError> {
    if let Verdict::Done { fallbacks, .. } = &v
        && let Some(f) = fallbacks.iter().find(|f| f.stage() == Stage::Entry)
    {
        return Err(refuse(&format!("cannot plan the {} entry at Z{z:.3}: only the {} fits ({})", f.asked(), f.used(), f.reason())));
    }
    Ok(v)
}

/// A feed to `to`, unless the tool is there.
fn feed(b: &mut PathBuilder, to: Point3, f: f64) {
    let at = b.at();
    if (to.x - at.x).hypot(to.y - at.y) > 0.0 || to.z != at.z {
        b.push(MoveKind::Feed, to, Some(f));
    }
}

/// The moves of the entry `e` of the first lap of the level at `z`, from
/// where the last lap ended (`last`, by the level link) or from the
/// clearance plane: down to the start of its descent, the descent at the
/// plunge feed, and its lead at the cut feed, to the start of the lead in
/// of the lap. The tool never moves up: each point above where the tool
/// stands is flown at that height, in the cleared column above the level.
pub(super) fn enter<'p>(b: &'p mut PathBuilder, last: Option<links::End>, cp: &ContourParams, e: &Entry, z: f64) -> Result<&'p mut PathBuilder, GenError> {
    if !matches!(e.kind(), EntryKind::Helix | EntryKind::Ramp) {
        return Err(refuse(&format!("planned a {} entry at Z{z:.3}, not the asked helix or ramp", e.kind().name())));
    }
    let first = e.approach().last().or(e.descent().first()).ok_or_else(|| refuse(&format!("found no entry at Z{z:.3}")))?;
    let (at, top) = (first.at(), z + first.depth());
    match last {
        Some(end) => links::link(b, cp, cp.links.level, &end, at, top.min(end.at.z)),
        None => {
            for h in [cp.clearance_z, cp.retract_z] {
                let to = Point3::new(at.x, at.y, h);
                if b.at() != to {
                    b.push(MoveKind::Rapid, to, None);
                }
            }
            if top < cp.retract_z {
                b.push(MoveKind::Plunge, Point3::new(at.x, at.y, top), Some(cp.plunge_feed));
            }
        }
    }
    for q in e.descent() {
        let h = (z + q.depth()).min(b.at().z);
        feed(b, Point3::new(q.at().x, q.at().y, h), cp.plunge_feed);
    }
    for q in e.lead().map(|l| l.pts()).unwrap_or_default() {
        feed(b, Point3::new(q.at().x, q.at().y, z), cp.feed);
    }
    Ok(b)
}
