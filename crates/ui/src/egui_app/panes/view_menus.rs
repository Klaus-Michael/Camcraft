//! The View menu's two submenus (#4498): Panels (the panel toggles, the
//! Panel setups window, Reset layout) and Theme (the switcher rows and the
//! colour-vision modes), as SolidCraft kit items (#5959). They file layout
//! requests and commands; nothing here changes state of its own. Our own
//! code; no vendor material.

use camcraft_app::commands::{color_vision_of, theme_of};
use camcraft_app::schema::ColorVision;
use solidcraft_ui_kit::Item;

use crate::egui_app::layout::{self, ViewRow};
use crate::state::{CommandKind, LayoutRequest, State};

use super::menu_rows::{Act, Rows};

/// The menu text of a row label: a trailing "..." is the one-character "…"
/// of the desktop menu convention, which a row that opens a dialog ends with.
pub(in crate::egui_app) fn dots(label: &str) -> String {
    match label.strip_suffix("...") {
        Some(stem) => format!("{stem}\u{2026}"),
        None => label.to_owned(),
    }
}

/// The label of the row that opens the Settings window's full theme list (#5964).
pub(in crate::egui_app) const MORE_THEMES: &str = "More themes...";

/// The row of View > Panels that folds and opens the ribbon.
pub(in crate::egui_app) const RIBBON: &str = "Ribbon";

/// The Colour vision group title of View > Theme.
pub(in crate::egui_app) const COLOUR_VISION: &str = "Colour vision";

/// View > Panels: one check row for each panel (the viewport is always
/// open, its row greyed), one for the ribbon (off: folded to the names of
/// its groups), then Panel setups… and Reset layout.
pub(super) fn panels(rows: &mut Rows, state: &State) -> Vec<Item> {
    let mut out = Vec::new();
    for row in layout::ROWS.into_iter().filter(|r| layout::listed(*r, state.debug_op_graph)) {
        let label = dots(layout::row_label(row));
        match row {
            ViewRow::Viewport => {
                out.push(rows.item(&label, Act::Nothing).checked(true).off_because(Some("The 3D viewport is always open".to_owned())));
            }
            ViewRow::Panel(p) => out.push(rows.item(&label, Act::Layout(LayoutRequest::Toggle(p))).checked(state.panels_open.get(p))),
            ViewRow::Setups => {
                out.push(rows.item(RIBBON, Act::FoldRibbon).checked(!state.ribbon_view.folded));
                out.push(Item::sep());
                out.push(rows.item(&label, Act::PanelSetups));
            }
            ViewRow::Reset => out.push(rows.item(&label, Act::Layout(LayoutRequest::Reset))),
        }
    }
    out
}

/// View > Theme: the theme rows (the current one checked), then the
/// colour-vision modes. A pick queues the door's own command; a pick of
/// the theme or mode in force changes nothing.
pub(super) fn theme(rows: &mut Rows, state: &State) -> Vec<Item> {
    let current = theme_of(&state.session_prefs);
    let vision = color_vision_of(&state.session_prefs);
    let mut out = Vec::new();
    for (label, cmd) in state.theme_door_options() {
        if matches!(cmd, CommandKind::SelectThemeDialog) {
            // #5964: the kit's themes are in the Settings window's list.
            out.push(rows.item(&dots(MORE_THEMES), Act::MoreThemes));
        }
        let why = if state.browser_build { crate::browser_files::refusal(&cmd, false) } else { None };
        let text = dots(&label);
        let item = match cmd {
            CommandKind::SelectTheme(r) if r == current => rows.item(&text, Act::Nothing).checked(true),
            CommandKind::SelectTheme(r) => rows.item(&text, Act::Queue(Box::new(CommandKind::SelectTheme(r)))).checked(false),
            other => rows.item(&text, Act::Queue(Box::new(other))),
        };
        out.push(match why {
            Some(why) => item.off_because(Some(why.to_string())),
            None => item,
        });
    }
    out.push(Item::sep());
    out.push(Item::heading(COLOUR_VISION));
    for mode in ColorVision::ALL {
        let act = if mode == vision { Act::Nothing } else { Act::Queue(Box::new(CommandKind::SelectColorVision(mode))) };
        out.push(rows.item(mode.label(), act).checked(mode == vision));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// #1431, #5957: in the browser build the Browse row is off and says
    /// why on hover (the kit shows the row's tip); the other rows stay on.
    #[test]
    fn browse_is_off_in_the_browser_with_its_reason() {
        for browser in [true, false] {
            let mut state = State::new();
            state.browser_build = browser;
            let items = theme(&mut Rows::default(), &state);
            let browse = items.iter().find(|i| i.label == "Browse\u{2026}").expect("the Browse row");
            assert_eq!(browse.enabled, !browser);
            let tip = browser.then(|| crate::browser_files::NEEDS_PICKER.to_owned());
            assert_eq!(browse.tip, tip);
            let light = items.iter().find(|i| i.label == "Light").expect("the Light row");
            assert!(light.enabled, "a theme row stays on");
        }
    }
}
