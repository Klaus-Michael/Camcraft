//! #2397: the tool shape editor's Profile section (#93) - a milling tool's
//! holder as a spun (revolved) half-outline - Parametric (the cylinder its
//! numbers state) or Custom (a table of points with optional arcs), the
//! live refusal by name, and Apply profile, which queues the one command.
//! #3930: the holder library left this window: the tool library window's
//! assembly group picks the holder (`tool_holder_picker`). #2007: the tool has one
//! preview - the to-scale one beside the fields (`tool_preview`), which
//! draws the draft of this tab through `tool_preview_inputs`. The shape
//! window draws the flat side view itself (`profile_view`). #93 slice 2:
//! Draw cutter switches the tab to the tool's own cutter, neck and shank
//! (`tool_cutter_page`). Turning tools are not spun profiles: for them
//! the editor stays the Body section alone (owner, #93).
//! Provenance: our own pane over `app::tool_body_view` and
//! `app::spun`. No vendor material consulted.

use egui::{Align2, Color32, FontId, Pos2, Sense, Shape, Stroke, Ui, Vec2};

use camcraft_app::spun::SpunProfile;
use camcraft_app::tools::Tool;
use camcraft_app::units::{self, Unit};

use crate::state::{ErrorScope, State, ToolColumn, is_spun_kind};

/// The side view's smallest size, logical px; #7413: it widens with its
/// column, to twice that, and keeps its height, so the line under it
/// stays in view in a window that only grew wider.
const VIEW: Vec2 = Vec2::new(260.0, 230.0);
/// #7413: the width of the controls column of the Profile tab.
const CONTROLS_W: f32 = 240.0;
/// #7413: the narrowest the points column may be beside the controls:
/// below it, the points and the side view go under the controls.
const POINTS_MIN_W: f32 = 380.0;
/// #7413: the tool shape window opens wide enough for the controls beside
/// the whole points table, and the user can make it as small as one
/// column of the side view's width.
pub(super) const WINDOW: super::kit_window::Sizes =
    super::kit_window::Sizes { default: Vec2::new(760.0, 700.0), min: Vec2::new(360.0, 320.0) };
fn note_ink() -> Color32 {
    crate::egui_app::theme::current().tool_note
}
fn holder_ink() -> Color32 {
    crate::egui_app::theme::current().tool_holder
}
pub(super) fn bad_ink() -> Color32 {
    crate::egui_app::theme::current().bad_ink
}
/// #5960: the points rows on the kit `Grid`, shared with the cutter.
#[path = "tool_points_grid.rs"]
pub(super) mod points;

/// #2397: the tool shape editor's body - the Body / Profile tabs for a
/// milling tool, the Body section alone for a turning tool. #3930: the
/// holder pick is the tool library window's (its assembly group).
pub(super) fn editor(ui: &mut Ui, state: &mut State, exists: bool, u: Unit) {
    let milling = is_spun_kind(state.tool_ui.tool_kind());
    if milling {
        state.sync_tool_profile_ui();
        // #2007: the tab row wraps in a narrow pane.
        ui.horizontal_wrapped(|ui| {
            let c = state.tool_profile_ui.column;
            if ui.selectable_label(c == ToolColumn::Body, "Body").on_hover_text("import a holder or assembly mesh").clicked() {
                state.tool_profile_ui.column = ToolColumn::Body;
            }
            if ui
                .selectable_label(c == ToolColumn::Profile, "Profile")
                .on_hover_text("draw the holder as a revolved outline")
                .clicked()
            {
                state.tool_profile_ui.column = ToolColumn::Profile;
            }
            // #93 slice 2: which outline the Profile tab draws - on the
            // tab row, so the holder view keeps its height.
            if state.tool_profile_ui.column == ToolColumn::Profile {
                ui.separator();
                let cutter = state.tool_cutter_ui.shown;
                if ui.selectable_label(!cutter, "Draw holder").on_hover_text("the holder as a revolved outline").clicked() {
                    state.tool_cutter_ui.shown = false;
                }
                if ui
                    .selectable_label(cutter, "Draw cutter")
                    .on_hover_text("the tool's own cutter, neck and shank as a revolved outline")
                    .clicked()
                {
                    state.tool_cutter_ui.shown = true;
                }
            }
        });
        ui.separator();
    }
    if milling && state.tool_profile_ui.column == ToolColumn::Profile {
        profile_section(ui, state, exists, u);
        // #7414: where the tool's own numbers are edited, when the
        // controls column did not say it (a narrow window).
        super::tool_summary::numbers_note_after(ui, state, exists);
    } else {
        super::tool_body_page::body_section(ui, state, exists, u);
    }
}

fn profile_section(ui: &mut Ui, state: &mut State, exists: bool, u: Unit) {
    if state.tool_cutter_ui.shown {
        super::tool_cutter_page::cutter_section(ui, state, exists, u);
        return;
    }
    if !exists {
        ui.strong("Holder profile");
        ui.label("Add the tool first, then draw its holder.");
        return;
    }
    state.sync_tool_profile_ui();
    // #2397: the outline controls, then the points and the to-scale side view.
    columns(ui, state, u, profile_controls, profile_view);
}

/// #2397, #7413: the controls on the left and the points and side view
/// on the right when the window has the room for both; in a narrow window
/// the points and the view go under the controls. The right column takes
/// the width that is left, so the table and the view grow with the window.
pub(super) fn columns(ui: &mut Ui, state: &mut State, u: Unit, left: fn(&mut Ui, &mut State, Unit), right: fn(&mut Ui, &mut State, Unit)) {
    let gap = ui.spacing().item_spacing.x * 2.0 + 1.0;
    if ui.available_width() >= CONTROLS_W + gap + POINTS_MIN_W {
        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(Vec2::new(CONTROLS_W, 0.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                ui.set_width(CONTROLS_W);
                left(ui, state, u);
            });
            ui.separator();
            ui.vertical(|ui| right(ui, state, u));
        });
    } else {
        left(ui, state, u);
        ui.separator();
        right(ui, state, u);
    }
}

/// The outline's controls: what landed, Parametric / Custom, Apply
/// profile, and the DXF / STEP doors.
fn profile_controls(ui: &mut Ui, state: &mut State, u: Unit) {
    ui.strong("Holder profile");
    let landed = state.editor_tool_body();
    // #2007: plain words - which holder the tool uses now.
    ui.label(match &landed {
        // #2016: a library holder is the entry, not a copy of it.
        Some(b) if b.library.is_some() => format!(
            "In use: library holder {}. Edit a point to make it a drawn outline.",
            b.library.as_ref().map_or("", |r| r.entry.as_str())
        ),
        Some(b) if b.spun.is_some() => "In use: a drawn holder outline".to_owned(),
        Some(b) => format!("In use: the imported holder {}. Apply profile replaces it.", b.source),
        None => "In use: the holder cylinder from the dimensions".to_owned(),
    });
    let custom = state.tool_profile_ui.custom;
    ui.horizontal(|ui| {
        if ui
            .selectable_label(!custom, "Parametric")
            .on_hover_text("the holder is a cylinder with the holder diameter and length, redrawn as they change")
            .clicked()
        {
            state.set_profile_custom(false);
        }
        if ui.selectable_label(custom, "Custom").on_hover_text("edit the outline point by point; changed dimensions leave it alone").clicked() {
            state.set_profile_custom(true);
        }
    });
    // #2007/#2397: the points table, the side view and the live refusal
    // moved into `profile_view`, drawn in the shape window.
    let state_custom = state.tool_profile_ui.custom;
    let can = state_custom || landed.is_some();
    if ui
        .add_enabled(can, egui::Button::new("Apply profile"))
        .on_hover_text(if state_custom {
            "use the drawn holder for this tool (one undo step)"
        } else {
            "remove the holder in use: the holder cylinder from the dimensions is checked again (one undo step)"
        })
        .clicked()
    {
        // #5960: a value still being typed lands as Enter would; text
        // that is no length refuses the apply by the cell's name.
        let settled = if state_custom { points::settle(ui.ctx(), points::PROFILE, &mut state.tool_profile_ui.points, u) } else { Ok(()) };
        match settled {
            Ok(()) => state.queue_apply_tool_profile(),
            Err(why) => state.refuse(ErrorScope::Tool, format!("profile not changed: {why}")),
        }
    }
    ui.small("The holder is a turned shape: you edit one half of its outline. Parts that are not round are covered by a larger safe shape, never cut away.");
    let has_export = !state.tool_profile_ui.points.is_empty() || landed.is_some();
    // #2007: the three file buttons wrap in a narrow column.
    let (imp_dxf, exp_dxf, imp_step) = ui
        .horizontal_wrapped(|ui| {
            let imp_dxf = crate::browser_files::button(
                ui,
                state.in_browser(crate::browser_files::NEEDS_PICKER),
                "Import DXF…",
                "read an ASCII DXF with a CENTRELINE layer and one open half-profile into Custom. The centreline must be parallel to Y. DXF +Y is tool +Z; z = 0 is the lower end of the centreline, independent of draw direction",
            );
            let exp_dxf = if has_export {
                crate::browser_files::button(
                    ui,
                    state.in_browser(crate::browser_files::NO_EXPORT),
                    "Export DXF…",
                    "write the half-profile or holder body as ASCII DXF (mm, layers CENTRELINE and PROFILE)",
                )
            } else {
                ui.add_enabled(false, egui::Button::new("Export DXF…")).clicked()
            };
            let imp_step = crate::browser_files::button(
                ui,
                state.in_browser(crate::browser_files::NEEDS_PICKER),
                "Import STEP…",
                "convert an ISO 13399 aligned STEP holder into a conservative editable half-profile",
            );
            (imp_dxf, exp_dxf, imp_step)
        })
        .inner;
    if imp_dxf {
        state.import_profile_dxf_dialog();
    }
    if exp_dxf {
        state.export_profile_dxf_dialog();
    }
    if imp_step {
        state.import_step_profile_dialog();
    }
    // #7414: where the tool's own numbers are edited.
    super::tool_summary::numbers_note_in_column(ui, state);
}

/// The points table, the holder line or the live refusal, and the flat
/// side view.
fn profile_view(ui: &mut Ui, state: &mut State, u: Unit) {
    points_table(ui, state, u);
    let tool = state.tool_ui.to_tool();
    let points = state.tool_profile_ui.points.clone();
    // #2685: the same memoised check the preview reads - one per changed draft.
    let check = if points.is_empty() { Err("No holder: the tool has none.".to_owned()) } else { super::tool_preview_inputs::holder_check(&tool, &points) };
    let cutter = camcraft_app::tool_cutter::shown(&tool, state.editor_tool_cutter().as_ref()).map(|c| c.outline()).unwrap_or_default();
    let holder: Vec<(f64, f64)> = check.as_ref().map_or_else(|_| points.iter().map(|p| (p.z, p.r)).collect(), SpunProfile::outline);
    // #7413: the holder line, or the refusal, stands under the table and
    // over the side view: it stays in view on a short screen.
    match &check {
        Ok(s) => {
            state.retire_profile_refusal();
            let top = s.points().last().map_or(0.0, |p| p.z);
            let foot = s.points().first().map_or(0.0, |p| p.z);
            let wide = s.max_radius();
            let mm = u.suffix();
            ui.label(format!(
                "holder Ø {} × {} {mm}, from {} to {} {mm} above the tip",
                units::len(2.0 * wide, u, 1),
                units::len(top - foot, u, 1),
                units::len(foot, u, 1),
                units::len(top, u, 1),
            ));
        }
        Err(e) => {
            ui.colored_label(bad_ink(), e);
        }
    }
    side_view(ui, &tool, (&cutter, true), (&holder, check.is_ok()), u);
}

/// The points, tip-up: z, r, arc radius (0 = line), insert after,
/// remove (#5960: kit grid rows). Read-only in Parametric.
fn points_table(ui: &mut Ui, state: &mut State, u: Unit) {
    let custom = state.tool_profile_ui.custom;
    let ink = super::colorvision::text_inks(ui, &state.session_prefs).error;
    let (insert, remove) = points::show(ui, points::PROFILE, &mut state.tool_profile_ui.points, u, custom, ink);
    if let Some(i) = insert {
        state.insert_profile_point(i);
    }
    if let Some(i) = remove {
        state.remove_profile_point(i);
    }
}

/// A compact unit-lens length cell (the `fields::num` law, narrower).
/// Inside an open property row the row's label names it (#1119).
pub(super) fn len_cell(ui: &mut Ui, u: Unit, v: &mut f64) -> egui::Response {
    use super::fields::numeric::{Field, UNBOUNDED, add};
    let size = Some(egui::vec2(54.0, ui.spacing().interact_size.y));
    // #5038: the seam's commit policy - focus without typing writes nothing.
    let r = if u == Unit::Millimeters {
        add(ui, v, UNBOUNDED, Field { size, ..Field::new(0.1) })
    } else {
        let mut d = units::to_display(*v, u);
        let r = add(ui, &mut d, UNBOUNDED, Field { size, ..Field::new(0.1 / 25.4) });
        if r.changed() {
            *v = units::from_display(d, u);
        }
        r
    };
    super::layout::name_by_row(ui, r)
}

/// The flat side view: the cutter, neck and shank outline and the
/// holder outline, each with whether it validates (filled when it
/// does, a red outline when not), to scale, tip at the bottom, with
/// the key dimensions. #2397: the shape window's own view - #2007's
/// one to-scale preview stands in the property panel.
pub(super) fn side_view(ui: &mut Ui, tool: &Tool, cutter: (&[(f64, f64)], bool), holder: (&[(f64, f64)], bool), u: Unit) {
    const PAD: f32 = 16.0;
    // #7413: the view fills its column's width.
    let w = ui.available_width().clamp(VIEW.x, 2.0 * VIEW.x);
    let (resp, painter) = ui.allocate_painter(Vec2::new(w, VIEW.y), Sense::hover());
    let rect = resp.rect;
    let pal = crate::egui_app::theme::current();
    painter.rect_filled(rect, 4.0, pal.tool_ground);
    let ((cutter, cutter_ok), (holder, ok)) = (cutter, holder);
    let all = || cutter.iter().chain(holder.iter()).filter(|q| q.0.is_finite() && q.1.is_finite());
    let r_max = all().fold(0.0f64, |a, q| a.max(q.1));
    let z_max = all().fold(0.0f64, |a, q| a.max(q.0));
    if r_max <= 0.0 || z_max <= 0.0 {
        painter.text(rect.center(), Align2::CENTER_CENTER, "enter dimensions", FontId::proportional(11.0), note_ink());
        return;
    }
    // The tool sits left of centre; the right margin holds the labels.
    let axis_x = rect.min.x + rect.width() * 0.38;
    let base_y = rect.max.y - PAD;
    let scale = ((rect.width() * 0.34) / r_max as f32).min((rect.height() - 2.0 * PAD) / z_max as f32).max(f32::EPSILON);
    let at = |z: f64, r: f64| Pos2::new(axis_x + r as f32 * scale, base_y - z as f32 * scale);
    painter.line_segment([Pos2::new(axis_x, rect.min.y + 4.0), Pos2::new(axis_x, rect.max.y - 4.0)], Stroke::new(1.0, pal.tool_axis));
    let zc = tool.flute_len.max(0.0);
    let slices = |o: &[(f64, f64)], fill: &dyn Fn(f64) -> Color32| {
        for w in o.windows(2) {
            let ((z0, r0), (z1, r1)) = (w[0], w[1]);
            if z1 > z0 && [z0, z1, r0, r1].iter().all(|v| v.is_finite()) {
                painter.add(Shape::convex_polygon(vec![at(z0, -r0), at(z0, r0), at(z1, r1), at(z1, -r1)], fill((z0 + z1) * 0.5), Stroke::NONE));
            }
        }
    };
    if cutter_ok {
        slices(cutter, &|zm| if zm < zc { pal.tool_flute } else { pal.tool_shank });
    }
    if ok {
        slices(holder, &|_| crate::egui_app::theme::with_alpha(pal.tool_holder, 90));
    }
    let outline = |o: &[(f64, f64)], ink: Color32| {
        let mut pts: Vec<Pos2> = o.iter().map(|&(z, r)| at(z, r)).collect();
        pts.extend(o.iter().filter(|q| q.1 > 0.0).rev().map(|&(z, r)| at(z, -r)));
        if pts.len() >= 2 {
            painter.add(Shape::closed_line(pts, Stroke::new(1.0, ink)));
        }
    };
    outline(cutter, if cutter_ok { pal.tool_edge } else { pal.bad_ink });
    outline(holder, if ok { holder_ink() } else { bad_ink() });
    // Heights: flute top, the holder's foot (stickout) and top (gauge).
    let small = FontId::proportional(10.0);
    let tick = |z: f64, what: &str| {
        if z.is_finite() && z > 0.0 {
            let y = base_y - z as f32 * scale;
            painter.line_segment([Pos2::new(axis_x + 4.0, y), Pos2::new(rect.max.x - 4.0, y)], Stroke::new(0.5, pal.tool_grid));
            painter.text(Pos2::new(rect.max.x - 4.0, y - 1.0), Align2::RIGHT_BOTTOM, format!("{what} {}", units::len(z, u, 1)), small.clone(), note_ink());
        }
    };
    tick(zc, "flutes");
    if let (Some(foot), Some(top)) = (holder.first().map(|q| q.0), holder.last().map(|q| q.0)) {
        tick(foot, "stickout");
        tick(top, "gauge");
    } else {
        tick(zc + tool.shank_len.max(0.0), "shank");
    }
    painter.text(Pos2::new(axis_x, rect.max.y - 2.0), Align2::CENTER_BOTTOM, format!("Ø {}", units::len(tool.diameter, u, 2)), small.clone(), note_ink());
    painter.text(
        rect.min + Vec2::new(6.0, 4.0),
        Align2::LEFT_TOP,
        format!("shank Ø {} {}", units::len(tool.shank_d, u, 2), u.suffix()),
        small,
        note_ink(),
    );
}

