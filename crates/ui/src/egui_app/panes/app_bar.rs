//! The application bar (#5232, revD slice 6): SolidCraft's kit bar
//! (`solidcraft_ui_kit::app_bar`) with the CamCraft mark and name and the
//! File menu at the left; right of it, drawn by the app, the other menus,
//! a divider, the quick actions Save, Undo and Redo, and the document tabs;
//! at the right the Donate link, Feedback, Help and Settings. On Windows the
//! same 34-point bar owns the native-style caption buttons.
//!
//! The bar only draws and reports clicks. The File and Help menus are the
//! kit's menu popup (#5959). Each click goes to the path that
//! it used before: the menus and the quick actions run `run_cmd` (the
//! keyboard's path into `crate::actions`), Home and Settings toggle their
//! view state, and Donate and Help open a browser tab. The bar adds no
//! state change of its own (AGENTS.md "Everything Is a Command").
//!
//! Provenance: our own host code over SolidCraft's public kit API (used
//! with the maintainers' permission, decision 655); no vendor material.

use egui::{Color32, Id, Pos2, Rect, Ui, Vec2, pos2};
use solidcraft_ui_kit::app_bar::{self, AppBar, BarAction, BarButton, Handles, Pill, Report};
use solidcraft_ui_kit::app_bar_items::{Layout, Placement, Zone};
use camcraft_ui_kit::window_chrome::TitleBar;

use crate::egui_app::icons::IconSet;
use crate::egui_app::theme::{self, Tokens};
use crate::egui_app::{browser_open, donate, home, settings_drop};
use crate::state::State;

use super::app_bar_row::start_row;
use super::app_bar_controls;
use solidcraft_ui_kit::{Menu as KitMenu, MenuAnchor};

use super::menu_bar::{MENU_GAP, MENU_PAD};
use super::menu_rows::{Rows, help_items, menu_items};
use super::table::Menu;

/// The app's name beside its mark.
pub(in crate::egui_app) const NAME: &str = "CamCraft";
/// The kit's Feedback button: its AccessKit name and its hover text.
pub(in crate::egui_app) const FEEDBACK: &str = "Feedback";
const FEEDBACK_TIP: &str = "Report an issue or request a feature";
/// The Help button: its AccessKit name and hover text.
pub(in crate::egui_app) const HELP: &str = "Help";
/// Help opens the rendered user guide on the docs site (#5986).
pub(in crate::egui_app) const HELP_URL: &str = "https://neotech.github.io/Camcraft/guide/";
/// The × of the Donate pill.
pub(in crate::egui_app) const HIDE_DONATE: &str = "Hide Donate";
/// The File button's AccessKit name: the other menus say "menu" too.
pub(in crate::egui_app) const FILE_MENU: &str = "File menu";

const DONATE_ID: &str = "donate";

/// From the kit's File text to the right edge of its button: its padding
/// (8) and the layout gap (4) that the kit puts before the next item.
const FILE_TAIL: f32 = 12.0;

/// The kit's saved-layout list: the File button at the left, Home and the
/// kit's quick slots hidden (the app draws them after the menus), and the
/// right end as Donate, Feedback, Help, Settings (revD: Help, Settings
/// at the edge). Built each frame; the bar saves nothing.
fn kit_layout() -> Layout {
    let at = |id: &str, zone, shown| Placement { id: id.to_owned(), zone, shown };
    Layout {
        items: vec![
            at("home", Zone::Start, true),
            at("file", Zone::Start, true),
            at("donate", Zone::End, true),
            at("report", Zone::End, true),
            at("help", Zone::End, true),
            at("settings", Zone::End, true),
        ],
    }
}

/// Where the kit publishes the bar's parts in its widget registry.
const HANDLES: Handles<'static> = Handles {
    home: &[],
    home_rect: &[],
    file: &[],
    file_rect: &[],
    button: &[],
    separator: "camcraft:appbar:separator:",
    search: "camcraft:appbar:search",
    report: "camcraft:appbar:report",
    pill: "camcraft:appbar:pill:",
    settings: "camcraft:appbar:settings",
    version: "camcraft:appbar:version",
};

const fn button<'a>(id: &'a str, icon: &'a str, tip: &'a str) -> BarButton<'a> {
    BarButton { id, icon, tip, enabled: true, narrow: false, wide_only: false }
}

/// The Donate link pill (#5547): a normal control, not a primary. It wears
/// the bar's own raised control shade (`AppBar::open`) with the bar's text,
/// the pair the kit paints (it paints the label in the bar text, not in
/// `ink`; the pale `field_bg` of the light theme read 1.21:1 under it). The
/// accent fill stays with the one primary action of a surface (Generate on
/// the operation page).
fn donate_pill(pal: &Tokens, labelled: bool) -> Pill<'static> {
    Pill {
        id: DONATE_ID,
        icon: "heart",
        label: donate::DONATE,
        // The pill's label is in the kit's semibold face too.
        labelled,
        tip: donate::TIP,
        hide_tip: "Hide the Donate link until the next start",
        name: donate::DONATE,
        hide_name: HIDE_DONATE,
        fill: theme::app_bar(pal).open,
        ink: theme::app_bar(pal).text,
    }
}

/// The application bar over the ribbon.
pub fn app_bar(ui: &mut Ui, state: &mut State, pal: &Tokens, icons: Option<&IconSet>) {
    crate::egui_app::layout::ensure_kit_icons();
    donate::poll(ui.ctx(), state);
    poll_help(ui.ctx(), state);
    let rect = Rect::from_min_size(ui.cursor().min, ui.available_size());
    let skin = theme::app_bar(pal);
    ui.painter().rect_filled(rect, 0.0, skin.fill);
    let title_bar = TitleBar {
        traffic_lights: false,
        caption_buttons: state.custom_titlebar,
        hide_caption_buttons: false,
    };
    let title_bar = title_bar.layout(rect);
    if let Some(drag) = title_bar.drag {
        camcraft_ui_kit::window_chrome::drag_area(ui, drag);
    }
    let logo = logo_texture(ui.ctx());
    let accent = pal.accent;
    let mark = move |p: &egui::Painter, at: Pos2| paint_mark(p, at, logo.as_ref(), accent);
    let mut pills = Vec::new();
    let has_font = has_name_font(ui.ctx());
    if !donate_hidden(ui.ctx()) {
        pills.push(donate_pill(pal, has_font));
    }
    let file_id = file_popup_id(ui);
    let layout = kit_layout();
    let data = AppBar {
        items: Some(&layout),
        quick_ids: &[],
        mark: &mark,
        name: if has_font { NAME } else { "" },
        leading: None,
        home: button("home", "home", home::HOME),
        file: "File",
        file_open: bar_menu_open(ui.ctx(), file_id),
        actions: Vec::new(),
        quick: 0,
        help: button("help", "help", HELP),
        settings: button("settings", "settings", settings_drop::TIP),
        report: Report { label: FEEDBACK, tip: FEEDBACK_TIP, icon_only: true },
        pills,
        // The command search stands in the bar (key S).
        search: true,
        search_shortcut: Some(super::ribbon_search_ui::SEARCH_KEY),
        assistant: false,
        version: None,
        handles: HANDLES,
    };
    let out = app_bar::show(ui, &data, title_bar.content, title_bar.content);
    if let Some(field) = out.search {
        super::ribbon_search_ui::search_field(ui, state, pal, icons, field);
    }
    name_kit_widgets(ui);
    // The app's part of the start zone runs from the kit's File button to
    // the first item right of it (the Donate pill included).
    let right = out
        .edit_items
        .iter()
        .filter(|i| i.id != "tabs" && i.left >= out.tabs_start)
        .map(|i| i.left)
        .fold(out.tabs_end.min(out.controls_left), f32::min);
    let right = right - pal.item_spacing_x;
    let from = out.tabs_start + (MENU_GAP - FILE_TAIL - MENU_PAD).max(0.0);
    if right > from {
        start_row(ui, state, pal, icons, title_bar.content, from, right);
    }
    let mut toggle_file = false;
    let mut help_at = None;
    for action in out.actions {
        match action {
            BarAction::Home => home::open(state),
            BarAction::File { .. } => toggle_file = true,
            BarAction::Button { id } if id == "settings" => settings_drop::toggle(state),
            BarAction::Help { x } => help_at = Some(x),
            BarAction::Report => state.report_open = !state.report_open,
            BarAction::Pill { id } if id == DONATE_ID => donate::open(ui, state),
            BarAction::HidePill { id } if id == DONATE_ID => hide_donate(ui.ctx()),
            _ => {}
        }
    }
    file_menu(ui, state, out.file, toggle_file);
    help_menu(ui, state, rect, help_at);
    if let Some(captions) = title_bar.captions
        && let Some(action) = app_bar_controls::caption_buttons(ui, captions, pal)
    {
        app_bar_controls::run_action(state, ui.ctx(), action);
    }
}

/// The kit names its File button "File" and gives its gear no name; the
/// shell's tests and screen readers find them as "File menu" and
/// "Settings". The ids are the kit's own (`ui.scope_id()` salts).
fn name_kit_widgets(ui: &Ui) {
    let ctx = ui.ctx();
    ctx.accesskit_node_builder(ui.scope_id().with(("ab", "file")), |b| b.set_label(FILE_MENU));
    ctx.accesskit_node_builder(ui.scope_id().with("sc_prefs_button"), |b| {
        b.set_role(egui::accesskit::Role::Button);
        b.set_label(settings_drop::SETTINGS);
    });
}

/// The kit paints the name in its semibold family. A context without that
/// face (a bare test harness) gets the mark alone, never a panic.
fn has_name_font(ctx: &egui::Context) -> bool {
    let font = solidcraft_ui_kit::type_face::semibold(14.0);
    ctx.fonts_mut(|f| f.has_glyphs(&font, NAME))
}

fn file_popup_id(ui: &Ui) -> Id {
    ui.scope_id().with("camcraft-file-menu")
}

fn help_popup_id(ui: &Ui) -> Id {
    ui.scope_id().with("camcraft-help-menu")
}

/// Whether the bar's menu `id` is open: view state, kept for one context.
fn bar_menu_open(ctx: &egui::Context, id: Id) -> bool {
    ctx.data(|d| d.get_temp::<bool>(id.with("open"))).unwrap_or(false)
}

/// The File menu under the kit's File button, on the kit's menu popup
/// (#5959): the same rows, and the same `run_cmd` path, as the other
/// menus. A press on the button toggles it.
fn file_menu(ui: &Ui, state: &mut State, anchor: Rect, toggle: bool) {
    let machine = camcraft_app::part_in_spindle::active_work_kind(&state.world);
    bar_menu(ui, state, file_popup_id(ui), anchor, toggle, |rows, state| menu_items(rows, state, Menu::File, machine));
}

/// The Help menu under the kit's Help button: the Tips window of #3030
/// (the old band door), the shortcuts window and the user guide link of
/// #5232, on the kit's menu popup (#5959).
fn help_menu(ui: &Ui, state: &mut State, bar: Rect, at: Option<f32>) {
    let id = help_popup_id(ui);
    let key = id.with("x");
    let x = match at {
        Some(x) => {
            ui.ctx().data_mut(|d| d.insert_temp(key, x));
            x
        }
        None => ui.ctx().data(|d| d.get_temp::<f32>(key)).unwrap_or(bar.right()),
    };
    let anchor = Rect::from_min_max(pos2(x, bar.top()), pos2(x + 1.0, bar.bottom()));
    bar_menu(ui, state, id, anchor, at.is_some(), |rows, _| help_items(rows));
}

/// One of the kit bar's menus (File, Help): the kit's popup at `anchor`
/// while it is open, its pick run by `Rows::run`. `toggle` is the press of
/// its button this frame; the popup closes on a pick, Escape or a press
/// outside it.
fn bar_menu(ui: &Ui, state: &mut State, id: Id, anchor: Rect, toggle: bool, build: impl FnOnce(&mut Rows, &State) -> Vec<solidcraft_ui_kit::Item>) {
    let ctx = ui.ctx();
    let open = bar_menu_open(ctx, id) != toggle;
    ctx.data_mut(|d| d.insert_temp(id.with("open"), open));
    if !open {
        KitMenu::dismiss(ctx, id);
        return;
    }
    let mut rows = Rows::default();
    let items = build(&mut rows, state);
    let out = KitMenu::popup(ctx, id, MenuAnchor::Rect(anchor), &items, toggle);
    rows.run(ui, state, &out);
    if out.close {
        ctx.data_mut(|d| d.insert_temp(id.with("open"), false));
    }
}

/// Help > User guide: the guide in a browser tab.
pub(super) fn open_guide(ui: &Ui, state: &State) {
    browser_open::open(ui, state.browser_build, "help-browser", help_result_id(), HELP_URL);
}

fn donate_hidden_id() -> Id {
    Id::unique("camcraft-app-bar-donate-hidden")
}

/// The pill's × hides it until the next start: view state, no setting.
fn donate_hidden(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<bool>(donate_hidden_id())).unwrap_or(false)
}

fn hide_donate(ctx: &egui::Context) {
    ctx.data_mut(|d| d.insert_temp(donate_hidden_id(), true));
}

fn help_result_id() -> Id {
    Id::unique("camcraft-help-browser-result")
}

/// The browser worker's answer for Help, as Donate reports its own.
fn poll_help(ctx: &egui::Context, state: &mut State) {
    let Some(result) = browser_open::take_result(ctx, help_result_id()) else { return };
    if let Err(error) = result {
        state.fail("Browser", "Help: could not open the browser", format!("{error}. Open {HELP_URL}"));
    } else {
        state.clear_reason("Browser");
    }
}

/// The logotype as a texture, decoded one time for each context. `None`
/// (and one log line) when it does not decode: the mark is then a disc.
fn logo_texture(ctx: &egui::Context) -> Option<egui::TextureHandle> {
    let id = Id::unique("camcraft-app-bar-logo");
    if let Some(t) = ctx.data(|d| d.get_temp::<Option<egui::TextureHandle>>(id)) {
        return t;
    }
    let texture = match crate::egui_app::app_icon::decode() {
        Ok((rgba, w, h)) => {
            let image = egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &rgba);
            Some(ctx.load_texture("camcraft-app-bar-logo", image, egui::TextureOptions::LINEAR))
        }
        Err(e) => {
            diag_warn!("application bar mark: {e}");
            None
        }
    };
    ctx.data_mut(|d| d.insert_temp(id, texture.clone()));
    texture
}

fn paint_mark(p: &egui::Painter, at: Pos2, logo: Option<&egui::TextureHandle>, accent: Color32) {
    match logo {
        Some(t) => {
            let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
            p.image(t.id(), Rect::from_center_size(at, Vec2::splat(20.0)), uv, Color32::WHITE);
        }
        None => {
            p.circle_filled(at, 8.0, accent);
        }
    }
}

#[cfg(test)]
mod donate_pill_tests {
    use super::{Tokens, donate_pill};
    use crate::egui_app::{contrast, theme};

    /// #5547: the Donate pill is not a second primary. It never wears the
    /// accent fill, and its label reads at the 4.5:1 body floor in both
    /// built-in themes (the accent fill read 3.64:1 light, 2.93:1 dark).
    #[test]
    fn the_donate_pill_is_a_normal_control_that_reads_at_the_body_floor() {
        for t in [Tokens::DARK, Tokens::LIGHT] {
            let pill = donate_pill(&t, true);
            assert_ne!(pill.fill, t.accent, "Donate must not wear the primary's accent fill");
            assert_eq!(pill.fill, theme::app_bar(&t).open, "Donate wears the bar's raised control shade");
            let r = contrast::ratio(pill.ink, pill.fill);
            assert!(r >= contrast::BODY, "the Donate label reads {r:.2}:1, under {}:1", contrast::BODY);
            // The kit paints the pill label in the app bar text, not in `ink`
            // (#5546), so the painted pair is pinned too.
            let painted = contrast::ratio(theme::app_bar(&t).text, pill.fill);
            assert!(painted >= contrast::BODY, "the painted Donate label reads {painted:.2}:1");
        }
    }
}
