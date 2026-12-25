//! The Stock page (the active setup's stock), split out of `pages.rs` and
//! laid out like the WCS page (#1440, after #739): named groups (Shape,
//! Size, Position, Fit to models) over the shared `layout` form helpers,
//! label-left rows in one grid column, and the three actions as equal
//! buttons under a divider. The per-side margins are shown only when
//! "Per side" is ticked, and the source rows only for stock from a model.
//! #2015: a Material group states the stock's workpiece material.
//! Every change is a command: `SetStockPose` (Apply), `SetStockMaterial`, `StockFit` /
//! `StockFitSides` (Fit to Models) and `DeleteByName` - the page only
//! drafts and queues. #5271: Fit to Models first queues the drafted
//! `SetStockPose` (the one Apply builds), so a fit along a drafted-but-
//! unapplied axis runs along that axis; undo walks both commands back.
//! #5284 review: the page validates the WHOLE draft through the queued
//! commands' own construction before it queues anything, so a refused
//! draft queues nothing - the queue runs each command alone, with no
//! stop after a refusal and no rollback.
//!
//! Provenance: behaviour specced from published CAM stock-setup practice;
//! the layout is our own over the `layout` form helpers; no vendor material.

pub(super) mod footer;

use egui::{RichText, Ui, Vec2};

use camcraft_app::commands::SetStock;
use camcraft_app::geometry::Point3;
use camcraft_app::model;
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::stock_fit::{self, FitKind as StockFitKind};

use crate::state::{CommandKind, ErrorScope, State};

use super::fields::{combo_owned, num};
use super::layout::{Look, Seg, choice_line, grid_row, group, kit_segments, prop_grid};

/// A button row's height (the WCS page's).
const BUTTON_H: f32 = 24.0;

/// The active setup's stock as the document has it: its shape and place.
pub(super) type Applied = (StockShape, Option<Location>);

/// Draws the page and returns the applied stock (`None` without one), so
/// the footer does not look it up again (#8276, frame cost).
pub(super) fn stock_page(ui: &mut Ui, state: &mut State) -> Option<Applied> {
    let u = state.units();
    group(ui, "Shape", None, |ui| shape_section(ui, state));
    group(ui, "Size", None, |ui| {
        models_size(ui, state, u);
        size_fields(ui, state, u);
    });
    group(ui, "Material", None, |ui| super::stock_material_row::stock_material_row(ui, state));
    group(ui, "Position and rotation", None, |ui| position_fields(ui, state, u));
    if state.stock_ui.shape != 2 {
        group(ui, "Fit to models", None, |ui| fit_fields(ui, state, u));
    }
    let stock = actions(ui, state);
    // #1863 / #2679: profiles placed on this stock's top, under the stock's
    // own actions (those act on the stock, not on its profiles).
    let profiles = group(ui, "Profiles", None, |ui| super::stock_profiles::profiles_group(ui, state));
    if profiles.inner.is_none() && let Some(draft) = &mut state.sketch_ui.text {
        draft.picking = false;
    }
    group(ui, super::stock_quick_op::GROUP, None, |ui| super::stock_quick_op::group_body(ui, state));
    // #3196: face this block to height from numbers, one undo step.
    group(ui, super::stock_face_to_size::GROUP, None, |ui| super::stock_face_to_size::group_body(ui, state));
    // #4476: a Drill, Bore or Thread from a hole pattern, one undo step.
    group(ui, super::stock_quick_op::hole_pattern::GROUP, None, |ui| super::stock_quick_op::hole_pattern::group_body(ui, state));
    stock
}

/// The shape choice. #7696: the document's unit is not a stock setting; it
/// lives on the Post page ("Program units"), and the shape sits directly
/// above the Size group it picks the fields of.
fn shape_section(ui: &mut Ui, state: &mut State) {
    let before = state.stock_ui.shape;
    choice_line(ui, true, |ui| {
        let opts = [Seg::new(0_i32, "Box"), Seg::new(1, "Cylinder"), Seg::new(2, "From model")];
        kit_segments(ui, "Stock shape", &mut state.stock_ui.shape, &opts, Look::Inline);
    });
    if state.stock_ui.shape != before && state.error_for(ErrorScope::Setup).is_some() {
        // A refusal describes the previous draft, including its status echo.
        if let Some((_, msg)) = state.feedback.take()
            && state.status == msg
        {
            *state.status = String::from("ready");
        }
        state.feedback_ctx = None;
        state.feedback_at = None;
        state.feedback_ghost = None;
    }
}

/// #197: the models' size, right above the numbers it informs.
fn models_size(ui: &mut Ui, state: &State, u: camcraft_app::units::Unit) {
    match super::stock_info::part_size_lines(&state.world, u) {
        Some([size, extents]) => {
            ui.label(size).on_hover_text("The models' bounding box - what Fit to Models wraps, plus the extra material");
            ui.label(RichText::new(extents).weak());
        }
        None => {
            ui.label(RichText::new("No models yet - load one to see its size.").weak());
        }
    }
}

/// The size fields of the chosen shape, or the source picker.
fn size_fields(ui: &mut Ui, state: &mut State, u: camcraft_app::units::Unit) {
    match state.stock_ui.shape {
        1 => prop_grid(ui, "stock_size_grid", |ui| {
            grid_row(ui, "Diameter", |ui| num(ui, u, &mut state.stock_ui.diameter));
            grid_row(ui, "Height", |ui| num(ui, u, &mut state.stock_ui.height));
        }),
        2 => source_fields(ui, state),
        _ => prop_grid(ui, "stock_size_grid", |ui| {
            grid_row(ui, "Length (X)", |ui| num(ui, u, &mut state.stock_ui.dx));
            grid_row(ui, "Width (Y)", |ui| num(ui, u, &mut state.stock_ui.dy));
            grid_row(ui, "Height (Z)", |ui| num(ui, u, &mut state.stock_ui.dz));
        }),
    }
}

/// Stock from a model: parts only, as the op Source picker.
fn source_fields(ui: &mut Ui, state: &mut State) {
    let models: Vec<String> = model::model_entities(&state.world)
        .into_iter()
        .filter(|(_, e)| !model::is_fixture(&state.world, e))
        .map(|(n, _)| n)
        .collect();
    if models.is_empty() {
        ui.label("No models to take stock from.");
        // The raw-stock row (and its hint) shows with no models too.
        super::raw_stock_row::raw_stock_row(ui, state);
        return;
    }
    prop_grid(ui, "stock_source_grid", |ui| {
        grid_row(ui, "Source", |ui| {
            let mut idx = models.iter().position(|m| *m == state.stock_ui.source).unwrap_or(models.len() - 1);
            combo_owned(ui, "stk_src", &mut idx, &models);
            // #3261: the draft holds the part the picker shows, also when the
            // user accepts the default (one model: the index never changes).
            if let Some(shown) = models.get(idx).or(models.last())
                && state.stock_ui.source != *shown
            {
                state.stock_ui.source = shown.clone();
            }
        });
    });
    super::raw_stock_row::raw_stock_row(ui, state);
}

fn position_fields(ui: &mut Ui, state: &mut State, u: camcraft_app::units::Unit) {
    prop_grid(ui, "stock_position_grid", |ui| {
        let s = &mut state.stock_ui;
        for (label, v) in [("X center", &mut s.x), ("Y center", &mut s.y), ("Z bottom", &mut s.z)] {
            grid_row(ui, label, |ui| num(ui, u, v));
        }
    });
    super::stock_axis_rows::axis_rows(ui, &mut state.stock_ui);
}

/// The fit allowance: one margin, or (a box only) one per side.
fn fit_fields(ui: &mut Ui, state: &mut State, u: camcraft_app::units::Unit) {
    // #198: a box can be fitted by a separate allowance on each side.
    if state.stock_ui.shape == 0 {
        ui.checkbox(&mut state.stock_ui.fit_per_side, "Per side")
            .on_hover_text("Fit to Models pads each face of the box by its own allowance");
    }
    let per_side = per_side(state);
    prop_grid(ui, "stock_fit_grid", |ui| {
        if per_side {
            for (i, name) in ["-X", "+X", "-Y", "+Y", "Bottom", "Top"].iter().enumerate() {
                grid_row(ui, format!("Extra material {name}"), |ui| num(ui, u, &mut state.stock_ui.fit_sides[i]));
            }
        } else {
            grid_row(ui, "Extra material", |ui| num(ui, u, &mut state.stock_ui.fit_margin));
        }
    });
}

fn per_side(state: &State) -> bool {
    state.stock_ui.shape == 0 && state.stock_ui.fit_per_side
}

/// Fit to Models / Delete as equal buttons filling the pane (Apply is in
/// the [`footer`]). Returns the active setup's applied stock.
fn actions(ui: &mut Ui, state: &mut State) -> Option<Applied> {
    // The stock pane edits the ACTIVE setup's stock entity (M3.2 A):
    // with no setups in the document this resolves to the old global
    // "Stock", so the legacy behavior is the degenerate case, not a
    // branch. sync_setup_ui already mirrored this entity's numbers.
    let active = camcraft_app::setup::active(&state.world);
    let stock_name = camcraft_app::setup::stock_entity_name(&state.world, active.as_deref());
    let stock = crate::frame_cost::time("ui/properties.stock.applied", || {
        let entity = model::find_by_name(&state.world, &stock_name)?;
        Some((model::stock_def_of(&state.world, &entity)?, model::transform_of(&state.world, &entity)))
    });
    if let Some(s) = active.as_deref() {
        ui.label(RichText::new(format!("Stock of setup {s}.")).small().weak());
    }
    let labels: &[&str] = match (state.stock_ui.shape == 2, stock.is_some()) {
        (true, true) => &["Delete"],
        (true, false) => &[],
        (false, true) => &["Fit to Models", "Delete"],
        (false, false) => &["Fit to Models"],
    };
    if !labels.is_empty() {
        let avail = ui.available_width();
        let gaps = ui.spacing().item_spacing.x * labels.len().saturating_sub(1) as f32;
        let size = Vec2::new(((avail - gaps) / labels.len() as f32).max(24.0), BUTTON_H);
        match super::wcs_page::even_row(ui, labels, size).and_then(|i| labels.get(i)).copied() {
            Some("Fit to Models") => fit(state),
            Some("Delete") => {
                state.stock_ui.close_ask = false;
                state.pending.push_back(CommandKind::DeleteByName(stock_name));
            }
            _ => {}
        }
    }
    stock
}

pub(super) fn apply(state: &mut State) {
    state.stock_ui.close_ask = false;
    if let Some((shape, pos, rot)) = drafted(state) {
        state.pending.push_back(CommandKind::SetStockPose { shape, pos, rot });
    }
}

/// The draft as the one `SetStockPose` Apply and Fit send (#2576): the
/// shape, its place and the whole turn from the axis choice. `None` -
/// with a refusal shown - when the draft cannot land: a Custom angle
/// that is not a number, or the `SetStock` construction refusing the
/// shape, its place or the turn. The check IS the queued command's own
/// construction, so the page cannot drift from what the dispatch will
/// refuse, and a refused draft queues nothing.
fn drafted(state: &mut State) -> Option<(StockShape, [f64; 3], [f64; 4])> {
    let Some(rot) = state.stock_ui.draft_rot() else {
        state.refuse(ErrorScope::Setup, String::from("stock not set: a turn angle is not a number"));
        return None;
    };
    let (shape, pos) = {
        let s = &state.stock_ui;
        (s.draft_shape(), [s.x, s.y, s.z])
    };
    let location = Location { pos: Point3::new(pos[0], pos[1], pos[2]), rot };
    if let Err(err) = SetStock::new(&state.world, shape.clone(), location) {
        state.refuse(ErrorScope::Setup, format!("stock not set: {err}"));
        return None;
    }
    Some((shape, pos, rot))
}

fn fit(state: &mut State) {
    // #5271: the fit runs against the world's applied stock, so a drafted-
    // but-unapplied axis (or shape, place or turn) must land first. Queue
    // the same pose Apply sends, then the fit; the round-trip re-mirrors
    // the applied pose, so the draft survives, and undo walks both back.
    // #5284 review: the whole draft is validated BEFORE anything queues -
    // the pose through its own `SetStock` construction (in `drafted`),
    // the fit through `fit_command_turned` against the DRAFTED turn, the
    // turn the pose lands before the fit runs. A refused draft queues
    // nothing: no fit on an old pose, no stock change left behind.
    let Some((shape, pos, rot)) = drafted(state) else { return };
    let (radio, margin, sides, per) = {
        let s = &state.stock_ui;
        (s.shape, s.fit_margin, s.fit_sides, per_side(state))
    };
    // From-model stock cannot be fitted (the dispatch refuses it by
    // name; the fit group hides for it, the guard keeps the page's
    // check equal to the dispatch's).
    let kind = if radio == 2 {
        state.refuse(
            ErrorScope::Setup,
            String::from("from-model stock follows its source: choose Box or Cylinder to fit"),
        );
        return;
    } else if per {
        StockFitKind::Sides(sides)
    } else if radio == 1 {
        StockFitKind::Cylinder(margin)
    } else {
        StockFitKind::Box(margin)
    };
    if let Err(why) = stock_fit::fit_command_turned(&state.world, kind, rot) {
        state.refuse(ErrorScope::Setup, why);
        return;
    }
    state.stock_ui.close_ask = false;
    state.pending.push_back(CommandKind::SetStockPose { shape, pos, rot });
    state.pending.push_back(if per {
        CommandKind::StockFitSides { sides }
    } else {
        CommandKind::StockFit { margin, shape: radio }
    });
}
