//! The Rotary Parallel run choice (#7472, slice 2): the op's radial
//! stepdown read into the kernel's ladder, and the
//! one kernel entry that posts moves - the radial ladder
//! (`multiaxis::rotary_parallel_ladder`) when a stepdown is stated, else
//! the one pass at full depth (`multiaxis::rotary_parallel_leave_avoiding`,
//! or the wrap passes on a part that is no revolve) exactly as before
//! the stepdown existed. The generate arm in
//! `generate.rs` calls [`run`] inside its `guard_posed` closure, so the
//! params the centre-cut guard hands back reach whichever entry runs.
//!
//! Provenance: our own wiring of the #7472 kernel to the operation
//! layer, in the shape of `rotary_guided_arm.rs`; no vendor material
//! consulted.

use super::*;

/// The op's ladder: `None` when no stepdown is stated (and for Rotary
/// Contour, which has none).
pub(super) fn ladder_of(params: &OpParams) -> Option<crate::multiaxis::Ladder> {
    match params {
        OpParams::RotaryParallel { stepdown, max_passes, .. } => {
            stepdown.map(|stepdown| crate::multiaxis::Ladder { stepdown, max_passes: *max_passes })
        }
        _ => None,
    }
}

/// The Rotary Parallel kernel run: the radial levels from the stock's
/// skin down, skipping its air, when `ladder` is stated; else the one
/// pass at full depth over the grown ball (#7409; leave 0 is the kind
/// as it was), kept clear of the op's "Do not touch" items (#7407), or
/// the wrap passes with `wrap`'s tool on a part that is no revolve
/// (#7175). A ladder that cannot run is refused by name - by the kernel
/// (with "Do not touch" items among others), or here on a wrap part,
/// whose passes have no levels - never a fall back to the one pass.
pub(super) fn run(
    job: &crate::multiaxis::ParallelJob<'_>,
    ladder: Option<&crate::multiaxis::Ladder>,
    wrap: Option<&crate::tools::Tool>,
) -> Result<crate::cl::Toolpath, GenError> {
    match (ladder, wrap) {
        (Some(_), Some(_)) => Err(GenError::Invalid(WRAP_NO_LADDER.into())),
        (Some(l), None) => crate::multiaxis::rotary_parallel_ladder(job, l),
        (None, Some(tool)) => crate::multiaxis::rotary_parallel_wrap_leave(
            job.facets, job.stock, &job.ax, tool, job.p, job.c, job.radial, (job.leave, job.avoid),
        ),
        (None, None) => crate::multiaxis::rotary_parallel_leave_avoiding(
            job.facets, job.stock, job.picked, job.ax, job.p, job.c, job.radial, (job.leave, job.avoid),
        ),
    }
}

/// The refusal of a stepdown on a part that is no revolve (#7175's wrap
/// passes): the ladder's levels are proved over a solid of revolution only.
pub(super) const WRAP_NO_LADDER: &str = "Rotary Parallel: a stepdown cuts radial levels of a part that turns \
     about its axis, and this part is no revolve (it gets the wrap passes) - leave the stepdown empty";
