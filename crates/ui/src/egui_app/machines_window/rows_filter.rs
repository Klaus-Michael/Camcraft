//! #6570: the filter of the machine library: which machines of the catalogue
//! a source, a search and the machine in use let through, and the cells of
//! each row. Split from `rows` (400-line rule); `rows::view` calls `build`.
//! Provenance: our own view over `camcraft_app::machine::library`; no
//! HSMWorks material involved.

use camcraft_app::machine::library::{MachineEntry, MachineSource};
use camcraft_app::machine::Kind;
use camcraft_app::prefs::LibraryPrefs;
use solidcraft_ui_kit::natural_cmp;

use super::rows::{AXES, FAVOURITES, GROUPS, Group, IN_PROJECT, MY_MACHINES, NAME, POST, Row, SHIPPED, View, slot_of};
use crate::egui_app::library_view::{Browse, matches, sort};
use crate::egui_app::machines_pane::{row_label, session_suffix, verdict};

/// `used`: the mounted machine and the project's machine paths.
pub(super) fn build(list: &[MachineEntry], (mounted, project): (&str, &[String]), browse: &Browse, marks: &LibraryPrefs) -> View {
    let query = browse.query.to_lowercase();
    let mut rows: Vec<(usize, Row)> = Vec::new();
    for (index, e) in list.iter().enumerate() {
        // The machine that the setup uses keeps its row under every source
        // (#7699): a shipped machine in use must not vanish from view, and
        // the setup never loses its machine to a filter.
        let in_use = !mounted.is_empty() && e.source.mount_path() == mounted;
        let shown = in_use
            || match browse.source {
                FAVOURITES => marks.machine_is_favorite(&e.source.mount_path()),
                SHIPPED => matches!(e.source, MachineSource::Builtin(_)),
                MY_MACHINES => matches!(e.source, MachineSource::File(_)),
                IN_PROJECT => project.contains(&e.source.mount_path()),
                _ => true,
            };
        if !shown {
            continue;
        }
        let slot = slot_of(e.kind);
        let row = row(index, e, in_use, marks);
        let text = [row.cells[NAME].as_str(), GROUPS[slot].1, &row.cells[AXES], &row.cells[POST], &row.about].join("\n");
        if matches(&text.to_lowercase(), &query) {
            rows.push((slot, row));
        }
    }
    // The listed order: the name, in natural order.
    rows.sort_by(|(_, a), (_, b)| natural_cmp(&a.cells[NAME], &b.cells[NAME]).then_with(|| a.key.cmp(&b.key)));
    sort::apply(&mut rows, browse.order, |(_, r), column| r.cells.get(column).map_or("", String::as_str));
    let mut groups: Vec<Group> = (0..GROUPS.len()).map(|slot| Group { slot, rows: Vec::new() }).collect();
    let (shown, refused) = (rows.len(), rows.iter().filter(|(_, r)| r.refused).count());
    for (slot, row) in rows {
        if let Some(g) = groups.get_mut(slot) {
            g.rows.push(row);
        }
    }
    groups.retain(|g| !g.rows.is_empty());
    let all = if browse.filters() { format!("{shown} of {} machines", list.len()) } else { format!("{shown} machines") };
    let in_use = list.iter().find(|e| e.source.mount_path() == mounted);
    // A default that names no machine of the catalogue: say so.
    let gone = marks.default_machine.as_ref().is_some_and(|d| !list.iter().any(|e| e.source.mount_path() == *d));
    View {
        groups,
        count: [Some(all), (refused > 0).then(|| format!("{refused} refused")), gone.then(|| "default missing".to_owned())]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(" - "),
        first: in_use.map_or(0, |e| slot_of(e.kind)),
    }
}

/// A fact of the sheet's first group that the file states.
fn stated<'a>(e: &'a MachineEntry, label: &str) -> Option<&'a str> {
    let rows = &e.groups.first()?.rows;
    rows.iter().find(|(l, _)| l == label).map(|(_, v)| v.as_str()).filter(|v| !v.is_empty() && *v != "not stated")
}

pub(super) fn row(index: usize, e: &MachineEntry, in_use: bool, marks: &LibraryPrefs) -> Row {
    let id = e.source.mount_path();
    let favorite = marks.machine_is_favorite(&id);
    let mut axes = e.axes.concat();
    axes.push_str(&e.rotaries.concat());
    let state = if !e.is_valid() {
        "refused"
    } else if in_use {
        "in use"
    } else if marks.default_machine.as_deref() == Some(id.as_str()) {
        "default"
    } else if session_suffix(&e.source).is_empty() {
        ""
    } else {
        "this session"
    };
    let kind = e.kind.map(|k| GROUPS[slot_of(Some(k))].1);
    let about: Vec<&str> = [stated(e, "Vendor"), kind, Some(e.units), stated(e, "Control")].into_iter().flatten().collect();
    Row {
        index,
        key: row_label(e),
        cells: [e.name.clone(), axes, e.units.to_owned(), e.named_post.clone().unwrap_or_default(), state.to_owned(), if favorite { "*" } else { "" }.to_owned()],
        id,
        favorite,
        refused: !e.is_valid(),
        in_use,
        from: e.source.label(),
        about: about.join(" · "),
        kind_label: stated(e, "Kind").and_then(kind_label),
        verdict: verdict(e),
    }
}

fn kind_label(value: &str) -> Option<String> {
    let inferred = " (inferred from the axes)";
    if let Some(word) = value.strip_suffix(inferred) {
        Kind::from_word(word).map(|kind| format!("{}{inferred}", kind.label()))
    } else {
        Kind::from_word(value).map(|kind| kind.label().to_owned())
    }
}
