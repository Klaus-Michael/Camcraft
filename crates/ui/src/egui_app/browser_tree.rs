//! The browser tree's rows (#343, split from `panes`): each setup is a
//! node with a radio (the active setup) and its own children, in order -
//! WCS, Stock, Machine, Post, Fixtures (each fixture a child), Tool list,
//! Operations (its 1+n operations, in machining order). A document without
//! setups shows the same children straight under the Setup section, for
//! its implicit setup. Models follow. #7697: the document's tools have no
//! section of their own - the tool library window is their one door to
//! open, edit and delete - and a setup keeps its one-line "Tools in this
//! setup" row, which opens that setup's tool list page.
//! Rows are pure data (`tree_rows::Row` plus a parallel `Leaf`), so the
//! tree's shape is testable without a harness; the kit's Browser draws
//! them (`browser_kit`) and the click law is `browser_pane`.
//! Provenance: our own tree layout (issue #343, the maintainer's node
//! list); no HSMWorks material consulted.

use camcraft_app::model;
use camcraft_app::tools::ToolKind;
use camcraft_app::{setup, setup_mount};

use crate::state::{SetupPage, State, UiTarget};

use super::icons::Icon;
use super::op_icons::op_icon;
use super::tree_rows;
pub(crate) use super::tree_state::row_state;
use super::tree_state::{RowState, Tone};
#[cfg(test)]
pub(crate) use super::tree_state::row_tag;
pub(crate) use super::tree_state::setup_hint_shown;

/// The tree's collapsible top-level sections.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BrowserSection {
    Setup,
    Models,
}

impl BrowserSection {
    /// The section's fold key in the Browser's `FoldMemory` (#5952).
    pub(crate) const fn key(self) -> &'static str {
        match self {
            Self::Setup => "section:setup",
            Self::Models => "section:models",
        }
    }
}

/// What a browser row's click means. Parallel to the painted Row list.
/// Setup-scoped rows carry their setup's name (`""` - the implicit setup
/// of a document without setups).
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Leaf {
    Section,
    Parent(BrowserSection),
    /// The Setups manager row (M3.2 A, #322): target-only, never arms Del.
    Setups,
    /// A setup node: the radio activates it, the row opens its settings.
    Setup(String),
    Wcs(String),
    Stock(String),
    /// The Machine / Post / Fixtures / Tool list nodes.
    Page(String, SetupPage),
    /// A setup's Operations node: the menu row for Paste.
    SetupOps(String),
    Model(String),
    ModelGroup(String),
    /// A DXF profile placed on a setup's stock (#1863): its setup, its name.
    Sketch(String, String),
    Op(String),
    /// A Pause / Home entry of the operation list (#155).
    Entry(String),
}

/// Append one tree row and its parallel leaf. `icon` is the bundled glyph
/// for the row's subject, `None` for headers (and the setup radio).
#[allow(clippy::too_many_arguments)]
pub(super) fn push_row(
    rows: &mut Vec<tree_rows::Row>,
    leaves: &mut Vec<Leaf>,
    label: String,
    suffix: String,
    kind: tree_rows::Kind,
    icon: Option<Icon>,
    selected: bool,
    hidden: bool,
    depth: usize,
    leaf: Leaf,
) {
    rows.push(tree_rows::Row { label, suffix, kind, icon, state: None, live: None, mark: None, selected, hidden, depth });
    leaves.push(leaf);
}

/// What a Models row says about its model (M3.2 B): the fixture marker
/// rides the suffix column ahead of the hidden marker, and the kind/icon
/// pair picks the vise glyph for steel the program must dodge.
pub(crate) fn model_row_marks(is_fixture: bool, hidden: bool) -> (String, tree_rows::Kind, Icon) {
    let mut suffix = String::new();
    if is_fixture {
        suffix.push_str(" (fixture)");
    }
    if hidden {
        suffix.push_str(" (hidden)");
    }
    (
        suffix,
        if is_fixture { tree_rows::Kind::Fixture } else { tree_rows::Kind::Model },
        if is_fixture { Icon::Fixture } else { Icon::Model },
    )
}

/// A Fixtures child row's suffix (#339 slice 4): how the gate judges
/// the steel - `mesh`, or `box only` (its reason is in the Issues card) - then the hidden marker.
pub(crate) fn fixture_row_suffix(mesh: Option<camcraft_app::fixture_view::MeshState>, hidden: bool) -> String {
    let mut suffix = mesh.map(|m| m.label()).unwrap_or_default();
    if hidden {
        suffix.push_str(" (hidden)");
    }
    suffix
}

pub(crate) fn kind_name(k: ToolKind) -> &'static str {
    match k {
        ToolKind::EndMill => "end mill",
        ToolKind::BallNose => "ball nose",
        ToolKind::BullNose => "bull nose",
        ToolKind::Drill => "drill",
        ToolKind::Tap => "tap",
        ToolKind::Bore => "boring bar",
        ToolKind::Turning => "turning insert",
        ToolKind::Groove => "grooving blade",
        ToolKind::Thread => "threading insert",
        ToolKind::Form => "form gauge",
        ToolKind::Taper => "chamfer mill",
        ToolKind::Probe => "touch probe",
        ToolKind::Torch => "plasma torch",
        ToolKind::Waterjet => "waterjet nozzle",
        ToolKind::Laser => "laser head",
        ToolKind::Electrode => "sinker electrode",
        ToolKind::ThreadMill => "thread mill",
        ToolKind::ThreadMillSingle => "single-form thread mill",
        ToolKind::Wire => "EDM wire",
        ToolKind::TSlot => "T-slot cutter",
        ToolKind::Keyseat => "keyseat cutter",
        ToolKind::Dovetail => "dovetail cutter",
        ToolKind::Lollipop => "lollipop cutter",
        ToolKind::FormMill => "form mill",
        ToolKind::Reamer => "reamer",
        ToolKind::Counterbore => "counterbore",
        ToolKind::SpotDrill => "spot drill",
        ToolKind::CenterDrill => "center drill",
    }
}

/// The whole tree: the Setup section (the manager row, then one node per
/// setup - or the implicit setup's children), Models, and the document's
/// tool library. Empty lists show a faint placeholder row.
pub(crate) fn browser_rows(state: &State) -> (Vec<tree_rows::Row>, Vec<Leaf>) {
    let mut rows = Vec::new();
    let mut leaves = Vec::new();
    let t = state.pane_target();

    let setup_open = state.section_open(BrowserSection::Setup);
    push_row(&mut rows, &mut leaves, "SETUP".into(), String::new(), tree_rows::Kind::Parent(setup_open), None, false, false, 0, Leaf::Parent(BrowserSection::Setup));
    if setup_open {
        // The manager row stands whenever the section is open (#322): its
        // page is where the FIRST setup is created.
        push_row(&mut rows, &mut leaves, "Setups".to_owned(), String::new(), tree_rows::Kind::Section, Some(Icon::Setup), matches!(t, UiTarget::Setups), false, 1, Leaf::Setups);
        let names = setup::names(&state.world);
        if names.is_empty() {
            setup_children(state, &t, "", 1, &mut rows, &mut leaves);
        }
        let active = setup::active(&state.world);
        for name in names {
            let is_active = active.as_deref() == Some(name.as_str());
            let selected = matches!(&t, UiTarget::SetupNode(n, SetupPage::Settings) if *n == name);
            let suffix = if is_active { "active".to_owned() } else { String::new() };
            push_row(&mut rows, &mut leaves, name.clone(), suffix, tree_rows::Kind::Setup(is_active), None, selected, !state.setup_displayed(&name), 1, Leaf::Setup(name.clone()));
            setup_children(state, &t, &name, 2, &mut rows, &mut leaves);
        }
    }

    let models_open = state.section_open(BrowserSection::Models);
    push_row(&mut rows, &mut leaves, "MODELS".into(), String::new(), tree_rows::Kind::Parent(models_open), None, false, false, 0, Leaf::Parent(BrowserSection::Models));
    if models_open {
        super::browser_models::rows(state, &t, &mut rows, &mut leaves);
    }

    // #7697: no section per tool here. The document's tools are the tool
    // library window's (`tool_library_dialog`): it opens, edits and deletes
    // every one of them, so a 15-tool project cannot eat the Browser, and
    // the Tools cell and the View menu's "Tool library…" stay its doors.
    super::browser_live::mark_live(state, &mut rows, &leaves);
    (rows, leaves)
}

/// One setup's children at `depth` (`name` `""` - the implicit setup).
fn setup_children(
    state: &State,
    t: &UiTarget,
    name: &str,
    depth: usize,
    rows: &mut Vec<tree_rows::Row>,
    leaves: &mut Vec<Leaf>,
) {
    let w = &state.world;
    let ctx = (!name.is_empty()).then_some(name);
    let is_active = ctx.is_none() || setup::active(w).as_deref() == ctx;
    let page_open = |p: SetupPage| matches!(t, UiTarget::SetupNode(n, q) if n == name && *q == p);
    // #342: one WCS per setup - plain "WCS", the word its post writes beside it.
    let word = setup::wcs_name(w, ctx);
    let wcs_hidden = state.hidden_offsets.contains(&setup::wcs_entity_name(w, ctx));
    push_row(rows, leaves, "WCS".to_owned(), word, tree_rows::Kind::Wcs, Some(Icon::WorkOffset), is_active && matches!(t, UiTarget::Wcs), wcs_hidden, depth, Leaf::Wcs(name.to_owned()));
    let stock_hidden = state.hidden_stocks.contains(&setup::stock_entity_name(w, ctx));
    let stock_text = super::browser_stock_dims::stock_row_text(state, ctx);
    push_row(rows, leaves, "Stock".to_owned(), stock_text, tree_rows::Kind::Stock, Some(Icon::Stock), is_active && matches!(t, UiTarget::Stock), stock_hidden, depth, Leaf::Stock(name.to_owned()));
    // Profiles placed on this stock's top.
    for profile in camcraft_app::sketch::placed_in(w, ctx) {
        let hidden = state.hidden_models.contains(&profile);
        let selected = model::find_by_name(w, &profile).is_some_and(|e| state.selection.is_selected(w, &e));
        let suffix = if hidden { "Profile (hidden)" } else { "Profile" }.to_owned();
        push_row(rows, leaves, profile.clone(), suffix, tree_rows::Kind::Model, Some(Icon::Contour), selected, hidden, depth + 1, Leaf::Sketch(name.to_owned(), profile));
    }
    let ops = setup_ops(state, ctx);
    let tools = count(distinct_tools(state, &ops), "tool");
    // Operations first - the core CAM workflow stays near the top.
    push_row(rows, leaves, "Operations".to_owned(), count(ops.len(), "operation"), tree_rows::Kind::Section, Some(Icon::OpGroup), false, false, depth, Leaf::SetupOps(name.to_owned()));
    if ops.is_empty() {
        push_row(rows, leaves, "(no operations yet)".into(), String::new(), tree_rows::Kind::Section, None, false, true, depth + 1, Leaf::Section);
    }
    for (key, entity) in &ops {
        if camcraft_app::program_entry::is_entry(w, entity) {
            super::tree_entry::entry_row(state, key, entity, depth + 1, rows, leaves);
        } else {
            op_row(state, t, key, entity, depth + 1, rows, leaves);
        }
    }
    push_row(rows, leaves, "Tools in this setup".to_owned(), tools, tree_rows::Kind::Section, Some(Icon::Tools), page_open(SetupPage::Tools), false, depth, Leaf::Page(name.to_owned(), SetupPage::Tools));
    let fixtures = camcraft_app::fixture::tagged(w, ctx);
    push_row(rows, leaves, "Fixtures".to_owned(), count(fixtures.len(), "fixture"), tree_rows::Kind::Section, Some(Icon::Fixture), page_open(SetupPage::Fixtures), false, depth, Leaf::Page(name.to_owned(), SetupPage::Fixtures));
    for (fixture, entity) in fixtures {
        let hidden = state.hidden_models.contains(&fixture);
        let selected = matches!(t, UiTarget::Model(n) if *n == fixture) || state.selection.is_selected(w, &entity);
        let suffix = fixture_row_suffix(state.fixture_mesh_state(&fixture), hidden);
        push_row(rows, leaves, fixture.clone(), suffix, tree_rows::Kind::Fixture, Some(Icon::Fixture), selected, hidden, depth + 1, Leaf::Model(fixture));
    }
    let own = |owns: bool| if owns { "  (own)" } else { "" };
    let machine = format!(
        "{}{}",
        setup_mount::machine_label(&setup_mount::machine_of(w, ctx)),
        own(setup_mount::own_machine(w, ctx).is_some()),
    );
    push_row(rows, leaves, "Machine".to_owned(), machine, tree_rows::Kind::Section, Some(Icon::Machine), page_open(SetupPage::Machine), false, depth, Leaf::Page(name.to_owned(), SetupPage::Machine));
    // revD (#5498): no machine reads "not set" with a warning glyph in the warn ink.
    if machine_missing(&setup_mount::machine_of(w, ctx))
        && let Some(row) = rows.last_mut()
    {
        row.suffix.clear();
        row.state = Some(RowState {
            word: "not set",
            tone: Tone::Warn,
            hover: "Not set - see Issues".to_owned(), // #6300: the reason is an Issues row (setup_rows)
        });
    }
    let post = format!(
        "{}{}",
        camcraft_app::posting::post_ref_label(&setup_mount::post_of(w, ctx)),
        own(setup_mount::own_post(w, ctx).is_some()),
    );
    push_row(rows, leaves, "Post".to_owned(), post, tree_rows::Kind::Section, Some(Icon::Post), page_open(SetupPage::Post), false, depth, Leaf::Page(name.to_owned(), SetupPage::Post));
}

/// True when the setup has no machine at all (the label would say "no machine").
pub(crate) fn machine_missing(m: &(String, Option<camcraft_app::machine::Machine>)) -> bool {
    m.1.is_none() && m.0.is_empty()
}

/// "1 word" / "N words", empty for none (the browser suffixes, #2340's status count).
pub(super) fn count(n: usize, word: &str) -> String {
    match n {
        0 => String::new(),
        1 => format!("1 {word}"),
        n => format!("{n} {word}s"),
    }
}

/// The setup's operations in program order (`None` - every operation),
/// its Pause / Home entries among them (#155).
fn setup_ops(state: &State, ctx: Option<&str>) -> Vec<(String, flecs_ecs::prelude::Entity)> {
    let w = &state.world;
    camcraft_app::program_entry::sequence(w)
        .into_iter()
        .filter(|(_, e)| {
            ctx.is_none_or(|s| {
                setup::belongs(w, camcraft_app::program_entry::declared_setup(w, e).as_deref(), s)
            })
        })
        .collect()
}

fn distinct_tools(state: &State, ops: &[(String, flecs_ecs::prelude::Entity)]) -> usize {
    let mut seen: Vec<String> = Vec::new();
    for (_, e) in ops {
        if let Some(op) = model::operation_of(&state.world, e)
            && !seen.contains(&op.tool)
        {
            seen.push(op.tool);
        }
    }
    seen.len()
}

/// One operation row: warnings and flow marks in the suffix, the state word
/// and glyph in the fixed column, the kind and a refusal reason on hover.
fn op_row(
    state: &State,
    t: &UiTarget,
    name: &str,
    entity: &flecs_ecs::prelude::Entity,
    depth: usize,
    rows: &mut Vec<tree_rows::Row>,
    leaves: &mut Vec<Leaf>,
) {
    let w = &state.world;
    let (kind, icon) = model::operation_of(w, entity)
        .map(|op| {
            let k = op.params.kind();
            (k.to_string(), op_icon(k))
        })
        .unwrap_or_else(|| (String::new(), Icon::Generate));
    // The one operation state (#5488): the same count and word as the band.
    let op_state = crate::operation_state::OperationState::read(state, entity);
    let warn_text = match op_state.warning_count_text() {
        t if t.is_empty() => t,
        t => format!("  {t}"),
    };
    // #110: a suppressed op and a stop / home after it say so on the row.
    let flow = model::operation_of(w, entity).map_or_else(String::new, |op| {
        let mut s = String::new();
        if op.suppressed {
            s.push_str("  SUPPRESSED");
        }
        if !op.after.is_default() {
            s.push_str("  then ");
            s.push_str(op.after.label());
        }
        s
    });
    let review = if camcraft_app::commands::turn_places::review_notes(w, entity).is_empty() { "" } else { "  needs review" };
    // #8179: the V2 planner made this path - the one test of the post hold.
    let v2_path = camcraft_app::operation::planner_choice::is_v2_path(w, entity);
    let v2 = if v2_path { EXPERIMENTAL_SUFFIX } else { "" };
    // The kind word left the row (#5498): it rides the hover text, the icon
    // says it too. The state is the fixed column, not part of the suffix.
    // #6108: a current op's estimated time; a state row shows it on its tooltip (row_tip).
    let est = crate::operation_state::estimate_text(w, entity, op_state.word).map_or_else(String::new, |t| format!("  {t}"));
    let suffix = format!("{v2}{review}{warn_text}{flow}{est}").trim_start().to_owned();
    let mut state_col = row_state(op_state.word, &kind);
    // #661 section 7: warnings or a review ask mark a quiet row too.
    if state_col.tone == Tone::Quiet && (op_state.warnings > 0 || !review.is_empty()) {
        state_col.tone = Tone::Warn;
    }
    let hidden = state.hidden_paths.iter().any(|p| p == name);
    let selected = matches!(t, UiTarget::Operation(n) if n == name);
    let label = model::operation_label(w, name, entity);
    push_row(rows, leaves, label, suffix, tree_rows::Kind::Op, Some(icon), selected, hidden, depth, Leaf::Op(name.to_owned()));
    if let Some(row) = rows.last_mut() {
        row.state = Some(state_col);
        // #8179: the mark stands on the row, also where a refused row has no word.
        row.mark = v2_path.then_some(V2_ROW_MARK);
    }
}

/// The suffix of an operation whose path the V2 planner made (#8179): the
/// row's tooltip reads it.
pub(crate) const EXPERIMENTAL_SUFFIX: &str = "  experimental";

/// The short mark in the place of the state word of such a row (#8179):
/// at the Browser's width "experimental" would be cut to "exp...".
pub(crate) const V2_ROW_MARK: &str = "V2";
