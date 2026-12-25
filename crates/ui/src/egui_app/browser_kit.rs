//! The Browser rows drawn by the SolidCraft kit's `browser::Browser`
//! (#5952): CamCraft gives the kit one `Node` for each row of its tree data
//! (`browser_tree`) and reads the kit's events back as its own verbs
//! (`Act`), which `browser_pane` runs as the same commands as before. The
//! kit draws the rows, the fold arrows, the eyes, the setup radio, the
//! state mark and the drop marks; CamCraft draws no row. A model group's
//! name is edited in CamCraft's own field over the kit row's name (the
//! kit's `Rename::Host`, `model_group_menu::tree_rename`).
//! Provenance: our own mapping onto the public Browser API of the SolidCraft
//! UI kit (MIT OR Apache-2.0, the pinned rev); no HSMWorks material consulted.

use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};

use egui::{Rect, Ui, pos2, vec2};
use solidcraft_ui_kit::browser::{Browser, BrowserState, Dragged, Drops, Event, Node, NodeId, NodeMenu, Rename, Selectable, Style, Zone};
use solidcraft_ui_kit::menu::Item;
use solidcraft_ui_kit::{Row as KitRow, Status};

use super::browser_kit_fonts::weights_bound;
use super::browser_live::{CANCEL_GEN, RowActions, SHOW_ISSUES};
#[cfg(test)]
pub(crate) use super::browser_live::{cancel_label, show_issues_label};
use super::browser_tree::Leaf;
use super::icons::IconSet;
use super::tree_rows::{Kind, Row, has_eye};
use super::tree_state::Tone;

/// Every row is one kind of item to the kit, so its keyboard cursor walks
/// them all (arrows, Enter, F2), also the rows out of view (the kit scrolls
/// the cursor's row in). The kit keyboard waits while a widget has focus: a
/// model group's name field takes its own Enter, Escape and arrows. CamCraft's
/// selection stays one entity: a kit `Select` is the row's click
/// (`Act::Click`), whatever its modifiers.
const ROW: Selectable = Selectable::Yes(0);
/// The drag kind of operation rows and Pause / Home entries.
const OP_DRAG: u32 = 1;
/// The Browser's drag scope: rows dragged in another scope never land.
const SCOPE: u64 = 5952;
/// The icon name of a row whose glyph CamCraft paints into the kit's icon
/// slot. The kit set does not know it, so the kit paints nothing there.
const HOST_GLYPH: &str = "camcraft_row_glyph";

/// What the user did on the rows this frame, by row index.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Act {
    Click(usize),
    Eye(usize),
    Activate(usize),
    Fold(usize, bool),
    /// A secondary click or Shift+F10 on a row that has a menu: the kit
    /// opens it; CamCraft notes which target it is for.
    Menu(usize),
    /// The item `id` of row `ix`'s menu was picked (`browser_menu`).
    MenuItem(usize, String),
    /// Drop `source` before `target` (`after`: after it).
    Move { source: usize, target: usize, after: bool },
    /// F2 or a slower second click on a renamable row's name.
    Rename(usize),
    ShowIssues(usize),
    /// #6955: Cancel on a row in work.
    CancelGeneration(usize),
}

/// The rows as drawn this frame: each row's screen rect (`None` off screen).
pub(crate) struct Drawn {
    pub rects: Vec<Option<Rect>>,
    /// Where each row's name is drawn (a host editor goes there).
    pub labels: Vec<Option<Rect>>,
    /// The visible part of the rows' area this frame (the clip, not the
    /// scrolled content origin).
    pub area: Rect,
}

impl Drawn {
    pub(crate) fn rect(&self, ix: usize) -> Option<Rect> {
        self.rects.get(ix).copied().flatten()
    }

    /// The rect a row's menu hangs under: the row, or the top of the rows'
    /// area when the row is out of view (the menu still shows).
    pub(crate) fn anchor(&self, ix: usize) -> Option<Rect> {
        self.rect(ix).or_else(|| {
            let top = self.rects.iter().flatten().next().map_or(24.0, |r| r.height());
            Some(Rect::from_min_size(self.area.min, egui::vec2(self.area.width(), top))).filter(|r| r.is_positive())
        })
    }

    pub(crate) fn label(&self, ix: usize) -> Option<Rect> {
        self.labels.get(ix).copied().flatten()
    }
}

/// A row's own part of its key.
fn leaf_key(leaf: &Leaf, label: &str) -> String {
    match leaf {
        Leaf::Section => format!("note:{label}"),
        Leaf::Parent(section) => section.key().to_owned(),
        Leaf::Setups => "setups".to_owned(),
        Leaf::Setup(name) => format!("setup:{name}"),
        Leaf::Wcs(_) => "wcs".to_owned(),
        Leaf::Stock(_) => "stock".to_owned(),
        Leaf::Page(_, page) => format!("page:{page:?}"),
        Leaf::SetupOps(_) => "operations".to_owned(),
        Leaf::Model(name) => format!("model:{name}"),
        Leaf::ModelGroup(key) => format!("group:{key}"),
        Leaf::Sketch(_, name) => format!("profile:{name}"),
        Leaf::Op(name) => format!("op:{name}"),
        Leaf::Entry(name) => format!("entry:{name}"),
    }
}

/// Each row's stable key: its parents' keys and its own, so a fixture that
/// is both a setup's child and a model has two keys. The key is the kit
/// row's handle (`row:<key>`, `eye:<key>`, ... in the kit's registry).
pub(crate) fn keys(rows: &[Row], leaves: &[Leaf]) -> Vec<String> {
    let mut path: Vec<String> = Vec::new();
    rows.iter()
        .zip(leaves)
        .map(|(row, leaf)| {
            path.truncate(row.depth);
            let own = leaf_key(leaf, &row.label);
            let key = path.last().map_or_else(|| own.clone(), |parent| format!("{parent}/{own}"));
            path.push(key.clone());
            key
        })
        .collect()
}

pub(crate) fn node_id(key: &str) -> NodeId {
    let mut h = DefaultHasher::new();
    key.hash(&mut h);
    h.finish()
}

/// What a tools row holds (owner, 7 Dec): a setup's view of the document's
/// tool library. #7697: the project's own tools row left the Browser; the
/// tool library window lists them all.
pub(crate) fn what_it_holds(leaf: &Leaf) -> Option<&'static str> {
    match leaf {
        Leaf::Page(_, crate::state::SetupPage::Tools) => Some("The tools that this setup's operations use, with their tool numbers"),
        _ => None,
    }
}

/// The rows that open a menu on a secondary click (`browser_pane`).
fn has_menu(leaf: &Leaf) -> bool {
    matches!(
        leaf,
        Leaf::Op(_) | Leaf::Entry(_) | Leaf::SetupOps(_) | Leaf::Model(_) | Leaf::ModelGroup(_) | Leaf::Page(_, crate::state::SetupPage::Fixtures)
    )
}

/// The state word the row shows. A refused row shows its error mark and
/// "Show in Issues" instead: at the Browser's width the kit row cuts its
/// trailing texts before the name, and the name must stay readable. The
/// word stays the row's accessible value and opens its tooltip.
pub(crate) fn word_on_row(state: Option<&super::tree_state::RowState>) -> &'static str {
    match state {
        Some(st) if st.tone != Tone::Refused => st.word,
        _ => "",
    }
}

/// The word drawn at a row's end: the words of a generation in work, else
/// the state word, else the row's mark (#8179: "V2" stands only where a
/// refused row has no word, never over "stale" or "blocked").
pub(crate) fn count_on_row(row: &Row) -> &str {
    let word = word_on_row(row.state.as_ref());
    row.live.as_deref().or(row.mark.filter(|_| word.is_empty())).unwrap_or(word)
}

/// A row's tooltip. A row with a state keeps its name and its word on the
/// row; its other text (warnings, flow marks) rides the tooltip, as the kit
/// row cuts its trailing texts to share the width with the name. A refused
/// row's tooltip starts with its word. It never carries the reason of a
/// refusal: failure texts are told in the Issues card only (owner, 7 Dec).
pub(crate) fn row_tip(row: &Row, leaf: &Leaf) -> String {
    match &row.state {
        None => {
            let mut tip = what_it_holds(leaf).unwrap_or_default().to_owned();
            // #7018: the Stock row's size can be cut by a narrow Browser; the tip holds it whole.
            if matches!(leaf, Leaf::Stock(_)) && !row.suffix.is_empty() {
                tip.push('\n');
                tip.push_str(&row.suffix);
            }
            tip
        }
        Some(st) => {
            let mut tip = if st.tone == Tone::Refused { format!("{} - {}", st.word, st.hover) } else { st.hover.clone() };
            if !row.suffix.is_empty() {
                tip.push('\n');
                tip.push_str(&row.suffix);
            }
            tip
        }
    }
}

/// The kit's mark for a row state: none for a quiet one.
pub(crate) fn status_of(tone: Tone) -> Option<Status> {
    match tone {
        Tone::Quiet => None,
        Tone::Warn => Some(Status::Warning),
        Tone::Refused => Some(Status::Error),
    }
}

/// Draw the rows through the kit. `setups` names the setup of each
/// operation and entry row (a drag lands only within its own setup).
/// `menus` builds the items of a row's menu, called only while it is open.
pub(crate) fn show_with_menus(
    ui: &mut Ui,
    browser: &mut BrowserState,
    rows: &[Row],
    leaves: &[Leaf],
    setups: &HashMap<usize, Option<String>>,
    icons: Option<&IconSet>,
    menus: &dyn Fn(usize) -> Vec<Item>,
) -> (Drawn, Vec<Act>) {
    if !weights_bound(ui.ctx()) {
        return (Drawn { rects: Vec::new(), labels: Vec::new(), area: Rect::NOTHING }, Vec::new());
    }
    let keys = keys(rows, leaves);
    let ids: Vec<NodeId> = keys.iter().map(|k| node_id(k)).collect();
    let index: HashMap<NodeId, usize> = ids.iter().enumerate().map(|(ix, id)| (*id, ix)).collect();
    let setup_of: HashMap<NodeId, Option<&str>> =
        setups.iter().filter_map(|(ix, s)| ids.get(*ix).map(|id| (*id, s.as_deref()))).collect();
    let tips: Vec<String> = rows.iter().zip(leaves).map(|(row, leaf)| row_tip(row, leaf)).collect();
    let owned = RowActions::new(rows, &keys);
    let actions = owned.of(rows);
    let accept = |d: &Dragged, target: NodeId, _zone: Zone| {
        d.class == OP_DRAG
            && setup_of.get(&target).is_some_and(|t| d.ids.iter().all(|id| *id != target && setup_of.get(id) == Some(t)))
    };
    let mut drawn = Drawn { rects: vec![None; rows.len()], labels: vec![None; rows.len()], area: Rect::NOTHING };
    let top = ui.cursor().min;
    let inks: Vec<egui::Color32> = rows.iter().map(|r| glyph_ink(ui.ctx(), r.selected, r.hidden)).collect();
    let keys_free = ui.memory(|m| m.focused().is_none());
    let mut opened: Vec<Act> = Vec::new();
    let out = Browser::new(browser, Style::default(), SCOPE).accept(&accept).keyboard(keys_free).scroll(false).show(ui, |list| {
        for (ix, (row, leaf)) in rows.iter().zip(leaves).enumerate() {
            let (Some(id), Some(key), Some(acts), Some(tip)) = (ids.get(ix), keys.get(ix), actions.get(ix), tips.get(ix)) else { continue };
            let op = matches!(leaf, Leaf::Op(_) | Leaf::Entry(_));
            let state = row.state.as_ref();
            let kit = KitRow {
                depth: row.depth,
                fold: match row.kind {
                    Kind::Parent(open) | Kind::ModelGroup(open) => Some(open),
                    _ => None,
                },
                eye: has_eye(row.kind).then_some(!row.hidden),
                icon: if row.icon.is_some() { HOST_GLYPH } else { "" },
                label: &row.label,
                handle: Some(key),
                name: !matches!(leaf, Leaf::Section | Leaf::Parent(_) | Leaf::Setups),
                selected: row.selected,
                dim: row.hidden,
                tip: Some(tip.as_str()).filter(|t| !t.is_empty()),
                radio: match row.kind {
                    Kind::Setup(active) => Some(active),
                    _ => None,
                },
                radio_hint: "Make this the active setup",
                status: state.and_then(|s| status_of(s.tone)),
                secondary: if state.is_some() { "" } else { &row.suffix },
                count: count_on_row(row),
                actions: acts,
                ..Default::default()
            };
            let build = || menus(ix);
            let out = list.row(Node {
                id: *id,
                key,
                row: kit,
                select: ROW,
                rename: if matches!(leaf, Leaf::ModelGroup(_)) { Rename::Host } else { Rename::Never },
                drag: op.then_some(OP_DRAG),
                drops: Drops { before: op, into: op },
                menu: if has_menu(leaf) { NodeMenu::Items(&build) } else { NodeMenu::None },
                click_folds: matches!(row.kind, Kind::Parent(_)),
                ..Default::default()
            });
            if has_menu(leaf)
                && out.response.as_ref().is_some_and(|r| {
                    r.secondary_clicked() || (r.has_focus() && r.ctx.input(|i| i.modifiers.shift && i.key_pressed(egui::Key::F10)))
                })
            {
                opened.push(Act::Menu(ix));
            }
            if let Some(rect) = out.rect.filter(|_| out.response.is_some()) {
                if let Some(slot) = drawn.rects.get_mut(ix) {
                    *slot = Some(rect);
                }
                if let Some(slot) = drawn.labels.get_mut(ix) {
                    *slot = out.label_rect;
                }
                if let Some(response) = &out.response {
                    // The kit row reports no accessible name; CamCraft's
                    // automation and tests find a row by "Browser: <name>",
                    // its state word as the value (#5498).
                    let word = row.live.clone().or_else(|| state.map(|s| s.word.to_owned()));
                    response.widget_info(|| {
                        let mut info = egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Browser: {}", row.label));
                        info.current_text_value = word.clone();
                        info
                    });
                }
                paint_glyph(list.ui(), icons, row, out.label_rect, rect, inks.get(ix).copied());
                name_controls(list.ui(), row, *id, &out, rect);
            }
        }
    });
    drawn.area = Rect::from_min_max(top, pos2(ui.max_rect().right(), top.y + out.content_height.max(0.0))).intersect(ui.clip_rect());
    let acts = opened.into_iter().chain(out.events.into_iter().filter_map(|e| act(e, &index))).collect();
    (drawn, acts)
}

/// The rows without menus (the tests that read the rows only).
#[cfg(test)]
pub(crate) fn show(
    ui: &mut Ui,
    browser: &mut BrowserState,
    rows: &[Row],
    leaves: &[Leaf],
    setups: &HashMap<usize, Option<String>>,
    icons: Option<&IconSet>,
) -> (Drawn, Vec<Act>) {
    show_with_menus(ui, browser, rows, leaves, setups, icons, &|_| Vec::new())
}

/// The ink of a row glyph: the kit row's own label ink (the selection's
/// accent ink, dim for a hidden row, else the body text).
pub(crate) fn glyph_ink(ctx: &egui::Context, selected: bool, dim: bool) -> egui::Color32 {
    let t = solidcraft_theme::Tokens::get();
    if selected {
        solidcraft_theme::TabAccent::current(ctx).ink
    } else if dim {
        t.text_dim
    } else {
        t.text
    }
}

/// CamCraft's row glyph in the kit's icon slot: 16 points, left of the
/// label (the kit lays the slot out and paints nothing there for
/// `HOST_GLYPH`). Kept until the row glyphs are kit masters (#5889).
fn paint_glyph(ui: &mut Ui, icons: Option<&IconSet>, row: &Row, label: Option<Rect>, rect: Rect, ink: Option<egui::Color32>) {
    let (Some(icon), Some(label), Some(ink)) = (row.icon, label, ink) else { return };
    let Some(tex) = icons.and_then(|s| s.texture(icon)) else { return };
    let at = Rect::from_min_size(pos2(label.left() - 21.0, rect.center().y - 8.0), vec2(16.0, 16.0));
    let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
    ui.painter().with_clip_rect(ui.clip_rect().intersect(rect)).image(tex.id(), at, uv, ink);
}

/// Accessible names for the kit row's eye and a model group's fold arrow
/// ("Hide Stock", "Expand model group Assembly"): the kit row is one widget
/// and names neither. Hover-only nodes over the kit's own targets: a click
/// there still lands on the kit row, which runs it.
fn name_controls(ui: &mut Ui, row: &Row, id: NodeId, out: &solidcraft_ui_kit::browser::RowOut, rect: Rect) {
    if let Some(eye) = out.eye_rect.filter(|r| r.is_positive()) {
        let verb = if row.hidden { "Show" } else { "Hide" };
        let r = ui.interact(eye, ui.scope_id().with(("browser-eye", id)), egui::Sense::hover());
        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("{verb} {}", row.label)));
    }
    if let (Kind::ModelGroup(open), Some(at)) = (row.kind, out.fold_at) {
        let verb = if open { "Collapse" } else { "Expand" };
        let fold = Rect::from_center_size(pos2(at.x, rect.center().y), vec2(12.0, rect.height())).intersect(rect);
        let r = ui.interact(fold, ui.scope_id().with(("browser-fold", id)), egui::Sense::hover());
        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("{verb} model group {}", row.label)));
    }
}

/// One kit event as CamCraft's verb; `None` for what CamCraft does not use.
fn act(event: Event, index: &HashMap<NodeId, usize>) -> Option<Act> {
    let ix = |id: &NodeId| index.get(id).copied();
    match event {
        // A double-click, or Enter on the cursor's row, opens it as a click does.
        Event::Click(id) | Event::Select { id, .. } | Event::Open(id) => ix(&id).map(Act::Click),
        Event::Fold { id, open } => ix(&id).map(|i| Act::Fold(i, open)),
        Event::Eye { id, .. } => ix(&id).map(Act::Eye),
        Event::Activate(id) => ix(&id).map(Act::Activate),
        Event::RenameRequested(id) => ix(&id).map(Act::Rename),
        Event::Move { ids, target, zone, .. } => {
            let source = ids.first().and_then(ix)?;
            Some(Act::Move { source, target: ix(&target)?, after: zone == Zone::Into })
        }
        Event::Action { id, action, .. } if action.starts_with(CANCEL_GEN) => ix(&id).map(Act::CancelGeneration),
        Event::Action { id, action, .. } if action.starts_with(SHOW_ISSUES) => ix(&id).map(Act::ShowIssues),
        Event::Action { id, action, .. } => ix(&id).map(|i| Act::MenuItem(i, action)),
        _ => None,
    }
}
