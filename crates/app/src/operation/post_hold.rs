//! #6123: does an operation hold the post with its own findings, and the
//! status word that says so. One predicate for MCP, the job scripts and
//! the app's operation rows. Provenance: this repo's own Prime Directive
//! ("a result that a check finds unsafe must never read as ok") and the
//! post's per-op law in `posting.rs` (`stream_records`, `review_problems`);
//! no vendor material.
//!
//! The generation status (`OpStatus`) says whether the path is current
//! with its inputs. It does not say whether the post takes it. The post
//! refuses an operation in the program (not suppressed) when one of its
//! live warnings blocks the post (a gouge, a fixture hit, a rapid into
//! the part), or while it carries `needs_review` notes. Such a current
//! operation reads "unsafe" or "needs_review", never "ok".

use super::{GenStamp, OpStatus};
use crate::model;
use crate::schema::{Operation, OperationMeta};
use flecs_ecs::core::EntityViewGet; // not re-exported in prelude (0.2.2)
use flecs_ecs::prelude::{Entity, World};

/// What one operation brings to the post: its live warnings (the cached
/// ones plus the first-traverse recheck, as verify and the post read
/// them), the ones that block the post, and its review notes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PostHold {
    pub warnings: usize,
    pub blocking: usize,
    pub review: usize,
    pub suppressed: bool,
}

impl PostHold {
    /// The post refuses this operation for its own findings.
    #[must_use]
    pub fn holds(&self) -> bool {
        !self.suppressed && (self.blocking > 0 || self.review > 0)
    }
}

/// Read the hold of one operation from the world.
#[must_use]
pub fn post_hold(world: &World, entity: &Entity) -> PostHold {
    let warns = super::first_traverse_entity_warnings(world, entity);
    // #8143: a pair over the chip table is a warning of the operation (Review), and above twice the limit it stops the post.
    let chip = crate::chip_pair::of_entity(world, entity).map(|f| f.factor);
    PostHold {
        warnings: warns.len() + usize::from(chip.is_some()) + usize::from(crate::tool_body::drill_chuck::side_load(world, entity)),
        blocking: warns.iter().filter(|w| w.blocks_post()).count() + usize::from(chip.is_some_and(|f| f > crate::chip_pair::BLOCK_FACTOR)),
        // #7774: a V2 path holds the post like a review note.
        review: crate::commands::turn_places::review_notes(world, entity).len()
            + usize::from(crate::posting::is_experimental(world, entity)),
        suppressed: model::operation_of(world, entity).is_some_and(|op| op.suppressed),
    }
}

/// What a hold is computed from, read in place (no clone of the path or
/// the operation; the chip pair's judgement is not part of it, see `PostHoldCache`): the operation's stamp, suppression, review notes, move
/// count and cached warnings, and the content digest of the post script its
/// setup mounts (#8490: the live recheck reads that file's text, and an edit
/// outside the app can keep its modified time). The first-traverse revision
/// also tracks changes made directly to its world inputs (#5886).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HoldInputs {
    pub stamp: Option<GenStamp>,
    pub suppressed: bool,
    pub review: usize,
    pub moves: usize,
    pub cached: usize,
    pub post_digest: Option<[u8; 32]>,
    pub first_traverse_revision: u64,
}

/// Read the [`HoldInputs`] of one operation.
#[must_use]
pub fn hold_inputs(world: &World, entity: &Entity) -> HoldInputs {
    let view = entity.entity_view(world);
    let (stamp, suppressed, setup) = view.try_get::<&Operation>(|o| (o.stamp, o.suppressed, o.setup.clone())).unwrap_or_default();
    let review = view.try_get::<&OperationMeta>(|m| m.needs_review.len()).unwrap_or(0)
        + usize::from(crate::commands::turn_places::waits(world, entity)); // #8412: a change of its folder
    let (moves, cached) = model::with_toolpath(world, entity, |tp| (tp.path.len(), tp.warnings.len())).unwrap_or((0, 0));
    HoldInputs {
        stamp, suppressed, review, moves, cached,
        post_digest: super::first_traverse_entry::mounted_script_digest(world, setup.as_deref()),
        first_traverse_revision: super::first_traverse_live::cache_revision(world),
    }
}

/// The status word of an operation row: the generation status, except
/// that a current path the post refuses reads "unsafe" (a blocking
/// warning) or "needs_review" (review notes only).
#[must_use]
pub fn status_word(status: OpStatus, hold: &PostHold) -> &'static str {
    match status {
        OpStatus::Ok if hold.holds() && hold.blocking > 0 => "unsafe",
        OpStatus::Ok if hold.holds() => "needs_review",
        OpStatus::Ok => "ok",
        OpStatus::Stale => "stale",
        OpStatus::Never => "never",
        OpStatus::Failed => "failed",
    }
}
