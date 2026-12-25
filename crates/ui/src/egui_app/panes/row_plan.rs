//! The groups of the ribbon's one row (flow v1 2.2, slice 21): Setup, the
//! operation families of the active setup's machine, and Run at the right.
//! A group shows some of its commands as buttons; its caption's menu lists
//! all of them, so a command that is not in the row is one click away.
//! Provenance: our own design notes (flow v1 2.2, flow v2 4.2); no
//! HSMWorks material.

use camcraft_app::machine::Kind;
use camcraft_app::{machine_modes, part_in_spindle, setup, setup_mount};

use crate::ribbon_tabs::{Family, families, section_word};
use crate::state::State;

use super::cmd::{Cmd, Group};
use super::table;

/// Flow slice 20: the group pinned at the right of the ribbon.
pub(in crate::egui_app) const RUN: &str = "Run";

/// What the row is a function of. Read fresh on each frame, so that another
/// machine, setup or pin cannot leave a stale group.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::egui_app) struct RowFacts {
    pub families: Vec<Family>,
    /// The name and the machine kind of the active setup, when the document
    /// has more than one setup: the caption of the Setup group (flow v2 V6).
    pub setup: Option<(String, &'static str)>,
    /// How many setups the document has.
    pub setups: usize,
}

impl RowFacts {
    pub(in crate::egui_app) fn read(state: &State) -> Self {
        let w = &state.world;
        let names = setup::names(w);
        let active = setup::active(w);
        Self {
            families: families(part_in_spindle::active_work_kind(w), setup_mount::has_rotary(w, active.as_deref()), &camcraft_app::ribbon::pinned_of(w)),
            setup: active.filter(|_| names.len() > 1).map(|name| {
                let kind = setup_mount::kind_of_setup(w, Some(&name));
                (name, kind_word(kind))
            }),
            setups: names.len(),
        }
    }
}

/// The word of a machine kind, as the machine type list has it ("Wire EDM").
fn kind_word(kind: Kind) -> &'static str {
    machine_modes::mode_row(kind).map_or(kind.label(), |(_, caption, _)| caption)
}

/// Setup selects the row of the active setup (the Setup home), Tools opens
/// the Tool library. The menu adds the two pages that the old Setup tab had,
/// and with several setups one row for each: a pick activates that setup.
fn setup_group(facts: &RowFacts) -> Group {
    let mut menu = vec![Cmd::Setups, Cmd::Stock, Cmd::Origin, Cmd::Tools];
    if facts.setups > 1 {
        menu.extend((0..facts.setups).map(Cmd::Activate));
    }
    Group {
        title: table::SETUP,
        caption: facts.setup.as_ref().map(|(name, kind)| (name.clone(), format!(" \u{b7} {kind}"))),
        cells: vec![Cmd::Setups, Cmd::Tools],
        menu,
        section: None,
    }
}

/// One family with its first `shown` kinds in the row and "More" when some
/// are left out. The menu lists every kind.
fn family_group(f: &Family, shown: usize) -> Group {
    let mut cells: Vec<Cmd> = f.kinds.iter().copied().take(shown).map(Cmd::Create).collect();
    if shown < f.kinds.len() {
        cells.push(Cmd::More(f.section));
    }
    Group {
        title: section_word(f.section),
        caption: None,
        cells,
        menu: f.kinds.iter().copied().map(Cmd::Create).collect(),
        section: Some(f.section),
    }
}

/// The groups left of Run: Setup, then the families, each with the number of
/// kinds of `shown` (`ribbon_fit::shown`).
///
/// Flow v1 2.9 names the one other row: while a simulation runs, its own
/// groups stand here (Playback, Stock, Checks, View). Slice 29 gives them
/// from this function and from [`run_group`] ("Close simulation").
pub(in crate::egui_app) fn left_groups(facts: &RowFacts, shown: &[usize]) -> Vec<Group> {
    let mut out = vec![setup_group(facts)];
    out.extend(facts.families.iter().enumerate().map(|(i, f)| family_group(f, shown.get(i).copied().unwrap_or(1))));
    out
}

/// Generate, Simulate and Post at a fixed place at the right (flow slice 20).
/// The menu adds the other ways to generate and to check the stock.
pub(in crate::egui_app) fn run_group() -> Group {
    Group {
        title: RUN,
        caption: None,
        cells: vec![Cmd::Run, Cmd::Simulate, Cmd::Post],
        menu: vec![Cmd::Run, Cmd::RegenerateStale, Cmd::RegenerateAll, Cmd::Simulate, Cmd::Deviate, Cmd::Post],
        section: None,
    }
}

/// The rows of the menu half of the Generate button.
pub(super) const GENERATE_MENU: [Cmd; 3] = [Cmd::Run, Cmd::RegenerateStale, Cmd::RegenerateAll];
