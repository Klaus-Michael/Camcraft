//! #6571: the rows of the post library: the posts searched, filtered by
//! source, sorted and grouped by where they come from, with each cell's words
//! ready to draw. Built when an input changes (the list, the setups' posts,
//! the marks, the search, the source or the order), never on a still frame.
//! A state word is one of "built-in", "user script", "refused to load" and
//! "file missing"; nothing here says "ready" or "proven", because nothing
//! here has run the post. Which posts the list shows for the mounted machine,
//! their order and why a post does not match are `post_pick`'s (#6077): this
//! module keeps no rule of its own.
//! Provenance: our own view over `camcraft_app::post_library`; no HSMWorks
//! material involved.

use std::collections::HashMap;
use std::sync::Arc;

use camcraft_app::machine::Kind;
use camcraft_app::post_library::{PostEntry, PostSource};
use camcraft_app::prefs::LibraryPrefs;
use camcraft_app::schema::PostRef;
use camcraft_app::{machine, posting, setup, setup_mount};
use solidcraft_ui_kit::natural_cmp;

use crate::egui_app::library_view::{Browse, matches, sort};
use crate::egui_app::post_pick::{self, MachineFilter, Mismatch};
use crate::state::State;

/// The source segments, in the order of [`Browse::source`].
pub(crate) const SOURCES: [&str; 4] = ["All", "Favourites", "Shipped", "Mine"];
const FAVOURITES: usize = 1;
const SHIPPED: usize = 2;
const MINE: usize = 3;

/// The group rows. The posts that do not match the mounted machine are the
/// last group, from each source (#6077: they stand under the ones that match).
pub(crate) const GROUPS: [&str; 4] = ["Shipped", "My posts", "This session", "Does not match machine"];
/// The place in [`GROUPS`] of the posts that do not match the machine.
pub(crate) const OTHERS: usize = 3;

/// The columns: the place of a cell's text in [`Row::cells`].
pub(crate) const NAME: usize = 0;
pub(crate) const SERVES: usize = 1;
pub(crate) const EXT: usize = 2;
pub(crate) const UNITS: usize = 3;
pub(crate) const USED: usize = 4;
pub(crate) const STATE: usize = 5;
/// The star column: its cell text is a mark, so a sort puts the favourites first.
pub(crate) const STAR: usize = 6;

pub(crate) const BUILT_IN: &str = "built-in";
pub(crate) const USER_SCRIPT: &str = "user script";
pub(crate) const REFUSED: &str = "refused to load";
pub(crate) const MISSING: &str = "file missing";

/// One post of the list.
#[derive(Clone, Debug)]
pub struct Row {
    /// Its id (`PostEntry::id`).
    pub id: String,
    pub cells: [String; 7],
    pub favorite: bool,
    /// Whether the script did not load, or its file is missing.
    pub refused: bool,
    /// The setups that use it ("the setup" for a document with none).
    pub used_by: Vec<String>,
    /// A synthetic row for a post that a setup names and the library lacks.
    pub missing: bool,
    /// Why it does not match the mounted machine; `None`: it matches.
    pub(crate) why: Option<Mismatch>,
}

#[derive(Clone, Debug)]
pub struct Group {
    pub slot: usize,
    pub rows: Vec<Row>,
}

#[derive(Clone, Debug, Default)]
pub struct View {
    pub groups: Vec<Group>,
    /// The line under the list.
    pub count: String,
    /// The group that is open at the start.
    pub first: usize,
}

impl View {
    /// The row of post `id` with its group, if it passes the filters.
    pub fn row(&self, id: &str) -> Option<(usize, &Row)> {
        self.groups.iter().find_map(|g| g.rows.iter().find(|r| r.id == id).map(|r| (g.slot, r)))
    }
}

/// The library's id of `post`: the registry name (an old name reads as the
/// name of today), or the file path.
pub(crate) fn id_of(post: &PostRef) -> Option<String> {
    match post {
        PostRef::File(f) => Some(f.clone()),
        other => posting::post_name(other).map(|n| posting::aliases::current_name(n).to_owned()),
    }
}

/// The posts that the setups use, as (post id, setup).
pub(crate) fn used(state: &State) -> Vec<(String, String)> {
    let world = &state.world;
    let names = setup::names(world);
    let each: Vec<Option<&str>> = if names.is_empty() { vec![None] } else { names.iter().map(|n| Some(n.as_str())).collect() };
    each.into_iter()
        .filter_map(|n| {
            let id = id_of(&setup_mount::post_of(world, n))?;
            Some((id, n.unwrap_or("the setup").to_owned()))
        })
        .collect()
}

#[derive(Debug)]
struct Key {
    list: Arc<Vec<PostEntry>>,
    used: Vec<(String, String)>,
    marks: LibraryPrefs,
    query: String,
    source: usize,
    order: sort::Order,
    current: PostRef,
    machine: MachineFilter,
    show_all: bool,
}

/// What `post_pick` says of the listed posts, by id: the place in its order,
/// and why the post does not match the machine. A post that is not here is
/// hidden until "Show all posts".
type Fit = HashMap<String, (usize, Option<Mismatch>)>;

fn fit(current: &PostRef, machine: Option<&machine::Machine>, show_all: bool) -> Fit {
    let scan = post_pick::scan();
    let choice = post_pick::choose(current, &scan, machine, show_all);
    let shipped = choice.entries.iter().map(|e| (e.name.to_owned(), e.why));
    let extra = choice.extra.iter().map(|e| (e.path.display().to_string(), e.why));
    shipped.chain(extra).enumerate().map(|(place, (id, why))| (id, (place, why))).collect()
}

#[derive(Debug, Default)]
pub struct Cache {
    key: Option<Key>,
    view: Arc<View>,
    /// How many times the view was built (the frame-cost tests read it).
    pub builds: u64,
}

#[cfg(test)]
impl Cache {
    pub(crate) fn view(&self) -> Arc<View> {
        Arc::clone(&self.view)
    }
}

/// The view for the list and what the user browses by now.
pub(crate) fn view(state: &mut State) -> Arc<View> {
    let list = state.post_pane.refresh();
    let used = used(state);
    let current = posting::post_of(&state.world);
    let (_, mounted) = machine::of(&state.world);
    let filter = MachineFilter::from_machine(mounted.as_ref());
    let marks = &state.session_prefs.library;
    let p = &mut state.post_pane;
    let show_all = p.show_all;
    let browse = &p.browse;
    let same = p.rows.key.as_ref().is_some_and(|k| {
        Arc::ptr_eq(&k.list, &list)
            && k.used == used
            && k.marks == *marks
            && k.query == browse.query
            && k.source == browse.source
            && k.order == browse.order
            && k.current == current
            && k.machine == filter
            && k.show_all == show_all
    });
    if !same {
        p.rows.view = Arc::new(build(&list, &used, browse, marks, &fit(&current, mounted.as_ref(), show_all)));
        p.rows.builds = p.rows.builds.saturating_add(1);
        p.rows.key = Some(Key { list, used, marks: marks.clone(), query: browse.query.clone(), source: browse.source, order: browse.order, current, machine: filter, show_all });
    }
    Arc::clone(&p.rows.view)
}

/// The place of `source` in [`GROUPS`].
fn slot_of(source: &PostSource) -> usize {
    match source {
        PostSource::Builtin => 0,
        PostSource::File(_) => 1,
        PostSource::Session => 2,
    }
}

fn state_word(e: &PostEntry, missing: bool) -> &'static str {
    if missing {
        MISSING
    } else if e.problem.is_some() {
        REFUSED
    } else if e.source == PostSource::Builtin {
        BUILT_IN
    } else {
        USER_SCRIPT
    }
}

fn build(list: &[PostEntry], used: &[(String, String)], browse: &Browse, marks: &LibraryPrefs, fit: &Fit) -> View {
    // A post that a setup names and the library lacks is a row too: its file is gone.
    let gone: Vec<PostEntry> = used
        .iter()
        .map(|(id, _)| id)
        .filter(|id| !list.iter().any(|e| e.id == **id))
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .map(|id| {
            let file = id.to_ascii_lowercase().ends_with(".cps");
            let source = if file { PostSource::File(id.into()) } else { PostSource::Builtin };
            let name = std::path::Path::new(id).file_name().map_or_else(|| id.clone(), |f| f.to_string_lossy().into_owned());
            PostEntry { id: id.clone(), name, source, serves: None, extension: String::new(), units: String::new(), description: String::new(), options: Vec::new(), problem: Some("The file of this post is not in the post folder.".into()) }
        })
        .collect();
    let query = browse.query.to_lowercase();
    let hidden = list.iter().filter(|e| !fit.contains_key(&e.id)).count();
    let mut rows: Vec<(usize, Row)> = Vec::new();
    for (e, missing) in list.iter().map(|e| (e, false)).chain(gone.iter().map(|e| (e, true))) {
        if !missing && !fit.contains_key(&e.id) {
            continue;
        }
        let favorite = marks.post_is_favorite(&e.id);
        let shown = match browse.source {
            FAVOURITES => favorite,
            SHIPPED => e.source == PostSource::Builtin,
            MINE => e.source != PostSource::Builtin,
            _ => true,
        };
        if !shown {
            continue;
        }
        let why = fit.get(&e.id).and_then(|(_, why)| *why);
        let row = row(e, missing, favorite, used, marks, why);
        let declared = e.serves.as_deref().unwrap_or_default().join(", ");
        let text = [row.cells[NAME].as_str(), &row.cells[SERVES], &declared, &row.cells[EXT], &row.cells[STATE], &e.description].join("\n");
        if matches(&text.to_lowercase(), &query) {
            rows.push((if why.is_some() { OTHERS } else { slot_of(&e.source) }, row));
        }
    }
    // #6077: the machine's own post first, then the posts that match, then the others.
    let place = |r: &Row| fit.get(&r.id).map_or(usize::MAX, |(place, _)| *place);
    rows.sort_by(|(_, a), (_, b)| place(a).cmp(&place(b)).then_with(|| natural_cmp(&a.cells[NAME], &b.cells[NAME])).then_with(|| a.id.cmp(&b.id)));
    sort::apply(&mut rows, browse.order, |(_, r), column| r.cells.get(column).map_or("", String::as_str));
    let mut groups: Vec<Group> = (0..GROUPS.len()).map(|slot| Group { slot, rows: Vec::new() }).collect();
    let (shown, refused) = (rows.len(), rows.iter().filter(|(_, r)| r.refused).count());
    for (slot, row) in rows {
        if let Some(g) = groups.get_mut(slot) {
            g.rows.push(row);
        }
    }
    groups.retain(|g| !g.rows.is_empty());
    let total = list.len() + gone.len();
    let all = if browse.filters() || hidden > 0 { format!("{shown} of {total} posts") } else { format!("{shown} posts") };
    let default_gone = marks.default_post.as_ref().is_some_and(|d| !list.iter().any(|e| e.id == *d));
    View {
        groups,
        count: [Some(all), (refused > 0).then(|| format!("{refused} refused")), default_gone.then(|| "default missing".to_owned())]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(" - "),
        first: 0,
    }
}

fn row(e: &PostEntry, missing: bool, favorite: bool, used: &[(String, String)], marks: &LibraryPrefs, why: Option<Mismatch>) -> Row {
    let used_by: Vec<String> = used.iter().filter(|(id, _)| *id == e.id).map(|(_, s)| s.clone()).collect();
    let default = marks.default_post.as_deref() == Some(e.id.as_str());
    let word = state_word(e, missing);
    let state = if default { format!("{word} (default)") } else { word.to_owned() };
    let serves = match &e.serves {
        Some(kinds) if !kinds.is_empty() => kinds
            .iter()
            .map(|word| Kind::from_word(word).map_or(word.as_str(), |kind| kind.label()))
            .collect::<Vec<_>>()
            .join(", "),
        _ if e.source == PostSource::Builtin && !missing => builtin_serves(&e.id),
        _ => String::new(),
    };
    Row {
        id: e.id.clone(),
        cells: [
            e.name.clone(),
            serves,
            e.extension.clone(),
            e.units.clone(),
            if used_by.is_empty() { String::new() } else { used_by.len().to_string() },
            state,
            if favorite { "*" } else { "" }.to_owned(),
        ],
        favorite,
        refused: e.problem.is_some() || missing,
        used_by,
        missing,
        why,
    }
}

/// The kinds that the registry lets a shipped post serve, in words.
fn builtin_serves(name: &str) -> String {
    let all = [Kind::Mill, Kind::Lathe, Kind::MillTurn, Kind::Plasma, Kind::Waterjet, Kind::Laser, Kind::WireEdm, Kind::SinkerEdm];
    all.into_iter().filter(|k| posting::post_serves(name, *k)).map(Kind::label).collect::<Vec<_>>().join(", ")
}
