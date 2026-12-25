//! The Settings window (#4493): one window for the per-user application
//! settings - Appearance (with the UI scale of #4563), Graphics, Graphics
//! device (read-only), Tools and import, AI, Viewport toolbar, Updates and
//! About. #4494 (F2) moved three per-user rows in (`settings_moved.rs`).
//! #5957: the window is SolidCraft's kit Preferences window as it is
//! (`prefs_window`): the page list, the search over every page, Restore
//! page defaults, and OK / Cancel / Apply over a snapshot
//! (`state_settings.rs`). A choice shows at once; Apply and OK write it
//! to the per-user files (`prefs.json`, `view.json`), Cancel and Esc put
//! it back. None is on the undo history (#877). This replaces the
//! apply-at-once window of #3025. The app bar's gear opens it.
//!
//! Provenance: our own pages, written from the section list of issues
//! #3025 and #4493; the window is SolidCraft's public kit component (MIT
//! OR Apache-2.0 at the pinned rev; decision 655). Our own wording.

use camcraft_app::commands::{color_vision_of, theme_of};
use camcraft_app::schema::ColorVision;
use camcraft_app::view::{Antialias, UiScale};
use egui::Ui;
use solidcraft_ui_kit::prefs_window::{self, HostPage, Page};
use solidcraft_ui_kit::{Icon, settings_page};

use super::layout;
use super::settings_graphics as graphics;
use super::settings_rows::row;
use crate::shortcut_keys::command_key_for;
use crate::state::{CommandKind, State};

/// The window title and its AccessKit name.
pub(crate) const TITLE: &str = "Settings";
/// The kit's Restore Defaults for the page shown (our catalog's words,
/// `layout/kit_text.rs`); the tests press it by this name.
#[cfg(test)]
pub(crate) const RESET: &str = "Restore page defaults";
/// The footer of the kit's window (#5957).
pub(crate) const OK: &str = "OK";
pub(crate) const CANCEL: &str = "Cancel";
pub(crate) const APPLY: &str = "Apply";
/// The prefix of the names the kit's window publishes (`settings:ok`, ...).
pub(crate) const PREFIX: &str = "settings";
/// The width of an Appearance dropdown, at least (it grows to its longest row).
const DROP_W: f32 = 160.0;
/// The Appearance rows.
pub(crate) const THEME: &str = "Colour theme";
pub(crate) const COLOR_VISION: &str = "Colour vision";
/// #853 Part 2: the interface language row on Appearance.
pub(crate) const LANGUAGE: &str = "Language";
/// #4563: the zoom of the whole UI.
pub(crate) const UI_SCALE: &str = "UI scale";
/// The Graphics rows (#2958; they were in the Display menu, #2818).
pub(crate) const LINE_WIDTH: &str = "Line width";
pub(crate) const ANTIALIAS: &str = "Anti-aliasing";
/// The Graphics device rows.
pub(crate) const ADAPTER: &str = "Adapter";
pub(crate) const BACKEND: &str = "Backend";
pub(crate) const SAMPLES: &str = "Sample counts";
/// The Updates row (#2428; it was the Settings dropdown's one row).
pub(crate) const CHECK_FOR_UPDATES: &str = "Check for updates";
/// #7552: reopen the project that was open at the last clean quit.
pub(crate) const REOPEN_LAST_PROJECT: &str = "Reopen the last project at start";

/// One section of the window, in list order.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Section {
    #[default]
    Appearance,
    Graphics,
    Device,
    /// #4494: the tool library import choices.
    Tools,
    /// #4494: the AI Chat policy.
    Ai,
    /// #5892: the floating viewport toolbar's buttons.
    Toolbar,
    Navigation,
    Updates,
    About,
}

impl Section {
    #[cfg(test)]
    pub(crate) const ALL: [Section; 9] = [
        Section::Appearance, Section::Graphics, Section::Device, Section::Tools, Section::Ai, Section::Toolbar,
        Section::Navigation, Section::Updates, Section::About,
    ];

    /// The section's name in the list.
    pub(crate) const fn label(self) -> &'static str {
        match self {
            Section::Appearance => "Appearance",
            Section::Graphics => "Graphics",
            Section::Device => "Graphics device",
            Section::Tools => "Tools and import",
            Section::Ai => "AI",
            Section::Toolbar => "Viewport toolbar",
            Section::Navigation => "Navigation",
            Section::Updates => "Updates",
            Section::About => "About",
        }
    }

    /// The name the kit publishes the section's tab under.
    pub(crate) const fn handle(self) -> &'static str {
        match self {
            Section::Appearance => "settings:page:Appearance",
            Section::Graphics => "settings:page:Graphics",
            Section::Device => "settings:page:Device",
            Section::Tools => "settings:page:Tools",
            Section::Ai => "settings:page:Ai",
            Section::Toolbar => "settings:page:Toolbar",
            Section::Navigation => "settings:page:Navigation",
            Section::Updates => "settings:page:Updates",
            Section::About => "settings:page:About",
        }
    }
}

/// Open the window (view state, not a command). The ribbon's dropdowns
/// close, so no list stays open over it.
pub(crate) fn open(state: &mut State) {
    state.settings.open = true;
    state.ribbon_more = None;
    state.ribbon_view_open = false;
    state.ribbon_theme_open = false;
    state.ribbon_recent_open = None;
}

/// Open the window on one section (#4494: the links of the moved rows).
pub(crate) fn open_at(state: &mut State, section: Section) {
    open(state);
    state.settings.open_at(section as usize, PAGES.len());
}

/// Close the window as Cancel does: every setting goes back.
pub(crate) fn cancel(state: &mut State) {
    // Cancel asks nothing of the host's drafts: it cannot be refused.
    let _ = press(state, prefs_window::Button::Cancel);
}

/// Press a footer button (or Restore page defaults) without the pointer,
/// as a command or a key would: the kit does what the click does.
pub(crate) fn press(state: &mut State, button: prefs_window::Button) -> Result<(), String> {
    prefs_window::press(state, PAGES, button)
}

/// The entry label of a line width (the page keeps them as `LINE_NAMES`;
/// a test pins that the two agree).
#[cfg(test)]
#[must_use]
pub(crate) fn line_label(w: camcraft_app::view::LineWidth) -> String {
    format!("{} pt", w.word())
}

/// Why an anti-aliasing choice cannot be picked on this device, if it cannot.
pub(crate) fn antialias_refusal(state: &State, a: Antialias) -> Option<String> {
    (!state.samples_offered.contains(&a.samples()))
        .then(|| format!("This graphics device does not offer {} anti-aliasing.", a.word()))
}

/// The adapter and the backend from the startup GPU line (`gpu: adapter
/// "<name>" via <backend>[ — ...]`, `gpu::GpuInfo::log_line`). `None` when
/// no graphics device is in use (a headless run) or the line has another
/// form.
#[must_use]
pub(crate) fn device_of(gpu_line: Option<&str>) -> Option<(String, String)> {
    let rest = gpu_line?.strip_prefix("gpu: adapter \"")?;
    let (adapter, rest) = rest.split_once("\" via ")?;
    let backend = rest.split(" — ").next().unwrap_or(rest).trim();
    Some((adapter.to_owned(), backend.to_owned()))
}

/// The sample counts that the device offers, as one line ("1, 4").
#[must_use]
pub(crate) fn samples_line(offered: &[u32]) -> String {
    if offered.is_empty() {
        return "None".to_owned();
    }
    offered.iter().map(u32::to_string).collect::<Vec<_>>().join(", ")
}

/// Draw the window while it is open: the kit's Preferences window, with
/// its page list, its search, Restore page defaults and OK / Cancel /
/// Apply over a snapshot (#5957). The files wait for Apply or OK.
pub(crate) fn window(ctx: &egui::Context, state: &mut State) {
    if state.settings.open {
        layout::ensure_kit_icons();
        state.hold_prefs();
        state.settings_frame_start();
    } else if state.holds_prefs() {
        // Closed by a path other than the kit's close: what is held is
        // written (as OK would), never kept back for the session.
        state.prefs_hold.keys = false;
        let _ = state.write_held_prefs(false);
    }
    let options = prefs_window::Options {
        id: egui::Id::unique("settings-window"),
        prefix: PREFIX,
        labels: prefs_window::Labels {
            title: TITLE,
            icon: "settings",
            ok: OK,
            cancel: CANCEL,
            apply: APPLY,
            restore_defaults_hint: "Put back the default value of each setting on this page.",
        },
        sidebar_footer: None,
        above_page: None,
    };
    let was_open = state.settings.open;
    prefs_window::show(ctx, state, PAGES, &options, |_| {});
    if was_open {
        state.settings_frame_end();
    }
}

/// One page of the list: the section's name and its drawing.
const fn page(section: Section, icon: &'static str, draw: Draw, defaults: fn(&mut State)) -> Page<State> {
    Page::Host(HostPage {
        icon: Icon::Kit(icon),
        label: section.label(),
        group: None,
        handle: section.handle(),
        scroll: true,
        draw,
        defaults,
    })
}

type Draw = fn(&mut Ui, &mut State);

/// The pages, in `Section` order. A page icon the CamCraft icon set does
/// not hold yet paints nothing.
const PAGES: &[Page<State>] = &[
    page(Section::Appearance, "prefs_appearance", |ui, s| settings_page(ui, |ui| appearance(ui, s)), appearance_defaults),
    page(Section::Graphics, "prefs_graphics", |ui, s| settings_page(ui, |ui| graphics::page(ui, s)), graphics::defaults),
    page(Section::Device, "prefs_device", |ui, s| settings_page(ui, |ui| graphics::device(ui, s)), |_| {}),
    page(Section::Tools, "prefs_tools", |ui, s| settings_page(ui, |ui| super::settings_moved::tools(ui, s)), |s| {
        s.set_import_tool_holders(true);
        super::settings_moved::set_regenerate_linked(s, false);
        super::settings_planner::set_debug_v2_paths(s, false);
        super::settings_planner::set_debug_op_graph(s, false);
    }),
    page(Section::Ai, "prefs_ai", |ui, s| settings_page(ui, |ui| super::settings_moved::ai(ui, s)), |s| {
        super::settings_moved::set_offline_only(s, false);
    }),
    page(Section::Toolbar, "prefs_toolbar", |ui, s| settings_page(ui, |ui| super::settings_toolbar::draw(ui, s)), |s| {
        super::viewport_toolbar::reset(s);
    }),
    page(Section::Navigation, "prefs_navigation", super::settings_navigation::page, super::settings_navigation::defaults),
    page(Section::Updates, "prefs_updates", |ui, s| settings_page(ui, |ui| updates(ui, s)), |s| {
        set_check_for_updates(s, true);
    }),
    page(Section::About, "prefs_about", |ui, _| super::settings_about::draw(ui), |_| {}),
];

/// Theme and colour vision. A pick runs the same `SelectTheme` /
/// `SelectColorVision` that the Theme door queues (panes/theme_door.rs), at
/// once (`State::settings_pick`).
fn appearance(ui: &mut Ui, state: &mut State) {
    let theme = theme_of(&state.session_prefs);
    let vision = color_vision_of(&state.session_prefs);
    let mut chose: Option<CommandKind> = None;
    let mut chose_theme: Option<usize> = None;
    let options = state.theme_options();
    let selected = state.theme_selection_text();
    let help = "The colours of the whole application.";
    row(ui, THEME, Some(help), |ui| {
        layout::prop_row_hint(ui, THEME, help, |ui| {
            let r = layout::kit_menu(ui, "settings-theme", &selected, DROP_W, |ui| {
                for (k, (label, cmd)) in options.iter().enumerate() {
                    let current = matches!(cmd, CommandKind::SelectTheme(r) if *r == theme);
                    let why = if state.browser_build { crate::browser_files::refusal(cmd, false) } else { None };
                    let r = ui.add_enabled(why.is_none(), egui::Button::selectable(current, label.as_str()));
                    let r = match why {
                        Some(why) => r.on_disabled_hover_text(why),
                        None => r,
                    };
                    if r.clicked() && !current {
                        chose_theme = Some(k);
                    }
                }
            });
            layout::name_by_row(ui, r);
        });
    });
    let help = "Remap the colours for a colour-vision deficiency.";
    row(ui, COLOR_VISION, Some(help), |ui| {
        layout::prop_row_hint(ui, COLOR_VISION, help, |ui| {
            let rows: Vec<(ColorVision, String, Option<&str>)> =
                ColorVision::ALL.into_iter().map(|m| (m, m.label().to_owned(), None)).collect();
            let mut mode = vision;
            let r = layout::kit_choice(ui, "settings-vision", &mut mode, &rows, DROP_W);
            if mode != vision {
                chose = Some(CommandKind::SelectColorVision(mode));
            }
            layout::name_by_row(ui, r);
        });
    });
    language_row(ui, state);
    ui_scale_row(ui, state);
    reopen_last_project_row(ui, state);
    if let Some((_, cmd)) = chose_theme.and_then(|k| options.into_iter().nth(k)) {
        state.settings_pick(cmd);
    }
    if let Some(cmd) = chose {
        state.settings_pick(cmd);
    }
}

/// #853 Part 2: the interface language, generated from `Lang::ALL`. The
/// current value is `camcraft_i18n::lang()` (the language in force), so a
/// `CAMCRAFT_LANG` override is visible here and a pick is a deliberate
/// pin that wins over the system locale from then on.
fn language_row(ui: &mut Ui, state: &mut State) {
    let help = "The language of the interface. Follow the system locale when no language is pinned; CAMCRAFT_LANG overrides it for one run.";
    row(ui, LANGUAGE, Some(help), |ui| {
        layout::prop_row_hint(ui, LANGUAGE, help, |ui| {
            let current = camcraft_i18n::lang();
            let rows: Vec<(camcraft_i18n::Lang, String, Option<&str>)> =
                camcraft_i18n::Lang::ALL.into_iter().map(|l| (l, l.native_name().to_owned(), None)).collect();
            let mut pick = current;
            let r = layout::kit_choice(ui, "settings-language", &mut pick, &rows, DROP_W);
            if pick != current {
                state.settings_pick(CommandKind::SelectLanguage(pick));
            }
            layout::name_by_row(ui, r);
        });
    });
}

/// Restore page defaults on Appearance: the Dark theme, no colour-vision
/// remap, a 100 % UI scale and "follow the system locale" for the language.
fn appearance_defaults(state: &mut State) {
    let d = camcraft_app::prefs::ViewPrefs::default();
    if theme_of(&state.session_prefs) != d.theme {
        state.settings_pick(CommandKind::SelectTheme(d.theme));
    }
    if color_vision_of(&state.session_prefs) != d.color_vision {
        state.settings_pick(CommandKind::SelectColorVision(d.color_vision));
    }
    if state.ui_scale != UiScale::default() {
        state.select_ui_scale(UiScale::default());
    }
    // #853 Part 2: the default is "follow the system locale", not English.
    if state.language.is_some() || state.language_pinned {
        state.follow_system_language();
    }
    if !state.reopen_last_project {
        state.reopen_last_project = true;
        state.persist_prefs();
    }
}

fn reopen_last_project_row(ui: &mut Ui, state: &mut State) {
    let mut on = state.reopen_last_project;
    let changed = solidcraft_ui_kit::checkbox(ui, REOPEN_LAST_PROJECT, &mut on)
        .on_hover_text("Reopen the project that was open at the last clean quit when starting without a file")
        .changed();
    if changed {
        state.reopen_last_project = on;
        state.persist_prefs();
    }
}

/// #6440: the UI scale hint names the command key of this platform (`Cmd` on
/// macOS, `Ctrl` elsewhere), the key `ui_scale::frame` reads.
pub(crate) fn ui_scale_hint_for(macos: bool) -> String {
    let key = command_key_for(macos);
    format!(
        "The size of the whole application: text, icons and spacing. {key}+Plus, {key}+Minus and {key}+0 change it too."
    )
}

/// The hint of this platform, built once (the platform never changes).
fn ui_scale_hint() -> &'static str {
    static HINT: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    HINT.get_or_init(|| ui_scale_hint_for(cfg!(target_os = "macos")))
}

/// #4563: the UI scale. A pick is a per-user view setting (never a
/// command); the shell zooms egui to it (`ui_scale.rs`).
fn ui_scale_row(ui: &mut Ui, state: &mut State) {
    let mut chose = None;
    let hint = ui_scale_hint();
    row(ui, UI_SCALE, Some(hint), |ui| {
        layout::prop_row_hint(ui, UI_SCALE, hint, |ui| {
            let rows: Vec<(UiScale, String, Option<&str>)> =
                UiScale::ALL.into_iter().map(|s| (s, s.word().to_owned(), None)).collect();
            let mut pick = state.ui_scale;
            let r = layout::kit_choice(ui, "settings-ui-scale", &mut pick, &rows, DROP_W);
            if pick != state.ui_scale {
                chose = Some(pick);
            }
            layout::name_by_row(ui, r);
        });
    });
    if let Some(s) = chose {
        state.select_ui_scale(s);
    }
}

/// The startup update check (#2428).
fn updates(ui: &mut Ui, state: &mut State) {
    let help = "Check GitHub for new releases once per day on startup";
    let mut on = state.check_for_updates;
    let changed = solidcraft_ui_kit::checkbox(ui, CHECK_FOR_UPDATES, &mut on).on_hover_text(help).changed();
    if changed {
        set_check_for_updates(state, on);
    }
}

/// Keep the update-check choice; off also hides a shown update notice.
fn set_check_for_updates(state: &mut State, on: bool) {
    state.check_for_updates = on;
    if !on {
        state.update_available = None;
    }
    state.persist_prefs();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn device_of_reads_the_adapter_and_the_backend() {
        assert_eq!(
            device_of(Some("gpu: adapter \"Test GPU\" via Metal")),
            Some(("Test GPU".to_owned(), "Metal".to_owned()))
        );
        assert_eq!(
            device_of(Some("gpu: adapter \"Soft\" via GL — gl path: conservative feature set")),
            Some(("Soft".to_owned(), "GL".to_owned()))
        );
        assert_eq!(device_of(None), None);
        assert_eq!(device_of(Some("something else")), None);
    }

    #[test]
    fn samples_line_joins_the_counts() {
        assert_eq!(samples_line(&[1, 4]), "1, 4");
        assert_eq!(samples_line(&[]), "None");
    }
}
