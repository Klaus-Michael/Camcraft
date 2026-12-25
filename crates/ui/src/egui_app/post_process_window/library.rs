//! #6571: the Library page of the Post process window: search and source
//! filter, the posts in a kit table grouped by where they come from, and the
//! selected post's detail card. Every document change is a command that the
//! old picker queued: "Use for <setup>" and a double click queue
//! `SelectPostNamed` (a shipped post) or `SelectPostFile` (a file),
//! "Load post (.cps)" `SelectPostDialog`, "Built-in" `SelectPostBuiltin`. The
//! star and "Set as default" are marks in the user's preferences: no command.
//! The list shows the posts that match the mounted machine; "Show all posts"
//! under it shows the others, which stay usable (#6077, `post_pick`).
//! Provenance: our own page over the SolidCraft kit's public controls; no
//! HSMWorks material involved.

use std::path::PathBuf;

use egui::{Align, Rect, ScrollArea, Ui};
use solidcraft_theme::Tokens;
use solidcraft_ui_kit::{CardSurface, Column, Segments, Table, Text, catalog_footer, icon_label_button, named_control, scope, segmented, text};

use camcraft_app::post_library::{PostEntry, PostSource};
use camcraft_app::schema::PostRef;
use camcraft_app::{machine, posting, setup};

use super::pane::TABS;
use super::rows::{self, EXT, GROUPS, NAME, Row, SERVES, SOURCES, STAR, STATE, UNITS, USED, View};
use super::detail;
use crate::egui_app::layout::{button, button_enabled, checkbox, kit_menu};
use crate::egui_app::library_view::{self, Head, star};
use crate::egui_app::post_pick::{Mismatch, SHOW_ALL_LABEL};
use crate::shortcut_keys::chord;
use crate::state::{CommandKind, State};

/// The search box's hint, and its accessible name.
pub(crate) const SEARCH: &str = "Search posts";
/// The accessible name of the list of setups.
pub(crate) const USE_FOR: &str = "Use for";
/// The primary action's hover words with no post picked.
pub(crate) const PICK_FIRST: &str = "Select a post first";
/// The primary action's label with no setup.
const USE_FOR_SETUP: &str = "Use for this setup";
/// A refused post's row stands back.
const REFUSED_OPACITY: f32 = 0.55;

/// What the primary action says, and why it cannot run, if it cannot.
#[derive(Default)]
pub(crate) struct Gate {
    pub label: String,
    why: Option<&'static str>,
}

impl Gate {
    pub(crate) fn ready(&self) -> bool {
        self.why.is_none()
    }

    pub(crate) fn hint(&self) -> String {
        match &self.why {
            Some(why) => why.to_string(),
            None => format!("Make this the setup's post ({} undoes it)", chord("Z")),
        }
    }
}

/// The id of the post that the active setup posts with now.
fn current_id(state: &State) -> Option<String> {
    rows::id_of(&posting::post_of(&state.world))
}

/// Why `e` cannot be made the setup's post, in words that name the cause.
fn blocked(e: &PostEntry, row: &Row, state: &State) -> Option<&'static str> {
    if row.missing {
        return Some("The file of this post is not in the post folder");
    }
    if e.problem.is_some() {
        return Some("This post refused to load");
    }
    (current_id(state).as_deref() == Some(e.id.as_str())).then_some("It is this setup's post already")
}

/// Why `e` does not match the mounted machine, in words. It does not shut the
/// action (#6077: every post is in reach); the post gate judges the program.
fn mismatch(e: &PostEntry, row: &Row, state: &State) -> Option<String> {
    if let Some(why) = row.why {
        return Some(why.words());
    }
    let kind = machine::kind_of(&state.world);
    (e.serves_kind(kind, posting::post_serves) == Some(false)).then(|| Mismatch::Kind(kind).words())
}

/// The row of the selected post in `view`, with its entry.
fn picked<'a>(state: &'a State, view: &'a View) -> Option<(&'a PostEntry, &'a Row)> {
    let e = state.post_pane.selected_entry()?;
    view.row(&e.id).map(|(_, r)| (e, r))
}

/// The primary action now.
pub(crate) fn gate(state: &mut State) -> Gate {
    let label = setup::active(&state.world).map_or_else(|| USE_FOR_SETUP.to_owned(), |s| format!("{USE_FOR} {s}"));
    let view = rows::view(state);
    let why = match picked(state, &view) {
        Some((e, row)) => blocked(e, row, state),
        None => Some(PICK_FIRST),
    };
    Gate { label, why }
}

/// The command that makes `e` the setup's post: the one that the picker queued.
fn command(e: &PostEntry) -> CommandKind {
    match &e.source {
        PostSource::Builtin => CommandKind::SelectPostNamed(e.id.clone()),
        PostSource::File(p) => CommandKind::SelectPostFile(p.clone()),
        PostSource::Session => CommandKind::SelectPostFile(PathBuf::from(&e.id)),
    }
}

/// The primary action: the post that is selected now, judged now.
pub(crate) fn assign(state: &mut State) {
    let view = rows::view(state);
    let pick = picked(state, &view).filter(|(e, row)| blocked(e, row, state).is_none()).map(|(e, _)| command(e));
    if let Some(cmd) = pick {
        state.pending.push_back(cmd);
    }
}

/// The page comes to the front: the list is read, and the setup's post is
/// the selection when there is none.
pub(crate) fn show(state: &mut State) {
    state.post_pane.refresh();
    if state.post_pane.selected.is_none() {
        state.post_pane.selected = current_id(state);
    }
    state.post_pane.reveal = state.post_pane.selected.clone();
    let view = rows::view(state);
    if let Some((slot, _)) = state.post_pane.selected.as_deref().and_then(|id| view.row(id)) {
        state.post_pane.browse.set_open(slot, true);
        if slot == rows::OTHERS {
            // The setup's post does not match the machine: show the ones that do, too.
            view.groups.iter().for_each(|g| state.post_pane.browse.set_open(g.slot, true));
        }
    }
}

/// Draw the page in the room that `ui` has left. `host` salts its ids.
pub(crate) fn page(ui: &mut Ui, state: &mut State, host: &str) {
    let _s = crate::frame_cost::span("ui/posts.library");
    crate::egui_app::icons::ensure_kit_icons();
    let mut refresh = false;
    let mut browse = std::mem::take(&mut state.post_pane.browse);
    scope(ui, |ui| {
        library_view::header(ui, host, SEARCH, &SOURCES, &mut browse, |ui| refresh = setup_and_refresh(ui, state, host));
        if let Some(name) = other_setup(state) {
            crate::egui_app::setup_pages::not_active_warning(ui, &name);
        }
    });
    state.post_pane.browse = browse;
    let top = ui.cursor().top() + Tokens::get().space_4;
    let room = ui.available_rect_before_wrap();
    let parts = library_view::split(ui, Rect::from_min_max(egui::pos2(room.left(), top), room.max.max(egui::pos2(room.left(), top))));
    let view = rows::view(state);
    drop_hidden(state, &view);
    library_view::place(ui, "posts-list", parts.list, |ui| scope(ui, |ui| list(ui, state, host, &view, &parts)));
    library_view::place(ui, "posts-count", parts.count, |ui| scope(ui, |ui| count(ui, state, &view.count)));
    library_view::place(ui, "posts-detail", parts.detail, |ui| scope(ui, |ui| card(ui, state, &view)));
    if refresh {
        // #2380: read the shipped folders again, then the list.
        posting::rescan();
        state.post_pane.entries = None;
    }
}

/// The setup that the window names when it is not the active one.
fn other_setup(state: &State) -> Option<String> {
    let name = state.post_window.as_deref().filter(|n| !n.is_empty())?;
    (setup::active(&state.world).as_deref() != Some(name)).then(|| name.to_owned())
}

/// A selection that no row shows is dropped, so no hidden post stays the
/// target of "Use for".
fn drop_hidden(state: &mut State, view: &View) {
    let p = &mut state.post_pane;
    if let Some(id) = p.selected.as_deref()
        && !view.row(id).is_some_and(|(slot, _)| p.browse.is_open(slot, view.first))
    {
        p.selected = None;
    }
}

/// Refresh, and the setup that "Use for" writes: the active one. Drawn right
/// to left. Returns whether Refresh was clicked.
fn setup_and_refresh(ui: &mut Ui, state: &mut State, host: &str) -> bool {
    let clicked = icon_label_button(ui, "Refresh", "refresh", true, false).on_hover_text("Read the post folder again").clicked();
    if let Some(active) = setup::active(&state.world) {
        let mut pick = None;
        let r = kit_menu(ui, (host, "use-for"), &active, 150.0, |ui| {
            for name in setup::names(&state.world) {
                if ui.selectable_label(name == active, &name).clicked() && name != active {
                    pick = Some(name);
                }
            }
        });
        crate::egui_app::fields::named(r, USE_FOR);
        text(ui, USE_FOR, Text::Inline);
        if let Some(name) = pick {
            if state.post_window.is_some() {
                state.post_window = Some(name.clone());
            }
            state.pending.push_back(CommandKind::ActivateSetup(Some(name)));
        }
    }
    clicked
}

/// The line under the list: how many posts it shows, and "Show all posts".
fn count(ui: &mut Ui, state: &mut State, words: &str) {
    let room = catalog_footer(ui, words).rect;
    library_view::place(ui, "posts-show-all", room, |ui| {
        ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
            let r = checkbox(ui, &mut state.post_pane.show_all, SHOW_ALL_LABEL)
                .on_hover_text("Show every post even when it does not match the mounted machine");
            if r.changed() && state.post_pane.show_all {
                state.post_pane.browse.set_open(rows::OTHERS, true);
            }
        });
    });
}

/// What the user did to a row this frame.
#[derive(Default)]
struct Hit {
    chose: Option<String>,
    assign: Option<String>,
    star: Option<String>,
}

fn list(ui: &mut Ui, state: &mut State, host: &str, view: &View, parts: &library_view::Split) {
    let head = |number: usize, label: &'static str, column: Column<'static>| Head { number, label, column };
    let star_head = head(STAR, "Fav", Column::new("Fav", 0.0).min_content_width(40.0));
    let name = head(NAME, "Name", Column::new("Name", 1.5).flex().min_content_width(150.0));
    let status = head(STATE, "State", Column::new("State", 0.0).min_content_width(120.0));
    let heads = if parts.wide {
        vec![
            star_head,
            name,
            head(SERVES, "Serves", Column::new("Serves", 1.0).flex().min_content_width(80.0)),
            head(EXT, "Ext", Column::new("Ext", 0.0).min_content_width(44.0)),
            head(UNITS, "Units", Column::new("Units", 0.0).min_content_width(56.0)),
            head(USED, "Used", Column::new("Used", 0.0).min_content_width(50.0)),
            status,
        ]
    } else {
        vec![star_head, name, status]
    };
    let shown: &[usize] = if parts.wide { &[STAR, NAME, SERVES, EXT, UNITS, USED, STATE] } else { &[STAR, NAME, STATE] };
    let p = &mut state.post_pane;
    let (selected, reveal) = (p.selected.clone(), p.reveal.take());
    let mut order = p.browse.order;
    let browse = &mut p.browse;
    let mut hit = Hit::default();
    let empty = (!view.groups.is_empty(), "No post matches.");
    library_view::table(ui, (host, parts.list), heads, &mut order, empty, |ui, table| {
        for g in &view.groups {
            let mut open = browse.is_open(g.slot, view.first);
            let label = GROUPS.get(g.slot).copied().unwrap_or("");
            if table.group(ui, label, label, g.rows.len(), &mut open).changed() {
                browse.set_open(g.slot, open);
            }
            if !open {
                continue;
            }
            for r in &g.rows {
                let response = ui.push_id(&r.id, |ui| row(ui, table, r, shown, selected.as_deref() == Some(r.id.as_str()), &mut hit)).inner;
                if reveal.as_deref() == Some(r.id.as_str()) {
                    ui.scroll_to_rect(response.rect, Some(Align::Center));
                }
            }
        }
    });
    p.browse.order = order;
    if let Some(id) = hit.star.take() {
        state.session_prefs.library.toggle_post(&id);
        state.persist_prefs();
        hit.chose = None;
        hit.assign = None;
    }
    if let Some(id) = hit.chose {
        let p = &mut state.post_pane;
        if let Some((slot, _)) = view.row(&id) {
            p.browse.set_open(slot, true);
        }
        p.selected = Some(id);
    }
    if let Some(id) = hit.assign {
        let cmd = state.post_pane.entries.as_ref().and_then(|l| l.iter().find(|e| e.id == id)).zip(view.row(&id)).filter(|(e, (_, r))| blocked(e, r, state).is_none()).map(|(e, _)| command(e));
        if let Some(cmd) = cmd {
            state.pending.push_back(cmd);
        }
    }
}

/// One post. The row is one Tab stop; a cell is the kit's inline text.
fn row(ui: &mut Ui, table: &mut Table<'_>, r: &Row, shown: &[usize], selected: bool, hit: &mut Hit) -> egui::Response {
    let response = table.row(ui, &r.id, selected, |row| {
        for &column in shown {
            if column == STAR {
                if row.cell(|ui| star::cell(ui, &r.id, r.favorite)) {
                    hit.star = Some(r.id.clone());
                }
                continue;
            }
            let words = r.cells.get(column).map_or("", String::as_str);
            row.cell(|ui| {
                ui.style_mut().interaction.selectable_labels = false;
                if r.refused && column != STATE {
                    ui.multiply_opacity(REFUSED_OPACITY);
                }
                let cell = text(ui, words, Text::Inline);
                if column == NAME {
                    cell.on_hover_text(&r.id);
                }
            });
        }
    });
    if response.clicked() {
        hit.chose = Some(r.id.clone());
    }
    if response.double_clicked() {
        hit.assign = Some(r.id.clone());
    }
    response
}

/// The detail card: the selected post, read after the list took its click.
fn card(ui: &mut Ui, state: &mut State, view: &View) {
    let t = Tokens::get();
    let room = ui.available_size();
    let pad = t.space_16;
    let id = picked(state, view).map(|(e, _)| e.id.clone());
    let mut starred = None;
    let mut tab = state.post_pane.tab.min(TABS.len() - 1);
    CardSurface(t).frame().inner_margin(pad).show(ui, |ui| {
        let inner = (room - egui::Vec2::splat(2.0 * pad + 2.0)).max(egui::Vec2::ZERO);
        ui.set_min_size(inner);
        ui.set_max_size(inner);
        let Some((e, row)) = picked(state, view) else {
            text(ui, detail::NOTHING, Text::Note("posts-nothing"));
            return;
        };
        let favorite = state.session_prefs.library.post_is_favorite(&e.id);
        if button(ui, if favorite { star::REMOVE } else { star::ADD }).clicked() {
            starred = id.clone();
        }
        ui.add_space(t.space_4);
        let why = blocked(e, row, state);
        detail::head(ui, e, row, why, mismatch(e, row, state).as_deref());
        let config = Segments { intrinsic: true, ..Default::default() };
        named_control(ui, "Post details", |ui| segmented(ui, &mut tab, &TABS, config));
        ui.add_space(t.space_4);
        ScrollArea::vertical().id_salt("posts-detail").auto_shrink([false, false]).show(ui, |ui| detail::tab(ui, e, row, tab));
    });
    state.post_pane.tab = tab;
    if let Some(id) = starred {
        state.session_prefs.library.toggle_post(&id);
        state.persist_prefs();
    }
}

/// The library's file actions, at the left of the footer: Load post (.cps),
/// Built-in and "Set as default".
pub(crate) fn actions(ui: &mut Ui, state: &mut State) {
    if crate::browser_files::button(ui, state.browser_refusal_of(&CommandKind::SelectPostDialog), "Load post (.cps)", "") {
        state.pending.push_back(CommandKind::SelectPostDialog);
    }
    let is_file = matches!(posting::post_of(&state.world), PostRef::File(_));
    if button_enabled(ui, is_file, "Built-in")
        .on_hover_text("Go back to the shipped default post")
        .on_disabled_hover_text("The setup uses a shipped post already")
        .clicked()
    {
        state.pending.push_back(CommandKind::SelectPostBuiltin);
    }
    let id = state.post_pane.selected_entry().map(|e| e.id.clone());
    let already = id.is_some() && state.session_prefs.library.default_post == id;
    let why = if already { "It is the default already" } else { "Select a post first" };
    if button_enabled(ui, id.is_some() && !already, "Set as default")
        .on_hover_text("Mark the selected post as the default of the library")
        .on_disabled_hover_text(why)
        .clicked()
    {
        state.session_prefs.library.default_post = id;
        state.persist_prefs();
    }
}
