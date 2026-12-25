//! Drag-to-move handles on a selected body (#1198 slice b): with the bar's
//! Move mode on, the one selected part wears three axis arms, each ending
//! in a round ball; pressing a ball and dragging slides the body along that
//! axis. The drag is a preview (view state, never undoable); the release
//! queues ONE `CommandKind::MoveModelBy`, which the drain turns into the
//! same `MoveModel` the Model page's fields run - so staleness, the stock
//! that follows the part and the fixture-clash warning all behave exactly
//! as for a typed-in move. Escape cancels with no history step; a drag
//! that ends where it began adds none.
//!
//! Provenance: our own code. The drag distance is the closest approach of
//! the cursor ray to the axis line (two-line closest points, any vector
//! geometry text); the constant-on-screen handle is the usual CAD gizmo
//! convention. No vendor material consulted.

use camcraft_app::commands::ModelGroupTransformPlan;

use crate::interact::{project_uv, ray_at};
use crate::state::{CommandKind, ModelGroupAction, State};
pub use crate::transform_target::CenterCache;
#[cfg(test)]
pub(crate) use crate::transform_target::one_part;
pub(crate) use crate::transform_target::{document_target, shown_center};
use crate::transform_target::{self, TransformTarget};

/// How long an arm looks on screen, logical px, whatever the zoom.
pub(crate) const ARM_PX: f64 = 70.0;
/// The ball's drawn radius and its (more forgiving) hit radius, px.
pub(crate) const BALL_PX: f32 = 7.0;
pub(crate) const BALL_HIT_PX: f32 = 11.0;
/// Below this (mm) a release is "no move" and queues nothing.
pub(crate) const MIN_MOVE_MM: f64 = 1e-6;
const AXES: [[f64; 3]; 3] = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

/// A live handle drag - view state like the camera's orbit, never saved,
/// never in history.
#[derive(Clone, Debug, PartialEq)]
pub struct BodyDrag {
    /// The part being dragged.
    pub name: String,
    /// Exact group plan captured at press; `None` means the old one-model
    /// target. It rejects stale release state before any command writes.
    pub group: Option<ModelGroupTransformPlan>,
    /// 0 = X, 1 = Y, 2 = Z of the shown (active setup's) frame.
    pub axis: usize,
    /// The gizmo centre at press, shown frame - the axis line's anchor.
    pub origin: [f64; 3],
    /// The axis parameter under the cursor at press.
    pub start_t: f64,
    /// Unsnapped drag distance so far, mm (keeps Shift toggle smooth).
    pub raw_delta: f64,
    /// The signed distance dragged so far (possibly snapped), mm.
    pub delta: f64,
}

impl BodyDrag {
    /// The preview offset, shown frame.
    #[must_use]
    pub fn offset(&self) -> [f64; 3] {
        let mut v = [0.0; 3];
        if let Some(c) = v.get_mut(self.axis) {
            *c = self.delta;
        }
        v
    }
}

/// The handles to draw this frame: the body, its centre (preview offset
/// included) and the arm length in mm that makes `ARM_PX` on screen.
#[derive(Clone, Debug)]
pub(crate) struct Handles {
    pub name: String,
    pub center: [f64; 3],
    pub len: f64,
    pub group: Option<ModelGroupTransformPlan>,
}

/// The one body the handles may grab: Move mode on, exactly one selected,
/// shown part (not a fixture, the stock or a work offset - those have their
/// own pages and commands).
fn draggable(state: &State) -> Option<TransformTarget> {
    if !state.move_handles {
        return None;
    }
    transform_target::grabbable(state)
}

pub(crate) fn aspect(state: &State) -> Option<f64> {
    let ([x0, y0], [x1, y1]) = state.viewport_rect;
    let (w, h) = (f64::from(x1 - x0), f64::from(y1 - y0));
    (w > 1.0 && h > 1.0).then(|| w / h)
}

/// Logical px of the viewport per mm at `at`, measured along the camera's
/// right vector (so no arm can blow up when it points at the eye).
pub(crate) fn px_per_mm(state: &State, at: [f64; 3]) -> Option<f64> {
    let aspect = aspect(state)?;
    let mvp = state.cam.mvp(aspect);
    let (r, _, _) = state.cam.view_basis();
    let a = project_uv(&mvp, at)?;
    let b = project_uv(&mvp, [at[0] + r.0, at[1] + r.1, at[2] + r.2])?;
    let ([x0, _], [x1, _]) = state.viewport_rect;
    let k = f64::from((b[0] - a[0]).abs() * (x1 - x0));
    (k.is_finite() && k > 1e-9).then_some(k)
}

/// The handles to draw, or None when nothing may be dragged.
pub(crate) fn handles(state: &State) -> Option<Handles> {
    let Some(target) = draggable(state) else {
        // Rotate shares the centre; keep it only while a shown part can use it.
        if !state.rotate_handles || transform_target::grabbable(state).is_none() {
            transform_target::clear(state);
        }
        return None;
    };
    let name = target.name().to_owned();
    let group = target.group_plan().cloned();
    let mut center = target.center();
    if let Some(d) = state.body_drag.as_ref().filter(|d| d.name == name) {
        let o = d.offset();
        for i in 0..3 {
            center[i] += o[i];
        }
    }
    let len = ARM_PX / px_per_mm(state, center)?;
    Some(Handles { name, center, len, group })
}

pub(crate) fn to_px(state: &State, uv: [f32; 2]) -> [f32; 2] {
    let ([x0, y0], [x1, y1]) = state.viewport_rect;
    [x0 + uv[0] * (x1 - x0), y0 + uv[1] * (y1 - y0)]
}

/// The centre and the three balls in logical px: (axis, centre px, ball px).
pub(crate) fn arms_px(state: &State) -> Vec<(usize, [f32; 2], [f32; 2])> {
    let (Some(h), Some(aspect)) = (handles(state), aspect(state)) else {
        return Vec::new();
    };
    let mvp = state.cam.mvp(aspect);
    let Some(c) = project_uv(&mvp, h.center) else {
        return Vec::new();
    };
    let c = to_px(state, c);
    AXES.iter()
        .enumerate()
        .filter_map(|(i, a)| {
            let end = [h.center[0] + a[0] * h.len, h.center[1] + a[1] * h.len, h.center[2] + a[2] * h.len];
            project_uv(&mvp, end).map(|uv| (i, c, to_px(state, uv)))
        })
        .collect()
}

/// The ball under `p`, nearest first.
pub(crate) fn ball_at(state: &State, p: [f32; 2]) -> Option<usize> {
    ball_in(&arms_px(state), p)
}

/// The ball under `p` among arms already computed this frame (the paint
/// code computes them once and asks twice).
pub(crate) fn ball_in(arms: &[(usize, [f32; 2], [f32; 2])], p: [f32; 2]) -> Option<usize> {
    arms.iter()
        .map(|&(i, _, b)| (i, (b[0] - p[0]).hypot(b[1] - p[1])))
        .filter(|(_, d)| *d <= BALL_HIT_PX)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(i, _)| i)
}

/// Below this angle between the cursor ray and the axis the axis is seen
/// almost end-on: a px of cursor is many mm along it, so the drag holds its
/// last value rather than jump (sin^2 of 3 degrees).
pub(crate) const END_ON_SIN2: f64 = 0.002_739_052_315_863_355;

/// The axis parameter of the point on the line `origin + t * u` (`u` a unit
/// axis) closest to the ray `o + s * d`. None when the ray runs within
/// 3 degrees of the axis.
pub(crate) fn ray_axis_t(o: [f64; 3], d: [f64; 3], origin: [f64; 3], u: [f64; 3]) -> Option<f64> {
    let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let w0 = [origin[0] - o[0], origin[1] - o[1], origin[2] - o[2]];
    let (b, c) = (dot(u, d), dot(d, d));
    let (dd, e) = (dot(u, w0), dot(d, w0));
    let denom = c - b * b;
    // NaN fails both comparisons, so it is refused too.
    let seen_across = c > 1e-24 && denom >= END_ON_SIN2 * c;
    if !seen_across {
        return None;
    }
    let t = (b * e - c * dd) / denom;
    t.is_finite().then_some(t)
}

/// One motion step moves the drag by at most `limit` mm (one view width):
/// a near end-on axis can never throw the part off screen in one event.
pub(crate) fn clamp_step(prev: f64, next: f64, limit: f64) -> f64 {
    if !limit.is_finite() || limit <= 0.0 {
        return prev;
    }
    next.clamp(prev - limit, prev + limit)
}

fn axis_t(state: &State, p: [f32; 2], origin: [f64; 3], axis: usize) -> Option<f64> {
    let u = *AXES.get(axis)?;
    let (o, d) = ray_at(state, p)?;
    ray_axis_t(o, d, origin, u)
}

/// One view width in mm at `at`: the most one motion event may drag.
fn step_limit(state: &State, at: [f64; 3]) -> Option<f64> {
    let ([x0, _], [x1, _]) = state.viewport_rect;
    let k = px_per_mm(state, at)?;
    Some(f64::from(x1 - x0) / k)
}

/// A left press at `p`: a ball under it starts a drag (ball wins). Elsewhere: false.
pub(crate) fn press(state: &mut State, p: [f32; 2]) -> bool {
    let Some(axis) = ball_at(state, p) else { return false };
    let Some(h) = handles(state) else { return false };
    let Some(start_t) = axis_t(state, p, h.center, axis) else { return false };
    state.body_drag = Some(BodyDrag {
        name: h.name,
        group: h.group,
        axis,
        origin: h.center,
        start_t,
        raw_delta: 0.0,
        delta: 0.0,
    });
    crate::egui_app::viewport_bar::controls::sync_move_drag(state, axis, 0.0);
    true
}

/// The pointer moved to `p` during a drag (without Shift snapping).
#[cfg(test)]
pub(crate) fn motion(state: &mut State, p: [f32; 2]) {
    motion_snapped(state, p, false);
}

/// The pointer moved to `p` during a drag: the preview follows, snapped to
/// `state.handle_bar.move_snap_mm` when `snap` is true.
pub(crate) fn motion_snapped(state: &mut State, p: [f32; 2], snap: bool) {
    let Some(d) = state.body_drag.clone() else { return };
    let Some(t) = axis_t(state, p, d.origin, d.axis) else { return };
    let Some(limit) = step_limit(state, d.origin) else { return };
    let raw = clamp_step(d.raw_delta, t - d.start_t, limit);
    if !raw.is_finite() {
        return;
    }
    let delta = if snap {
        crate::egui_app::viewport_bar::controls::snap_step(raw, state.handle_bar.move_snap_mm)
    } else {
        raw
    };
    if let Some(live) = state.body_drag.as_mut()
        && delta.is_finite()
    {
        live.raw_delta = raw;
        live.delta = delta;
    }
    crate::egui_app::viewport_bar::controls::sync_move_drag(state, d.axis, delta);
}

/// Re-evaluate snapping on a held drag when Shift changes without motion.
pub(crate) fn resnap(state: &mut State, snap: bool) {
    let Some(d) = state.body_drag.clone() else { return };
    let next = if snap {
        crate::egui_app::viewport_bar::controls::snap_step(d.raw_delta, state.handle_bar.move_snap_mm)
    } else {
        d.raw_delta
    };
    if next != d.delta
        && next.is_finite()
        && let Some(live) = state.body_drag.as_mut()
    {
        live.delta = next;
        crate::egui_app::viewport_bar::controls::sync_move_drag(state, d.axis, next);
    }
}

/// The release: one `MoveModelBy` for a real move, nothing for none.
pub(crate) fn release(state: &mut State) {
    let Some(d) = state.body_drag.take() else { return };
    if d.delta.is_finite() && d.delta.abs() > MIN_MOVE_MM {
        crate::egui_app::viewport_bar::controls::sync_move_drag(state, d.axis, d.delta);
        match d.group {
            Some(group) => state.pending.push_back(CommandKind::ModelGroup(
                ModelGroupAction::MoveBy {
                    group,
                    axis: d.axis,
                    distance: d.delta,
                },
            )),
            None => state.pending.push_back(CommandKind::MoveModelBy { delta: d.offset(), name: d.name }),
        }
    } else {
        crate::egui_app::viewport_bar::controls::clear_live_draft(state, true);
    }
}

/// Escape: drop the drag, queue nothing. True when there was one.
pub(crate) fn cancel(state: &mut State) -> bool {
    let had = state.body_drag.take().is_some();
    if had {
        crate::egui_app::viewport_bar::controls::clear_live_draft(state, true);
    }
    had
}

/// The preview offset for `name` while it is being dragged (shown frame).
#[must_use]
pub(crate) fn preview_offset(state: &State, name: &str) -> Option<[f64; 3]> {
    state
        .body_drag
        .as_ref()
        .filter(|drag| {
            drag.group
                .as_ref()
                .map_or(drag.name == name, |group| group.members().iter().any(|member| member == name))
        })
        .map(BodyDrag::offset)
}

/// The bar's readout while dragging: "X +12.500 mm".
#[must_use]
pub(crate) fn readout(state: &State) -> Option<String> {
    let d = state.body_drag.as_ref()?;
    let u = state.units();
    let axis = ["X", "Y", "Z"].get(d.axis)?;
    Some(format!("{axis} {} {}", camcraft_app::units::len_signed(d.delta, u, 3), u.suffix()))
}

/// The status line's "by X +12.500 mm" for a drag of `delta` (shown frame):
/// the axis or axes it moved along, signed.
#[must_use]
pub(crate) fn shown_delta(delta: [f64; 3], u: camcraft_app::units::Unit) -> String {
    let parts: Vec<String> = ["X", "Y", "Z"]
        .iter()
        .zip(delta)
        .filter(|(_, v)| v.abs() > MIN_MOVE_MM)
        .map(|(a, v)| format!("{a} {}", camcraft_app::units::len_signed(v, u, 3)))
        .collect();
    if parts.is_empty() { "by nothing".to_string() } else { format!("by {} {}", parts.join(", "), u.suffix()) }
}
