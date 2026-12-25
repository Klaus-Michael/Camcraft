//! The lathe clause of the document stock (#19, M13.1 owed): which
//! Turn-family operations the field eye cuts through the revolved
//! stadium (`Stock::simulate_lathe_about`), about which spindle line,
//! and why the column VERDICT still refuses them by name. Provenance:
//! our own engines, the M5.2 E nose-centre convention and the M5.2
//! meridian law; nothing from vendor binaries.
//!
//! ## The laws here
//!
//! - **The plan carries the footprint and the frame.** A turning op's
//!   moves are the insert's nose-CENTRE path (a blade's tip at its
//!   band's centre), written by the kernels in the
//!   plane of the axis `turning::Frame::about` fits to the op's own
//!   source facets. The plan re-fits that same frame from the same
//!   facets (`operation::source_facets` - `material_of`'s read, one
//!   law), so the sweep revolves about the line the generator turned
//!   about, never an assumed world Z. The field revolves about that
//!   FITTED axis; generation guarantees it is the machine spindle the
//!   lathe post turns about (world Z through the work offset - #62
//!   refuses at generation any turning op whose fitted axis is not),
//!   so the picture and the posted program turn about one line.
//! - **Each tool cuts with its own footprint (#21).** A turning insert
//!   (and a boring bar's ground nose) sweeps its nose circle - the
//!   field's revolved stadium, with meridian parity
//!   (`lathe_field_sim.rs`). A grooving/parting blade sweeps its
//!   rectangle (`width` along the axis, corners by `corner_r`), a
//!   threading insert its V of `tip_angle` cut off at the `width`
//!   crest, a form gauge its crown of `nose_radius` across `width` -
//!   each with its tip at the band's centre and its body `flute_len`
//!   outward, the reading #103's meridian rapid law
//!   (`operation::turning_rapids`) holds the same blade to. A profile
//!   that is no footprint (a NaN or oversize corner, a gauge band wider
//!   than its crown) refuses by name, never a guessed stand-in.
//! - **A thread is not cut yet.** The Threading kernel writes helical
//!   half-turn arcs about the spindle; a revolved reading of a helix
//!   removes a full ring at every station, so the picture would show
//!   the crests cut that the insert leaves. A thread tool's program
//!   with helical moves refuses by name ([`LATHE_THREAD_REFUSAL`]),
//!   any other program arcing about its spindle likewise
//!   ([`LATHE_HELIX_REFUSAL`]); the thread op's own revolved verdict
//!   at generation stands. An axial thread pass (meridian moves only)
//!   is cut with the V footprint.
//! - **The footprint is the whole modelled solid.** Only the nose
//!   stadium or the blade's footprint is swept: an insert's flanks and
//!   the holder are not
//!   (unlike the mill field, which sweeps the shank above the flute),
//!   so a flank or holder rub is the revolved verdict's at generation
//!   to refuse (a modelled lathe holder: `operation::turning_holder`,
//!   #369), not the picture's to show.
//! - **The eye cuts; the verdict refuses.** The column verdict
//!   (`simulate_document`) reads Z heights from above: a parting kerf
//!   reads as a plunge and an undercut groove as nothing - so a lathe
//!   program is not judged there, by name ([`LATHE_VERDICT_REFUSAL`]);
//!   the revolved verdict at generation governs, and the post gate
//!   shows "not judged". Rapids touch nothing on the field (RS-274 G0,
//!   every arm's law): a rapid through steel is the generation-time
//!   rapid verdict's to refuse, not the picture's to hide.

use crate::stock_sim::{LatheAxis, LatheProfile};
use crate::tools::{Tool, ToolKind};

/// The column verdict's refusal of a turning program, said once.
pub const LATHE_VERDICT_REFUSAL: &str = "a turning program is cut by the field eye about its fitted spindle, but the column verdict reads Z heights from above (a parting kerf reads as a plunge) - not judged here; the revolved verdict at generation stands";

/// The refusal of a helical threading program, said once.
pub const LATHE_THREAD_REFUSAL: &str = "the lathe stock sim does not cut threads yet (helical passes) - not simulated; the thread op's verdict still stands";

/// The refusal of any other turning program that arcs about its
/// spindle (a helix, not a meridian move), said once.
pub const LATHE_HELIX_REFUSAL: &str =
    "a move arcs about the spindle (a helix, not a move in one meridian) - the lathe stock sim revolves only meridian moves - not simulated";

/// Whether `m` is an arc whose plane does not hold the spindle line:
/// its normal is not square to the axis, so the arc winds about it
/// (a meridian plane contains the axis, so its normal is square to it).
fn arcs_about(axis: &LatheAxis, m: &crate::cl::Move) -> bool {
    let Some(arc) = m.arc else { return false };
    let n = arc.plane.point(0.0, 0.0, 1.0);
    let d = axis.dir();
    (n.x * d[0] + n.y * d[1] + n.z * d[2]).abs() > 1e-9
}

// #2268: the plan is plain data the playback in camcraft-sim holds.
pub use camcraft_sim::stock_sim::LathePlan;

/// The footprint `tool` cuts with: `None` for a tool that is no
/// turning steel. `pub(crate)`: #369's holder law credits the same cut.
pub(crate) fn profile_of(tool: &Tool) -> Option<LatheProfile> {
    let height = tool.flute_len;
    Some(match tool.kind {
        ToolKind::Turning | ToolKind::Bore => LatheProfile::Nose { radius: tool.nose_radius },
        // The tool's own numbers, unclamped: a nonsense corner or
        // crown refuses by name at the gate below.
        ToolKind::Groove => LatheProfile::Blade { width: tool.width, corner: tool.corner_r, height },
        ToolKind::Thread => LatheProfile::Thread { width: tool.width, angle: tool.tip_angle, height },
        ToolKind::Form => LatheProfile::Form { width: tool.width, crown: tool.nose_radius, height },
        _ => return None,
    })
}

/// The lathe plan of `op` cutting `moves`: `None` for an op outside
/// the Turn family, the plan for a turning tool, and the refusal by
/// name for a non-turning tool, a footprint that is no footprint, a
/// helical thread, or a source no axis fits.
pub(crate) fn lathe_plan(
    world: &flecs_ecs::prelude::World,
    name: &str,
    op: &crate::schema::Operation,
    tool: &Tool,
    moves: &[crate::cl::Move],
) -> Result<Option<LathePlan>, String> {
    if op.params.kind().info().family() != crate::operation::Family::Turn {
        return Ok(None);
    }
    let Some(profile) = profile_of(tool) else {
        return Err(format!(
            "{name}: a turning op cut by a {} - a milling/drilling tool on the lathe has no revolved solid the field can sweep - not simulated",
            tool.kind
        ));
    };
    // The footprint's own gate, said here by the op's name rather than
    // deep in the field walk.
    if let LatheProfile::Nose { radius } = profile
        && !(radius.is_finite() && radius > 0.0)
    {
        return Err(format!("{name}: the insert carries no sane nose radius ({radius}) - not simulated"));
    }
    profile.validate().map_err(|e| format!("{name}: {e} - not simulated"))?;
    let facets = crate::operation::source_facets(world, op.setup.as_deref(), &op.src)
        .map_err(|e| format!("{name}: the lathe frame needs the op's source: {e}"))?;
    let frame = crate::turning::profile::Frame::about(&facets)
        .map_err(|e| format!("{name}: no spindle fits the op's source, so its turn has no frame to cut in: {e}"))?;
    let (o, p) = (frame.point(0.0, 0.0), frame.point(0.0, 1.0));
    let axis = LatheAxis::new(o, [p.x - o.x, p.y - o.y, p.z - o.z]).map_err(|e| format!("{name}: {e}"))?;
    // A helix about the spindle (the Threading kernel's half-turn
    // arcs) is no meridian chord: it is refused here by name, never
    // as a "skewed chord" deep in the field walk (the law above).
    if moves.iter().any(|m| arcs_about(&axis, m)) {
        return Err(if matches!(profile, LatheProfile::Thread { .. })
            || matches!(op.params, crate::operation::OpParams::Threading { .. })
        {
            format!("{name}: {LATHE_THREAD_REFUSAL}")
        } else {
            format!("{name}: {LATHE_HELIX_REFUSAL}")
        });
    }
    Ok(Some(LathePlan { profile, axis }))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// #8424: a blade the rack accepts is a blade outline the lathe
    /// stock field can build, and the field's refusal of a corner over
    /// half the width or the height is the rack's refusal too.
    #[test]
    fn a_sane_blade_is_a_blade_outline_the_field_builds() {
        let (_, base) = crate::tools::catalog().into_iter().find(|(n, _)| *n == "GT-0300").expect("the 3 mm blade");
        let mut judged = 0;
        for width in [1.0, 2.0, 3.0, 4.0] {
            for corner_r in [0.0, 0.25, 0.5, 0.75, 1.0, 1.5, 2.0, 2.5] {
                for flute_len in [0.5, 1.0, 2.0, 3.0, 8.0] {
                    let t = Tool { diameter: 20.0, width, corner_r, flute_len, ..base.clone() };
                    let outline = profile_of(&t).expect("a blade profile").validate();
                    assert_eq!(t.is_sane(), outline.is_ok(), "{t:?}: rack {:?}, field {outline:?}", t.why_not_sane());
                    judged += 1;
                }
            }
        }
        assert_eq!(judged, 160);
        for (name, t) in crate::tools::catalog().into_iter().filter(|(_, t)| t.kind == ToolKind::Groove) {
            assert!(profile_of(&t).expect("a blade profile").validate().is_ok(), "{name}");
        }
    }
}
