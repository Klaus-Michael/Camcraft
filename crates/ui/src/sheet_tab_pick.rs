//! The Passes tab's tab pick of a Plasma, Laser or Waterjet Profile
//! (#5319). The viewport draws where the tabs lie (manual and automatic,
//! `operation::sheet_tabs_of`, the generator's own layout). Armed, a
//! click is cast onto the sheet top plane - a DXF profile has no faces
//! to pick - and the app's rule (`operation::pick_sheet_tab`, shared with
//! the MCP `pick_sheet_tab` tool) suppresses the automatic tab within
//! reach or places a manual tab at the point. The reach is half a tab
//! gap or [`PICK_PX`] pixels at the plane, whichever is wider. Each
//! landed pick is one undoable `EditOperationParams` built on the STORED
//! operation, queued as the command that a hole pick uses;
//! while the page holds edits that are not applied, a pick is refused by
//! name, as Pick holes refuses one.
//!
//! Provenance: our own viewport pick over general sheet-cutting practice
//! (tabs or micro-joints hold a part in the skeleton); no vendor
//! material consulted.

use std::cell::RefCell;

use camcraft_app::model;
use camcraft_app::operation::{self, OpParams, SheetTabView, TabPickAction};
use camcraft_app::units;

use crate::egui_app::op_tabs::SEC_PASSES;
use crate::hole_pick::Picked;
use crate::interact::{project_uv, ray_at};
use crate::state::{CommandKind, State, UiTarget};

/// The pick button's words, as the page and its tests find them.
pub const PICK_TABS: &str = "Pick tabs";
pub const STOP_PICKING_TABS: &str = "Stop picking tabs";
/// The least reach of a click, logical px at the sheet plane.
pub const PICK_PX: f32 = 8.0;

/// Screen-space viewport uv segment `([u0, v0], [u1, v1])`.
pub(crate) type Seg = ([f32; 2], [f32; 2]);

/// Does this draft hold tabs that a pick can edit?
#[must_use]
pub fn takes(params: &OpParams) -> bool {
    match params {
        OpParams::PlasmaProfile(op) => op.tabs.is_some(),
        OpParams::WaterjetProfile(op) => op.tabs.is_some(),
        OpParams::LaserProfile(op) => op.tabs.is_some(),
        _ => false,
    }
}

/// Arm the tab pick; every other viewport collector stands down.
pub fn arm(state: &mut State) {
    crate::pick_collectors::activate(state, crate::pick_collectors::Collector::SheetTabs);
    state.op_ui.picks.sheet_tabs = true;
    *state.status = "Picking tabs: click an automatic tab to suppress it, or the profile's edge to place a manual tab".into();
}

/// Disarm the tab pick.
pub fn disarm(state: &mut State) {
    state.op_ui.picks.sheet_tabs = false;
}

/// The page's button: arm, or stop.
pub fn toggle(state: &mut State) {
    if state.op_ui.picks.sheet_tabs {
        disarm(state);
        *state.status = "Stopped picking tabs".into();
    } else {
        arm(state);
    }
}

/// Is the open page a sheet profile with tabs, shown in the pane?
fn page_open(state: &State) -> bool {
    takes(&state.op_ui.params)
        && !state.op_ui.name.is_empty()
        && state.panels_open.properties
        && state.properties_shown
        && state.pane_target() == UiTarget::Operation(state.op_ui.name.clone())
}

/// Whether viewport clicks route to the tab pick now.
#[must_use]
pub fn collecting(state: &State) -> bool {
    state.op_ui.picks.sheet_tabs && page_open(state) && state.section_shown(SEC_PASSES)
}

type Memo = Option<((String, OpParams, u64), Result<SheetTabView, String>)>;

thread_local! {
    static MEMO: RefCell<Memo> = const { RefCell::new(None) };
}

/// Where the open page's tabs lie (the draft's), read once per draft and
/// document version; `None` when no sheet profile with tabs is open.
pub(crate) fn view(state: &State) -> Option<Result<SheetTabView, String>> {
    if !page_open(state) {
        return None;
    }
    let key = (state.op_ui.name.clone(), state.op_ui.params.clone(), state.doc_version);
    MEMO.with(|memo| {
        let mut memo = memo.borrow_mut();
        if let Some((old, view)) = memo.as_ref()
            && *old == key
        {
            return Some(view.clone());
        }
        let _span = crate::frame_cost::span("display/sheet_tabs.view");
        let view = operation::sheet_tabs_of(&state.world, &key.0, &key.1);
        *memo = Some((key, view.clone()));
        Some(view)
    })
}

/// The screen-space marks of the open page's tabs, `(manual, automatic)`:
/// a diamond per manual tab and a square per automatic one, at the sheet
/// top.
pub(crate) fn marks(state: &State, aspect: f64) -> (Vec<Seg>, Vec<Seg>) {
    let (mut manual, mut auto) = (Vec::new(), Vec::new());
    let Some(Ok(view)) = view(state) else {
        return (manual, auto);
    };
    let mvp = state.cam.mvp(aspect);
    for m in &view.marks {
        let at = [m.at.x, m.at.y, view.z];
        if m.auto {
            square(&mvp, at, aspect, &mut auto);
        } else {
            crate::vertex_pick::vertex_marker(&mvp, at, aspect, &mut manual);
        }
    }
    (manual, auto)
}

fn square(mvp: &[[f32; 4]; 4], world: [f64; 3], aspect: f64, out: &mut Vec<Seg>) {
    let Some(c) = project_uv(mvp, world) else {
        return;
    };
    let r = 0.007_f32;
    let rx = r / (aspect.max(1e-3) as f32);
    let pts = [[c[0] - rx, c[1] - r], [c[0] + rx, c[1] - r], [c[0] + rx, c[1] + r], [c[0] - rx, c[1] + r]];
    for i in 0..4 {
        out.push((pts[i], pts[(i + 1) % 4]));
    }
}

/// Where the camera ray through the logical-px point `p` meets the plane
/// `Z = z`, ahead of the camera.
fn on_plane(state: &State, p: [f32; 2], z: f64) -> Option<[f64; 2]> {
    let (o, d) = ray_at(state, p)?;
    if !(d[2].is_finite() && d[2].abs() > 1e-9) {
        return None;
    }
    let t = (z - o[2]) / d[2];
    let xy = [o[0] + t * d[0], o[1] + t * d[1]];
    (t.is_finite() && t >= 0.0 && xy[0].is_finite() && xy[1].is_finite()).then_some(xy)
}

/// One viewport click while the pick is armed: cast it onto the sheet
/// plane and take it there.
pub fn click(state: &mut State, p: [f32; 2]) {
    if !state.op_ui.picks.sheet_tabs {
        return;
    }
    let label = state.op_ui.params.kind().info().label;
    let view = match view(state) {
        Some(Ok(view)) => view,
        Some(Err(why)) => {
            state.refuse_drop(why);
            return;
        }
        None => return,
    };
    let Some(at) = on_plane(state, p, view.z) else {
        state.refuse_drop(format!("{label}: that click does not meet the sheet - look at the sheet from above to pick its tabs"));
        return;
    };
    let reach = on_plane(state, [p[0] + PICK_PX, p[1]], view.z).map_or(0.0, |q| (q[0] - at[0]).hypot(q[1] - at[1]));
    take(state, at, reach);
}

/// One tab pick at world `at` (reach `reach` mm, at least half a gap):
/// the edit is queued as one undoable command, or the refusal says why and
/// nothing changes.
pub fn take(state: &mut State, at: [f64; 2], reach: f64) {
    if !state.op_ui.picks.sheet_tabs {
        return;
    }
    let name = state.op_ui.name.clone();
    let Some(op) = model::find_by_name(&state.world, &name).and_then(|e| model::operation_of(&state.world, &e)) else {
        state.refuse_drop(format!("no operation named '{name}'"));
        return;
    };
    let label = op.params.kind().info().label;
    if op.params != state.op_ui.params || op.area != state.op_ui.area || op.tool != state.op_ui.tool {
        state.refuse_drop(format!("{label}: the page has edits that are not applied - Apply them (or close the page to drop them) before you pick tabs"));
        return;
    }
    let done = match operation::pick_sheet_tab(&state.world, &name, &op.params, at, reach) {
        Ok(done) => done,
        Err(why) => {
            state.refuse_drop(why);
            return;
        }
    };
    let u = state.units();
    let place = format!("X {} Y {} {}", units::len(done.xy[0], u, 3), units::len(done.xy[1], u, 3), u.as_str());
    let said = match (done.action, done.contour) {
        (TabPickAction::Suppressed, Some(c)) => format!("{label}: automatic tab {} of contour C{c} suppressed ({place})", done.number),
        (TabPickAction::Suppressed, None) => format!("{label}: automatic tab {} suppressed ({place})", done.number),
        (TabPickAction::Placed, _) => format!("{label}: tab {} placed ({place})", done.number),
    };
    state.op_ui.params = done.params.clone();
    state.pending.push_back(CommandKind::PickedHole(Picked { name, params: done.params, said, what: "tabs", new_source: None }));
}

#[cfg(test)]
#[path = "sheet_tab_pick_tests.rs"]
mod tests;
