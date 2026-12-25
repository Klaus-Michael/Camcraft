//! #4335 (U9 of #3663): the tool list header has source tabs, a search
//! box and the New tool…, Import…, Export… and Convert to components…
//! buttons. Guided setup… goes next to New tool… or below the row.
//! Import… opens a menu with the import mode (#899), the "Import tool
//! holders" choice (#889) and the file button. Esc clears the search.
//! Provenance: our own header row after the #3663 mock-up and the egui
//! menu docs; no HSMWorks material involved.

use crate::egui_app::layout::{button, shelf_popup};
use egui::{Align, Key, Layout, TextEdit, Ui, WidgetInfo};
use solidcraft_ui_kit::{Item, Menu};

use crate::browser_files::{self, NEEDS_PICKER};
use crate::state::{State, ToolSource};
use crate::actions;
use camcraft_app::commands::ImportMode;

/// The search box's AccessKit name and its placeholder text.
pub(crate) const SEARCH: &str = "Search tools";
pub(crate) const PLACEHOLDER: &str = "Filter by name, diameter or part number";
/// The buttons of the row.
pub(crate) const NEW: &str = "New tool…";
pub(crate) const GUIDED: &str = "Guided setup…";
pub(crate) const IMPORT: &str = "Import…";
pub(crate) const EXPORT: &str = "Export…";
/// The file button of the Import… menu.
pub(crate) const CHOOSE_FILE: &str = "Choose a library file…";
/// The source tabs, in the order the row shows them.
pub(crate) const DOCUMENT: &str = "Document";
pub(crate) const CATALOG: &str = "Catalog";
/// The width of the four standard buttons at the row's right.
const BUTTONS_W: f32 = 390.0;
const GUIDED_W: f32 = 110.0;

/// The header row, then the Tool refusal (if any).
pub(super) fn draw(ui: &mut Ui, state: &mut State) {
    // Keep Guided setup reachable on windows that only fit the standard row.
    let inline_guide = ui.available_width() >= BUTTONS_W + GUIDED_W + 320.0;
    let mut guided = false;
    let mut new_indexable = false;
    let Some(source) = state.tool_library.as_ref().map(|v| v.source) else {
        return;
    };
    let mut picked = source;
    let (mut new, mut export, mut import, mut convert) = (false, false, false, false);
    ui.horizontal(|ui| {
        ui.selectable_value(&mut picked, ToolSource::Document, DOCUMENT).on_hover_text("the tools of this document");
        ui.selectable_value(&mut picked, ToolSource::Library, super::components::SOURCE)
            .on_hover_text("the tool components: the built-in ones, your own library file and the document's");
        ui.selectable_value(&mut picked, ToolSource::Catalog, CATALOG)
            .on_hover_text("the built-in catalog: Add puts a tool into the document");
        ui.add_space(8.0);
        let guide_width = if inline_guide { GUIDED_W } else { 0.0 };
        let w = (ui.available_width() - BUTTONS_W - guide_width).max(120.0);
        search_box(ui, &mut state.tool_search, w);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            convert = button(ui, super::convert::OPEN)
                .on_hover_text("give the standalone tools of this document component stacks: a preview first, then one undo step")
                .clicked();
            export = browser_files::button(
                ui,
                None,
                EXPORT,
                "write the document's tools to a CamCraft (.camtools), PathPilot (.csv) or Hurco (.TCM) file",
            );
            import = import_menu(ui, state);
            new = button(ui, NEW).on_hover_text("make a new tool in this document").clicked();
            if inline_guide {
                guided = guided_button(ui);
            }
        });
    });
    if !inline_guide {
        ui.horizontal_wrapped(|ui| {
            guided = guided_button(ui);
            new_indexable = indexable_button(ui);
        });
    } else {
        ui.horizontal(|ui| {
            new_indexable = indexable_button(ui);
        });
    }
    if picked != source
        && let Some(view) = state.tool_library.as_mut()
    {
        view.source = picked;
    }
    if convert {
        state.open_convert();
    }
    if new {
        actions::begin_new_tool(state);
    }
    if export {
        state.export_tool_library_dialog();
    }
    if import {
        state.import_tool_library_dialog();
    }
    if guided {
        state.guided_tool = Some(crate::state::guided_tool::GuidedTool::new(state));
    }
    if new_indexable {
        state.open_indexable_mill();
    }
    super::super::issues_card::tool_library_reasons::refusal_word(ui, state);
}

fn guided_button(ui: &mut Ui) -> bool {
    crate::egui_app::layout::button(ui, GUIDED)
        .on_hover_text("Make a new tool in this document, one step at a time")
        .clicked()
}

fn indexable_button(ui: &mut Ui) -> bool {
    crate::egui_app::layout::button(ui, super::indexable_mill::OPEN)
        .on_hover_text("Make a new indexable mill from a cutter body and an insert")
        .clicked()
}

/// The search box: the placeholder while it is empty; Esc clears it.
fn search_box(ui: &mut Ui, text: &mut String, w: f32) {
    let r = ui.add(TextEdit::singleline(text).hint_text(PLACEHOLDER).desired_width(w));
    let shown = text.clone();
    r.widget_info(|| {
        let mut info = WidgetInfo::text_edit(true, &shown, &shown, PLACEHOLDER);
        info.label = Some(SEARCH.to_owned());
        info
    });
    let r = r.on_hover_text("words and numbers, each must match: \"6 ball\" finds the 6 mm ball nose mills; Esc clears");
    if (r.has_focus() || r.lost_focus()) && ui.input(|i| i.key_pressed(Key::Escape)) {
        text.clear();
    }
}

/// The ids of the Import… menu's rows.
const MODE_ADD: &str = "import-mode-add";
const MODE_UPDATE: &str = "import-mode-update";
const MODE_REPLACE: &str = "import-mode-replace";
const KEEP_NUMBERS: &str = "import-keep-numbers";
const HOLDERS: &str = "import-holders-setting";
const FILE: &str = "import-choose-file";

/// Import…: a menu on SolidCraft's kit menu (#5959) with the mode, the
/// link to the holders setting and the file row. Gives whether the file
/// row was picked.
fn import_menu(ui: &mut Ui, state: &mut State) -> bool {
    let r = button(ui, IMPORT).on_hover_text("import tools from a library file: pick what happens to a taken name, then the file");
    if !r.clicked() && !Menu::response_is_open(&r) {
        return false;
    }
    let mode = state.tool_import_mode;
    // A pick of a mode keeps the menu open.
    let choice = |id: &str, label: &str, m: ImportMode, tip: &str| Item {
        radio: true,
        checked: Some(mode == m),
        keep_open: true,
        tip: Some(tip.to_owned()),
        ..Item::action(id, label, "")
    };
    let keep_numbers = Item {
        checked: Some(state.keep_tool_numbers),
        keep_open: true,
        tip: Some("keep the file's tool numbers when free in the document; renumber any that collide".to_owned()),
        ..Item::action(KEEP_NUMBERS, "Keep free file numbers", "")
    };
    let file = Item { tip: Some("import tools from a CamCraft (.camtools/.json), PathPilot (.csv) or Hurco (.TCM) file (one undo step)".to_owned()), ..Item::action(FILE, CHOOSE_FILE, "") };
    let items = vec![
        Item::heading("A name the document has"),
        choice(MODE_ADD, "Add (rename duplicates)", ImportMode::Add, "an identical tool is skipped, a different tool of a taken name comes in as \"Name (2)\""),
        choice(MODE_UPDATE, "Update same-named", ImportMode::Update, "a same-named tool takes the file's definition in place (number kept; operations using it go Stale); new names are added"),
        choice(MODE_REPLACE, "Replace library", ImportMode::Replace, "update, and tools the file lacks are removed - refused if an operation uses one"),
        Item::sep(),
        keep_numbers,
        // #4494: the holders choice (#889) is a per-user setting now, in the
        // Settings window; the menu links to it.
        Item { tip: Some("Open this setting in the Settings window.".to_owned()), ..Item::action(HOLDERS, crate::egui_app::settings_moved::LINK_HOLDERS, "") },
        Item::sep(),
        file.off_because(state.in_browser(NEEDS_PICKER).map(str::to_owned)),
    ];
    match shelf_popup::button_items(&r, &items).map(|item| item.id) {
        Some(id) if id == MODE_ADD => state.tool_import_mode = ImportMode::Add,
        Some(id) if id == MODE_UPDATE => state.tool_import_mode = ImportMode::Update,
        Some(id) if id == MODE_REPLACE => state.tool_import_mode = ImportMode::Replace,
        Some(id) if id == KEEP_NUMBERS => state.keep_tool_numbers = !state.keep_tool_numbers,
        Some(id) if id == HOLDERS => crate::egui_app::settings_window::open_at(state, crate::egui_app::settings_window::Section::Tools),
        Some(id) if id == FILE => return true,
        _ => {}
    }
    false
}
