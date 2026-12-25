//! The ribbon's command table: the cells, the group plan, captions and
//! tips, split from panes.rs (#4393, the 400-line law); our own design notes.

use camcraft_app::operation;

use crate::state::State;

use super::super::viewport_bar::Nav;

use super::TYPES;
use super::table;
use super::gates::{NO_STOCK_TIP, browser_refusal, has_stock, no_tool_for, tool_law_note};

/// One ribbon cell: command identity plus the state it reads for enabled,
/// toggled, label and tip. The table is the whole group layout - command
/// for command since M6.2 divided the Create row into the catalog's
/// family sections; the only hand-typed group left is the anchors below.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::egui_app) enum Cmd {
    New,
    Model,
    Project,
    Save,
    SaveAs,
    Post,
    /// The setups door (#322): opens the Setups page, the one place a
    /// document's first setup is created - a fresh document has no
    /// other way there.
    Setups,
    Stock,
    Origin,
    Tools,
    Create(usize),
    /// The dropdown button of a folded section (M6.2): it carries the
    /// section's label, never a faceless chevron - the cell's whole
    /// caption is that label plus the combo's own arrow glyph.
    More(operation::Section),
    Undo,
    Redo,
    Run,
    RegenerateStale,
    RegenerateAll,
    Delete,
    Frame,
    Paths,
    Simulate,
    Deviate,
    /// The View door: one cell whose list toggles the dock's closable
    /// panels and resets the layout (layout.rs). View state, no command.
    View,
    /// The Theme door (#441): the user's look - the built-in and
    /// discovered themes plus the colour-vision remap - right of the
    /// View door. Opening it is view state; a pick queues `SelectTheme`
    /// / `SelectColorVision`, kept as a user preference (#877).
    Theme,
    /// Menu and keyboard only (#4484): copy the selected operation.
    Copy,
    /// Menu and keyboard only: paste the copied operation.
    Paste,
    /// Menu and keyboard only: the window close law (Ctrl+Q).
    Quit,
    /// Menu and keyboard only: flip perspective and orthographic (#434).
    Projection,
    /// #6941: arm or close the viewport Measure tool (#5176). The Display
    /// menu's row and the bare `I` key run it; Search commands lists it.
    Measure,
    /// #4493: open the per-user Settings window. The ribbon's top band
    /// has its own Settings button (settings_drop.rs), so no ribbon cell.
    Settings,
    /// #3393: Operations > Apply Cut Recipe…: open the saved recipe list.
    /// Menu only; the browser's Operations row offers it too.
    ApplyCutRecipe,
    /// #5892: a viewport view command that has no other cell: the standard
    /// views, isometric, the orbit, pan and zoom tools, the wireframe switch.
    /// The viewport toolbar's buttons and the View menu run it.
    Nav(Nav),
}

/// The bar's whole op-shortcut budget (the ribbon law): at most this
/// many Create cells stand inline, and they are the user's pins. The
/// rest of the catalog lives behind the section doors at every width.
pub(super) const MAX_PINS: usize = 4;

/// One anchor group from the command table (#4484): file work opens the
/// row, setup follows, and the run/judge groups close it. The middle is
/// the registry's (`ribbon_geometry`).
#[cfg(test)]
fn anchor(title: &'static str) -> Group {
    Group { title, cells: table::ribbon_group(title), section: None }
}

/// One ribbon group before layout: its caption and every cell it would
/// show in a row that never ran out of width. `section` marks the
/// registry-seeded Create groups - only those fold into a dropdown.
#[derive(Clone, Debug)]
pub(in crate::egui_app) struct Group {
    pub title: &'static str,
    pub cells: Vec<Cmd>,
    pub section: Option<operation::Section>,
}

/// The whole ribbon as data (M6.2's home law): the anchors, the user's
/// pinned kinds, then every catalog section the document's machine can
/// run. Hiding, not darkening - the mill document's table carries no
/// Turning cells to grey out; `KindInfo::admits` is the single word
/// this filter and the command door share (M13.5 B: per kind, so the
/// lathe's Drilling door fronts the one axial Drill cell). The
/// registry's `section` column is the only seed, and the row order is
/// the product order, so a section's cells list the kinds in table
/// sequence.
/// #5500: the old one-row ribbon. The workflow tabs (`workflow::tab_plan`)
/// replaced it on screen; the tests keep it as the catalogue that every tab
/// together must still reach.
#[cfg(test)]
#[must_use]
pub(in crate::egui_app) fn ribbon_plan(
    machine: camcraft_app::machine::Kind,
    pinned: &[usize],
) -> Vec<Group> {
    ribbon_geometry(machine, pinned)
}

#[cfg(test)]
fn ribbon_geometry(
    machine: camcraft_app::machine::Kind,
    pinned: &[usize],
) -> Vec<Group> {
    let mut plan = vec![
        anchor(table::FILE),
        anchor(table::SETUP),
    ];
    // Pinned kinds first among the Create groups, in pin order - and
    // only those the machine can run, so the hiding law has one more
    // surface saying the same thing (a pin to other work survives in
    // the list unread, waiting for the mill-turn document that shows
    // it again). These are the bar's only inline op cells, and their
    // number is its budget: the promise of a pin is that it stands
    // where the user put it, so the fold law starts Pinned inline,
    // unfolded, at most MAX_PINS deep.
    let pins: Vec<usize> = pinned
        .iter()
        .copied()
        .filter(|i| {
            operation::KindInfo::ALL
                .get(*i)
                .is_some_and(|k| k.admits(machine))
        })
        // The bar's op budget (the ribbon law): the first MAX_PINS
        // admitted pins stand inline. A document whose list outgrew
        // the cap - pinned on an earlier build, or one that ignored
        // it - still renders, it just shows the first four; the rest
        // wait behind their section doors, listed and reachable.
        .take(MAX_PINS)
        .collect();
    if !pins.is_empty() {
        plan.push(Group {
            title: "Pinned",
            cells: pins.iter().copied().map(Cmd::Create).collect(),
            section: None,
        });
    }
    plan.extend(operation::shown_for(machine).into_iter().filter_map(|s| {
        // One home per kind (the ribbon law's corollary): a pinned
        // kind stands on the bar and leaves its section's list - the
        // door holds "everything of this family not already in
        // reach", never a duplicate of what the user can see.
        let cells: Vec<Cmd> = s
            .kinds_for(machine)
            .into_iter()
            .filter(|i| !pins.contains(i))
            .map(Cmd::Create)
            .collect();
        (!cells.is_empty()).then_some(Group {
            title: s.label(),
            cells,
            section: Some(s),
        })
    }));
    plan.push(anchor(table::MODIFY));
    plan.push(anchor(table::INSPECT));
    plan.push(anchor(table::VIEW));
    plan
}


/// #4498: the AccessKit name of the Generate cell and menu row. The
/// operation page has its own "Generate" button, so the shell's command
/// names its subject; the name still starts with the visible word.
pub(in crate::egui_app) const GENERATE_NAME: &str = "Generate selected operation";

/// The AccessKit name of a command where it differs from its label.
pub(in crate::egui_app) fn access_name(c: Cmd) -> Option<&'static str> {
    match c {
        Cmd::Run => Some(GENERATE_NAME),
        _ => None,
    }
}

/// A command's one label (#4484): the table's, or the registry's for the
/// Create cells and the section doors.
pub(in crate::egui_app) fn label_of(c: Cmd) -> &'static str {
    match c {
        Cmd::Create(_) => "op", // formatted by the group row; ribbon shows TYPES
        Cmd::More(s) => s.label(),
        other => match table::row_of(other) {
            Some(r) => r.label,
            None => {
                debug_assert!(false, "{other:?} has no command table row");
                diag_warn!("ribbon: {other:?} has no command table row");
                "?"
            }
        },
    }
}

/// The word of a section door on its tab (#5500).
pub(in crate::egui_app) const MORE_DOOR: &str = "More";

pub(in crate::egui_app) fn text_of(c: Cmd) -> String {
    match c {
        // #5500: the door stands on its section's own tab, after the
        // kinds that fit, so it says what it holds there: the rest. The
        // tip names the section (M6.2: a labeled door, never a faceless
        // chevron).
        Cmd::More(_) => MORE_DOOR.to_owned(),
        Cmd::View | Cmd::Theme => label_of(c).to_owned(),
        // The ribbon caption is registry data (M5.0.2) - imgui's strings,
        // same order as the Create cells below. The list here is built
        // from the table, so an out-of-range index means a table bug:
        // stop in debug, name it and stay on screen in release.
        Cmd::Create(i) => match camcraft_app::operation::KindInfo::ALL.get(i) {
            Some(k) => k.caption.to_owned(),
            None => {
                debug_assert!(false, "Create({i}) past the kind table");
                diag_warn!("ribbon: unknown op kind {i}");
                "op".to_owned()
            }
        },
        other => label_of(other).to_owned(),
    }
}

/// Borrow these tips in the ribbon, including the disabled explanation.
pub(super) fn regeneration_tip(c: Cmd, state: &State) -> &'static str {
    super::gates::disabled_reason(c, state).unwrap_or(match c {
        Cmd::RegenerateStale => "Regenerate only stale toolpaths",
        _ => "Regenerate every operation, including current toolpaths",
    })
}

/// The tip table, `tips_match_the_imgui_table`'s guard. The strings
/// were imgui's verbatim (ribbon.rs:140-222) until M6.2 restructured
/// the ribbon; the promise retired that day (RECOMMENDED.md) and the
/// table became the product's own - the test still pins it row for
/// row, because a tip is a promise and promises want a guard, not
/// because the wording is borrowed. Every advertised key is live:
/// `shortcuts` implements them all, and the pin gesture names itself.
pub(in crate::egui_app) fn tip_of(c: Cmd, state: &State) -> String {
    if let Some(why) = browser_refusal(c, state) {
        return why.into();
    }
    match c {
        Cmd::New => with_key("New document", c),
        Cmd::Model => with_key("Import a model", c),
        Cmd::Project => with_key("Open a project", c),
        Cmd::Save => with_key("Save the project", c),
        Cmd::SaveAs => with_key("Save the project under a new name", c),
        Cmd::Post => with_key("Post NC program (validation gate), then review it", c),
        Cmd::Setups => "Setups: create, activate and delete the document's setups".into(),
        Cmd::Stock => "Stock definition".into(),
        Cmd::Origin => "Work offset (WCS)".into(),
        Cmd::Tools => "Tool library".into(),
        Cmd::Create(i) => {
            // The tool-less swap first (imgui's law, ribbon.rs:138):
            // an empty tool list is the deeper trouble - nothing
            // lights until a tool exists, whatever the machine is.
            // Then the family truth (M5.2 stage A): since M6.2 the
            // plan already hides what the machine cannot run, so the
            // darkening branch is defense in depth for any surface
            // that renders a plan the door would refuse - it says so
            // and names the fix, the same pair CreateOperation
            // enforces at the command. The pin hint rides every live
            // tip: the gesture a ribbon cell answers to beyond the
            // click, so the tip table is where it belongs.
            if no_tool_for(i, state) {
                "No tool yet - add one (Setup > Tools)".into()
            } else {
                let machine = camcraft_app::part_in_spindle::active_work_kind(&state.world);
                let dark = camcraft_app::operation::KindInfo::ALL
                    .get(i)
                    .is_some_and(|k| !k.admits(machine));
                if dark {
                    let f = camcraft_app::operation::KindInfo::ALL[i].family();
                    let (fword, mword) = (f.work(), f.machine());
                    // #670: plasma work has no mill-turn to fall back on.
                    let or_mt = if matches!(f, camcraft_app::operation::Family::Plasma | camcraft_app::operation::Family::WireEdm | camcraft_app::operation::Family::Sinker | camcraft_app::operation::Family::Waterjet | camcraft_app::operation::Family::Laser) { "" } else { " or a mill-turn" };
                    format!(
                        "The document's machine is a {} - {fword} operations do not drive it; mount a {mword}{or_mt} (Setup > Machine)",
                        machine.word()
                    )
                } else if !has_stock(state) {
                    NO_STOCK_TIP.into()
                } else if let Some(reason) = tool_law_note(i, state) {
                    reason
                } else if i == 0 {
                    "Add a Face mill operation\tRight-click to pin/unpin".into()
                } else {
                    format!("Add a {} operation\tRight-click to pin/unpin", TYPES[i])
                }
            }
        }
        Cmd::More(s) => format!("The rest of the {} kinds", s.label()),
        Cmd::Undo => with_key("Undo", c),
        Cmd::Redo => with_key("Redo", c),
        Cmd::Run => with_key("Generate the selected operation", c),
        Cmd::RegenerateStale | Cmd::RegenerateAll => regeneration_tip(c, state).into(),
        Cmd::Delete => with_key("Delete the selection", c),
        Cmd::Frame => with_key("Frame all", c),
        Cmd::Paths => if state.show_all_paths {
            "Hide every toolpath".into()
        } else {
            "Show every cached toolpath".into()
        },
        Cmd::Simulate => with_key("Simulate tool moves (transport bar)", c),
        Cmd::Deviate => {
            "Judge the program's stock against the model (deviation map)".into()
        }
        Cmd::View => "Show or hide the browser, properties and machines panes, or reset the layout".into(),
        Cmd::Theme => "Pick the document's theme and colour-vision mode (undoable)".into(),
        Cmd::Copy => with_key("Copy the selected operation", c),
        Cmd::Paste => with_key("Paste the copied operation", c),
        Cmd::Quit => with_key("Quit the application", c),
        Cmd::Projection => with_key("Switch between perspective and orthographic projection", c),
        Cmd::Measure => with_key("Measure features: click faces, edges and points in the view and read their sizes", c),
        Cmd::Settings => "Open the Settings window: appearance, graphics, graphics device and updates".into(),
        Cmd::ApplyCutRecipe => "Create an operation from a saved cut recipe".into(),
        Cmd::Nav(kind) => super::super::viewport_bar::tooltip(kind, state),
    }
}

/// A tip with the command's shortcut hint from the table after a tab.
fn with_key(text: &str, c: Cmd) -> String {
    match table::key_hint(c) {
        Some(k) => format!("{text}\t{k}"),
        None => text.to_owned(),
    }
}
