//! The viewport interaction law (M1.4.2 M-e), moved verbatim out of the
//! then-live `app.rs` so BOTH shells of the migration drove one copy -
//! imgui's raw-winit pipeline and the egui shell's pointer events both
//! ended in these free functions. The imgui half retired at M-g; the law
//! it carried is what lives here - not a mirror.
//!
//! The law, in one breath: a press starts a gesture only while the
//! viewport is the topmost hovered window and the cursor is inside the
//! image rect; motion with Middle orbits, with Right pans, and past
//! [`CLICK_TRAVEL_PX`] travel from a held Left promotes to an orbit; a
//! Left release under that threshold picks - anchor markers first in pick
//! mode, else the routing of [`GeoPick`]; idle motion refreshes the hover
//! highlight; the wheel dollies toward the cursor. Direct two-finger touch
//! is owned by `egui_app::viewport_touch`, which suppresses this
//! one-pointer path while the gesture is live. Everything persistent rides
//! `State::pending` as a command - picking queues, it never writes
//! (AGENTS.md).
//!
//! The 3D overlay (`overlay_parts` and its producers) and the screen
//! space chips belong here for the same reason: they read the camera and
//! the drafts every frame, and the two shells must show one truth.
//! Provenance: our own code, from our own imgui app (M1-era, specced from
//! public CAM conventions; see app.rs's history and ROADMAP).

use camcraft_app::geometry::feature;
use camcraft_app::geometry::{Aabb, Point3, transform_point};
use camcraft_app::operation::{FeatureSel, GeoSel};
use camcraft_app::{model, operation, pick};
use winit::keyboard::ModifiersState;

use crate::state::{CommandKind, GeoPick, HoverHit, State};
use crate::egui_app::ground_ink::{Overlay, light_ground, overlay};

/// Keyboard modifiers as the pick law reads them - the winit state or the
/// egui `Modifiers`, converted at the shell's edge so the law itself names
/// no windowing library. `command` is the platform command modifier
/// (Cmd on macOS, Ctrl elsewhere - the key the shortcuts use, #1238): it
/// adds to a feature pick or toggles one in Edge mode. Shift adds (and
/// closes a loop in Edge mode); Alt in Edge mode takes the one segment
/// under the cursor. Control on macOS is the secondary click, so it is not
/// the add key there.
#[derive(Clone, Copy, Default, Debug)]
pub struct Mods {
    pub command: bool,
    pub shift: bool,
    pub alt: bool,
    /// The click is the second of a double-click: a face pick takes the
    /// tangent faces (the whole smooth band), not the one face (#5890).
    pub double: bool,
}

impl From<ModifiersState> for Mods {
    fn from(m: ModifiersState) -> Self {
        let command = if cfg!(target_os = "macos") { m.super_key() } else { m.control_key() };
        Mods { command, shift: m.shift_key(), alt: m.alt_key(), double: false }
    }
}

impl From<egui::Modifiers> for Mods {
    fn from(m: egui::Modifiers) -> Self {
        Mods { command: m.command, shift: m.shift, alt: m.alt, double: false }
    }
}

/// A press-and-release under this (logical px) is a click; past it the
/// gesture was an orbit drag that the release must end, not a pick. The
/// number imgui's winit pipeline used since the drag law was written - the
/// egui arm restates the same threshold (egui's own `max_click_dist` is
/// not the law; the shells' must agree).
pub(crate) const CLICK_TRAVEL_PX: f32 = 4.0;

// ------------------------------------------------------------ gestures

/// Is the point inside the published viewport image rect? Clicks start
/// only inside; a drag begun inside continues past the edges (the caller
/// keeps the gesture, not the hit test).
pub(crate) fn inside_viewport(state: &State, p: [f32; 2]) -> bool {
    let ([x0, y0], [x1, y1]) = state.viewport_rect;
    x1 > x0 && y1 > y0 && p[0] >= x0 && p[0] <= x1 && p[1] >= y0 && p[1] <= y1
}

/// Camera ray through a logical-px viewport point; None outside a
/// laid-out image or behind the camera. Shared by picking and hover.
pub(crate) fn ray_at(state: &State, p: [f32; 2]) -> Option<([f64; 3], [f64; 3])> {
    let ([x0, y0], [x1, y1]) = state.viewport_rect;
    let (w, h) = (x1 - x0, y1 - y0);
    if w <= 1.0 || h <= 1.0 {
        return None;
    }
    let ndc = [
        (p[0] - x0) / w * 2.0 - 1.0,
        1.0 - (p[1] - y0) / h * 2.0,
    ];
    state.cam.ray_through(ndc, f64::from(w / h))
}

/// #1514: is the open operation's selection locked? Picking is a mode: a
/// viewport click edits an operation's geometry only while its Geometry
/// tab shows (`op_tab == 0`) or a pick collector collects (a boundary
/// entry, a Start/Exit pick, the setup-page drafts: each is its own mode
/// and owns the click, `pick_collectors`, #5866). On any other tab the
/// click does nothing: the picked geometry stays, and that tab draws no
/// picking line (#7628). Ephemeral view state derived each time from the tab and
/// the drafts; never a command (selection changes stay undoable commands).
pub fn op_pick_locked(state: &State) -> bool {
    use crate::pick_collectors::{Gesture, owner_accepts};
    !state.op_ui.name.is_empty()
        && !state.section_shown(0)
        && owner_accepts(state, Gesture::Click) != Some(true)
}

/// A click inside the viewport, routed by the pick mode: models,
/// feature faces, or edge chains.
pub(crate) fn pick_at(state: &mut State, p: [f32; 2], mods: Mods) {
    // The WCS page's picks win over entity picking while armed: anchor
    // markers (a click beside one still picks normally) and the #739
    // circle-centre edge pick.
    if crate::wcs_circle_pick::take_click(state, p) {
        return;
    }
    // #1514: off the Geometry tab the click is swallowed whole - no
    // geometry change, and no model select that would swap the dialog.
    if op_pick_locked(state) {
        *state.status = String::from("picking is off - open the Geometry tab to change the selection");
        return;
    }
    // #692: every feature click resolves through the one pick rule.
    if feature_routed(state) {
        crate::feature_click::click(state, p, mods);
    } else {
        pick_model(state, p);
    }
}

/// Does a viewport click (and the hover) go through the feature pick
/// rule rather than the whole-model pick? In a Face, Edge or Vertex mode,
/// and (#1562) while the Setups page's WCS role draft collects: that row
/// keeps the toolbar's mode on purpose, so in the default Model mode its
/// clicks must still reach `feature_click`, or the draft never receives a
/// pick. Disarmed or paused, the mode's own click behaviour is back.
/// #3335 / #6098: an armed Boundary row ("Do not touch" included) or Pick
/// holes is the same: it takes faces and edges whatever the toolbar's mode
/// (`feature_click::ask`), so with "Click selects" on Models its clicks
/// must reach the row or the hole list, not select the whole model.
pub(crate) fn feature_routed(state: &State) -> bool {
    state.geo_pick != GeoPick::Model
        || state.boundary_pick.is_some()
        || crate::wcs_pick::collecting(state)
        || crate::start_exit_pick::collecting(state)
        || crate::op_picks::collecting(state)
        || state.text_pick_collecting()
}

/// Raycast at a logical-px point inside the viewport; queues Select
/// (None on a miss, which clears selection - standard CAM behavior).
fn pick_model(state: &mut State, p: [f32; 2]) {
    let Some((origin, dir)) = ray_at(state, p) else {
        return;
    };
    // A browser-eye hidden model is display-off, not gone: it still
    // feeds stock and paths, but it is transparent to the ray here -
    // a click selects what the user can SEE, and geometry behind a
    // hidden model is honestly pickable (filtered `first_hit_f`). A
    // stock hit is read against the machined mesh when one is drawn
    // (M13.1 owed): the click lands on what the viewer shows.
    let hit = pick::first_hit_f(&state.world, origin, dir, |name| {
        state.hidden_in_view(name)
    });
    let (hit, facet) = crate::machined::filter_hit_facet(state, origin, dir, hit);
    state.hover_mesh = facet;
    // The click also tells us the exact facet under the pointer;
    // keeping it alive so the highlight matches the selection.
    state.hover = hit
        .as_ref()
        .map(|(name, facet, _)| HoverHit {
            entity: name.clone(),
            facet: *facet,
            feature: None,
        });
    let hit = hit.map(|(name, _, _)| name);
    state.remember_selection_for_undo(hit.as_deref());
    // Status is the feedback channel: a pick always says what it did.
    *state.status = match &hit {
        Some(name) => format!("selected {name}"),
        None => String::from("no model under the cursor"),
    };
    state.pending.push_back(CommandKind::Select(hit));
}

/// A Face/Edge pick while the Boundary group collects (M11.5 UX): Ctrl or
/// Shift toggles the pick in or out of the target entry, a double-click on
/// an edge adds it and closes the entry around its face loop (#7559, as in
/// SolidCraft), a plain click replaces the entry's picks with this one
/// (`boundary_draft::take_pick`). A draft write, never a command until Apply.
pub fn queue_boundary_pick(state: &mut State, pick: GeoSel, mods: Mods) {
    let Some(target) = state.boundary_pick else {
        queue_feature_pick(state, pick, mods.command || mods.shift);
        return;
    };
    if state.op_ui.name.is_empty() {
        *state.status = String::from("open an operation first - geometry picks fill the open one");
        return;
    }
    // #7559: a double-click on an edge closes the entry around its face loop.
    // On a face it keeps the tangent band of #5890, so Ctrl still toggles it.
    let close = mods.double && matches!(pick.feature, FeatureSel::Chain(_));
    let m = crate::boundary_draft::PickMods { toggle: (mods.command || mods.shift) && !close, close };
    crate::boundary_draft::take_pick(state, target, pick, m);
}

/// Refresh the hover highlight from the cursor: a filtered raycast (the
/// one pick rule in the feature modes, #692), only while the pointer is
/// over the live viewport image with no button held and no menu or popup
/// on top of it. Anywhere else the highlight clears - it must never
/// linger where the cursor isn't. In a feature mode the hover carries
/// the feature it resolves to, so the highlight draws the same face,
/// chain or point the click would pick; the rule is shared, so they
/// cannot disagree. Ephemeral view state; never a command
/// (AGENTS.md). `held` stands in for the shell's own left-press book-
/// keeping (the app keeps `left_press` OUTSIDE State, across frames).
pub(crate) fn update_hover(state: &mut State, p: [f32; 2], held: bool) {
    state.hover_mesh = None; // re-earned below by a mesh hit, or gone
    // #1514: a locked selection takes no clicks, so nothing lights as pickable.
    let idle_over_viewport = state.drag.is_none()
        && !held
        && state.viewport_hot
        && inside_viewport(state, p)
        && !op_pick_locked(state);
    if !idle_over_viewport {
        state.hover = None;
        return;
    }
    // #692: a feature mode hovers exactly what its click would take - the
    // one pick rule, the armed tool's kinds.
    if feature_routed(state) || state.wcs_ui.pick_circle {
        crate::feature_click::hover(state, p);
        return;
    }
    let Some((origin, dir)) = ray_at(state, p) else {
        state.hover = None;
        return;
    };
    let hit = pick::first_hit_f(&state.world, origin, dir, |name| {
        state.hidden_in_view(name)
    });
    // The machined mesh, when drawn, is what a stock hover reports
    // (M13.1 owed) - never the uncut box the ray crossed. Model mode keeps
    // hover free of features: the triangle highlight is its answer.
    let (hit, facet) = crate::machined::filter_hit_facet(state, origin, dir, hit);
    state.hover_mesh = facet;
    state.hover = hit.map(|(entity, facet, _)| HoverHit { entity, facet, feature: None });
}

/// Fold one feature pick into the open operation's geometry list and
/// queue it: plain click replaces, Ctrl/Shift adds, a repeat of what is
/// already selected is refused as a no-op (the command would dedupe it
/// anyway - saying so is the honest feedback). The entity name rides along
/// in the pick, so selecting the stock's top face needs no tree selection.
/// A pure State write: it queues, the command validates, undo is the
/// history's job. The Geometry section's chip buttons queue the same
/// commands from the other end - viewport and chips are two entrances to
/// one list, pinned together in `tests/operations.rs`.
pub fn queue_feature_pick(state: &mut State, pick: GeoSel, append: bool) {
    queue_feature_pick_as(state, pick, append, false);
}

/// [`queue_feature_pick`], and with `replace` (the second click of a
/// double-click, #5890) one that folds into the pick step before it. A
/// pick that overlaps what the list holds (a face of a picked tangent
/// band, or the band over faces already picked) never doubles a face.
pub fn queue_feature_pick_as(state: &mut State, pick: GeoSel, append: bool, replace: bool) {
    // A fresh pick forgets the step of the last one; it is set again only
    // when this pick makes a step, so a double-click whose first click made
    // none (already selected, refused) folds into nothing (#5890).
    if !replace {
        state.last_pick_entry = None;
    }
    let name = state.op_ui.name.clone();
    if name.is_empty() {
        *state.status = String::from("open an operation first - geometry picks fill the open one");
        return;
    }
    // The Boundary group is collecting (M11.5): the pick fills its draft.
    if let Some(target) = state.boundary_pick {
        let mods = crate::boundary_draft::PickMods { toggle: append, close: false };
        crate::boundary_draft::take_pick(state, target, pick, mods);
        return;
    }
    let base: Vec<GeoSel> = if append {
        model::find_by_name(&state.world, &name)
            .and_then(|e| model::operation_of(&state.world, &e))
            .map_or(Vec::new(), |op| match op.src {
                operation::SrcRef::Selection(items) => items,
                _ => Vec::new(),
            })
    } else {
        Vec::new()
    };
    let what = camcraft_app::pick::geo_label(&state.world, &pick);
    if base.iter().any(|g| g.entity == pick.entity && g.feature == pick.feature) {
        *state.status = format!("{what} is already selected");
        return;
    }
    let items = match crate::pick_overlap::fold(&state.world, base, &pick) {
        Ok(items) => items,
        Err(why) => {
            *state.status = format!("{what} {why}");
            return;
        }
    };
    *state.status = format!("{what} added to {name}");
    let kind = if replace {
        CommandKind::ReplaceOperationGeometry { name, items }
    } else {
        CommandKind::SetOperationGeometry { name, items }
    };
    state.pending.push_back(kind);
}

// ------------------------------------------------- gizmos and anchors

/// Compass names for the 3x3 XY anchor grid, row-major north-to-south,
/// west-to-east (viewed from +Z: X east, Y north). Point `k` has XY
/// indices `[k % 3, 2 - k / 3]` in the box's lo/center/hi axes.
const COMPASS: [&str; 9] = ["NW", "N", "NE", "W", "C", "E", "SW", "S", "SE"];

/// Which box the anchor points live on, per the pane's explicit choice
/// (feedback: "a dropdown under WCS that states if the origin is on stock
/// or on model"), falling back honestly to the other when the chosen one
/// doesn't exist. Returns the box and which one it is, for the pane note.
///
/// #326: the model bounds are read in the ACTIVE setup's frame - the
/// setup whose offsets the pane places (`SetWcs` lands in the active
/// setup) and the frame the viewport draws the part in. An aligned
/// (flipped or turned) part's corners are its corners on the table, so
/// G54 lands on the corner the operator touches off. The stock is that
/// setup's own (setup furniture, already placed in its frame).
pub(crate) fn anchor_reference(state: &State) -> Option<(Aabb, &'static str)> {
    let active = camcraft_app::setup::active(&state.world);
    let solid = || {
        // #1538: the parts only - a vise's corner is never G54's.
        camcraft_app::stock_fit::part_bounds(&state.world, active.as_deref()).map(|b| (b, "model bounds"))
    };
    // #8438: a carried stock is the material that is left. When the sim
    // cannot say, the page shows no corner rather than the raw block.
    let stock = crate::stock_corner_cache::read(state, active.as_deref());
    if state.wcs_ui.anchor_source == 1 {
        let fallback = match stock {
            camcraft_app::stock_corner::Read::Box(b) => Some((b, "stock box")),
            _ => None,
        };
        return solid().or(fallback);
    }
    match stock {
        camcraft_app::stock_corner::Read::Box(b) => Some((b, "stock box")),
        camcraft_app::stock_corner::Read::NoStock => solid(),
        camcraft_app::stock_corner::Read::Unknown(_) => None,
    }
}

/// The nine anchor points of the current Z level, in grid order, with their
/// compass names. The pane buttons and the viewport markers both come from
/// here, so what you click and what you see are the same points by
/// construction.
pub(crate) fn anchor_points(state: &State) -> Vec<([f64; 3], &'static str)> {
    let Some((b, _)) = anchor_reference(state) else {
        return Vec::new();
    };
    let z = state.wcs_ui.anchor_z.min(2);
    (0..9)
        .map(|k| (model::anchor_point(&b, [k % 3, 2 - k / 3, z]), COMPASS[k]))
        .collect()
}

/// Nearest on-screen anchor marker to a logical-px click, within `radius`
/// px. Markers are overlay lines with no pickable geometry and no depth
/// pass, so selection is screen-space nearest-within-threshold; points
/// behind the camera never win.
pub(crate) fn anchor_hit(state: &State, p: [f32; 2], radius: f32) -> Option<(usize, [f64; 3])> {
    let ([x0, y0], [x1, y1]) = state.viewport_rect;
    let (w, h) = (x1 - x0, y1 - y0);
    if w <= 1.0 || h <= 1.0 {
        return None;
    }
    let mvp = state.cam.mvp(f64::from(w) / f64::from(h));
    let pts = anchor_points(state);
    let mut best: Option<(f32, usize)> = None;
    for (k, (pt, _)) in pts.iter().enumerate() {
        let Some(uv) = project_uv(&mvp, *pt) else {
            continue;
        };
        let dx = x0 + uv[0] * w - p[0];
        let dy = y0 + uv[1] * h - p[1];
        let d2 = dx * dx + dy * dy;
        if d2 <= radius * radius && best.is_none_or(|(bd, _)| d2 < bd) {
            best = Some((d2, k));
        }
    }
    best.map(|(_, k)| (k, pts[k].0))
}

/// Clip-projection of a world point through the column-major `mvp` to
/// viewport uv (x right, y down from the top edge); None behind the camera
/// or at degenerate `w`. Shared by the gizmo labels and anchor picking.
pub(crate) fn project_uv(mvp: &[[f32; 4]; 4], p: [f64; 3]) -> Option<[f32; 2]> {
    // Column-major mvp: clip_i = sum_c mvp[c][i] * v_c.
    let v = [p[0] as f32, p[1] as f32, p[2] as f32, 1.0f32];
    let mut clip = [0.0f32; 4];
    for (i, out_i) in clip.iter_mut().enumerate() {
        *out_i = mvp[0][i] * v[0] + mvp[1][i] * v[1] + mvp[2][i] * v[2] + mvp[3][i] * v[3];
    }
    let w = clip[3];
    if !w.is_finite() || w <= 1e-6 {
        return None; // behind the camera or degenerate
    }
    let (ndc_x, ndc_y) = (clip[0] / w, clip[1] / w);
    if !ndc_x.is_finite() || !ndc_y.is_finite() {
        return None;
    }
    Some([(ndc_x + 1.0) * 0.5, (1.0 - ndc_y) * 0.5])
}

/// One origin gizmo to draw: a triad at `pos`/`rot`; the dimmed variant is
/// the neutral world origin shown while no work offset claims that corner.
pub(crate) struct Gizmo {
    pub pos: [f64; 3],
    pub rot: [f64; 4],
    /// Triad axes sit on X/Y/Z at this exact position with no rotation.
    pub world_axes: bool,
    /// #727, #7015: whose origin this is - the offset name of the post of
    /// the setup that owns it (`G54`, `preset 1`), or `World` for the
    /// dimmed neutral axes. Drawn beside the origin so whose-zero is
    /// whose reads at a glance, with no hover.
    pub name: String,
    /// #1720: the reversed axes (X, Y, Z) of this WCS; a flipped axis is
    /// drawn pointing the other way, so the triad shows what is stored.
    pub flip: [bool; 3],
}

impl Gizmo {
    /// The world axis direction `dir` of axis `i`, reversed when that
    /// axis is flipped.
    pub(crate) fn axis_dir(&self, i: usize, dir: &[f64; 3]) -> [f64; 3] {
        let s = if self.flip.get(i).copied().unwrap_or(false) { -1.0 } else { 1.0 };
        [dir[0] * s, dir[1] * s, dir[2] * s]
    }
}

/// The axis inks on a light viewport (#698): the dark set washes out on
/// paper (the blue tip sat near 2:1 on the light ground).
pub(crate) const AXES_LIGHT: [([f32; 3], [f64; 3]); 3] = [
    ([0.75, 0.12, 0.10], [1.0, 0.0, 0.0]),
    ([0.10, 0.55, 0.20], [0.0, 1.0, 0.0]),
    ([0.10, 0.35, 0.85], [0.0, 0.0, 1.0]),
];

/// The axis set the live viewport ground reads (see [`AXES_DARK`], [`AXES_LIGHT`]).
pub(crate) fn axes() -> [([f32; 3], [f64; 3]); 3] {
    if light_ground(crate::egui_app::theme::current().viewport) { AXES_LIGHT } else { AXES_DARK }
}

/// Axis colors and tip offsets shared by the line overlay and the labels.
pub(crate) const AXES_DARK: [([f32; 3], [f64; 3]); 3] = [
    ([0.90, 0.25, 0.20], [1.0, 0.0, 0.0]),
    ([0.25, 0.82, 0.35], [0.0, 1.0, 0.0]),
    // #195: the old 0.28/0.48/0.95 blue all but vanished on the dark
    // viewport ground once dimmed for the world axes.
    ([0.38, 0.64, 1.0], [0.0, 0.0, 1.0]),
];

/// How much the neutral world axes are dimmed against a work offset's
/// triad (#195: was 0.55 for the lines - too dark to read).
pub(crate) const WORLD_DIM: f32 = 0.8;

/// #727: the name the dimmed world axes carry, and the gray they wear it
/// in - neutral, because no axis color belongs to the world as a whole.
const WORLD_LABEL: &str = "World";
const WORLD_GRAY: f32 = 0.75;

/// #727: how far a gizmo's name sits below its projected origin, in uv
/// (same currency as `axis_note::NOTE_DROP_UV`) - enough to clear the
/// axis lines that meet at the origin, close enough to read as the
/// origin's own tag.
const NAME_DROP_UV: f32 = 0.02;

/// Screen-space stroke widths of a gizmo axis, px (#195): the coloured
/// line over a dark outline that keeps it readable on any ground.
pub(crate) const GIZMO_STROKE_PX: f32 = 3.0;
pub(crate) const GIZMO_OUTLINE_PX: f32 = 5.0;

const AXIS_NAMES: [&str; 3] = ["X", "Y", "Z"];

/// Triad extent for the current document (never smaller than 10 mm).
/// The bounds are `model::solid_world_aabb`'s, each body's read from the
/// frame cache (#5933: three uncached triangle walks a frame before).
pub(crate) fn gizmo_len(state: &State) -> f64 {
    let b = model::model_entities(&state.world)
        .into_iter()
        .filter_map(|(_, e)| crate::body_extent::world_bounds(state, &e))
        .fold(crate::body_extent::Bounds::empty(), crate::body_extent::Bounds::union);
    let extent = if b.any {
        (b.max[0] - b.min[0]).max(b.max[1] - b.min[1]).max(b.max[2] - b.min[2])
    } else {
        0.0
    };
    // #195: shorter - the triad marks the origin, it does not span the part.
    (extent * 0.15).max(8.0)
}

/// Reference-geometry overlay: world origin axes (dimmed) plus one colored
/// triad per defined work offset. Length scales with the model extent, with
/// a floor so an empty or tiny document still shows orientation.
///
/// Which origin gizmos to draw (feedback 6): a triad per defined work
/// offset, plus the dimmed world axes - unless some triad already sits
/// exactly on the world origin, in which case its own lines are the world
/// axes and drawing both reads as a duplicated gizmo, or the Models panel
/// has the axes hidden: two gizmos around a moved G5x read as clutter, and
/// the world axes are context furniture, not setup. The triads stay: they
/// are the work offsets themselves.
pub(crate) fn gizmos(state: &State) -> Vec<Gizmo> {
    let mut out: Vec<Gizmo> = Vec::new();
    for (name, entity) in model::named_entities(&state.world) {
        if state.hidden_offsets.contains(&name) || state.wcs_hidden_by_setup(&name) || !model::is_wcs(&state.world, &entity) {
            continue;
        }
        let Some(stored) = model::transform_of(&state.world, &entity) else {
            continue;
        };
        // #558: another setup's WCS is a point on the part in ITS setup's
        // frame; the viewport shows the active setup's, so it rides the
        // part's transform between the two. A refused transform hides
        // the triad - never drawn at a place that is not on the part.
        let loc = match camcraft_app::setup_relative::wcs_view_pose(&state.world, &name, stored) {
            Ok(mapped) => mapped.unwrap_or(stored),
            Err(_) => continue, // app logs why (setup_relative::wcs_view_pose)
        };
        out.push(Gizmo {
            pos: [loc.pos.x, loc.pos.y, loc.pos.z],
            rot: loc.rot,
            world_axes: false,
            name: crate::gizmo_label::of_wcs(&state.world, &name),
            flip: camcraft_app::setup_wcs_flip::of_entity(&state.world, &entity),
        });
    }
    let claims_origin = out.iter().any(|g| {
        let on_spot = g.pos[0].abs() < 1e-3 && g.pos[1].abs() < 1e-3 && g.pos[2].abs() < 1e-3;
        // Unit quaternion up to sign: [0,0,0,±1] is identity rotation.
        let unrotated = g.rot[0].abs() < 1e-6
            && g.rot[1].abs() < 1e-6
            && g.rot[2].abs() < 1e-6
            && (1.0 - g.rot[3].abs()).abs() < 1e-6;
        on_spot && unrotated && !g.flip.iter().any(|f| *f)
    });
    if !claims_origin && state.show_world_axes {
        out.push(Gizmo {
            pos: [0.0, 0.0, 0.0],
            rot: [0.0, 0.0, 0.0, 1.0],
            world_axes: true,
            name: WORLD_LABEL.to_string(),
            flip: [false; 3],
        });
    }
    out
}

// ------------------------------------------------- screen-space layers

/// Screen-space segments of the FEATURE under the cursor - in the viewport,
/// (the Geometry-list row hover is [`row_hover_segments`]) - as viewport-uv
/// pairs (0..1 within the image, like `overlay_labels` - each shell maps
/// them through the image rect and draws with its own draw list). A
/// draw-list producer on purpose: hovering must never rebuild the 3D
/// overlay buffer, and the projection tracks camera moves without a new
/// raycast. A face lights its boundary loops, a chain its polyline; the
/// per-segment projection drops any part behind the camera rather than
/// the whole feature, so a ring half off-screen still draws honestly.
/// Gone entities, hidden models, deleted features and stale ids draw
/// nothing - a highlight must never promise a pick the click cannot make.
#[cfg(test)]
pub(crate) fn hover_features(state: &State, aspect: f64) -> Vec<([f32; 2], [f32; 2])> {
    if !aspect.is_finite() || aspect <= 0.0 || state.hover.as_ref().and_then(|h| h.feature.as_ref()).is_none() {
        return Vec::new();
    }
    let resolved = crate::pick_highlight::resolved_hover(state);
    crate::pick_highlight::project_segments(&resolved, true, &state.cam.mvp(aspect), aspect)
}

/// Stroke width of the Geometry-list row hover (#1507), over a
/// [`ROW_HOVER_HALO_PX`] dark halo: strong enough to read on the shaded and
/// the wireframe model in both themes, and apart from the 1 px viewport hover.
pub(crate) const ROW_HOVER_PX: f32 = 3.5;
/// The dark halo under the row hover stroke.
pub(crate) const ROW_HOVER_HALO_PX: f32 = 7.0;

/// Screen-space segments of the feature a Geometry-list row (or its remove
/// button) is hovered over (`state.geo_hover_drawn`, #1507), drawn strongly by the
/// shell. Same resolution rules as [`hover_features`]: stale, hidden and
/// gone draw nothing.
#[cfg(test)]
pub(crate) fn row_hover_segments(state: &State, aspect: f64) -> Vec<([f32; 2], [f32; 2])> {
    if !aspect.is_finite() || aspect <= 0.0 || state.geo_hover_drawn.is_none() {
        return Vec::new();
    }
    let resolved = crate::pick_highlight::resolved_row_hover(state);
    crate::pick_highlight::project_segments(&resolved, true, &state.cam.mvp(aspect), aspect)
}

/// One (entity, feature) resolved to viewport-uv segments: gone entities,
/// hidden models, deleted features and stale ids draw nothing.
pub(crate) fn feature_segments(
    state: &State,
    entity: &str,
    sel: FeatureSel,
    aspect: f64,
    out: &mut Vec<([f32; 2], [f32; 2])>,
) {
    if state.hidden_in_view(entity) {
        return;
    }
    let mvp = state.cam.mvp(aspect);
    if matches!(sel, FeatureSel::SketchChain(_) | FeatureSel::SketchLayer(_)) {
        let id_loc = camcraft_app::schema::Location::default();
        for poly in crate::pick_highlight::sketch_polylines(&state.world, entity, &sel) {
            push_poly(&mvp, &id_loc, &poly.pts, poly.closed, out);
        }
        return;
    }
    let Some(found) = model::find_by_name(&state.world, entity) else {
        return;
    };
    let Some(features) = model::features_of(&state.world, &found) else {
        return;
    };
    let loc = camcraft_app::setup_align::view_pose(&state.world, &found).unwrap_or_default(); // #326
    match sel {
        FeatureSel::Face(fid) => {
            let Some(face) = features.faces.iter().find(|f| f.id == fid) else {
                return; // stale id: the model re-meshed under the hover
            };
            for l in &face.loops {
                let pts: Vec<[f64; 3]> = l
                    .verts
                    .iter()
                    .filter_map(|&vi| features.verts.get(vi as usize).copied())
                    .collect();
                push_poly(&mvp, &loc, &pts, !matches!(l.kind, feature::LoopKind::Open), out);
            }
        }
        FeatureSel::Chain(cid) => {
            let Some(chain) = camcraft_app::pick::resolve_chain_of(&state.world, &found, &features, cid) else {
                return;
            };
            let pts = feature::chain_points(&features, &chain);
            push_poly(&mvp, &loc, &pts, chain.closed, out);
        }
        FeatureSel::Patch(pid) => {
            let Some(rings) = model::patch_rings(&features, pid) else {
                return; // stale id: the model re-meshed under the hover
            };
            for r in rings.iter() {
                let pts: Vec<[f64; 3]> = r
                    .verts
                    .iter()
                    .filter_map(|&vi| features.verts.get(vi as usize).copied())
                    .collect();
                push_poly(&mvp, &loc, &pts, r.closed, out);
            }
        }
        FeatureSel::Vertex(vid) => {
            let Some(v) = feature::resolve_vertex(&features, vid).and_then(|vi| features.verts.get(vi as usize))
            else {
                return; // stale id: the model re-meshed under the hover
            };
            let w = transform_point(Point3::new(v[0], v[1], v[2]), loc.pos, loc.rot);
            crate::vertex_pick::vertex_marker(&mvp, [w.x, w.y, w.z], aspect, out);
        }
        FeatureSel::SketchChain(_) | FeatureSel::SketchLayer(_) => {}
    }
}

/// Project a local-space polyline (feature vertices, entity transform
/// applied) to viewport-uv segments, closing the ring when it is a loop.
/// A vertex behind the camera drops only the segments that touch it.
fn push_poly(
    mvp: &[[f32; 4]; 4],
    loc: &camcraft_app::schema::Location,
    pts: &[[f64; 3]],
    closed: bool,
    out: &mut Vec<([f32; 2], [f32; 2])>,
) {
    let uv = |p: &[f64; 3]| {
        let w = transform_point(Point3::new(p[0], p[1], p[2]), loc.pos, loc.rot);
        project_uv(mvp, [w.x, w.y, w.z])
    };
    let n = pts.len();
    if n < 2 {
        return;
    }
    let last = if closed { n } else { n - 1 };
    for i in 0..last {
        let (a, b) = match (uv(&pts[i]), uv(&pts[(i + 1) % n])) {
            (Some(a), Some(b)) => (a, b),
            _ => continue,
        };
        if a != b {
            out.push((a, b));
        }
    }
}

/// Screen-space labels for the gizmos just drawn (feedback 7): each axis
/// tip gets its letter, projected through the same camera math. #727:
/// each gizmo also wears its name just under its origin - the work
/// offset's entity name, or `World` for the dimmed neutral axes. Entries
/// are (uv within the viewport image, linear rgb, text); tips behind the
/// camera or at degenerate `w` are skipped.
pub(crate) fn overlay_labels(state: &State, aspect: f64) -> Vec<([f32; 2], [f32; 3], String)> {
    let len = gizmo_len(state);
    let mvp = state.cam.mvp(aspect);
    let mut out = Vec::new();
    // #375: an inverted machine axis is noted once, on the first triad
    // (the setup's own offset before the world axes) - the arrow is the
    // program frame and is never flipped.
    let mut notes = crate::axis_note::triad_notes(state);
    let shown = crate::view_frame::axes_shown(state);
    for gizmo in gizmos(state) {
        let base = Point3::new(gizmo.pos[0], gizmo.pos[1], gizmo.pos[2]);
        // #727: the gizmo's own name, at its origin - whose zero this is,
        // readable without a hover. Emitted before the letters so each
        // name leads its gizmo's labels. The theme's Z-axis blue for
        // offsets (via `axes()`, so it lifts for the light ground like
        // the triad does); neutral gray dimmed like the world axes it
        // stands for.
        // #645: names only while the user's "Show origin names" is on -
        // the letters below never depend on it, and no line does.
        if state.show_gizmo_names
            && let Some(uv) = project_uv(&mvp, gizmo.pos)
        {
            let c = if gizmo.world_axes {
                [WORLD_GRAY * WORLD_DIM; 3]
            } else {
                axes()[2].0
            };
            out.push(([uv[0], uv[1] + NAME_DROP_UV], c, gizmo.name.clone()));
        }
        for (axis, (rgb, dir)) in axes().iter().enumerate() {
            if !shown[axis] {
                continue; // #2019: no Y letter on a lathe without a Y axis
            }
            let dir = gizmo.axis_dir(axis, dir);
            let p = transform_point(
                Point3::new(
                    dir[0] * len * 1.08,
                    dir[1] * len * 1.08,
                    dir[2] * len * 1.08,
                ),
                base,
                gizmo.rot,
            );
            let Some(uv) = project_uv(&mvp, [p.x, p.y, p.z]) else {
                continue;
            };
            let c = if gizmo.world_axes {
                [rgb[0] * WORLD_DIM, rgb[1] * WORLD_DIM, rgb[2] * WORLD_DIM]
            } else {
                *rgb
            };
            out.push((uv, c, AXIS_NAMES[axis].to_string()));
            if let Some(note) = notes.get_mut(axis).and_then(Option::take) {
                out.push(([uv[0], uv[1] + crate::axis_note::NOTE_DROP_UV], c, note));
            }
        }
    }
    out.extend(crate::operator_side::label(state, &mvp)); // #2632
    out
}

/// The origin gizmos as screen-space segments (#195): (uv start, uv end,
/// linear rgb) per axis, for the shell to stroke at [`GIZMO_STROKE_PX`]
/// over the 1 px GPU lines of [`overlay_parts`] (a wgpu line has no
/// width). An axis with an end behind the camera is skipped.
pub(crate) fn gizmo_segments(state: &State, aspect: f64) -> Vec<([f32; 2], [f32; 2], [f32; 3])> {
    let len = gizmo_len(state);
    let mvp = state.cam.mvp(aspect);
    let shown = crate::view_frame::axes_shown(state);
    let mut out = Vec::new();
    for gizmo in gizmos(state) {
        let base = Point3::new(gizmo.pos[0], gizmo.pos[1], gizmo.pos[2]);
        let Some(o) = project_uv(&mvp, gizmo.pos) else {
            continue;
        };
        for (axis, (rgb, dir)) in axes().iter().enumerate() {
            if !shown[axis] {
                continue;
            }
            let dir = gizmo.axis_dir(axis, dir);
            let p = transform_point(Point3::new(dir[0] * len, dir[1] * len, dir[2] * len), base, gizmo.rot);
            let Some(tip) = project_uv(&mvp, [p.x, p.y, p.z]) else {
                continue;
            };
            let c = if gizmo.world_axes {
                [rgb[0] * WORLD_DIM, rgb[1] * WORLD_DIM, rgb[2] * WORLD_DIM]
            } else {
                *rgb
            };
            out.push((o, tip, c));
        }
    }
    out
}

// ------------------------------------------------------ the ground grid

/// The dark ground the grid fades toward at its rim, so the floor never
/// ends on a hard edge. The live clear colour is the `viewport` token; this
/// is the line-ink table's `grid_fade` row (#4209).
const VIEWPORT_BG: [f32; 3] = crate::egui_app::theme::LineInks::DARK_GROUND.grid_fade;

/// Minor / major ground-grid ink, a step above [`VIEWPORT_BG`] so the floor
/// reads as a surface without competing with the part or the toolpath.
const GRID_MINOR: [f32; 3] = crate::egui_app::theme::LineInks::DARK_GROUND.grid_minor;
const GRID_MAJOR: [f32; 3] = crate::egui_app::theme::LineInks::DARK_GROUND.grid_major;

/// Grid lines from the camera target to the rim, per axis. The rim sits
/// beyond what the default framing shows, so no hard edge is ever on
/// screen; the outermost rings fade into the ground (issue: an empty
/// viewport read as a void).
const GRID_HALF_STEPS: i64 = 24;
/// Beyond this (mm) the grid is not drawn: far past any machine table, and
/// where `step * GRID_HALF_STEPS` can overflow to infinity and stretch the
/// line-index range to the whole of i64.
const GRID_MAX_COORD: f64 = 1.0e9;
/// Every fifth line is a major one (0.5, 1, 5, 10, 50 ... on a 1-2-5 step).
const GRID_MAJOR_EVERY: i64 = 5;

/// The ground grid: the floor under the bodies (#2172: at
/// [`crate::floor::floor_z`], the lowest point of the model, the stock and
/// the setup's fixtures, so they all stand on it), one line
/// per 1-2-5 step of `dist / 10`, centred on the camera target and snapped
/// to round machine coordinates so the spacing reads in whole millimetres
/// at any zoom. World-space geometry in the overlay buffer, not a
/// screen-space overlay, so the part occludes it like a real table.
///
/// Its own switch: the Display menu's "Grid" box (`show_grid`, #2818)
/// hides the grid alone. The axes switch (`show_world_axes`) hides the axes
/// alone and does not change the grid (#3322). It fades
/// toward the viewport ground at the rim rather than stopping on a rectangle.
pub(crate) fn ground_grid_lines(state: &State) -> Vec<[f32; 6]> {
    if !state.show_grid {
        return Vec::new();
    }
    let step = nice_step(state.cam.dist / 10.0);
    let (cx, cy) = (state.cam.target[0], state.cam.target[1]);
    // A non-finite or absurdly far target (or a non-finite step) would
    // turn the index range below into billions of lines; the grid is
    // furniture, so it simply stays out of that frame (Prime Directive:
    // no hang).
    if !(cx.is_finite() && cy.is_finite() && step.is_finite())
        || cx.abs() > GRID_MAX_COORD
        || cy.abs() > GRID_MAX_COORD
        || step > GRID_MAX_COORD
    {
        return Vec::new();
    }
    let z = crate::floor::floor_z(state);
    let reach = step * GRID_HALF_STEPS as f64;
    let (k0x, k1x) = (
        ((cx - reach) / step).floor() as i64,
        ((cx + reach) / step).ceil() as i64,
    );
    let (k0y, k1y) = (
        ((cy - reach) / step).floor() as i64,
        ((cy + reach) / step).ceil() as i64,
    );
    // The line nearest the target is the fade's centre.
    let (cix, ciy) = ((cx / step).round() as i64, (cy / step).round() as i64);
    let mut out: Vec<[f32; 6]> = Vec::new();
    // Lines of constant y run along X, and the other way round.
    for k in k0y..=k1y {
        let y = k as f64 * step;
        let c = grid_ink(k, ciy);
        push_line(&mut out, Point3::new(cx - reach, y, z), Point3::new(cx + reach, y, z), c);
    }
    for k in k0x..=k1x {
        let x = k as f64 * step;
        let c = grid_ink(k, cix);
        push_line(&mut out, Point3::new(x, cy - reach, z), Point3::new(x, cy + reach, z), c);
    }
    out
}

/// The ink of the grid line at index `k` (round machine coordinates, so a
/// zoomed camera keeps landing on 0, 5, 10 ...), faded toward the viewport
/// ground for the lines near the rim, `centre` being the target's index.
fn grid_ink(k: i64, centre: i64) -> [f32; 3] {
    let base = if k.rem_euclid(GRID_MAJOR_EVERY) == 0 {
        GRID_MAJOR
    } else {
        GRID_MINOR
    };
    // Cube the falloff: only the last few rings dim visibly.
    let d = (k - centre).unsigned_abs() as f32 / GRID_HALF_STEPS as f32;
    let fade = (1.0 - d * d * d).clamp(0.0, 1.0);
    [
        VIEWPORT_BG[0] + (base[0] - VIEWPORT_BG[0]) * fade,
        VIEWPORT_BG[1] + (base[1] - VIEWPORT_BG[1]) * fade,
        VIEWPORT_BG[2] + (base[2] - VIEWPORT_BG[2]) * fade,
    ]
}

/// The next 1-2-5 decade at or above `v` (0.1, 0.2, 0.5, 1, 2, 5, 10 ...),
/// so grid spacing is a round machine number at every zoom.
fn nice_step(v: f64) -> f64 {
    if !v.is_finite() || v <= 0.0 {
        return 1.0;
    }
    let decade = 10f64.powf(v.log10().floor());
    let m = v / decade;
    let m = if m <= 1.0 {
        1.0
    } else if m <= 2.0 {
        2.0
    } else if m <= 5.0 {
        5.0
    } else {
        10.0
    };
    m * decade
}

/// Is this overlay label an axis letter (drawn larger, #195)?
pub(crate) fn is_axis_label(text: &str) -> bool {
    AXIS_NAMES.contains(&text)
}

// ---------------------------------------------------- overlay builders

/// The overlay lines; the paths' direction arrows go into `arrows` and
/// their warning marks into `marks` (#2261: the viewport draws them over
/// the lines, in that order).
pub(crate) fn overlay_parts(
    state: &State,
    arrows: &mut crate::overlay_parts::Overlay,
    marks: &mut crate::overlay_parts::Overlay,
) -> crate::overlay_parts::Overlay {
    use crate::frame_cost::time;
    let mut out = crate::overlay_parts::Overlay::default();
    out.own(crate::overlay_parts::furniture_lines(state));
    let paths = time("scene/overlay.toolpaths", || crate::path_overlay::toolpath_overlay(state));
    out.append(paths.lines);
    *arrows = paths.arrows;
    *marks = paths.marks;
    out.own(time("scene/overlay.regions", || region_lines(state)));
    out.own(time("scene/overlay.height_planes", || crate::height_marks::lines(state)));
    // #1863: the active setup's DXF profiles on its stock top.
    out.append(time("scene/overlay.sketches", || crate::sketch_overlay::sketch_parts(state)));
    out.share(&time("scene/overlay.height_cylinders", || crate::radial_view::drawn(state)).lines, usize::MAX);
    out.own(time("scene/overlay.envelope", || crate::work_envelope::overlay_lines(state)));
    out.own(time("scene/overlay.machine", || crate::machine_view::overlay_lines(state)));
    out.share_slice(time("scene/overlay.selection_features", || selection_feature_lines(state)));
    out
}

// The move-kind inks of cached paths (feed green, rapid blue, plunge red)
// are rows of the verdict palettes (`Semantic`, #4209); the move
// vocabulary follows the RS-274 motion words, not any vendor's screen.
/// Vertex budget for the overlay buffer (24 bytes each, ~25 MB). Past it
/// the line list is truncated with a logged diagnostic - never silently,
/// and never by refusing to draw at all.
pub(crate) const MAX_OVERLAY_VERTICES: usize = 1 << 20;
/// Sagitta bound for drawing arc moves: arcs flatten through the same
/// law the verifier and the golden dump use, at a display tolerance
/// fine enough that zoomed-in curvature still reads as a curve.
const DISPLAY_CHORD_TOL: f64 = 0.02;

/// One overlay line: two `[x, y, z, r, g, b]` vertices.
pub(crate) fn push_line(out: &mut Vec<[f32; 6]>, a: Point3, b: Point3, c: [f32; 3]) {
    out.push([ftoz(a.x), ftoz(a.y), ftoz(a.z), c[0], c[1], c[2]]);
    out.push([ftoz(b.x), ftoz(b.y), ftoz(b.z), c[0], c[1], c[2]]);
}

pub(crate) fn ftoz(v: f64) -> f32 {
    if v.is_finite() { v as f32 } else { 0.0 }
}

/// #2201: the path lines moved to their cached home.
pub use crate::path_overlay::{PathOverlay, toolpath_lines, toolpath_overlay};
#[cfg(test)]
pub(crate) use crate::overlay_parts::collect_overlay;

/// An arc move as displayed 3-D chords - `Move::segments3`, the one
/// plane-aware law (M11.2 A). A helical XY arc (the helix entry's half
/// turns) descends linearly in sweep, Z riding the equal-sweep chord
/// index: drawing every chord at `from.z` showed a continuous helix as
/// flat arcs stepping between planes (user hand-test, 2026-11-05). An
/// XZ / YZ arc draws its own vertical chords.
pub(crate) fn arc_segments(m: &camcraft_app::cl::Move) -> Vec<(Point3, Point3)> {
    m.segments3(DISPLAY_CHORD_TOL)
}

/// #6866: the region outline and fills moved to their plane's home.
pub(crate) use crate::region_plane::{region_lines, shown_region_levels, shown_regions, visit_region_outlines};
/// Safety level (our own palette): the clearance plane everything starts
/// above, and - Contour only - the shorter retract between passes.
pub(crate) const CLEARANCE_RGB: [f32; 3] = crate::egui_app::theme::LineInks::DARK_GROUND.clearance;
#[cfg(test)]
pub(crate) const RETRACT_RGB: [f32; 3] = crate::egui_app::theme::LineInks::DARK_GROUND.retract;
// The depth the stock is cut to is red, unmistakably the low water mark:
// the `LineInks::cut` row through `overlay(Overlay::Cut)` (#4209).

/// One level of the open operation's draft parameters to mark in the viewport.
pub(crate) struct HeightPlane {
    /// The generation fold coordinate; subtract origin.z before to_world.
    pub z: f64,
    pub rgb: [f32; 3],
    pub name: &'static str,
    /// The region plane's rectangle is dropped where `region_lines`
    /// already outlines the region at the same level: the outline IS the
    /// plane, and a coincident double would only thicken one line.
    pub skip_rect: bool,
}

/// The setup context the viewport's height planes and their work-offset
/// chip resolve in (#329): the shown operation's own declared setup; with
/// no such operation (a draft name), the ACTIVE setup - what
/// CreateOperation would declare - never a locally chosen default.
pub(crate) fn shown_setup(state: &State) -> Option<String> {
    match model::find_by_name(&state.world, &state.op_ui.name)
        .and_then(|e| model::operation_of(&state.world, &e))
    {
        Some(op) => op.setup,
        None => camcraft_app::setup::active(&state.world),
    }
}

/// The open operation's height planes, read from the draft parameters -
/// what the spinboxes point at right now, not what was last applied, so
/// spinning Clearance visibly walks the plane before Apply commits it.
/// No operation open (empty or unresolved name): no planes, ever.
pub(crate) fn height_planes(state: &State) -> Vec<HeightPlane> {
    if !crate::interact_heights::operation_shown(state) {
        return Vec::new();
    }
    let draft = &state.op_ui.params;
    let Ok(frame) = crate::height_display::frame(state) else {
        return Vec::new();
    };
    // Where the orange outline actually stands, level by level: the
    // shared `shown_region_levels` gate, so `region_lines` and the
    // plane rectangles answer to one predicate, never two.
    let levels = if frame.is_none_or(|f| f.is_upright()) {
        shown_region_levels(state)
    } else {
        Vec::new()
    };
    // Tilted region outlines cannot replace a rectangle in the tool plane.
    let stands = |z: f64| frame.is_none_or(|f| f.is_upright()) && levels.contains(&z);
    // Heights resolve against the world before they reach the viewport:
    // an unavailable source drops its plane (never a rectangle at a
    // guessed z) - the panel says why, and generation refuses by name.
    let world = &state.world;
    // A work-offset height measures from the shown op's OWN setup (#329).
    let ctx = shown_setup(state);
    let setup = ctx.as_deref();
    // A From: Selection height reads the open op's own source (M11.3 A).
    let src_owned = state.op_ui.src();
    let src = Some(&src_owned);
    let resolve = |h| crate::height_memo::height(world, setup, src, draft.tilt(), h).ok();
    let cut_depth = |h| crate::interact_heights::cut_depth(draft, &resolve, h);
    let mut out = Vec::new();
    let clr = draft.clearance();
    if let Some(z) = resolve(clr) {
        out.push(HeightPlane {
            z,
            rgb: CLEARANCE_RGB,
            name: "Clearance",
            skip_rect: false,
        });
    }
    let hop = crate::interact_heights::hop_height(draft);
    if let Some(hop) = hop
        && let (Some(r), Some(c)) = (resolve(hop), resolve(draft.clearance()))
    {
        out.push(HeightPlane {
            z: r.min(c),
            rgb: overlay(Overlay::Retract),
            name: "Retract",
            skip_rect: false,
        });
    }
    match draft {
        // For the depth kinds, Top is the section the paths run in and
        // Bottom the last step down. Face skims one plane unless it
        // stages: then its Top is the first level, drawn like the depth
        // kinds' Top, with the finished Cut below it.
        operation::OpParams::Face { top_z, cut_z, .. } => {
            let cut = cut_depth(*cut_z);
            if let (Some(t), Some(c)) = ((*top_z).to_owned(), cut)
                && let Some(tz) = resolve(t)
                && tz != c
            {
                out.push(HeightPlane {
                    z: tz,
                    rgb: overlay(Overlay::Region),
                    name: "Top",
                    skip_rect: stands(tz),
                });
            }
            if let Some(z) = cut {
                out.push(HeightPlane {
                    z,
                    rgb: overlay(Overlay::Cut),
                    name: "Cut",
                    // Stands only where no outline is painted AT the cut
                    // level: a staged Face's outline sits up at its Top,
                    // so the finished Cut keeps its own rectangle - the
                    // old blanket flag used to erase it.
                    skip_rect: stands(z),
                });
            }
        }
        // The 3-D pocket's Top plane is its first level - the one plane
        // of a ladder the viewport cannot draw here (the model's own
        // sections are the rest); Bottom is the snapped last level, cut
        // exact, so the shared depth-kind drawing is right for both.
        // The finish's Top is the first ring's tip plane and Bottom the
        // snapped last one - the same ladder drawing (the rings between
        // them are the model's own, undrawable here, like the pocket's).
        // The 5-axis twins draw the finish's ladder: first ring plane
        // up top, snapped last one below (M5.1 stage C).
        operation::OpParams::Contour { top_z, bottom_z, .. }
        | operation::OpParams::Pocket { top_z, bottom_z, .. }
        // The twins run the pocket's ladder: first level up top, the
        // floor below, the levels between the section's own (M2.4 A).
        | operation::OpParams::Adaptive2D { top_z, bottom_z, .. }
        | operation::OpParams::Offset2D { top_z, bottom_z, .. }
        | operation::OpParams::Pocket3D { top_z, bottom_z, .. }
        | operation::OpParams::Finish3D { top_z, bottom_z, .. }
        | operation::OpParams::Contour5D { top_z, bottom_z, .. }
        | operation::OpParams::Parallel5D { top_z, bottom_z, .. }
        // The swarf family draws the same ladder planes (M5.1 stage D),
        // and the rotary twins' are the stations' own top and bottom
        // (stage E): first and last axial rung, the rungs between are
        // the model's, like every ladder here.
        | operation::OpParams::Swarf { top_z, bottom_z, .. }
        | operation::OpParams::AdvancedSwarf { top_z, bottom_z, .. }
        | operation::OpParams::RotaryContour { top_z, bottom_z, .. }
        | operation::OpParams::RotaryParallel { top_z, bottom_z, .. }
        // The rough ladder's stations draw the same two rungs (E2),
        // and so does the stamped one - it IS the pocket ladder (E3).
        | operation::OpParams::RotaryOffset { top_z, bottom_z, .. }
        | operation::OpParams::MultiAxisRough { top_z, bottom_z, .. }
        // Flow draws the raster's ladder: first and last line planes,
        // the turning of the lines in between needs no plane (M5.1 I).
        // The drive-curve contour draws the same two planes, but its
        // pair is no ladder - it is the machining window: a picked
        // chain standing outside it is refused, so the planes say
        // exactly what may be cut (M5.1 J).
        | operation::OpParams::Flow5D { top_z, bottom_z, .. }
        | operation::OpParams::MultiAxisContour { top_z, bottom_z, .. }
        | operation::OpParams::Slot { top_z, bottom_z, .. }
        | operation::OpParams::TrochoidalSlot { top_z, bottom_z, .. }
        | operation::OpParams::VCarve { top_z, bottom_z, .. }
        // The engrave twin draws the trace's ladder - first level up
        // top, floor below - and the circular ladder its rings' two
        // rungs: vault or flat, the dome law's stations live between
        // the same pair (M2.4 B).
        | operation::OpParams::Engrave { top_z, bottom_z, .. }
        | operation::OpParams::Circular { top_z, bottom_z, .. }
        // The facing ladder reads the same two rungs (M5.2 A): stock
        // top above, the facing plane below - world Z planes standing
        // as stations on the fitted axis, the rungs between them the
        // stepdown's own, like every ladder here. The profile kinds
        // bound their window the same two planes (M5.2 B).
        | operation::OpParams::Trace { top_z, bottom_z, .. }
        | operation::OpParams::Facing { top_z, bottom_z, .. }
        | operation::OpParams::ProfileRough { top_z, bottom_z, .. }
        | operation::OpParams::ProfileFinish { top_z, bottom_z, .. }
        // The groove kinds bound their window the same two planes
        // (M5.2 C): Top is where the blade may enter, Bottom the
        // floor or finished groove it walks to. The threading window
        // is the same promise (M5.2 D): Top is the first turn's
        // plane, Bottom the last rungs' - the helix lives between.
        | operation::OpParams::GrooveRough { top_z, bottom_z, .. }
        | operation::OpParams::GrooveFinish { top_z, bottom_z, .. }
        // The contour window is the same promise (M5.2 E): the two
        // planes the promised face stands between.
        | operation::OpParams::Threading { top_z, bottom_z, .. }
        // The form window is the same pair of planes: the stations
        // the formed surfaces stand between (M5.2 E2).
        | operation::OpParams::Chamfering { top_z, bottom_z, .. }
        | operation::OpParams::TaperTurning { top_z, bottom_z, .. }
        | operation::OpParams::MultiPassTurning { top_z, bottom_z, .. }
        | operation::OpParams::FormTurning { top_z, bottom_z, .. }
        // The bore window is the same pair of planes: the length of
        // wall the ride walks (M5.2 F). The deburr window is the two
        // planes the tip rides between - the ceiling and floor its
        // loci are clipped by (M2.5 E B).
        | operation::OpParams::BoringTurning { top_z, bottom_z, .. }
        // The plate the torch cuts through: its top (the cut plane) and
        // bottom (#670).
        | operation::OpParams::PlasmaProfile(operation::PlasmaOp { top_z, bottom_z, .. })
        // The sheet the jet cuts through (#1883).
        | operation::OpParams::WaterjetProfile(operation::WaterjetOp { top_z, bottom_z, .. })
        // The sheet the beam cuts through (#4081).
        | operation::OpParams::LaserProfile(operation::LaserOp { top_z, bottom_z, .. })
        // The workpiece the wire cuts through: its two programmed
        // planes (#532).
        | operation::OpParams::WireContour(operation::WireContourOp { top_z, bottom_z, .. })
        // The work top and the cavity floor datum the burn stops at (#541).
        | operation::OpParams::SinkerBurn(operation::SinkerBurnOp { top_z, floor_z: bottom_z, .. })
        // #545: the side burn's own plunge.
        | operation::OpParams::SinkerSideBurn(operation::SinkerSideBurnOp {
            burn: operation::SinkerBurnOp { top_z, floor_z: bottom_z, .. },
            ..
        })
        // #1444: the material top and the undercut's floor.
        | operation::OpParams::SlotUndercut(operation::SlotUndercutOp { top_z, bottom_z, .. })
        | operation::OpParams::Deburr { top_z, bottom_z, .. } | operation::OpParams::MultiAxisDeburr { top_z, bottom_z, .. } => {
            if let Some(z) = resolve(*top_z) {
                out.push(HeightPlane {
                    z,
                    rgb: overlay(Overlay::Region),
                    name: "Top",
                    skip_rect: stands(z),
                });
            }
            if let Some(z) = cut_depth(*bottom_z) {
                out.push(HeightPlane {
                    z,
                    rgb: overlay(Overlay::Cut),
                    name: "Bottom",
                    skip_rect: false,
                });
            }
        }
        // The probe draws only its clearance plane (#108): its touches
        // are points, not a window.
        operation::OpParams::Probe { .. } => {}
        // #4587: the center punch draws its Top - the plane a mark
        // stands on; nothing goes below it.
        operation::OpParams::CenterPunch(operation::CenterPunchOp { top_z, .. }) => {
            if let Some(z) = resolve(*top_z) {
                out.push(HeightPlane {
                    z,
                    rgb: overlay(Overlay::Region),
                    name: "Top",
                    skip_rect: stands(z),
                });
            }
        }
        // Parting draws one plane: the parting station itself, the
        // kerf's only promise (M5.2 C). Its Top of Part bound is a
        // sanity gate on the parameter, not geometry - the column the
        // blade severs comes from the model, so painting a Top the
        // path never walks to would advertise a window it cuts past.
        operation::OpParams::Part { bottom_z, .. } => {
            if let Some(z) = resolve(*bottom_z) {
                out.push(HeightPlane {
                    z,
                    rgb: overlay(Overlay::Cut),
                    name: "Parting",
                    skip_rect: false,
                });
            }
        }
        // The chamfer ride draws its one authored plane: the top edge's
        // own Z. The virtual cone tip stands below it by the selected
        // cone-band reach. The face's floor is DERIVED
        // (width·tan(angle), variant docs) - a rectangle at a
        // z no height author could disagree with is honest, and Part's
        // law above says an advertised window the path cannot be
        // measured against is not. The cone-tip note reads the same
        // two face numbers plus the minimum radius.
        operation::OpParams::Chamfer2D { top_z, .. } => {
            if let Some(z) = resolve(*top_z) {
                out.push(HeightPlane {
                    z,
                    rgb: overlay(Overlay::Region),
                    name: "Top",
                    skip_rect: stands(z),
                });
            }
        }
        // A drill's Top is its R plane - where the feed move starts in
        // every hole - and its Bottom exists only as an override: the
        // hole floors ride the holes themselves, and a floor per hole
        // is not a plane. The boring ride and the thread mill keep
        // the same promise: they are hole-list kinds, one ring or one
        // helix per hole (M2.4 C).
        operation::OpParams::Drill { top_z, bottom_z, .. }
        | operation::OpParams::Bore { top_z, bottom_z, .. }
        | operation::OpParams::Thread { top_z, bottom_z, .. } => {
            if let Some(z) = resolve(*top_z) {
                out.push(HeightPlane {
                    z,
                    rgb: overlay(Overlay::Region),
                    name: "R plane",
                    skip_rect: stands(z),
                });
            }
            if let Some(b) = bottom_z
                && let Some(z) = resolve(*b)
            {
                out.push(HeightPlane {
                    z,
                    rgb: overlay(Overlay::Cut),
                    name: "Depth",
                    skip_rect: false,
                });
            }
        }
        // The flow band's heights are BALL-CENTER RADII about the stated
        // axis (#2826) - never world Z planes: a radius drawn at a Z
        // would advertise a window the band does not have. The picked
        // chains bound it; `radial_view` draws the two cylinders (#8007).
        // #6462: the guided passes' heights are the same radii.
        operation::OpParams::RotaryFlow { .. } | operation::OpParams::RotaryGuided { .. } => {}
    }
    // #8007: a height stated as a radius is a cylinder (`radial_view`), no plane.
    out.retain(|p| p.z.is_finite() && !crate::radial_view::is_radius(draft, p.name));
    out
}

/// The planes' XY reach: the stock box (the model bounds when there is no
/// stock), padded outward past the tool so a rectangle always sits clear
/// of the material. Nothing resolvable, or a non-finite pad, leaves the
/// planes unplaced - never a rectangle of nonsense extent.
pub(crate) fn plane_rect(state: &State) -> Option<[f64; 4]> {
    let b = crate::height_display::bounds(state)?;
    let pad = crate::interact_heights::tool_pad(state);
    let rect = [b.min.x - pad, b.min.y - pad, b.max.x + pad, b.max.y + pad];
    rect.iter()
        .all(|v| v.is_finite())
        .then_some(rect)
}

/// Short tags at the screen-right edge of each plane. The Heights key
/// carries the operation name and values. Project the corners per frame so
/// the tags follow the camera without rebuilding the scene.
pub(crate) fn height_plane_labels(state: &State, aspect: f64) -> Vec<([f32; 2], [f32; 3], &'static str)> {
    crate::frame_memo::scene_scope(|| {
        let planes = height_planes(state);
        if planes.is_empty() {
            return Vec::new();
        }
        let mvp = state.cam.mvp(aspect);
        let frame = crate::height_display::frame(state).ok().flatten();
        let rect = plane_rect(state);
        let mut outline_anchors = vec![None::<[f32; 2]>; planes.len()];
        if planes.iter().any(|plane| plane.skip_rect) {
            operation::display_heights(|| visit_region_outlines(
                state,
                |z| planes.iter().any(|plane| plane.skip_rect && plane.z == z),
                |z, plane, points, _| {
                    // A tilted outline stands in for no flat rectangle.
                    let right = points.iter().filter(|_| plane.is_none())
                        .filter_map(|p| project_uv(&mvp, [p.x, p.y, z]))
                        .max_by(|a, b| a[0].total_cmp(&b[0]));
                    if let Some(right) = right {
                        for (plane, anchor) in planes.iter().zip(&mut outline_anchors) {
                            if plane.skip_rect && plane.z == z && anchor.is_none_or(|uv| uv[0] < right[0]) {
                                *anchor = Some(right);
                            }
                        }
                    }
                },
            ));
        }
        planes
            .into_iter()
            .zip(outline_anchors)
            .filter_map(|(plane, outline)| {
                let right = if plane.skip_rect {
                    outline
                } else {
                    let [x0, y0, x1, y1] = rect?;
                    [(x0, y0), (x1, y0), (x1, y1), (x0, y1)]
                        .into_iter()
                        .filter_map(|(x, y)| {
                            let p = crate::height_display::point(frame.as_ref(), x, y, plane.z);
                            project_uv(&mvp, [p.x, p.y, p.z])
                        })
                        .max_by(|a, b| a[0].total_cmp(&b[0]))
                }?;
                Some((right.map(|coord| coord.clamp(0.0, 1.0)), plane.rgb, plane.name))
            })
            .collect()
    })
}

/// The height planes as overlay geometry: one rectangle each, at the
/// plane's level. Under the same document/draft gates as the rest of
/// `overlay_parts` - `draft_key` folds the draft heights, so a spinbox
/// edit walks its plane without touching the document.
pub(crate) fn height_plane_lines(state: &State) -> Vec<[f32; 6]> {
    let planes = height_planes(state);
    if planes.iter().all(|p| p.skip_rect) {
        return Vec::new();
    }
    let Some(rect) = plane_rect(state) else {
        return Vec::new();
    };
    let [x0, y0, x1, y1] = rect;
    let ring = [[x0, y0], [x1, y0], [x1, y1], [x0, y1]];
    let mut out = Vec::new();
    let frame = crate::height_display::frame(state).ok().flatten();
    for p in planes.iter().filter(|p| !p.skip_rect) {
        for i in 0..4 {
            let a = ring[i];
            let b = ring[(i + 1) % 4];
            push_line(
                &mut out,
                crate::height_display::point(frame.as_ref(), a[0], a[1], p.z),
                crate::height_display::point(frame.as_ref(), b[0], b[1], p.z),
                p.rgb,
            );
        }
    }
    out
}

/// The open operation's resolved pick list in 3D: each picked face's
/// boundary loops and each picked chain's polyline, drawn where the
/// feature actually is - violet, deliberately not region orange. Orange
/// answers "what the path cuts, at the cut plane" (see `region_lines`);
/// violet answers "what you picked, where it is" - the two disagree
/// honestly (a face picked low on a wall cuts at its own height, a chain
/// runs in the solid's skin, not at some level's offset). The hover
/// highlight is screen-space and evaporates under camera moves; this is
/// overlay-buffer geometry, rebuilt under the same document and
/// selection gates as the rest of `overlay_parts`, so picks hold their
/// place while orbiting. A vanished pick - hidden model, deleted entity,
/// stale id - draws nothing rather than a ghost, the hover rule again.
///
/// #2250: the lines are built when the input changes and read from
/// [`crate::pick_line_memo`] on other frames.
pub(crate) fn selection_feature_lines(state: &State) -> std::sync::Arc<[[f32; 6]]> {
    let items = shown_picks(state);
    crate::pick_line_memo::lines(state, &items, overlay(Overlay::Pick), || gizmo_len(state), |its| feature_lines(state, its))
}

/// [`selection_feature_lines`] without the memo: one real build, for the
/// pins that prove a hit equals a fresh build.
#[cfg(test)]
pub(crate) fn selection_feature_lines_fresh(state: &State) -> Vec<[f32; 6]> {
    crate::pick_line_memo::fresh(state, &shown_picks(state), |its| feature_lines(state, its))
}

/// The picks shown: the collecting Setups page draft, else the open operation's.
pub(crate) fn shown_picks(state: &State) -> Vec<GeoSel> {
    // #330: while the Setups page collects a lay-on-a-plane pick, its
    // draft picks are the ones drawn.
    // #561: the locate draft's mates and its waiting half.
    if let Some(d) = &state.locate_pick {
        return d.mates.iter().flat_map(|m| [m.part.clone(), m.fixture.clone()]).chain(d.half.clone()).collect();
    }
    if let Some(draft) = state.plane_pick.as_ref().filter(|d| d.picking) {
        return draft.picks.clone();
    }
    // #4565: the Model page's face, while its draft collects (the
    // preview moves the model; the fill in `align_pick_viz` follows it).
    if crate::model_align_pick::collecting(state) {
        return crate::model_align_pick::shown_picks(state).unwrap_or_default();
    }
    // #555: the three-points draft's picks.
    if let Some(d) = &state.points_pick {
        return d.picks.clone();
    }
    // #557: the axes-in-the-plane draft's picks, while it collects.
    if let Some(d) = state.axis_pick.as_ref().filter(|d| d.picking.is_some()) {
        return [&d.axes.y, &d.axes.x].into_iter().flatten().flat_map(|p| p.picks.clone()).collect();
    }
    if state.op_ui.name.is_empty() || state.hidden_paths.contains(&state.op_ui.name) {
        return Vec::new(); // nothing open: nothing picked to pin down
    }
    let op = model::find_by_name(&state.world, &state.op_ui.name).and_then(|e| model::operation_of(&state.world, &e));
    match op.map(|o| o.src) {
        Some(operation::SrcRef::Selection(items)) => items,
        _ => Vec::new(),
    }
}

// The pick violet of the 3D outlines and the picked points' screen marks
// is the `LineInks::pick` row through `overlay(Overlay::Pick)` (#4209).

/// The picks' outlines in 3D, violet (see [`selection_feature_lines`]).
fn feature_lines(state: &State, items: &[GeoSel]) -> Vec<[f32; 6]> {
    let mut out = Vec::new();
    for item in items {
        if state.hidden_in_view(&item.entity) {
            continue; // display-off models are transparent to picking and drawing
        }
        if matches!(item.feature, FeatureSel::SketchChain(_) | FeatureSel::SketchLayer(_)) {
            for poly in crate::pick_highlight::sketch_polylines(&state.world, &item.entity, &item.feature) {
                let n = poly.pts.len();
                if n < 2 || (poly.closed && n < 3) {
                    continue;
                }
                let last = if poly.closed { n } else { n - 1 };
                for i in 0..last {
                    let a = Point3::new(poly.pts[i][0], poly.pts[i][1], poly.pts[i][2]);
                    let q = poly.pts[(i + 1) % n];
                    let b = Point3::new(q[0], q[1], q[2]);
                    push_line(&mut out, a, b, overlay(Overlay::Pick));
                }
            }
            continue;
        }
        let Some(entity) = model::find_by_name(&state.world, &item.entity) else {
            continue;
        };
        let Some(features) = model::features_of(&state.world, &entity) else {
            continue;
        };
        let loc = camcraft_app::setup_align::view_pose(&state.world, &entity).unwrap_or_default(); // #326
        let draw = |out: &mut Vec<[f32; 6]>, pts: &[[f64; 3]], closed: bool| {
            let n = pts.len();
            if n < 2 || (closed && n < 3) {
                return; // never mod 0; a ring needs three corners
            }
            let last = if closed { n } else { n - 1 };
            for i in 0..last {
                let a = transform_point(Point3::new(pts[i][0], pts[i][1], pts[i][2]), loc.pos, loc.rot);
                let q = &pts[(i + 1) % n];
                let b = transform_point(Point3::new(q[0], q[1], q[2]), loc.pos, loc.rot);
                push_line(out, a, b, overlay(Overlay::Pick));
            }
        };
        match &item.feature {
            FeatureSel::Face(fid) => {
                let Some(face) = features.faces.iter().find(|f| f.id == *fid) else {
                    continue; // stale id: the model re-meshed since the pick
                };
                for l in &face.loops {
                    let pts: Vec<[f64; 3]> = l
                        .verts
                        .iter()
                        .filter_map(|&vi| features.verts.get(vi as usize).copied())
                        .collect();
                    draw(&mut out, &pts, !matches!(l.kind, feature::LoopKind::Open));
                }
            }
            FeatureSel::Chain(cid) => {
                let Some(chain) = camcraft_app::pick::resolve_chain_of(&state.world, &entity, &features, *cid) else {
                    continue;
                };
                let pts = feature::chain_points(&features, &chain);
                draw(&mut out, &pts, chain.closed);
            }
            FeatureSel::Patch(pid) => {
                // The weld's outline, not the seams inside it: the seam
                // edges are exactly what the patch dissolved, and
                // drawing them would advertise strips the pick is not.
                let Some(rings) = model::patch_rings(&features, *pid) else {
                    continue; // stale id: the model re-meshed since the pick
                };
                for r in rings.iter() {
                    let pts: Vec<[f64; 3]> = r
                        .verts
                        .iter()
                        .filter_map(|&vi| features.verts.get(vi as usize).copied())
                        .collect();
                    draw(&mut out, &pts, r.closed);
                }
            }
            FeatureSel::Vertex(vid) => {
                // A point has no outline: a small 3-axis cross pins it.
                let Some(v) = feature::resolve_vertex(&features, *vid)
                    .and_then(|vi| features.verts.get(vi as usize))
                else {
                    continue; // stale id: the model re-meshed since the pick
                };
                let c = transform_point(Point3::new(v[0], v[1], v[2]), loc.pos, loc.rot);
                let arm = (gizmo_len(state) * 0.05).max(0.5);
                for d in [[arm, 0.0, 0.0], [0.0, arm, 0.0], [0.0, 0.0, arm]] {
                    let a = Point3::new(c.x - d[0], c.y - d[1], c.z - d[2]);
                    let b = Point3::new(c.x + d[0], c.y + d[1], c.z + d[2]);
                    push_line(&mut out, a, b, overlay(Overlay::Pick));
                }
            }
            FeatureSel::SketchChain(_) | FeatureSel::SketchLayer(_) => {}
        }
    }
    out
}
