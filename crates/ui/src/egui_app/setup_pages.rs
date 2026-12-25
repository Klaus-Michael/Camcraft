//! A setup's own pages, opened from its browser nodes (#343): the setup's
//! settings (active radio, stock source, part alignment, WCS label), its
//! Machine and Post (own, or following the document's), its Fixtures and
//! its Tool list. Every change is a queued command - `ActivateSetup`,
//! `SetupOwnMachine` / `SetupOwnPost`, the machine and post verbs (routed
//! to the setup's own mount, `state::setup_mount`), the fixture verbs -
//! so undo walks each one back.
//!
//! The mounted machine and post are the ACTIVE setup's (the one-mount
//! law, `camcraft_app::setup_mount`): a page of an inactive setup edits
//! nothing until it is activated, so no click can change a setup the
//! page does not name. (The browser activates a setup before it opens
//! one of its nodes, so this guard only shows after a later radio click.)
//!
//! Provenance: our own page law (issue #343, the maintainer's per-node
//! behaviour; #1515, a pick on one setup never re-mounts another); no
//! HSMWorks material consulted.

use egui::Ui;

use camcraft_app::{setup, setup_mount};

use crate::state::{CommandKind, SetupPage, State};

use super::pages;

/// Draw the page of `name`'s `page` node (`""` - the implicit context).
pub(super) fn page(ui: &mut Ui, state: &mut State, name: &str, page: SetupPage) {
    let ctx = (!name.is_empty()).then_some(name);
    let title = ctx.unwrap_or("Setup");
    match page {
        SetupPage::Settings => {
            ui.heading(title);
            ui.separator();
            super::setup_settings_page::settings_page(ui, state, ctx);
        }
        SetupPage::Machine => {
            // #6570: machine selection and setup live in the Machines
            // window. `actions::target` opens it for this node, so Properties
            // never shows a machine control; this line is the safe fallback.
            ui.heading(format!("Machine - {title}"));
            ui.separator();
            ui.label(super::machines_window::IN_WINDOW);
        }
        SetupPage::Post => {
            // #6571: post selection and setup live in the Post process
            // window. `actions::target` opens it for this node, so
            // Properties shows no post control; this is the safe fallback.
            ui.heading(format!("Post - {title}"));
            ui.separator();
            ui.label(super::post_process_window::IN_WINDOW);
        }
        SetupPage::Fixtures => {
            ui.heading(format!("Fixtures - {title}"));
            ui.separator();
            if editable(ui, state, ctx) {
                pages::fixtures_section(ui, state, ctx);
            }
        }
        SetupPage::Tools => {
            ui.heading(format!("Tool list - {title}"));
            ui.separator();
            super::tool_list_page::tool_list_page(ui, state, ctx);
        }
    }
}

fn hint(ui: &mut Ui, key: &str, words: &str) {
    solidcraft_ui_kit::text(ui, words, solidcraft_ui_kit::Text::Note(key));
}

/// Whether `ctx` is the active setup (or the implicit one): the pages
/// that edit the mounted steel draw their editors only then.
/// #6570: the body of the Machines window for setup `ctx`: the setup's own
/// machine page, then its rotary and trunnion sections. Same widgets and
/// commands as the page that stood in Properties before; only the host moved.
pub(super) fn machine_body(ui: &mut Ui, state: &mut State, ctx: Option<&str>) {
    if editable(ui, state, ctx) {
        let machine = setup_mount::machine_label(&camcraft_app::machine::of(&state.world));
        of_setup(ui, state, ctx, &machine, |ui, state| {
            super::machine_page::machine_page(ui, state, ctx);
            super::setup_rotary_page::section(ui, state, ctx);
            super::setup_trunnion_page::section(ui, state, ctx);
        });
    }
}

/// Draw `add` with number fields that belong to the setup and to its
/// `mounted` machine or post (#8935).
fn of_setup(ui: &mut Ui, state: &mut State, ctx: Option<&str>, mounted: &str, add: impl FnOnce(&mut Ui, &mut State)) {
    let id = format!("{}|{mounted}", pages::page_id::named(state, ctx.unwrap_or_default()));
    super::fields::owner::owned(ui, &id, ctx.unwrap_or("The setup"), |ui| add(ui, state));
}

/// The line for a setup that is not the active one: the machine and post
/// that are mounted are the active setup's. Drawn by the Machines window's
/// "This setup" page and, when the window names another setup, by its
/// Library page.
pub(super) fn not_active_warning(ui: &mut Ui, name: &str) {
    solidcraft_ui_kit::status_line(ui, &format!("{name} is not the active setup - activate it to edit its machine, post and fixtures."), solidcraft_ui_kit::StatusTone::Warning);
}

fn editable(ui: &mut Ui, state: &mut State, ctx: Option<&str>) -> bool {
    let Some(name) = ctx else {
        return true;
    };
    if setup::active(&state.world).as_deref() == Some(name) {
        return true;
    }
    not_active_warning(ui, name);
    if ui.button(format!("Activate {name}")).clicked() {
        state.pending.push_back(CommandKind::ActivateSetup(Some(name.to_owned())));
    }
    false
}

#[derive(Clone, Copy)]
pub(super) enum Mount {
    Machine,
    Post,
}

/// The own / follow-the-document choice of a setup's machine or post.
pub(super) fn ownership(ui: &mut Ui, state: &mut State, ctx: Option<&str>, which: Mount) {
    let Some(name) = ctx else {
        hint(ui, "own-none", "A document without setups uses the document's machine and post.");
        return;
    };
    let w = &state.world;
    let (owns, doc) = match which {
        Mount::Machine => (
            setup_mount::own_machine(w, Some(name)).is_some(),
            setup_mount::machine_label(&setup_mount::document_machine(w)),
        ),
        Mount::Post => (
            setup_mount::own_post(w, Some(name)).is_some(),
            camcraft_app::posting::post_ref_label(&setup_mount::document_post(w)),
        ),
    };
    let word = match which {
        Mount::Machine => "machine",
        Mount::Post => "post",
    };
    let mut pick = owns;
    own_choice(ui, (name, word), &mut pick, [format!("Use the document's {word}"), format!("This setup has its own {word}")]);
    if !owns {
        hint(ui, "own-doc", &format!("The document's {word} is {doc}."));
    }
    // #1515: say by name where a pick on this page lands - this setup's
    // own mount, or the document's (which every following setup reads).
    let target = match which {
        Mount::Machine => state.machine_target(),
        Mount::Post => state.post_target(),
    };
    hint(ui, "own-target", &target_line(word, name, target.as_deref() == Some(name)));
    if pick != owns {
        let setup = name.to_owned();
        state.pending.push_back(match which {
            Mount::Machine => CommandKind::SetupOwnMachine { setup, own: pick },
            Mount::Post => CommandKind::SetupOwnPost { setup, own: pick },
        });
    }
    // #2105: the two prose lines of this block are read-mostly guidance.
    // They are the tallest rows of the machine page in a 274 px pane
    // (three wrapped lines each), and their size pushed the page's action
    // row under the visible bottom of a 720 px window. They keep their
    // words and their AccessKit labels; they are drawn small and dimmed,
    // like the machine page's own help line.
    hint(ui, "own-one-post", &format!(
        "Setups with different {word}s post one at a time: a program is written by one post for one machine."
    ));
}

/// #6570: the own / follow-the-document choice as the kit's two-segment
/// control. `pick` is true for "own". `key` salts the ids and names the control.
pub(super) fn own_choice(ui: &mut Ui, key: (&str, &str), pick: &mut bool, labels: [String; 2]) {
    let mut at = usize::from(*pick);
    let names = [labels[0].as_str(), labels[1].as_str()];
    // #7695 (review): this choice row takes the same guarded flag as every
    // other choice row, so the page does not keep a second look.
    let config = solidcraft_ui_kit::Segments { intrinsic: true, primary: super::layout::choice_primary(ui, true), ..Default::default() };
    if ui.push_id(("own-choice", key), |ui| solidcraft_ui_kit::segmented(ui, &mut at, &names, config)).inner {
        *pick = at == 1;
    }
}

/// Where a machine (`word`) or post picked on setup `name`'s page lands
/// (#1515): `own` - that setup's own, nothing else moves; else the
/// document's, named as such.
pub(super) fn target_line(word: &str, name: &str, own: bool) -> String {
    if own {
        format!("A {word} picked on this page is {name}'s own - no other setup changes.")
    } else {
        format!("A {word} picked on this page sets the document's {word} - every setup without its own uses it.")
    }
}

/// The active-setup radio's words (#866: "furniture" was our in-code
/// word for a setup's stock, WCS and fixtures - never a user's).
/// The one pointer line to the browser's Fixtures and Tool list nodes, shared
/// by the Setups page (no setups) and the implicit Settings page (#1197).
pub(crate) const WORKHOLDING_POINTER: &str = "Fixtures and tools are under Setup in the browser, not on this page.";

pub(crate) const ACTIVE_SETUP_LABEL: &str = "Active setup - new operations go into it, and the Stock and Work offset pages edit it";

/// #6571: the body of the Post process window for setup `ctx`: the setup's
/// own / document choice, the post picker, its options and the script
/// options. Same widgets and commands as the page that stood in Properties
/// before; only the host moved.
pub(super) fn post_body(ui: &mut Ui, state: &mut State, ctx: Option<&str>) {
    if !editable(ui, state, ctx) {
        return;
    }
    ownership(ui, state, ctx, Mount::Post);
    // No setups: the hint runs straight into the post, as before.
    if ctx.is_some() {
        ui.add_space(8.0);
    }
    super::agie_inspection::section(ui, state, ctx);
    pages::post_section(ui, state);
    ui.add_space(8.0);
    super::setup_post_page::options_ownership(ui, state, ctx);
    let post = camcraft_app::posting::post_ref_label(&camcraft_app::posting::post_of(&state.world));
    of_setup(ui, state, ctx, &post, super::post_script_options::section);
}
