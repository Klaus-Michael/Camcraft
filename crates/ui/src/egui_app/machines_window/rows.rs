//! #6570: the rows of the machine library: the catalogue searched, filtered
//! by source, sorted and grouped by machine kind, with each cell's words
//! ready to draw. Built when an input changes (the catalogue, the mounted
//! machine, the search, the source or the order), never on a still frame.
//! Display only: a row carries its index into the catalogue, so an action
//! always reads the machine that the row shows.
//! Provenance: our own view over `camcraft_app::machine::library`; no
//! HSMWorks material involved.

use std::sync::Arc;

use camcraft_app::machine::library::MachineEntry;
use camcraft_app::machine::Kind;
use camcraft_app::prefs::LibraryPrefs;
use camcraft_app::setup_mount::MachineUse;

use crate::egui_app::library_view::sort;
use crate::state::State;

use super::rows_filter::build;

/// The source segments, in the order of [`Browse::source`](crate::egui_app::library_view::Browse::source).
pub(crate) const SOURCES: [&str; 5] = ["All", "Shipped", "My machines", "In project", "Favourites"];
/// Every machine, whatever its source: the segment of a page whose user has
/// no starred machine (#7699).
pub(crate) const ALL: usize = 0;
pub(super) const SHIPPED: usize = 1;
/// The machine files that the user added (main's "Mine" of #7743, renamed).
/// An ordinary source: no special treatment beyond the star they get.
pub(crate) const MY_MACHINES: usize = 2;
pub(crate) const IN_PROJECT: usize = 3;
/// The starred machines: the segment that the Machines library starts on
/// when it holds one (#7699, UI owner's decision of 19 Dec).
pub(crate) const FAVOURITES: usize = 4;

/// The group rows: each machine kind, then the files that state none (a
/// file that does not read).
pub(crate) const GROUPS: [(Option<Kind>, &str); 9] = [
    (Some(Kind::Mill), "Mill"),
    (Some(Kind::Lathe), "Lathe"),
    (Some(Kind::MillTurn), "Mill-turn"),
    (Some(Kind::Plasma), "Plasma"),
    (Some(Kind::Waterjet), "Waterjet"),
    (Some(Kind::Laser), "Laser"),
    (Some(Kind::WireEdm), "Wire EDM"),
    (Some(Kind::SinkerEdm), "Sinker EDM"),
    (None, "Kind not known"),
];

/// The columns: the place of a cell's text in [`Row::cells`].
pub(crate) const NAME: usize = 0;
pub(crate) const AXES: usize = 1;
pub(crate) const UNITS: usize = 2;
pub(crate) const POST: usize = 3;
pub(crate) const STATE: usize = 4;
/// The star column: its cell text is a mark, so a sort puts the favourites first.
pub(crate) const STAR: usize = 5;

/// One machine of the list.
#[derive(Clone, Debug)]
pub struct Row {
    /// Its index into the catalogue (`MachinesPane::list`).
    pub index: usize,
    /// Its accessible name (`row_label`).
    pub key: String,
    pub cells: [String; 6],
    /// Its id in the favourites and defaults (`MachineSource::mount_path`).
    pub id: String,
    /// Whether it carries a star.
    pub favorite: bool,
    /// Whether the file fails validation.
    pub refused: bool,
    /// Whether it is the active setup's machine now.
    pub in_use: bool,
    /// Where it comes from (the hover text of the name).
    pub from: String,
    /// "vendor · kind · units · control", each where the file states it.
    pub about: String,
    /// The display wording of the Kind property, when recognized.
    pub kind_label: Option<String>,
    /// The validation line.
    pub verdict: String,
}

/// One kind's rows.
#[derive(Clone, Debug)]
pub struct Group {
    /// Its place in [`GROUPS`].
    pub slot: usize,
    pub rows: Vec<Row>,
}

/// What the list draws.
#[derive(Clone, Debug, Default)]
pub struct View {
    pub groups: Vec<Group>,
    /// The line under the list.
    pub count: String,
    /// The group that is open at the start: the kind of the machine in use.
    pub first: usize,
}

impl View {
    /// The row of catalogue entry `index`, with its group, if it passes the
    /// search and the source filter.
    pub fn row(&self, index: usize) -> Option<(usize, &Row)> {
        self.groups.iter().find_map(|g| g.rows.iter().find(|r| r.index == index).map(|r| (g.slot, r)))
    }
}

/// Everything that the view is built from.
#[derive(Debug)]
struct Key {
    list: Arc<Vec<MachineEntry>>,
    /// The machines in use: a new `Arc` when one of them changes.
    used: Arc<MachineUse>,
    marks: LibraryPrefs,
    query: String,
    source: usize,
    order: sort::Order,
}

/// The view as last built: one entry, replaced when an input changes.
#[derive(Debug, Default)]
pub struct Cache {
    key: Option<Key>,
    view: Arc<View>,
    /// How many times the view was built (the frame-cost tests read it).
    pub builds: u64,
}

#[cfg(test)]
impl Cache {
    /// The view that the last frame drew.
    pub(crate) fn view(&self) -> Arc<View> {
        Arc::clone(&self.view)
    }
}

/// The view for the catalogue and what the user browses by now. Runs after
/// the pane's `refresh`, which keeps the catalogue and the machines in use.
pub(crate) fn view(state: &mut State) -> Arc<View> {
    let Some(list) = state.machines_pane.list.clone() else { return Arc::default() };
    let p = &mut state.machines_pane;
    let used = Arc::clone(&p.used);
    let browse = &p.browse;
    let marks = &state.session_prefs.library;
    let same = p.rows.key.as_ref().is_some_and(|k| {
        Arc::ptr_eq(&k.list, &list)
            && Arc::ptr_eq(&k.used, &used)
            && k.marks == *marks
            && k.query == browse.query
            && k.source == browse.source
            && k.order == browse.order
    });
    if !same {
        p.rows.view = Arc::new(build(&list, (&used.mounted, &used.paths), browse, marks));
        p.rows.builds = p.rows.builds.saturating_add(1);
        p.rows.key = Some(Key { list, used, marks: marks.clone(), query: browse.query.clone(), source: browse.source, order: browse.order });
    }
    Arc::clone(&p.rows.view)
}

/// The place of `kind` in [`GROUPS`].
pub(crate) fn slot_of(kind: Option<Kind>) -> usize {
    GROUPS.iter().position(|(k, _)| *k == kind).unwrap_or(GROUPS.len() - 1)
}

/// #7699: the source that the Machines library starts on. A shop adds a
/// machine file rarely and uses its starred machines daily, so the page opens
/// on "Favourites" when the catalogue holds a starred machine, and on "All"
/// when it holds none - the catalogue decides, so the first is never the
/// empty page. Only this page starts so: the shared [`Browse`](crate::egui_app::library_view::Browse) keeps "All"
/// for the library windows that do not ask.
pub(crate) fn start_source(state: &State) -> usize {
    let marks = &state.session_prefs.library;
    let starred = state.machines_pane.list.as_ref().is_some_and(|list| list.iter().any(|e| marks.machine_is_favorite(&e.source.mount_path())));
    if starred { FAVOURITES } else { ALL }
}

#[cfg(test)]
mod tests {
    use super::*;
    use camcraft_app::machine::library::{MachineSource, builtins};
    use super::super::rows_filter::row;
    use crate::egui_app::library_view::Browse;
    use crate::egui_app::machines_pane::row_label;
    use solidcraft_ui_kit::Sort;

    fn names(view: &View) -> Vec<&str> {
        view.groups.iter().flat_map(|g| g.rows.iter().map(|r| r.cells[NAME].as_str())).collect()
    }

    /// Each row of each search and order names the catalogue entry that its
    /// index points at, and no machine is lost or doubled.
    #[test]
    fn each_row_keeps_the_index_of_its_own_machine_in_every_order() {
        let list = builtins();
        for column in [NAME, AXES, UNITS, POST, STATE, STAR] {
            for sort in [Sort::Listed, Sort::Ascending, Sort::Descending] {
                let browse = Browse { order: sort::Order { column, sort }, ..Default::default() };
                let view = build(&list, ("", &[]), &browse, &LibraryPrefs::default());
                let mut seen: Vec<usize> = Vec::new();
                for (g, r) in view.groups.iter().flat_map(|g| g.rows.iter().map(move |r| (g, r))) {
                    let e = &list[r.index];
                    assert_eq!((&r.cells[NAME], &r.key), (&e.name, &row_label(e)));
                    assert_eq!(GROUPS[g.slot].0, e.kind, "{} stands in its kind's group", e.name);
                    seen.push(r.index);
                }
                seen.sort_unstable();
                assert_eq!(seen, (0..list.len()).collect::<Vec<_>>(), "column {column} {sort:?}");
            }
        }
    }

    #[test]
    fn the_search_reads_name_kind_axes_post_and_vendor() {
        let list = builtins();
        let hits = |query: &str| {
            let browse = Browse { query: query.to_owned(), ..Default::default() };
            let view = build(&list, ("", &[]), &browse, &LibraryPrefs::default());
            (names(&view).into_iter().map(str::to_owned).collect::<Vec<_>>(), view.count)
        };
        let (picomax, count) = hits("PICOMAX");
        assert_eq!(picomax, ["Fehlmann Picomax 55 (iTNC 530)"]);
        assert_eq!(count, format!("1 of {} machines", list.len()));
        assert!(hits("klartext").0.contains(&picomax[0]), "the post");
        let lathes = list.iter().filter(|e| e.kind == Some(Kind::Lathe)).count();
        assert!(hits("lathe").0.len() >= lathes, "the kind");
        assert!(hits("no such machine").0.is_empty());
    }

    #[test]
    fn the_sources_split_the_catalogue_and_the_states_say_one_word() {
        let mut list = builtins();
        let file = MachineSource::File("shop.mch".into());
        list.push(MachineEntry::from_text("Shop", file.clone(), "{}"));
        let shown = |source: usize, mounted: &str, project: &[String]| {
            let browse = Browse { source, ..Default::default() };
            let view = build(&list, (mounted, project), &browse, &LibraryPrefs::default());
            names(&view).len()
        };
        assert_eq!(shown(SHIPPED, "", &[]), list.len() - 1);
        assert_eq!(shown(FAVOURITES, "", &[]), 0, "no star yet");
        assert_eq!(shown(MY_MACHINES, "", &[]), 1);
        assert_eq!(shown(IN_PROJECT, "", &[]), 0);
        assert_eq!(shown(IN_PROJECT, "", &[file.mount_path()]), 1);
        let mounted = list[0].source.mount_path();
        let view = build(&list, (&mounted, &[]), &Browse::default(), &LibraryPrefs::default());
        assert_eq!(view.row(0).map(|(_, r)| r.cells[STATE].as_str()), Some("in use"));
        assert_eq!(view.row(1).map(|(_, r)| r.cells[STATE].as_str()), Some(""));
        assert_eq!(view.row(list.len() - 1).map(|(_, r)| (r.cells[STATE].as_str(), r.refused)), Some(("refused", true)));
        assert_eq!(view.count, format!("{} machines - 1 refused", list.len()));
    }

    /// A file that does not read states no kind: it has a group of its own,
    /// the last one, and the search finds it there.
    #[test]
    fn a_file_without_a_kind_stands_in_the_last_group() {
        let mut list = builtins();
        list.push(MachineEntry::from_text("Broken", MachineSource::File("broken.mch".into()), "{"));
        let last = list.len() - 1;
        assert_eq!(list[last].kind, None);
        let view = build(&list, ("", &[]), &Browse::default(), &LibraryPrefs::default());
        assert_eq!(view.row(last).map(|(slot, _)| GROUPS[slot]), Some((None, "Kind not known")));
        let group = view.groups.last().expect("groups");
        assert_eq!((group.slot, group.rows.len()), (GROUPS.len() - 1, 1), "it stands alone, under the kinds");
        let found = build(&list, ("", &[]), &Browse { query: "kind not known".to_owned(), ..Default::default() }, &LibraryPrefs::default());
        assert_eq!(found.groups.iter().flat_map(|g| &g.rows).map(|r| r.index).collect::<Vec<_>>(), [last]);
    }

    /// One state word for each row: "refused" is stronger than "in use", and
    /// "in use" is stronger than "this session".
    #[test]
    fn refused_wins_over_in_use_and_in_use_over_this_session() {
        let name = "unit-6570-session.mch";
        let text = camcraft_app::posting::builtin_machine_text("Lathe").expect("shipped");
        camcraft_app::session_files::add_machine(name, text, |t| camcraft_app::machine::parse_mch(t).map_err(|e| e.to_string())).expect("the session keeps it");
        let of = |text: &str| MachineEntry::from_text("Mine", MachineSource::File(name.into()), text);
        let state = |e: &MachineEntry, in_use: bool| row(0, e, in_use, &LibraryPrefs::default()).cells[STATE].clone();
        assert!(of(text).is_valid() && !of("{}").is_valid());
        assert_eq!(state(&of(text), false), "this session");
        assert_eq!(state(&of(text), true), "in use");
        assert_eq!(state(&of("{}"), true), "refused");
        assert_eq!(state(&of("{}"), false), "refused");
    }

    /// A star puts the machine in the Favourites segment and first under a
    /// star sort; the default says "default" unless the machine is in use
    /// or refused; an id that names nothing shows no row.
    #[test]
    fn a_star_and_the_default_are_read_from_the_marks() {
        let list = builtins();
        let (first, second) = (list[0].source.mount_path(), list[1].source.mount_path());
        let marks = LibraryPrefs {
            favorite_machines: vec![second.clone(), "gone.mch".into()],
            default_machine: Some(first.clone()),
            ..LibraryPrefs::default()
        };
        let favourites = Browse { source: FAVOURITES, ..Default::default() };
        let view = build(&list, ("", &[]), &favourites, &marks);
        assert_eq!(view.groups.iter().flat_map(|g| &g.rows).map(|r| r.index).collect::<Vec<_>>(), [1], "only the starred machine that exists");
        assert!(view.row(1).is_some_and(|(_, r)| r.favorite && r.cells[STAR] == "*" && r.id == second));
        let all = build(&list, ("", &[]), &Browse::default(), &marks);
        assert_eq!(all.row(0).map(|(_, r)| r.cells[STATE].as_str()), Some("default"));
        let used = build(&list, (&first, &[]), &Browse::default(), &marks);
        assert_eq!(used.row(0).map(|(_, r)| r.cells[STATE].as_str()), Some("in use"), "in use is the stronger word");
        let by_star = Browse { order: sort::Order { column: STAR, sort: solidcraft_ui_kit::Sort::Ascending }, ..Default::default() };
        let sorted = build(&list, ("", &[]), &by_star, &marks);
        let kind = list[1].kind;
        let top = sorted.groups.iter().find(|g| GROUPS[g.slot].0 == kind).and_then(|g| g.rows.first()).map(|r| r.index);
        assert_eq!(top, Some(1), "the star first within its kind");
    }
}
