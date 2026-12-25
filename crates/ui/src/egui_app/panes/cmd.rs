//! The shell's commands: their identity, labels and tips, split from
//! panes.rs (#4393, the 400-line law); our own design notes.

use camcraft_app::operation;

use crate::state::State;

use super::super::viewport_bar::Nav;

use super::TYPES;
use super::table;
use super::gates::{NO_STOCK_TIP, browser_refusal, has_stock, no_tool_for, tool_law_note};

/// One command of the shell: its identity plus the state it reads for
/// enabled, toggled, label and tip. The ribbon row (`row_plan`), the menus,
/// the command search and the keyboard name commands by it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::egui_app) enum Cmd {
    New,
    Model,
    Project,
    Save,
    SaveAs,
    Post,
    /// Selects the row of the active setup: the Setup home (#322).
    Setups,
    /// Setup number `n` in document order: make it the active setup. A row
    /// of the Setup group's menu when the document has more than one.
    Activate(usize),
    Stock,
    Origin,
    Tools,
    Create(usize),
    /// The "More" button of a family (flow slice 21): it opens the list of
    /// all kinds of the family, as the group's caption does.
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
    /// View > Panels: the submenu that shows or hides the panels. From the
    /// command search it opens the Panel setups window. View state.
    View,
    /// View > Theme (#441): the submenu of the user's look. From the command
    /// search it opens the Settings window's Appearance page. A pick queues
    /// `SelectTheme` / `SelectColorVision`, a user preference (#877).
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

/// How many kinds the user can pin: a pinned kind stands first in its
/// family, so it is in the row at every width that shows the family.
pub(super) const MAX_PINS: usize = 4;

/// One anchor group from the command table (#4484): file work opens the
/// row, setup follows, and the run/judge groups close it. The middle is
/// the registry's (`ribbon_geometry`).
#[cfg(test)]
fn anchor(title: &'static str) -> Group {
    Group { title, caption: None, cells: table::ribbon_group(title), menu: Vec::new(), section: None }
}

/// One ribbon group: its buttons and its menu.
#[derive(Clone, Debug)]
pub(in crate::egui_app) struct Group {
    /// The group's name: its key, and its caption unless `caption` is set.
    pub title: &'static str,
    /// Another caption: a name (cut with "…" when it is long) and its tail.
    pub caption: Option<(String, String)>,
    /// The buttons, in row order.
    pub cells: Vec<Cmd>,
    /// Every command of the group, as its caption's menu lists it.
    pub menu: Vec<Cmd>,
    /// The operation family of the group, if it is one.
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
/// The commands of the ribbon before the workflow tabs (#5500) and the one
/// labelled row (flow slice 21). The tests keep it as the catalogue: each of
/// its commands must still have a place.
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
            caption: None,
            cells: pins.iter().copied().map(Cmd::Create).collect(),
            menu: Vec::new(),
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
            caption: None,
            cells,
            menu: Vec::new(),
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
        Cmd::Activate(_) => "Setup", // the menu row has the setup's name (`setup_named`)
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

/// The name of setup number `n` in document order (`Cmd::Activate`).
pub(super) fn setup_named(state: &State, n: usize) -> Option<String> {
    camcraft_app::setup::names(&state.world).into_iter().nth(n)
}

/// The word of the button that opens the rest of a family.
pub(in crate::egui_app) const MORE_DOOR: &str = "More";

pub(in crate::egui_app) fn text_of(c: Cmd) -> String {
    match c {
        // The button stands after the kinds of its family that fit, so it
        // says what it holds: the rest. The tip names the family.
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
        Cmd::Setups => "The page of the active setup: machine, stock, work zero, tools and workholding".into(),
        Cmd::Activate(n) => setup_named(state, n)
            .map_or_else(String::new, |name| format!("Make {name} the active setup: the ribbon shows the operations of its machine")),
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
                needs_tool(i)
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
                } else if tool_law_note(i, state).is_some() {
                    needs_tool(i)
                } else if i == 0 {
                    "Add a Face mill operation\tRight-click to pin/unpin".into()
                } else {
                    format!("Add a {} operation\tRight-click to pin/unpin", TYPES[i])
                }
            }
        }
        Cmd::More(s) => format!("The other {} operations", crate::ribbon_tabs::section_word(s)),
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
        Cmd::View => "Show or hide the panels, or reset the layout".into(),
        Cmd::Theme => "Pick the theme and the colour-vision mode".into(),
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

/// What a greyed kind needs, in shop words: "Chamfer needs a chamfer mill or spot drill;
/// add one in Tools". A click on it gives the whole reason (`follow_gate`).
fn needs_tool(i: usize) -> String {
    let Some(k) = operation::KindInfo::ALL.get(i) else { return String::new() };
    let tools = operation::tool_gate::kinds_phrase(k.tool_kinds);
    let a = if tools.starts_with(['a', 'e', 'i', 'o', 'u']) { "an" } else { "a" };
    format!("{} needs {a} {tools}; add one in Tools", k.caption)
}

/// A tip with the command's shortcut hint from the table after a tab.
fn with_key(text: &str, c: Cmd) -> String {
    match table::key_hint(c) {
        Some(k) => format!("{text}\t{k}"),
        None => text.to_owned(),
    }
}
