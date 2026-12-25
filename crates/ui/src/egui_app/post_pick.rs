//! The post picker's list, machine filter, natural sort and selection
//! (#2380, #6077): shows the shipped posts that fit the mounted machine
//! (kind, axis count and control family), puts the machine's named post
//! on top, sorts naturally like the Machines list (#5987), keeps a
//! non-matching saved post selected and marked, shows all posts when the
//! machine or post lacks match data, and keeps every post reachable via
//! "Show all posts". The Library page of the Post process window draws the
//! list (#6571); the setup page shows the selected text.
//!
//! Provenance: our own rule, from PR #2414 (post name resolution) and
//! issue #6077 (machine-aware post filtering); no vendor material.

use std::cmp::Ordering;
use std::path::PathBuf;

use camcraft_app::machine::Machine;
use camcraft_app::posting::{self, FolderScan};
use camcraft_app::schema::PostRef;

#[path = "post_pick_extra.rs"]
mod extra;
#[path = "post_pick_match.rs"]
mod matching;

pub(super) use matching::{MachineFilter, Mismatch};
#[cfg(test)]
use matching::{fits_spec, spec, PostSpec};

/// The text after a post's name when its file is not in the post folder.
pub(super) const MISSING: &str = "(file missing)";

/// The text after a saved post's name when it does not match the mounted machine.
pub(super) const NOT_MATCHING: &str = "(does not match machine)";

/// The AccessKit label of the Library page's toggle to show every post.
pub(super) const SHOW_ALL_LABEL: &str = "Show all posts";

/// One built-in entry of the list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct PostEntry {
    pub name: &'static str,
    pub label: String,
    pub selected: bool,
    pub matches: bool,
    /// Why it does not match the machine; `None` for a post that matches.
    pub why: Option<Mismatch>,
}

/// One extra `.cps` entry of the list.
pub(super) struct ExtraEntry<'a> {
    pub label: String,
    pub path: &'a PathBuf,
    pub selected: bool,
    /// Why it does not match the machine; `None` for a post that matches.
    pub why: Option<Mismatch>,
}

/// What the post list shows for one document post, folder scan, and machine.
pub(super) struct PostChoice<'a> {
    /// Built-in posts to list, in display order (machine's named post on
    /// top, matching posts naturally sorted, then non-matching if shown).
    pub entries: Vec<PostEntry>,
    /// User / session `.cps` files, naturally sorted.
    pub extra: Vec<ExtraEntry<'a>>,
    /// The text of the setup's post: always the post that the program uses.
    pub text: String,
}

fn natural_order(a: &str, b: &str) -> Ordering {
    solidcraft_ui_kit::natural_cmp(a, b).then_with(|| a.cmp(b))
}

/// The list and selection for `current` against `scan` and `machine`.
/// Never switches the document's post; a non-matching saved post stays
/// selected and marked, and a missing post shows [`MISSING`].
pub(super) fn choose<'a>(
    current: &PostRef,
    scan: &'a FolderScan,
    machine: Option<&Machine>,
    show_all: bool,
) -> PostChoice<'a> {
    let filter = MachineFilter::from_machine(machine);
    let wanted = posting::post_name(current).map(posting::aliases::current_name);
    let present: Vec<&'static str> = posting::BUILTINS
        .iter()
        .map(|(n, _)| *n)
        .filter(|n| scan.present.contains(n))
        .collect();

    let named = filter.named_post.as_deref();
    let mut fits_list: Vec<&'static str> = Vec::new();
    let mut non_matching: Vec<(&'static str, Mismatch)> = Vec::new();
    for &n in &present {
        let is_selected = wanted == Some(n);
        match matching::why_not_builtin(n, &filter) {
            None => fits_list.push(n),
            Some(why) if show_all || is_selected => non_matching.push((n, why)),
            Some(_) => {}
        }
    }
    fits_list.sort_by(|a, b| {
        let a_top = named == Some(*a);
        let b_top = named == Some(*b);
        b_top.cmp(&a_top).then_with(|| natural_order(a, b))
    });
    non_matching.sort_by(|a, b| natural_order(a.0, b.0));

    let mut entries = Vec::with_capacity(fits_list.len() + non_matching.len());
    for n in fits_list {
        let selected = wanted == Some(n);
        entries.push(PostEntry { name: n, label: n.to_owned(), selected, matches: true, why: None });
    }
    for (n, why) in non_matching {
        let selected = wanted == Some(n);
        let label = if selected { format!("{n} {NOT_MATCHING}") } else { n.to_owned() };
        entries.push(PostEntry { name: n, label, selected, matches: false, why: Some(why) });
    }

    let mut sorted_extra: Vec<&(String, PathBuf)> = scan.extra.iter().collect();
    sorted_extra.sort_by(|a, b| natural_order(&a.0, &b.0));

    let file_sel_path = match current {
        PostRef::File(f) => Some(f.as_str()),
        _ => None,
    };
    let mut extra = Vec::new();
    for (n, p) in sorted_extra {
        let selected = file_sel_path.is_some_and(|f| p.display().to_string() == f);
        let why = extra::why_not_extra(p, &filter);
        if why.is_none() || show_all || selected {
            let label = if selected && why.is_some() { format!("{n} {NOT_MATCHING}") } else { n.clone() };
            extra.push(ExtraEntry { label, path: p, selected, why });
        }
    }

    let text = match (entries.iter().find(|e| e.selected), extra.iter().find(|e| e.selected), wanted) {
        (Some(e), _, _) => e.label.clone(),
        (None, Some(e), _) => e.label.clone(),
        (None, None, Some(w)) => format!("{w} {MISSING}"),
        (None, None, None) => "custom".to_owned(),
    };
    PostChoice { entries, extra, text }
}

/// The line under the post when the post folder did not read.
pub(super) fn folder_problem(why: &str) -> String {
    format!("The post folder could not be read: {why}")
}

#[cfg(test)]
thread_local! {
    /// A test's own post folder scan, for this thread only (the shared
    /// scan reads the real folder, and other tests run beside this one).
    pub(super) static SCAN_FOR_TEST: std::cell::RefCell<Option<FolderScan>> = const { std::cell::RefCell::new(None) };
}

/// The post folder as last scanned (a test can set its own on its thread).
pub(super) fn folder_scan() -> FolderScan {
    #[cfg(test)]
    if let Some(s) = SCAN_FOR_TEST.with(|s| s.borrow().clone()) {
        return s;
    }
    posting::post_scan()
}

/// The folder scan and the session's own posts: what the list offers.
pub(super) fn scan() -> FolderScan {
    with_session(folder_scan())
}

/// #2950: the session's own posts (the browser's picks and drops) join
/// the folder's other files, with a label for this session and the
/// unchanged file name as the path used to select the post.
fn with_session(mut scan: FolderScan) -> FolderScan {
    for name in camcraft_app::session_files::post_names() {
        let path = PathBuf::from(&name);
        let label = format!("{name} (this session)");
        if let Some((existing, _)) = scan.extra.iter_mut().find(|(_, p)| *p == path) {
            *existing = label;
        } else {
            scan.extra.push((label, path));
        }
    }
    scan
}

#[cfg(test)]
#[path = "post_pick_tests.rs"]
mod tests;
