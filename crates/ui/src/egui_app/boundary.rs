//! The operation page's Boundary group (M11.5; reworked on the user's
//! hand-tests - "unclear what open boundary affects .. unclear what
//! boundary actually does"): a plain-language summary of what the draft
//! does (`crate::boundary_summary`), the notices for settings this kind
//! ignores, then the Tool group (containment, offset, corner style, the
//! extension past exterior edges - each with its hover hint) and the
//! Boundaries group: ONE list of entries, each with a role dropdown
//! (Include / Exclude / Open - machine side A / B), what its picks spell,
//! which side an open boundary machines (in viewport words, with a one-
//! click flip) and pick / close / remove buttons; roles the shape cannot
//! take are greyed with the reason. It sits on the Geometry tab, under
//! the picks, because it answers the same question the selection does -
//! where the tool may go. Every field edits the page's draft
//! (`OpUi::area`, the law in `boundary_draft`); Apply commits it with the
//! parameters as one undoable edit. Viewport picks for an entry are
//! routed there by `State::boundary_pick` - transient view state, never
//! a command.
//!
//! Provenance: our own UI; no vendor material consulted.

use egui::{RichText, Ui};

use camcraft_app::operation::{
    self, AreaControls, BoundaryMode, BoundaryShape, Containment, CornerStyle, ExtraBoundary,
    PickShape, area_unsupported,
};
use camcraft_app::{model, units};

use crate::boundary_draft::{self, Entry, EntryRef, Role};
use crate::boundary_summary;
use crate::shortcut_keys::command_key;
use crate::state::{BoundaryPick, GeoPick, State};

use super::colorvision::{ink, palette_of, text_inks};
use super::fields::{combo, named, num};
use super::layout::{auto_value, choice_button_enabled, consequence, group, group_open, hint, list_row, list_row_wrapped, named_by, prop_row, prop_row_hint, small_button, small_button_enabled};

/// One line each: what the roles do and how to pick (the user's "very
/// unclear how the open boundary selection works") - the hover of the
/// Boundaries group's rows.
/// The picking line names the platform command key (Cmd on macOS), the
/// one the pick reads (`mods.command`, #1238).
pub fn hints() -> [String; 4] {
    [
        "Include adds the area a closed boundary encloses; Exclude keeps the whole tool out of it.".to_owned(),
        "Open: an open edge chain runs on straight to the stock and splits it - side A holds more of the selection's area, side B is the rest; arrows in the viewport point into the side machined.".to_owned(),
        format!(
            "Picking: click an edge to take that one edge, {}-click to add or remove one (Shift-click too, and removing breaks a picked loop open), double-click to close the edges around their face loop, Alt for a single mesh segment; a face adds its loop.",
            command_key()
        ),
        "The filled area in the viewport is what the operation will machine after Apply.".to_owned(),
    ]
}

const CONTAINMENT_HINT: &str = "Inside: the tool's edge touches the boundary from inside (its centre a tool radius in). On: the tool centre rides the boundary. Outside: the tool's edge touches it from outside (its centre a tool radius out). As the kind cuts: the kind's own law.";
pub(super) const OFFSET_HINT: &str = "Moves the picked edge or face loop: + grows the area outward, - shrinks it inward, before the tool containment applies.";
pub(super) const OUTER_OFFSET_HINT: &str = "Moves only the outer side of an open boundary, the stock side the area runs on to: - pulls the air passes in, + reaches further. The picked edge stays. A closed area has no outer side.";
const CORNER_HINT: &str = "How the offset treats convex corners: Round arcs them, Sharp keeps them square.";
const EXTEND_HINT: &str = "Carries the area past its exterior edges - edges with no part material beyond them - by this distance. An open boundary is never crossed.";

/// The state word of a kind with no machining area; the reason is an Issues
/// row (#6300).
pub(crate) const NOT_USED: &str = "Boundary not used - see Issues";

/// Draw the group for the open operation's draft; a kind without a
/// machining area says why instead of drawing controls it would ignore
/// - the app's one list (`area_unsupported`), never a UI copy.
pub(super) fn boundary_group(ui: &mut Ui, state: &mut State) {
    if area_unsupported(state.op_ui.params.kind()).is_some() {
        // #6300: the state word only; the reason is an Issues row (page_reasons).
        list_row(ui, RichText::new(NOT_USED).weak());
        protected_only(ui, state);
        return;
    }
    let u = state.units();
    let set = !state.op_ui.area.is_default();
    let r = group_open(ui, "Boundary", None, set, |ui| body(ui, state, u));
    let open = r.inner.is_some();
    state.boundary_view.shown = open;
    if !open {
        state.boundary_pick = None;
    }
}

/// #5370, #5371: a kind without a machining area that still honors "Do
/// not touch" (a Slot, a 2D Chamfer) shows only the protected rows; any
/// other boundary collecting stops.
fn protected_only(ui: &mut Ui, state: &mut State) {
    let applies = operation::do_not_touch_applies(state.op_ui.params.kind());
    if !applies || state.boundary_pick != Some(BoundaryPick::DoNotTouch) {
        state.boundary_pick = None;
    }
    if !applies {
        return;
    }
    let mut acts = Vec::new();
    collecting_line(ui, state, &mut acts);
    let u = state.units();
    do_not_touch_ui(ui, state, u, &mut acts);
    for act in acts {
        apply(state, act);
    }
}

fn body(ui: &mut Ui, state: &mut State, u: camcraft_app::units::Unit) {
    crate::frame_cost::time("ui/properties.boundary.warm", || boundary_draft::warm(state));
    crate::frame_cost::time("ui/properties.boundary.preview", || boundary_draft::refresh_preview(state));
    let s = crate::frame_cost::time("ui/properties.boundary.summary", || boundary_summary::summarize(state));
    let inks = text_inks(ui, &state.session_prefs);
    for (k, line) in s.lines.iter().enumerate() {
        let t = RichText::new(line);
        list_row_wrapped(ui, if k == 0 { t.strong() } else { t });
    }
    for n in &s.notices {
        ui.colored_label(inks.warn, n);
    }
    if let Some(p) = &state.boundary_view.preview
        && let Some(why) = &p.refusal
    {
        ui.colored_label(inks.warn, why);
    }
    ui.add_space(4.0);
    let a = &mut state.op_ui.area;
    group(ui, "Tool", None, |ui| {
        let mut c = match a.containment {
            None => 0,
            Some(Containment::Inside) => 1,
            Some(Containment::On) => 2,
            Some(Containment::Outside) => 3,
        };
        prop_row_hint(ui, "Containment", CONTAINMENT_HINT, |ui| {
            combo(ui, "area_containment", &mut c, &["As the kind cuts", "Inside", "Centre on", "Outside"])
        });
        a.containment = match c {
            1 => Some(Containment::Inside),
            2 => Some(Containment::On),
            3 => Some(Containment::Outside),
            _ => None,
        };
        prop_row_hint(ui, "Inside boundary offset", OFFSET_HINT, |ui| num(ui, u, &mut a.offset));
        prop_row_hint(ui, "Outside boundary offset", OUTER_OFFSET_HINT, |ui| num(ui, u, &mut a.outer_offset));
        let mut corner = usize::from(a.corner == CornerStyle::Sharp);
        prop_row_hint(ui, "Offset corners", CORNER_HINT, |ui| combo(ui, "area_corner", &mut corner, &["Round", "Sharp"]));
        a.corner = if corner == 1 { CornerStyle::Sharp } else { CornerStyle::Round };
        auto_value(ui, "Extend past open edges", "Off", &mut a.extension, "off", 2.0, |ui, v| num(ui, u, v));
        hint(ui, EXTEND_HINT);
        if a.extension < 0.0 {
            a.extension = 0.0;
        }
    });

    let mut acts: Vec<Act> = Vec::new();
    group(ui, "Boundaries", None, |ui| {
        let entries = crate::frame_cost::time("ui/properties.boundary.entries", || boundary_draft::entries(state));
        if entries.is_empty() {
            list_row(ui, "None - the selection bounds the area.");
            hint(ui, &hints()[0]);
        }
        for (n, e) in entries.iter().enumerate() {
            entry_row(ui, state, n, e, &mut acts);
        }
        add_row(ui, state, &mut acts);
        collecting_line(ui, state, &mut acts);
        do_not_touch_ui(ui, state, u, &mut acts);
        ui.horizontal_wrapped(|ui| {
            list_row(ui, RichText::new("(i) roles, picking and the fill").small().weak())
                .on_hover_text(hints().join("\n\n"));
        });
    });
    if small_button(ui, "Reset boundary").on_hover_text("every Boundary setting back to the kind's own law (Apply commits it)").clicked() {
        acts.push(Act::Reset);
    }
    for act in acts {
        apply(state, act);
    }
}

/// What a click asked for, applied after the draw (the rows read the
/// draft while they draw).
enum Act {
    Role(EntryRef, Role),
    Pick(Option<BoundaryPick>),
    RemoveDoNotTouch(usize),
    Extend(EntryRef),
    Remove(EntryRef),
    Add(ExtraBoundary),
    Reset,
}

fn apply(state: &mut State, act: Act) {
    let said = match act {
        Act::Role(at, role) => boundary_draft::set_role(state, at, role).map(|()| format!("boundary is now {}", role.label())),
        Act::Pick(t) => {
            if t.is_some() && state.geo_pick == GeoPick::Model {
                state.geo_pick = GeoPick::Edge;
            }
            if let Some(target) = t {
                crate::pick_collectors::arm_boundary(state, target);
            } else {
                state.boundary_pick = None;
            }
            Ok(if t.is_some() { "click edges or faces in the viewport".to_owned() } else { "boundary picking stopped".to_owned() })
        }
        Act::Extend(at) => boundary_draft::extend(state, at).map(|()| "closed around its face loop".to_owned()),
        Act::RemoveDoNotTouch(i) => {
            if i < state.op_ui.area.do_not_touch.picks.len() {
                state.op_ui.area.do_not_touch.picks.remove(i);
            }
            Ok("removed item from Do not touch".to_owned())
        }
        Act::Remove(at) => {
            boundary_draft::remove(state, at);
            Ok("boundary removed from the draft".to_owned())
        }
        Act::Add(b) => {
            state.op_ui.area.extra.push(b);
            Ok("boundary added to the draft".to_owned())
        }
        Act::Reset => {
            state.op_ui.area = AreaControls::default();
            state.boundary_pick = None;
            Ok("Boundary settings reset in the draft".to_owned())
        }
    };
    *state.status = match said {
        Ok(s) => format!("{s} - Apply commits it"),
        Err(why) => format!("boundary not changed: {why}"),
    };
}

fn role_rgb(state: &State, role: Role) -> egui::Color32 {
    let p = palette_of(&state.session_prefs);
    ink(match role {
        // A Limit bounds where the cut stays, as an Include bounds where it reaches.
        Role::Include | Role::Limit => p.bound_include,
        Role::Exclude => p.bound_exclude,
        Role::OpenA | Role::OpenB => p.bound_open,
    })
}

fn entry_row(ui: &mut Ui, state: &State, n: usize, e: &Entry, acts: &mut Vec<Act>) {
    let col = role_rgb(state, e.role);
    ui.horizontal_wrapped(|ui| {
        list_row(ui, RichText::new(format!("{}.", n + 1)).color(col).strong());
        named(egui::ComboBox::from_id_salt(("area_role", n)).selected_text(RichText::new(e.role.label()).color(col)).show_ui(ui, |ui| {
            for role in Role::ALL {
                let block = boundary_draft::role_block(state, e, role);
                let r = choice_button_enabled(ui, block.is_none(), role == e.role, role.label());
                if let Some(why) = block {
                    r.on_disabled_hover_text(why);
                } else if r.clicked() && role != e.role {
                    acts.push(Act::Role(e.at, role));
                }
            }
        }).response, &format!("Boundary {} role", n + 1));
        list_row(ui, &e.summary);
    });
    if e.role.is_open() {
        // The side is the user's choice: said in viewport words, with the
        // one-click flip beside it.
        consequence(ui, &boundary_summary::side_caption(state, e.role));
        let other = if e.role == Role::OpenA { Role::OpenB } else { Role::OpenA };
        prop_row(ui, "Machined side", |ui| {
            // Left to right (#5962): the side, then the flip beside it.
            list_row(ui, if e.role == Role::OpenA { "A" } else { "B" });
            if small_button(ui, "Machine the other side").on_hover_text(format!("switch to {}", other.label())).clicked() {
                acts.push(Act::Role(e.at, other));
            }
        });
    }
    ui.horizontal_wrapped(|ui| {
        if !e.picks.is_empty() {
            let target = boundary_draft::target_of(e.at);
            let on = state.boundary_pick == Some(target);
            if super::pick_button::pick_button(ui, on, "Pick").on_hover_text("route viewport clicks into this boundary").clicked() {
                acts.push(Act::Pick(if on { None } else { Some(target) }));
            }
        }
        if matches!(e.shape, Some(PickShape::Open { .. })) && small_button(ui, "Extend to loop").on_hover_text("close the picked edges around their face loop").clicked() {
            acts.push(Act::Extend(e.at));
        }
        if !e.role.is_open() && matches!(e.shape, Some(PickShape::Open { .. })) {
            let block = boundary_draft::role_block(state, e, Role::OpenA);
            let r = small_button_enabled(ui, block.is_none(), "Use as open boundary");
            if let Some(why) = block {
                r.on_disabled_hover_text(why);
            } else if r.clicked() {
                acts.push(Act::Role(e.at, Role::OpenA));
            }
        }
        if small_button(ui, "Remove").clicked() {
            acts.push(Act::Remove(e.at));
        }
    });
    if let Some(issue) = &e.issue {
        ui.colored_label(text_inks(ui, &state.session_prefs).warn, issue);
    }
}

fn add_row(ui: &mut Ui, state: &State, acts: &mut Vec<Act>) {
    ui.horizontal_wrapped(|ui| {
        if small_button(ui, "+ Pick a boundary").on_hover_text("starts an Include entry - change its role after picking").clicked() {
            acts.push(Act::Pick(Some(BoundaryPick::Include)));
        }
        let has_open = state.op_ui.area.open.is_some();
        let r = small_button_enabled(ui, !has_open, "+ Pick an open boundary");
        if has_open {
            r.on_disabled_hover_text("an operation has one open boundary - use its Pick button to re-pick it");
        } else if r.on_hover_text("pick the edge chain the operation machines up to").clicked() {
            acts.push(Act::Pick(Some(BoundaryPick::Open)));
        }
        if small_button(ui, "+ Stock outline").on_hover_text("include the setup stock's outline").clicked() {
            acts.push(Act::Add(ExtraBoundary { mode: BoundaryMode::Include, shape: BoundaryShape::Stock }));
        }
        if small_button(ui, "+ Part silhouette").on_hover_text("keep the tool out of the part's silhouette").clicked() {
            acts.push(Act::Add(ExtraBoundary { mode: BoundaryMode::Exclude, shape: BoundaryShape::Silhouette }));
        }
    });
}

fn collecting_line(ui: &mut Ui, state: &State, acts: &mut Vec<Act>) {
    let Some(t) = state.boundary_pick else { return };
    let what = match t {
        BoundaryPick::Include => "a new boundary".to_owned(),
        BoundaryPick::Exclude => "a new exclude boundary".to_owned(),
        BoundaryPick::Open => "the open boundary".to_owned(),
        BoundaryPick::Extra(i) => format!("boundary {}", i + 1),
        BoundaryPick::DoNotTouch => "Do not touch".to_owned(),
    };
    ui.horizontal_wrapped(|ui| {
        list_row(ui, RichText::new(format!("Picking into {what} - viewport clicks fill it, not the selection.")).strong());
        if small_button(ui, "Done").clicked() {
            acts.push(Act::Pick(None));
        }
    });
}

fn do_not_touch_ui(ui: &mut Ui, state: &mut State, u: units::Unit, acts: &mut Vec<Act>) {
    ui.separator();
    list_row(ui, RichText::new("Do not touch").strong());
    if let Some(why) = operation::do_not_touch_unsupported(state.op_ui.params.kind()) {
        if state.boundary_pick == Some(BoundaryPick::DoNotTouch) {
            state.boundary_pick = None;
        }
        list_row(ui, RichText::new(why).small().weak());
        return;
    }
    // #655: wraps, so the pick button stays in the pane with the kit's
    // wider buttons and SolidCraft's wider type.
    ui.horizontal_wrapped(|ui| {
        let clearance = list_row(ui, "Clearance");
        named_by(ui, clearance.id, |ui| num(ui, u, &mut state.op_ui.area.do_not_touch.clearance));
        if state.op_ui.area.do_not_touch.clearance < 0.0 || !state.op_ui.area.do_not_touch.clearance.is_finite() {
            state.op_ui.area.do_not_touch.clearance = 0.0;
        }
        let picking = state.boundary_pick == Some(BoundaryPick::DoNotTouch);
        let label = if picking { "Picking…" } else { "Pick protected" };
        if ui
            .selectable_label(picking, label)
            .on_hover_text("click faces or edges in the viewport to keep the full tool (flutes, shank, holder) clear")
            .clicked()
        {
            acts.push(Act::Pick(if picking { None } else { Some(BoundaryPick::DoNotTouch) }));
        }
    });
    let picks = state.op_ui.area.do_not_touch.picks.clone();
    if picks.is_empty() {
        list_row(ui, RichText::new("None - pick faces or edges the tool assembly must never touch.").small().weak());
    } else {
        for (i, pick) in picks.iter().enumerate() {
            let row = ui
                .horizontal(|ui| {
                    list_row(ui, operation::describe_sel(pick));
                    if small_button(ui, "×").on_hover_text("remove from Do not touch").clicked() {
                        acts.push(Act::RemoveDoNotTouch(i));
                    }
                })
                .response;
            if row.hovered() {
                state.geo_hover = Some(pick.clone());
            }
        }
    }
    let src = model::find_by_name(&state.world, &state.op_ui.name)
        .and_then(|e| model::operation_of(&state.world, &e))
        .map(|op| op.src);
    if let Some(why) = operation::avoid_overlap_issue(&state.world, &picks, src.as_ref(), &state.op_ui.area) {
        ui.colored_label(text_inks(ui, &state.session_prefs).warn, why);
    }
}

#[cfg(test)]
#[path = "boundary_frame_tests.rs"]
mod frame;
