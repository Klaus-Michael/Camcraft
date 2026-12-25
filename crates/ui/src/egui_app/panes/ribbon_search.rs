//! The ribbon's command search (#5499, UI revD slice 7a): the commands of
//! every workflow tab of the document's machine mode and every other row
//! of the command table (#4484), found by name, keywords, tab and menu
//! path, and run through the one command path of the buttons and menus.
//! Provenance: our own design notes and the revD mockups of 2026-11-29;
//! no HSMWorks material involved.

use crate::ribbon_tabs::tabs_for;
use crate::state::State;

use super::cmd::{Cmd, text_of, tip_of};
use super::op_field_search::{self, FieldRef};
use super::gates::{browser_refusal, disabled_reason, enabled};
use super::run::run_direct;
use super::table;
use super::workflow::tab_plan;

/// The most rows that the result list shows.
pub(in crate::egui_app) const MAX_HITS: usize = 8;

/// One result row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::egui_app) struct Hit {
    pub cmd: Cmd,
    /// The command's name, as on its button.
    pub name: String,
    /// "Tab › Group": where the button stands.
    pub path: String,
    /// The shortcut hint, empty when the command has no key.
    pub key: String,
    /// The command can run now. A disabled row is listed with `why`.
    pub live: bool,
    pub why: Option<String>,
    /// #6443: a field of the open operation. A pick opens its section and
    /// focuses it; `cmd` then only names the operation's icon.
    pub field: Option<FieldRef>,
}

/// One searchable command: its name and the words that find it.
struct Entry {
    cmd: Cmd,
    name: String,
    path: String,
    /// Lower case; the name, the tab, the group and the table's words.
    words: String,
}

/// Each command of the tabs of the document's machine mode once, in tab
/// order (the first tab that holds it names its place), then each row of
/// the command table that no tab holds (Settings, Quit, Copy, Paste,
/// Toggle projection, ...), with its menu path. A section door is a
/// place, not a command, so it is not listed.
fn entries(state: &State) -> Vec<Entry> {
    let machine = camcraft_app::part_in_spindle::active_work_kind(&state.world);
    let pins = camcraft_app::ribbon::pinned_of(&state.world);
    let mut out: Vec<Entry> = Vec::new();
    for tab in tabs_for(machine) {
        for group in tab_plan(tab, machine, &pins) {
            for c in group.cells {
                if matches!(c, Cmd::More(_)) || out.iter().any(|e| e.cmd == c) {
                    continue;
                }
                let name = text_of(c);
                let path = format!("{} › {}", tab.label(), group.title);
                let mut words = format!("{name} {} {}", tab.label(), group.title);
                match c {
                    Cmd::Create(i) => {
                        if let Some(k) = camcraft_app::operation::KindInfo::ALL.get(i) {
                            words.push_str(&format!(" {} {}", k.label, k.section.label()));
                        }
                    }
                    other => {
                        if let Some(r) = table::row_of(other) {
                            words.push_str(&format!(" {} {}", r.id.replace(['.', '_'], " "), r.menu_label.unwrap_or("")));
                            if let Some(m) = r.menu {
                                words.push(' ');
                                words.push_str(m.title());
                            }
                        }
                    }
                }
                out.push(Entry { cmd: c, name, path, words: words.to_lowercase() });
            }
        }
    }
    for r in table::TABLE {
        let Some(menu) = r.menu else { continue };
        if out.iter().any(|e| e.cmd == r.cmd) {
            continue;
        }
        let name = text_of(r.cmd);
        let path = format!("{} › {}", menu.title(), r.menu_label.unwrap_or(r.label));
        let words = format!(
            "{name} {} {} {} {}",
            menu.title(),
            r.label,
            r.menu_label.unwrap_or(""),
            r.id.replace(['.', '_'], " ")
        );
        out.push(Entry { cmd: r.cmd, name, path, words: words.to_lowercase() });
    }
    out
}

/// Why a command cannot run now: the reason that its button gives.
fn why_of(c: Cmd, state: &State) -> Option<String> {
    if enabled(c, state) {
        return None;
    }
    let why = match (disabled_reason(c, state), browser_refusal(c, state)) {
        (Some(w), _) => w.to_owned(),
        (None, Some(w)) => w.to_owned(),
        (None, None) => tip_of(c, state).split('\t').next().unwrap_or_default().to_owned(),
    };
    Some(why)
}

/// The rank of an entry for `query` (lower is better); `None` when a word
/// of the query is not in the entry at all.
fn rank(e: &Entry, query: &str) -> Option<u8> {
    let name = e.name.to_lowercase();
    if !query.split_whitespace().all(|w| e.words.contains(w)) {
        return None;
    }
    Some(if name.starts_with(query) {
        0
    } else if name.split_whitespace().any(|w| w.starts_with(query)) {
        1
    } else if name.contains(query) {
        2
    } else {
        3
    })
}

/// The commands that `query` finds, best first, at most `MAX_HITS`. An
/// empty query finds none.
pub(in crate::egui_app) fn hits(state: &State, query: &str) -> Vec<Hit> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return Vec::new();
    }
    // #6443: the open operation's fields come first.
    let (kind, fields) = op_field_search::find(state, &q);
    let field_hits = fields.into_iter().filter_map(|f| {
        let ix = camcraft_app::operation::KindInfo::ALL.iter().position(|k| Some(k.ty) == kind)?;
        Some(Hit {
            cmd: Cmd::Create(ix),
            name: f.label.to_owned(),
            path: f.path(),
            key: String::new(),
            live: true,
            why: None,
            field: Some(f),
        })
    });
    let mut found: Vec<(u8, usize, Entry)> = entries(state)
        .into_iter()
        .enumerate()
        .filter_map(|(at, e)| rank(&e, &q).map(|r| (r, at, e)))
        .collect();
    found.sort_by_key(|(r, at, _)| (*r, *at));
    field_hits
        .chain(found.into_iter().map(|(_, _, e)| e).map(|e| {
            let why = why_of(e.cmd, state);
            Hit {
                cmd: e.cmd,
                key: table::key_hint(e.cmd).unwrap_or_default(),
                live: why.is_none(),
                why,
                name: e.name,
                path: e.path,
                field: None,
            }
        }))
        .take(MAX_HITS)
        .collect()
}

/// Run a result through the command path of its button (`run_direct`: the
/// ribbon's path, with the file dialogs of Model and Open, whose recent
/// list hangs under a button that another tab may not show). A command
/// that cannot run now does not run: the status line names why. Returns
/// whether the command ran.
pub(in crate::egui_app) fn run(state: &mut State, hit: &Hit) -> bool {
    // #6443: a field of the open operation: open its section, run nothing.
    if let Some(f) = hit.field {
        op_field_search::open_section(state, f);
        return true;
    }
    if let Some(why) = why_of(hit.cmd, state) {
        *state.status = format!("{}: {why}", hit.name);
        return false;
    }
    run_direct(hit.cmd, state);
    true
}
