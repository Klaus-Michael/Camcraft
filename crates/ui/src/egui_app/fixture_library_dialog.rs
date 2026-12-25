//! The fixture library dialogs (#339 slice 6), opened from a setup's
//! Fixtures node menu: "Save fixture to library" (check the setup's
//! fixtures, pick the datum, add a note; a name already in the library
//! asks before it is replaced) and "Insert from library" (pick an entry,
//! type the datum's origin and rotation, Insert - one undoable
//! `InsertFixture` through the queue; Delete removes the entry from the
//! library file after a confirmation). The kit `Window` frame (#5958) with
//! its fixed footer (`kit_window::dialog`); Escape or the title row's close
//! button closes it. The Replace and Delete
//! confirms are kit prompts (`kit_prompt`). "Add built-in vise…" (#788) shares
//! the window; its body is `fixture_vise_dialog`. So does "Add
//! accessory…" (#789, `fixture_accessory_dialog`).
//! Provenance: our own layout over our own library format; no vendor
//! fixture material consulted.

use egui::{Id, RichText, ScrollArea, TextEdit};

use camcraft_app::fixture_library::DatumChoice;
use camcraft_app::units::Unit;

use crate::state::{CommandKind, ErrorScope, FixtureLibDialog, InsertFixtureDraft, State};

use super::fields::{num_plain_row, num_row};
use super::layout::{Look, Seg, kit_segments, prop_row};
use super::fixture_profile_dialog::ProfileDialogAct;
use solidcraft_ui_kit::Action;

/// What a click asked for; applied after the dialog is drawn.
enum Act {
    Close,
    LoadProfileDxf,
    Save { replace: bool },
    Insert(Box<CommandKind>),
    /// Ask before the picked library entry is deleted.
    AskDelete,
    /// Close the dialog and open the Stock page of this setup.
    OpenStock(String),
}

/// The Insert button's command for this draft (`None`: nothing picked).
#[must_use]
pub(crate) fn insert_command(d: &InsertFixtureDraft) -> Option<CommandKind> {
    let entry = d.selected.clone()?;
    Some(CommandKind::InsertFixtureFromLibrary {
        entry,
        setup: (!d.setup.is_empty()).then(|| d.setup.clone()),
        pos: d.pos,
        rpy_deg: d.rpy_deg,
    })
}

fn setup_label(setup: &str) -> &str {
    if setup.is_empty() { "the setup" } else { setup }
}

/// The footer of each dialog (#6191): its primary and closing buttons, an
/// optional third one, and whether the primary one can be pressed. The
/// buttons stay in the kit window's fixed footer, never in its scroll.
fn footer(dialog: &FixtureLibDialog) -> (&'static str, &'static str, Option<&'static str>, bool) {
    match dialog {
        FixtureLibDialog::Save(_) => ("Save", "Cancel", None, true),
        FixtureLibDialog::Insert(d) => ("Insert", "Cancel", Some("Delete from library…"), insert_command(d).is_some()),
        FixtureLibDialog::Plate(_) | FixtureLibDialog::Accessory(_) => ("Place", "Cancel", None, true),
        FixtureLibDialog::Vise(d) => ("Place", "Cancel", super::fixture_vise_dialog::no_stock(d).then_some("Open the Stock page"), true),
        FixtureLibDialog::Profile(_) => ("Insert", "Cancel", None, true),
    }
}

/// What a footer answer asks for.
fn footer_act(dialog: &mut FixtureLibDialog, answer: Action, ctx: &egui::Context, u: Unit) -> Option<Act> {
    match (answer, dialog) {
        (Action::Cancel, _) => Some(Act::Close),
        (Action::Ok, FixtureLibDialog::Save(_)) => Some(Act::Save { replace: false }),
        (Action::Ok, FixtureLibDialog::Insert(d)) => insert_command(d).map(|c| Act::Insert(Box::new(c))),
        (Action::Ok, FixtureLibDialog::Plate(d)) => Some(Act::Insert(Box::new(super::fixture_plate_dialog::place_command(d)))),
        (Action::Ok, FixtureLibDialog::Vise(d)) => Some(Act::Insert(Box::new(super::fixture_vise_dialog::place_command(d)))),
        (Action::Ok, FixtureLibDialog::Accessory(d)) => match super::fixture_accessory_dialog::place_command(d) {
            Ok(c) => Some(Act::Insert(Box::new(c))),
            // #6884: a non-finite yaw is refused by name in the dialog,
            // which stays open; no unrotated accessory is placed.
            Err(why) => {
                d.error = Some(why);
                None
            }
        },
        (Action::Ok, FixtureLibDialog::Profile(d)) => super::fixture_profile_dialog::settled_insert(ctx, u, d).map(|c| Act::Insert(Box::new(c))),
        (Action::Apply, FixtureLibDialog::Insert(d)) => d.selected.is_some().then_some(Act::AskDelete),
        (Action::Apply, FixtureLibDialog::Vise(d)) => Some(Act::OpenStock(d.setup.clone())),
        _ => None,
    }
}

pub(crate) fn window(ctx: &egui::Context, state: &mut State) {
    window_with_kinds(ctx, state, &camcraft_app::accessory::KINDS);
}

/// `window`, with the kind buttons the accessory body offers (#7002): the
/// app passes `accessory::KINDS`, so the pick refusal below has one honest
/// test that clicks a kind with no default through the real window.
pub(crate) fn window_with_kinds(ctx: &egui::Context, state: &mut State, kinds: &[&str]) {
    let u = state.units();
    let browser_why = state.in_browser(crate::browser_files::NEEDS_PICKER);
    let path = state.fixture_library_path().map(|p| p.display().to_string()).unwrap_or_else(|e| e);
    state.read_vise_fit();
    let Some(dialog) = state.fixture_lib.as_mut() else {
        return;
    };
    let mut act: Option<Act> = None;
    let title = match &*dialog {
        FixtureLibDialog::Save(_) => "Save fixture to library",
        FixtureLibDialog::Insert(_) => "Insert from library",
        FixtureLibDialog::Plate(_) => "Add fixture plate",
        FixtureLibDialog::Vise(_) => "Add built-in vise",
        FixtureLibDialog::Accessory(_) => "Add accessory",
        FixtureLibDialog::Profile(_) => "Add profile fixture",
    };
    let (ok, cancel, third, valid) = footer(dialog);
    let mut refused: Option<String> = None;
    let (closed, answer) =
        super::kit_window::dialog(ctx, Id::unique("fixture-library"), ("folder", title), 420.0, (ok, cancel, third), valid, |ui| {
        ui.set_max_width(420.0);
        match dialog {
            FixtureLibDialog::Save(d) => {
                ui.label(RichText::new(&path).small());
                ui.add_space(4.0);
                if d.fixtures.is_empty() {
                    ui.label(format!("{} has no fixtures to save.", setup_label(&d.setup)));
                }
                for (name, on) in &mut d.fixtures {
                    ui.checkbox(on, name.as_str());
                }
                ui.label("Placed by");
                let opts = [Seg::new(DatumChoice::ModelOrigin, "Model origin"), Seg::new(DatumChoice::BottomCentre, "Bottom centre")];
                kit_segments(ui, "Placed by", &mut d.datum, &opts, Look::Inline);
                let l = ui.label("Note");
                ui.add(TextEdit::singleline(&mut d.note).desired_width(320.0)).labelled_by(l.id);
                if let Some(err) = &d.error {
                    super::error_text::error_text(ui, ui.visuals().error_fg_color, err);
                }
            }
            FixtureLibDialog::Plate(d) => super::fixture_plate_dialog::body(ui, u, d),
            FixtureLibDialog::Vise(d) => super::fixture_vise_dialog::body(ui, u, d),
            FixtureLibDialog::Accessory(d) => {
                refused = super::fixture_accessory_dialog::body(ui, u, d, kinds);
            }
            FixtureLibDialog::Profile(d) => {
                if let Some(ProfileDialogAct::LoadDxf) = super::fixture_profile_dialog::body(ui, u, d, browser_why) {
                    act = Some(Act::LoadProfileDxf);
                }
            }
            FixtureLibDialog::Insert(d) => {
                ui.label(RichText::new(&path).small());
                ui.add_space(4.0);
                if d.rows.is_empty() && d.error.is_none() {
                    ui.label("The library is empty - save a fixture to it first.");
                }
                ScrollArea::vertical().max_height(180.0).show(ui, |ui| {
                    for r in &d.rows {
                        let text = match &r.note {
                            Some(n) => format!("{} - {} facets - {n}", r.name, r.facets),
                            None => format!("{} - {} facets", r.name, r.facets),
                        };
                        if ui.selectable_label(d.selected.as_ref() == Some(&r.name), text).clicked() {
                            d.selected = Some(r.name.clone());
                            d.confirm_delete = None;
                        }
                    }
                });
                ui.label(format!("Datum at (into {})", setup_label(&d.setup)));
                for (k, axis) in ["X", "Y", "Z"].iter().enumerate() {
                    prop_row(ui, axis, |ui| num_row(ui, u, &mut d.pos[k]));
                }
                for (k, axis) in ["Tilt about X (roll)", "Tilt about Y (pitch)", "Turn about Z (yaw)"].iter().enumerate() {
                    prop_row(ui, axis, |ui| num_plain_row(ui, &mut d.rpy_deg[k]));
                }
                if let Some(err) = &d.error {
                    super::error_text::error_text(ui, ui.visuals().error_fg_color, err);
                }
            }
        }
    });
    if let Some(msg) = refused {
        // A picked kind with no default (#7002): said in the status and
        // the setup feedback, never a made-up size in the draft.
        state.refuse(ErrorScope::Setup, msg);
    }
    if act.is_none() {
        act = if closed { Some(Act::Close) } else { state.fixture_lib.as_mut().and_then(|d| footer_act(d, answer, ctx, u)) };
    }
    match act {
        Some(Act::Close) => state.fixture_lib = None,
        Some(Act::LoadProfileDxf) => state.load_profile_dxf_dialog(),
        Some(Act::Save { replace }) => state.save_fixtures_to_library(replace),
        Some(Act::Insert(cmd)) => state.pending.push_back(*cmd),
        Some(Act::AskDelete) => {
            if let Some(FixtureLibDialog::Insert(d)) = state.fixture_lib.as_mut() {
                d.confirm_delete = d.selected.clone();
            }
        }
        Some(Act::OpenStock(setup)) => {
            // The same path as the browser's Stock row.
            state.fixture_lib = None;
            super::browser_pane::click(state, super::browser_tree::Leaf::Stock(setup));
        }
        None => {}
    }
    confirms(ctx, state);
}

/// The Replace and Delete confirms: kit prompts over the library window.
/// Cancel, Escape and the close button keep the window and drop only the
/// question; Enter answers nothing.
fn confirms(ctx: &egui::Context, state: &mut State) {
    use solidcraft_ui_kit::Tone;
    use super::kit_prompt::{self, Labels, Prompt};
    let keys = kit_prompt::takes_keys(state, Prompt::FixtureLibrary);
    let (replace, delete) = match state.fixture_lib.as_ref() {
        Some(FixtureLibDialog::Save(d)) => (d.confirm_replace.clone(), None),
        Some(FixtureLibDialog::Insert(d)) => (None, d.confirm_delete.clone()),
        _ => return,
    };
    if let Some(taken) = replace {
        let ok = kit_prompt::named("Replace", &taken);
        let labels = Labels { ok: &ok, left: None, cancel: "Cancel" };
        let answer = kit_prompt::ask(ctx, Id::unique("fixture-replace-prompt"), ("status_warning", "Replace in the library", Tone::Warning), &labels, keys, |ui| {
            kit_prompt::message(ui, format!("Replace {} in the library?", taken.join(", ")));
        });
        match answer {
            Some(Action::Ok) => state.save_fixtures_to_library(true),
            Some(_) => {
                if let Some(FixtureLibDialog::Save(d)) = state.fixture_lib.as_mut() {
                    d.confirm_replace = None;
                }
            }
            None => {}
        }
    }
    if let Some(name) = delete {
        let ok = kit_prompt::named("Delete", std::slice::from_ref(&name));
        let labels = Labels { ok: &ok, left: None, cancel: "Cancel" };
        let answer = kit_prompt::ask(ctx, Id::unique("fixture-delete-prompt"), ("delete", "Delete from the library", Tone::Danger), &labels, keys, |ui| {
            kit_prompt::message(ui, format!("Delete '{name}' from the library? This edits the file and cannot be undone."));
        });
        match answer {
            Some(Action::Ok) => state.delete_library_entry(&name),
            Some(_) => {
                if let Some(FixtureLibDialog::Insert(d)) = state.fixture_lib.as_mut() {
                    d.confirm_delete = None;
                }
            }
            None => {}
        }
    }
}
