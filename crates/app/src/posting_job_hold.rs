//! #7054 S4: the Post dialog's hold on the job. The hold is the post's own
//! check with nothing written (`post_hold`); here it runs on a copy of the
//! document, off the window's thread. The answer says only what the hold
//! says: the window decides if it is still about the document.
//! Provenance: our own code over `post_hold` and the document copy; no
//! HSMWorks material.

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::Arc;

use camcraft_post::watch::Scope;
use flecs_ecs::prelude::World;

use super::{hold, Stage, Watch, CANCELLED, STOPPED};
use crate::document_copy::{NotCopyable, Staged};
use crate::jobs::BeforeRun;

/// How a hold on the job ended.
#[derive(Debug)]
pub enum HoldChecked {
    /// The hold's own answer: `Ok(not_judged)` or the refusal.
    Held(Result<Option<String>, String>),
    /// The copy could not be made: no verdict on the program.
    NotCopied(NotCopyable),
}

/// The cause that keeps a hold in the window, `None` when the job can take
/// it. A native Agie job checks through its own writer's gate.
#[must_use]
pub fn hold_in_window(world: &World) -> Option<String> {
    hold::agie_one_mount(world).then(|| "an Agie Wire EDM job".to_owned())
}

/// Run the hold on the staged copy. Call it on the worker. A panic is a
/// refusal by name (never a pass), and so is a stop of `watch`. `before`
/// runs first (tests hold a job).
#[must_use]
pub fn check_hold(staged: Staged, per_op: bool, before: Option<BeforeRun>, watch: Arc<Watch>) -> HoldChecked {
    let _scope = Scope::install(Arc::clone(&watch));
    let held = catch_unwind(AssertUnwindSafe(|| {
        if let Some(before) = before {
            before();
        }
        if let Err(why) = watch.enter(Stage::Copying) {
            return HoldChecked::Held(Err(why));
        }
        match staged.into_world() {
            Ok(copy) => HoldChecked::Held(copy.run(|world| hold::post_hold(world, per_op))),
            Err(why) => HoldChecked::NotCopied(why),
        }
    }))
    .unwrap_or_else(|_| HoldChecked::Held(Err(STOPPED.into())));
    if watch.stopped() { HoldChecked::Held(Err(CANCELLED.to_owned())) } else { held }
}
