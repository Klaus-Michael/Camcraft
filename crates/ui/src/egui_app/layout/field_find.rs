//! #6443: a find-a-field request. The command search names a field of the
//! open operation by its row label; the property page focuses that row's
//! control when it draws the row, without changing a value. The request is
//! one slot of egui temp data (no list, nothing that grows).
//!
//! #7202: the request stays until the field holds the focus over one whole
//! frame (a row that starts out of view scrolls in first, and egui drops a
//! focus that its widget does not keep), or until [`FRAME_LIMIT`] frames
//! have passed: then the page says so. It belongs to the operation page
//! that answers it: it ends with no word when the user moves the focus to
//! another control, or when that page is left or shows another operation.
//! Provenance: our own design over egui's temp data; no vendor material.

use egui::{Context, Id};

/// Frames a request may live before it ends unfocused: the search closes,
/// the page draws, the row scrolls in and its control takes the focus.
pub const FRAME_LIMIT: u64 = 30;

/// Frames the operation page may be missing (from the request, or from its
/// last draw) before the request counts as left behind: the search closes
/// and the page draws in the next frames.
pub const PAGE_GAP: u64 = 3;

/// Frames the claimed control must keep the focus before the request ends:
/// egui keeps a focus for the frame it was given even when the widget is not
/// drawn, so the frame after that one proves it.
const HOLD_FRAMES: u64 = 2;

/// The open request: the row label, the frame it was asked in, the page
/// that answers it (set by the first page that draws) with the last frame
/// it was seen in, and the control that last claimed the focus for it
/// (with that frame).
#[derive(Clone, Copy, Debug)]
struct Find {
    label: &'static str,
    frame: u64,
    page: Option<Id>,
    seen: u64,
    claimed: Option<(Id, u64)>,
    single_draw: bool,
}

fn key() -> Id {
    Id::unique("camcraft.field_find")
}

fn open(ctx: &Context) -> Option<Find> {
    ctx.data(|d| d.get_temp::<Find>(key()))
}

fn store(ctx: &Context, f: Find) {
    ctx.data_mut(|d| d.insert_temp(key(), f));
}

fn end(ctx: &Context, f: Find, why: &str) {
    tracing::debug!(field = f.label, why, "field search: the request ended");
    ctx.data_mut(|d| d.remove::<Find>(key()));
}

/// Ask the property page to focus the row labelled `label`.
pub fn request(ctx: &Context, label: &'static str) {
    let frame = ctx.cumulative_frame_nr();
    store(ctx, Find { label, frame, page: None, seen: frame, claimed: None, single_draw: false });
}

/// Show a refusal's row once, even when its control does not claim focus.
pub fn request_row(ctx: &Context, label: &'static str, target: &str) {
    let frame = ctx.cumulative_frame_nr();
    let page = Some(Id::unique(target));
    store(ctx, Find { label, frame, page, seen: frame, claimed: None, single_draw: true });
}

/// #7414: ask page `target` (not the operation page) to focus the row
/// labelled `label`. The request belongs to that page from the start, so an
/// operation page drawn meanwhile ends it as a left page.
pub fn request_on(ctx: &Context, label: &'static str, target: &str) {
    let frame = ctx.cumulative_frame_nr();
    // Not seen yet: a row answers only after its page announced itself.
    let seen = frame.saturating_sub(1);
    store(ctx, Find { label, frame, page: Some(Id::unique(target)), seen, claimed: None, single_draw: false });
}

/// #7414: [`on_page`] for a page that answers only its own requests
/// ([`request_on`]): an open request of another page is left as it is.
pub fn on_own_page(ctx: &Context, target: &str) -> Option<&'static str> {
    let own = open(ctx).is_some_and(|f| f.page == Some(Id::unique(target)));
    if own { on_page(ctx, target) } else { None }
}

/// The page of operation `target` draws this frame, before its rows. A
/// request that another operation's page answered, or whose page was not
/// drawn for more than [`PAGE_GAP`] frames, ends with no word. The label
/// comes back once when the field did not take the focus within
/// [`FRAME_LIMIT`] frames on this page.
pub fn on_page(ctx: &Context, target: &str) -> Option<&'static str> {
    let mut f = open(ctx)?;
    let now = ctx.cumulative_frame_nr();
    let page = Id::unique(target);
    if now.saturating_sub(f.seen) > PAGE_GAP
        || f.page.is_some_and(|p| p != page)
        || (f.single_draw && now.saturating_sub(f.frame) > PAGE_GAP)
    {
        end(ctx, f, "its page was left");
        return None;
    }
    if now.saturating_sub(f.frame) > FRAME_LIMIT {
        tracing::warn!(field = f.label, frames = FRAME_LIMIT, "field search: the field did not take the focus");
        end(ctx, f, "the frame limit");
        return Some(f.label);
    }
    f.page = Some(page);
    f.seen = now;
    store(ctx, f);
    None
}

/// Whether the row labelled `label` must scroll into view and claim the
/// focus this frame. Only a row of the page that [`on_page`] announced this
/// frame answers. The request stays until its control held the focus, and
/// ends when the user gave the focus to another control after the claim.
pub fn take(ctx: &Context, label: &str) -> bool {
    let Some(f) = open(ctx) else {
        return false;
    };
    let now = ctx.cumulative_frame_nr();
    if f.label != label || f.page.is_none() || f.seen != now {
        return false;
    }
    if f.single_draw {
        end(ctx, f, "the refusal row was drawn");
        #[cfg(test)]
        HITS.with(|h| h.set(h.get() + 1));
        return true;
    }
    let Some((id, at)) = f.claimed else {
        return true;
    };
    match ctx.memory(|m| m.focused()) {
        Some(has) if has == id => {
            if now.saturating_sub(at) >= HOLD_FRAMES {
                end(ctx, f, "the field has the focus");
            }
            false
        }
        Some(_) => {
            end(ctx, f, "the user moved the focus");
            false
        }
        // egui dropped the claim: the row was not drawn yet. Claim again.
        None => true,
    }
}

/// The row's control `id` asked for the focus for the open request.
pub fn claimed(ctx: &Context, id: Id) {
    if let Some(mut f) = open(ctx) {
        f.claimed = Some((id, ctx.cumulative_frame_nr()));
        store(ctx, f);
    }
}

#[cfg(test)]
thread_local! {
    static HITS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// Show field requests that a row took on this thread (#6442).
#[cfg(test)]
pub fn hits() -> u64 {
    HITS.with(std::cell::Cell::get)
}

/// The number of open requests (0 or 1); for the leak pin.
#[cfg(test)]
pub fn open_requests(ctx: &Context) -> usize {
    usize::from(open(ctx).is_some())
}

#[cfg(test)]
#[path = "field_find_tests.rs"]
mod tests;

#[cfg(test)]
mod refusal_tests {
    use super::*;

    /// One egui pass; the texture deltas are cleared as egui asks.
    fn pass(ctx: &Context) {
        ctx.run_ui(Default::default(), |_| {}).textures_delta.clear();
    }

    /// `passes` frames after the request, is it still taken?
    fn taken_after(passes: usize) -> bool {
        let ctx = Context::default();
        pass(&ctx);
        request_row(&ctx, "Stepdown", "A");
        for _ in 0..passes {
            pass(&ctx);
        }
        assert_eq!(on_page(&ctx, "A"), None);
        take(&ctx, "Stepdown")
    }

    #[test]
    fn a_request_is_fresh_for_three_frames_and_not_a_fourth() {
        assert!(taken_after(3), "three frames later it is still taken");
        assert!(!taken_after(4), "four frames later it is stale");
    }

    #[test]
    fn a_stale_or_used_request_leaves_no_slot() {
        let ctx = Context::default();
        request_row(&ctx, "Stepdown", "A");
        assert_eq!(open_requests(&ctx), 1);
        assert!(!take(&ctx, "Other"), "another label does not take it");
        assert!(take(&ctx, "Stepdown"));
        assert_eq!(open_requests(&ctx), 0, "a used request is removed");
    }
}
