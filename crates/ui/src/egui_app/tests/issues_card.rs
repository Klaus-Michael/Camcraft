//! #5503 (revD slice 10): the Issues card under the view. One row for each
//! open issue with one fix button that runs an existing command or opens
//! the page of the cause; the card folds to the Issues pill at the lower
//! left with the counts as text; the counts agree with the Browser pill;
//! a refused post stays a failed row.
//! Gate map: covers ui::egui_app::issues_card (rows, draw) and
//! ui::egui_app::workspace (issues_fold).
//! Provenance: our own tests, specced from the revD mockups and the
//! workspace seam; no HSMWorks material involved.

use egui_kittest::kittest::NodeT;

use super::pane_fold::{chip_texts, make_stale, seeded, H};
use super::*;
use crate::egui_app::issues_card::rows::{self, Counts, Fix, Level};
use crate::state::PanelSetupAsk;
mod checks_review; // #5504: the Jobs and Checks tabs, in their own files.
mod fixture_cover;
mod issues_checks;
mod issues_jobs;
mod jobs_agree;
mod notices;
mod refusal_field; // #6442: the row action of a refusal that names its field.
mod post_mismatch; // #6132: machine/post mismatch persists in Issues after posting.
// #5953: the pill and the kit words, in their own file.
pub(super) mod pill;
// #6185: state words and setup refusals, reasons in the card.
mod state_words;
mod same_offset;
mod gap_rows; mod seat_rows; mod setup_refusals; // #8329 #8305
mod stale_reason_frame_cost;
mod stale_reason_lifecycle;

fn rows_of(h: &H) -> Vec<rows::IssueRow> {
    rows::collect(&h.state().state)
}

/// The pill's counts, as its setting button reads them (#5953).
fn pill_text(h: &H) -> String {
    let counts = Counts::of(&h.state().state);
    if counts.total() == 0 { "No issues".to_owned() } else { counts.text() }
}

/// Open the Issues card by its pill's counts, as the user does. A refused
/// generation opens the card by itself, so a card that stands open stays.
/// The #6006 page tests open the card with it too (#6175).
pub(super) fn open_card(h: &mut H) {
    // A refused generation opens the card by itself (#5887).
    if !h.state().dock.is_folded(&Tab::Issues) {
        return;
    }
    let want = pill_text(h);
    let button = h
        .query_all_by_role(egui::accesskit::Role::Button)
        .find(|n| n.accesskit_node().label().is_some_and(|l| l.starts_with(&want)))
        .expect("the pill's counts button");
    button.click();
    h.run_steps(3);
    assert!(!h.state().dock.is_folded(&Tab::Issues), "the pill opens the card");
}

/// The shell starts with the Issues card folded to its pill at the lower
/// left of the view, under the Browser side (the shell layout test calls
/// this).
pub(super) fn assert_issues_pill_layout(h: &H) {
    let dock = &h.state().dock;
    assert!(dock.is_folded(&Tab::Issues), "shell: the Issues card starts as its pill");
    let pill = pill::issues_pill(h).expect("the Issues pill");
    let view = dock.rect_of(&Tab::Viewport).expect("the view's room");
    assert!(view.contains_rect(pill), "shell: the Issues pill {pill:?} is on the view {view:?}");
    assert!(pill.left() < view.center().x && pill.top() > view.center().y, "shell: the Issues pill {pill:?} is at the lower left");
}

#[test]
fn issues_card_layout_when_open() {
    let mut h = seeded();
    open_card(&mut h);
    let dock = &h.state().dock;
    let card = dock.rect_of(&Tab::Issues).expect("the open Issues card is laid out");
    let view = dock.rect_of(&Tab::Viewport).expect("the view's room");
    assert!(card.top() >= view.bottom(), "the Issues card {card:?} is under the view {view:?}");
    for side in [Tab::Browser, Tab::Properties] {
        let r = dock.rect_of(&side).expect("side card");
        assert!(r.bottom() <= card.top(), "the host's bottom row is under {side:?} {r:?}: {card:?}");
    }
    assert!(card.width() > 1366.0 / 2.0, "the bottom row spans the window: {card:?}");
    let n = Counts::of(&h.state().state).total();
    let tab = h.get_by_label(&format!("Issues {n}")).rect();
    assert!(card.contains(tab.center()), "the Issues tab {tab:?} is in its card {card:?}");
    for label in ["Show warnings", "Choose machine"] {
        let b = h.get_by_label(label).rect();
        assert!(card.contains_rect(b), "the fix button {label:?} {b:?} is whole in the card {card:?}");
    }
}

#[test]
fn a_stale_operation_gives_one_row_with_regenerate() {
    let mut h = seeded();
    make_stale(&mut h);
    let stale: Vec<_> = rows_of(&h).into_iter().filter(|r| r.level == Level::Stale).collect();
    assert_eq!(stale.len(), 1, "one stale row: {stale:?}");
    assert_eq!(stale[0].fix, Fix::Regenerate("Contour1".into()));
    assert!(stale[0].cause.starts_with("Contour1 is stale: "), "the cause names the operation: {}", stale[0].cause);
    open_card(&mut h);
    h.get_by_label("Regenerate").click();
    h.run_steps(4);
    let w = &h.state().state.world;
    let e = model::find_by_name(w, "Contour1").expect("the seed's op");
    assert_ne!(camcraft_app::operation::status_of(w, &e), camcraft_app::operation::OpStatus::Stale, "Regenerate generated it again");
    assert!(rows_of(&h).iter().all(|r| r.level != Level::Stale), "no stale row is left");
}

#[test]
fn a_missing_machine_gives_one_row_with_choose_machine() {
    let mut h = seeded();
    let machine: Vec<_> = rows_of(&h).into_iter().filter(|r| matches!(r.fix, Fix::ChooseMachine(_))).collect();
    assert_eq!(machine.len(), 1, "the seed has no machine: one row {machine:?}");
    assert_eq!(machine[0].level, Level::Note);
    assert!(machine[0].cause.starts_with("No machine"), "{}", machine[0].cause);
    open_card(&mut h);
    let done = h.state().state.history.done_len();
    h.get_by_label("Choose machine").click();
    h.run_steps(2);
    assert!(
        h.state().state.machines_pane.window.is_some(),
        "Choose machine opens the Machines window: {:?}",
        h.state().state.machines_pane.window
    );
    assert_eq!(h.state().state.history.done_len(), done, "opening a page is no command");
}

#[test]
fn the_folded_pill_shows_the_counts_as_text() {
    let mut h = seeded();
    make_stale(&mut h);
    let counts = Counts::of(&h.state().state);
    assert!(counts.stale == 1 && counts.notes >= 1, "a stale op and the missing machine: {counts:?}");
    assert!(h.state().dock.is_folded(&Tab::Issues), "the card starts folded");
    assert!(h.state().dock.rect_of(&Tab::Issues).is_none(), "the folded card is out of the engine");
    let texts = chip_texts(&h, &Tab::Issues);
    let want = counts.text();
    assert!(want.contains("1 stale"), "{want}");
    assert!(texts.contains(&want), "the pill paints the counts as text: {texts:?}");
    open_card(&mut h);
    assert!(h.state().dock.rect_of(&Tab::Issues).is_some());
    // The kit's collapse button folds it back to the pill.
    assert!(h.state_mut().dock.fold(&Tab::Issues));
    h.run_steps(3);
    assert!(h.state().dock.is_folded(&Tab::Issues), "a folded card is its pill");
    assert!(h.state().dock.rect_of(&Tab::Issues).is_none(), "the folded card leaves the engine");
    assert!(chip_texts(&h, &Tab::Issues).contains(&want));
    open_card(&mut h);
    // The card's close folds it too: the counts never leave the screen.
    h.state_mut().dock.close(&Tab::Issues);
    h.run_steps(3);
    assert!(h.state().dock.is_folded(&Tab::Issues), "a closed card is its pill");
    assert!(!chip_texts(&h, &Tab::Issues).is_empty());
}

/// The number before `word` in the Browser pill's text, 0 when absent.
fn pill_number(pill: &str, word: &str) -> usize {
    let at = pill.find(&format!(" {word}")).map_or("", |i| &pill[..i]);
    at.rsplit(|c: char| !c.is_ascii_digit()).next().and_then(|n| n.parse().ok()).unwrap_or(0)
}

/// Both pills fold; the Browser pill's text and the Issues counts.
fn browser_pill(h: &mut H) -> String {
    if !h.state().dock.is_folded(&Tab::Browser) {
        assert!(h.state_mut().dock.fold(&Tab::Browser));
    }
    h.run_steps(3);
    chip_texts(h, &Tab::Browser).join(" ")
}

#[test]
fn the_counts_match_the_browser_pill() {
    let mut h = seeded();
    make_stale(&mut h);
    let check = |h: &mut H, refused: usize| {
        let counts = Counts::of(&h.state().state);
        let browser = browser_pill(h);
        assert_eq!(counts.stale, pill_number(&browser, "stale"), "stale: Issues {counts:?}, Browser {browser:?}");
        assert_eq!(
            counts.failed,
            pill_number(&browser, "blocked") + pill_number(&browser, "post refused"),
            "failed operations: Issues {counts:?}, Browser {browser:?}"
        );
        assert_eq!(counts.refused, refused, "the standing refusal window is its own item: {counts:?}");
        let texts = chip_texts(h, &Tab::Issues).join(" ");
        assert_eq!(texts.contains("refused"), refused > 0, "the Issues pill names the refusal: {texts}");
    };
    // Without a refusal window.
    check(&mut h, 0);
    // With one standing: the failed count of the two pills still agrees, and
    // the Issues pill adds the refusal as its own "refused" item.
    let before = Counts::of(&h.state().state);
    let refusal = crate::egui_app::post_refusal::PostRefusal::new(
        &h.state().state,
        std::path::PathBuf::from("out.nc"),
        "Contour1: the tool collides with the fixture".to_owned(),
    );
    h.state_mut().state.post_refusal = Some(refusal);
    h.run_steps(2);
    check(&mut h, 1);
    let after = Counts::of(&h.state().state);
    assert_eq!(after.failed, before.failed, "the refusal window is not one more failed operation");
    assert_eq!(after.total(), before.total() + 1, "but it is counted, not dropped");
}

#[test]
fn choose_tool_opens_the_page_of_a_blocked_operation() {
    let mut h = seeded();
    h.state_mut().state.pending.push_back(CommandKind::DeleteByName("EM-0600-4FL".into()));
    h.run_steps(4);
    let row = rows_of(&h).into_iter().find(|r| r.fix == Fix::ChooseTool("Contour1".into())).expect("a blocked op is a Choose tool row");
    assert_eq!(row.level, Level::Failed);
    assert!(row.cause.starts_with("Contour1 failed: "), "{}", row.cause);
    open_card(&mut h);
    let done = h.state().state.history.done_len();
    h.get_by_label("Choose tool").click();
    h.run_steps(3);
    assert_eq!(h.state().state.ui_target, UiTarget::Operation("Contour1".into()), "Choose tool opens the operation page");
    assert_eq!(h.state().state.history.done_len(), done, "opening a page is no command");
}

#[test]
fn choose_machine_opens_the_setup_machine_page_for_a_misfit_operation() {
    let mut h = seeded();
    h.state_mut().state.pending.push_back(CommandKind::LoadBuiltinMachine("Sodick ALC400G".into()));
    h.run_steps(4);
    let row = rows_of(&h)
        .into_iter()
        .find(|r| r.operation() == Some("Contour1") && r.level == Level::Failed)
        .expect("a misfit op is a Failed row for Contour1");
    assert_eq!(row.fix, Fix::ChooseMachine(String::new()));
    assert!(row.cause.contains("wire EDM"), "{}", row.cause);
    open_card(&mut h);
    let done = h.state().state.history.done_len();
    h.get_by_label("Choose machine").click();
    h.run_steps(3);
    assert_eq!(
        h.state().state.machines_pane.window.as_deref(),
        Some(""),
        "Choose machine opens the Machines window for the implicit setup"
    );
    assert_eq!(h.state().state.history.done_len(), done, "opening a page is no command");
}

#[test]
fn show_warnings_opens_the_page_of_the_operation() {
    let mut h = seeded();
    let row = rows_of(&h).into_iter().find(|r| matches!(r.fix, Fix::Open(_))).expect("the seed's op has warnings to read");
    assert_eq!(row.fix, Fix::Open("Contour1".into()));
    open_card(&mut h);
    let done = h.state().state.history.done_len();
    h.get_by_label("Show warnings").click();
    h.run_steps(3);
    assert_eq!(h.state().state.ui_target, UiTarget::Operation("Contour1".into()), "Show warnings opens the operation page");
    assert_eq!(h.state().state.history.done_len(), done, "opening a page is no command");
}

#[test]
fn a_refused_post_stays_a_failed_row() {
    let mut h = seeded();
    let refusal = crate::egui_app::post_refusal::PostRefusal::new(
        &h.state().state,
        std::path::PathBuf::from("out.nc"),
        "Contour1: the tool collides with the fixture".to_owned(),
    );
    h.state_mut().state.post_refusal = Some(refusal);
    h.run_steps(2);
    let failed = |h: &H| rows_of(h).into_iter().find(|r| r.fix == Fix::ShowRefusal);
    let row = failed(&h).expect("the refusal is a row");
    assert_eq!(row.level, Level::Failed, "a refusal is never softened");
    assert_eq!(rows_of(&h)[0].level, Level::Failed, "failed rows come first");
    // An edit does not lift it: only the gate does.
    h.state_mut().state.doc_version += 1;
    h.run_steps(2);
    let row = failed(&h).expect("the refusal stays after an edit");
    assert_eq!(row.level, Level::Failed);
    assert!(row.cause.ends_with("The document has changed since."), "{}", row.cause);
    // Folded, the pill still counts it, as its own "refused" item.
    let texts = chip_texts(&h, &Tab::Issues).join(" ");
    assert!(texts.contains("1 refused"), "the pill keeps the refusal: {texts}");
}

/// A refusal window stands with `reason` (the test sets `post_refusal`
/// directly, as the other refusal tests do).
fn refuse(h: &mut H, reason: &str) {
    let refusal = crate::egui_app::post_refusal::PostRefusal::new(
        &h.state().state,
        std::path::PathBuf::from("out.nc"),
        reason.to_owned(),
    );
    h.state_mut().state.post_refusal = Some(refusal);
    h.run_steps(2);
}

#[test]
fn a_multi_line_refusal_keeps_the_whole_reason_in_its_row() {
    let mut h = seeded();
    refuse(&mut h, "Contour1: the tool collides with the fixture\nline 2: the plunge is too deep.\n\nline 3: the spindle is not set\n");
    let row = rows_of(&h).into_iter().find(|r| r.fix == Fix::ShowRefusal).expect("the refusal is a row");
    assert_eq!(
        row.cause,
        "Post refused: Contour1: the tool collides with the fixture line 2: the plunge is too deep. line 3: the spindle is not set. Nothing was written.",
        "every line is kept, joined, with no doubled stop"
    );
    // A reason that ends in a full stop does not end "..".
    refuse(&mut h, "the tool collides.");
    let row = rows_of(&h).into_iter().find(|r| r.fix == Fix::ShowRefusal).expect("row");
    assert_eq!(row.cause, "Post refused: the tool collides. Nothing was written.");
}

/// #5953: the kit's card paints one line of its summary, so the whole cause
/// stays in the card's accessible name, its hover and its details.
#[test]
fn a_failed_row_keeps_its_whole_cause_in_its_name() {
    let mut h = seeded();
    let long = "the tool collides with the fixture while it plunges beside the uncut wall and the spindle stops short of the stock, ".repeat(6);
    refuse(&mut h, &long);
    open_card(&mut h);
    let row = rows_of(&h).into_iter().find(|r| r.fix == Fix::ShowRefusal).expect("row");
    assert!(row.cause.len() > 600, "a long cause: {}", row.cause.len());
    let card = h
        .query_by_role_and_label(egui::accesskit::Role::DisclosureTriangle, &row.cause)
        .expect("the card's summary carries the whole cause")
        .rect();
    let button = h.get_by_label("Show refusal").rect();
    assert!(card.right() <= button.left() + 1.0, "the card leaves the fix button whole: {card:?} {button:?}");
}

#[test]
fn close_with_a_standing_refusal_keeps_the_refused_count_on_the_pill() {
    let mut h = seeded();
    refuse(&mut h, "Contour1: the tool collides with the fixture");
    open_card(&mut h);
    h.state_mut().dock.close(&Tab::Issues);
    h.run_steps(3);
    assert!(h.state().dock.is_folded(&Tab::Issues), "a closed card is its pill");
    let texts = chip_texts(&h, &Tab::Issues).join(" ");
    assert!(texts.contains("1 refused"), "Close keeps the refusal on the pill: {texts}");
    // The collapse button does the same.
    open_card(&mut h);
    assert!(h.state_mut().dock.fold(&Tab::Issues));
    h.run_steps(3);
    assert!(chip_texts(&h, &Tab::Issues).join(" ").contains("1 refused"), "folded: the refusal stays on the pill");
}

/// A store file of its own, so two runs never share one.
fn store(tag: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("camcraft-issues-card-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a temp folder for the setups");
    dir.join(camcraft_app::prefs::SETUPS_FILE_NAME)
}

/// Save `dock` as `name`, put the default layout back, load `name`.
fn save_and_load(state: &mut State, dock: &mut Workspace, name: &str) -> Workspace {
    state.panel_setup_ask = Some(PanelSetupAsk::Save(name.to_owned()));
    dock.settle(state);
    assert_eq!(state.status, format!("panel setup '{name}' saved"));
    let mut back = Workspace::default_layout();
    assert!(back.is_folded(&Tab::Issues), "the default layout starts as the pill");
    state.panel_setup_ask = Some(PanelSetupAsk::Load(name.to_owned()));
    back.settle(state);
    assert_eq!(state.status, format!("panel setup '{name}' loaded"));
    back
}

#[test]
fn a_saved_layout_keeps_the_card_open_and_loads_closed_or_folded_as_the_pill() {
    let mut state = State::new();
    state.load_panel_setups_from(store("layout"));
    // Saved open: loads open.
    let mut dock = Workspace::default_layout();
    dock.unfold(&Tab::Issues);
    assert!(dock.is_open(&Tab::Issues) && !dock.is_folded(&Tab::Issues), "the card is open to save");
    let back = save_and_load(&mut state, &mut dock, "Open");
    assert!(back.is_open(&Tab::Issues) && !back.is_folded(&Tab::Issues), "saved open, it loads open");
    // Saved folded (a folded card saves as closed): loads as the pill.
    let mut dock = Workspace::default_layout();
    dock.unfold(&Tab::Issues);
    assert!(dock.fold(&Tab::Issues), "the card folds");
    let back = save_and_load(&mut state, &mut dock, "Folded");
    assert!(back.is_folded(&Tab::Issues), "saved folded, it loads as the pill");
    // Saved closed: loads as the pill.
    let mut dock = Workspace::default_layout();
    dock.unfold(&Tab::Issues);
    dock.close(&Tab::Issues);
    let back = save_and_load(&mut state, &mut dock, "Closed");
    assert!(back.is_folded(&Tab::Issues), "saved closed, it loads as the pill");
    // Saved before the card existed: loads as the pill.
    let old = camcraft_app::prefs::SavedSetup { name: "Old".to_owned(), dock: workspace::old_setup("machines_beside_properties") };
    state.panel_setups.setups.push(old);
    let mut back = Workspace::default_layout();
    state.panel_setup_ask = Some(PanelSetupAsk::Load("Old".to_owned()));
    back.settle(&mut state);
    assert_eq!(state.status, "panel setup 'Old' loaded");
    assert!(back.is_folded(&Tab::Issues), "an older layout loads as the pill");
}
