//! #5955: the kit toasts at the bottom right of the view, one column, the
//! most urgent lowest: a refused post (an error dot, no lifetime and no
//! close: it goes only when a later post succeeds or the document is
//! switched; Details opens its notice), the status message (an error dot
//! and no lifetime for a refusal, and no lifetime for a warning, until it
//! is closed or replaced; else [`STATUS_SECONDS`] with the kit's countdown
//! ring, paused while the pointer is on it), and an available update
//! (Release notes, closed for this session by its close). While an import
//! runs, its progress row says what an ordinary status would, and the
//! standing post refusal's own status is told by its toast. A status
//! longer than [`STATUS_CHARS`] is cut, with the whole text on hover and in
//! its AccessKit node. The same words written again show again: each write
//! of the status bumps its serial (`StatusText`), and the toast keys on the
//! words and the serial.
//! Provenance: our own glue over the SolidCraft kit's public toast and
//! `NoticeLifetime`; no HSMWorks material.

use egui::{Id, Rect, Ui};
use solidcraft_ui_kit::toast::{self, Action, Extras, Lead, NoticeLifetime, Place};

use crate::egui_app::{status_alert, update_notice};
use crate::post_job::{CHECKING, WAITING};
use crate::state::State;

/// How long an ordinary status message stays.
pub(crate) const STATUS_SECONDS: f64 = 6.0;
/// The longest status the toast shows whole.
pub(crate) const STATUS_CHARS: usize = 240;
/// The refused post's button.
pub(crate) const DETAILS: &str = "Details";
/// The update toast's button.
pub(crate) const RELEASE_NOTES: &str = "Release notes";

/// The status toast's view state, kept in egui's memory: the text it
/// shows, whether that is a refusal, its lifetime and whether it was
/// closed, and where it was drawn (its hover pauses the countdown).
#[derive(Clone, Default)]
struct StatusToast {
    text: String,
    /// The status's write serial when last seen: a new write of the same
    /// words has a new serial.
    key: u64,
    alert: bool,
    life: Option<NoticeLifetime>,
    closed: bool,
    expired: bool,
    rect: Option<Rect>,
}

/// A status that stays until it is closed or replaced: a refusal, or a
/// message that carries a warning ("moved ... - warning: ...", "posted ...
/// - WARNING: ...").
fn sticky(state: &State) -> bool {
    status_alert::is_alert(state) || state.status.contains("warning:") || state.status.contains("WARNING")
}

/// Paint the toasts into `free`, the lowest first, and return their rects.
pub(super) fn paint(ui: &Ui, free: Rect, state: &mut State) -> Vec<Rect> {
    let mut rects = Vec::new();
    let mut free = free;
    let shown = refusal(ui, free, state);
    stack(shown, &mut rects, &mut free);
    let shown = status(ui, free, state);
    stack(shown, &mut rects, &mut free);
    let shown = update(ui, free, state);
    stack(shown, &mut rects, &mut free);
    rects
}

/// The next toast goes above a drawn one.
fn stack(shown: Option<toast::Shown>, rects: &mut Vec<Rect>, free: &mut Rect) {
    if let Some(s) = shown {
        rects.push(s.rect);
        free.max.y = s.rect.top() - 8.0;
    }
}

/// A refused post: never timed, never closed here.
fn refusal(ui: &Ui, free: Rect, state: &mut State) -> Option<toast::Shown> {
    let doc_version = state.doc_version;
    let refusal = state.post_refusal.as_mut()?;
    let text = refusal.toast_text(doc_version);
    let shown = toast::show(ui, free, Place::Corner, text.clone(), Lead::Dot(true), &[(DETAILS, Action::Primary)], Extras::default());
    announce(ui, shown.as_ref(), &text, "refusal");
    if shown.as_ref().is_some_and(|s| s.clicked == Some(0)) {
        refusal.recall();
    }
    shown
}

/// The status message; a refusal stays until it is closed or replaced.
fn status(ui: &Ui, free: Rect, state: &State) -> Option<toast::Shown> {
    let id = Id::unique("view-notices-status");
    let mut st: StatusToast = ui.ctx().data(|d| d.get_temp(id)).unwrap_or_default();
    let key = state.status.serial();
    // New words, or the same words written again after the toast went.
    if st.text != *state.status || (st.key != key && (st.closed || st.expired)) {
        let alert = status_alert::is_alert(state);
        let life = (!sticky(state)).then(|| NoticeLifetime::new(STATUS_SECONDS));
        st = StatusToast { text: state.status.to_string(), alert, life, ..StatusToast::default() };
    }
    st.key = key;
    let now = ui.input(|i| i.time);
    let held = st.rect.is_some_and(|r| ui.input(|i| i.pointer.hover_pos()).is_some_and(|p| r.contains(p)));
    st.expired = st.life.as_mut().is_some_and(|life| life.advance(now, held));
    // While an import runs its progress row says what an ordinary status
    // would; the standing post refusal's own status is told by its toast.
    let refusal_said = state.post_refusal.as_ref().is_some_and(|r| st.text == camcraft_app::post_refusal_note::status_line(&r.reason));
    // #7054: so does the post's card, for the post's own line.
    let post_said = state.post_jobs.busy() && [CHECKING, WAITING].contains(&st.text.as_str());
    let quiet = (!st.alert && state.import_in_progress()) || refusal_said || post_said;
    let shown = if st.text.is_empty() || st.closed || st.expired || quiet {
        None
    } else {
        let countdown = st.life.as_ref().map(|life| ((life.remaining() / STATUS_SECONDS) as f32, STATUS_SECONDS));
        // A long message is cut so its toast fits the view; its hover has
        // the whole text.
        let words = if st.text.chars().count() > STATUS_CHARS {
            format!("{}\u{2026}", st.text.chars().take(STATUS_CHARS).collect::<String>())
        } else {
            st.text.clone()
        };
        let extras = Extras { close: Some("toast:status:close"), countdown, ..Extras::default() };
        toast::show(ui, free, Place::Corner, words, Lead::Dot(st.alert), &[], extras)
    };
    // #192: a refusal reads with its "! " marker, as the strip's line did.
    let said = if st.alert { format!("! {}", st.text) } else { st.text.clone() };
    announce(ui, shown.as_ref(), &said, "status");
    st.rect = shown.as_ref().map(|s| s.rect);
    if shown.as_ref().is_some_and(|s| s.closed) {
        st.closed = true;
    }
    ui.ctx().data_mut(|d| d.insert_temp(id, st));
    shown
}

/// An available update, until its close is clicked (for this session).
fn update(ui: &Ui, free: Rect, state: &mut State) -> Option<toast::Shown> {
    update_notice::take_browser_result(ui.ctx(), state);
    let info = update_notice::visible_update(state)?.clone();
    let id = Id::unique("view-notices-update-closed");
    if ui.ctx().data(|d| d.get_temp::<String>(id)).as_deref() == Some(info.version.as_str()) {
        return None;
    }
    let tip = update_notice::tooltip_text(&info);
    let tips = [tip.as_str()];
    let extras = Extras { close: Some("toast:update:close"), tips: &tips, ..Extras::default() };
    let text = update_notice::notice_text(&info);
    let shown = toast::show(ui, free, Place::Corner, text.clone(), Lead::Dot(false), &[(RELEASE_NOTES, Action::Primary)], extras);
    announce(ui, shown.as_ref(), &text, "update");
    if let Some(s) = &shown {
        if s.clicked == Some(0) {
            update_notice::open_notes(ui, state, &info);
        }
        if s.closed {
            ui.ctx().data_mut(|d| d.insert_temp(id, info.version.clone()));
        }
    }
    shown
}

/// The toast's words for AccessKit (a label node over the text, clear of
/// its buttons and its close), so a screen reader and the behaviour tests
/// read what the toast paints.
fn announce(ui: &Ui, shown: Option<&toast::Shown>, text: &str, key: &str) {
    let Some(s) = shown else {
        return;
    };
    let right = s.close.map_or(s.rect.right(), |c| c.left());
    let bottom = s.buttons.iter().map(|b| b.top()).fold(s.rect.bottom(), f32::min);
    let words = Rect::from_min_max(s.rect.min, egui::pos2(right.max(s.rect.left()), bottom.max(s.rect.top())));
    let response = ui.interact(words, Id::unique(("view-toast-words", key)), egui::Sense::hover());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, text));
    // A cut toast has its whole text on hover.
    response.on_hover_text(text);
}
