//! The holding tabs of a Plasma, Laser or Waterjet Profile where they
//! lie, and one picked tab (#5319): the marks are the gaps the generator
//! lays (`sheet::tabs_marks`), read over the same input as Generate -
//! the operation's sketch plan, its picked contours or its model's
//! through-silhouette, and the same cut parameters. A pick near an
//! automatic tab suppresses it (its exact gap middle goes into the
//! suppressed list); any other pick places a manual tab at the point.
//! The new tabs are laid again by the generator's rule, so a pick that
//! rule cannot hold (off every contour, an overlap, a suppression that
//! names no tab) is refused by name and changes nothing. The caller
//! stores the new params as one undoable `EditOperationParams`.
//!
//! Reach: a pick suppresses the automatic tab whose gap middle stands
//! within `max(reach, half gap)` of it, the half gap being the tab width
//! / 2 + the kerf / 2 (the half the generator lays). MCP passes no
//! reach, so its reach is the half gap; the viewport passes a few pixels
//! in mm.
//!
//! Provenance: our own pick rule over our own tab layout (general
//! sheet-cutting practice: tabs or micro-joints hold a part in the
//! skeleton). No vendor material.

use flecs_ecs::prelude::World;

use crate::geo2d::{Loop, Point2, Region};
use crate::geometry::slice;
use crate::model;
use crate::plasma::{plasma_tab_marks, ContourOverride, PlasmaParams};
use crate::sheet::tabs_marks::{hit, TabMark};
use crate::units;
use crate::waterjet::{waterjet_tab_marks, WaterjetParams};

use super::material::FOOTPRINT_SAMPLES;
use super::types::JetTabsOp;
use super::OpParams;

/// The tabs of one sheet profile where they lie.
#[derive(Clone, Debug, PartialEq)]
pub struct SheetTabView {
    /// Every laid tab, in cut order.
    pub marks: Vec<TabMark>,
    /// The sheet top (world Z), where the tabs are drawn.
    pub z: f64,
    /// Half a tab's gap, mm: the tab width / 2 + the kerf / 2.
    pub half: f64,
}

/// What one tab pick did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TabPickAction {
    /// A manual tab went in at the point.
    Placed,
    /// The automatic tab nearest the point is left out.
    Suppressed,
}

/// The params after one tab pick, and what it did.
#[derive(Clone, Debug)]
pub struct PickedTab {
    pub params: OpParams,
    pub action: TabPickAction,
    /// The manual tab's number (placed), or the automatic tab's number
    /// on its contour (suppressed).
    pub number: usize,
    /// The suppressed tab's contour (`C{n}`), `None` for a placed tab.
    pub contour: Option<usize>,
    /// The stated point: the pick (placed), or the tab's gap middle
    /// (suppressed).
    pub xy: [f64; 2],
    /// The tabs after the pick.
    pub view: SheetTabView,
}

fn tabs_of(params: &OpParams) -> Option<&Option<JetTabsOp>> {
    match params {
        OpParams::PlasmaProfile(op) => Some(&op.tabs),
        OpParams::WaterjetProfile(op) => Some(&op.tabs),
        OpParams::LaserProfile(op) => Some(&op.tabs),
        _ => None,
    }
}

fn tabs_mut(params: &mut OpParams) -> Option<&mut Option<JetTabsOp>> {
    match params {
        OpParams::PlasmaProfile(op) => Some(&mut op.tabs),
        OpParams::WaterjetProfile(op) => Some(&mut op.tabs),
        OpParams::LaserProfile(op) => Some(&mut op.tabs),
        _ => None,
    }
}

/// The cut parameters of the kind: the plasma's own, or the sheet's
/// (the waterjet's, and the laser's through `as_sheet`).
enum Cut {
    Plasma(Box<PlasmaParams>),
    Sheet(Box<WaterjetParams>),
}

/// What Generate would cut, read once.
struct Input {
    loops: Vec<Loop>,
    chains: Vec<Vec<Point2>>,
    overrides: Vec<ContourOverride>,
    part: Region,
    cut: Cut,
    kerf: f64,
    z: f64,
}

impl Input {
    /// The marks of `tabs` over this input.
    fn marks(&self, tabs: &JetTabsOp) -> Result<Vec<TabMark>, String> {
        let t = Some(tabs.to_sheet());
        match &self.cut {
            Cut::Plasma(p) => plasma_tab_marks(&self.loops, &self.chains, &self.overrides, &self.part, &PlasmaParams { tabs: t, ..(**p).clone() }),
            Cut::Sheet(p) => waterjet_tab_marks(&self.loops, &self.chains, &self.part, &WaterjetParams { tabs: t, ..(**p).clone() }),
        }
        .map_err(|e| e.to_string())
    }
}

/// Read the input of the operation `name` with `params` in place of its
/// own, as Generate reads it.
fn input(world: &World, name: &str, params: &OpParams) -> Result<Input, String> {
    let label = params.kind().info().label;
    let mut op = model::find_by_name(world, name)
        .and_then(|e| model::operation_of(world, &e))
        .ok_or_else(|| format!("no operation named '{name}'"))?;
    op.params = params.clone();
    let mut job = super::collect_job(world, &op, name).map_err(|e| format!("{label}: {e}"))?;
    let part = if job.material.facets.is_empty() {
        Region::empty()
    } else {
        slice::project(&job.material.facets, FOOTPRINT_SAMPLES).map_err(|e| format!("{label}: the part's silhouette is unreadable: {e}"))?
    };
    let excess = job.material.excess;
    let refused = |e: crate::machining2d::GenError| format!("{label}: {e}");
    let cut = match &job.params {
        OpParams::PlasmaProfile(p) => Cut::Plasma(Box::new(super::plasma_op::plasma_params(p, &job.tool, &job.hs, excess, job.material.file_tolerance).map_err(refused)?)),
        OpParams::WaterjetProfile(p) => Cut::Sheet(Box::new(super::waterjet_op::waterjet_params(p, &job.tool, &job.hs, excess).map_err(refused)?)),
        OpParams::LaserProfile(p) => Cut::Sheet(Box::new(super::laser_op::laser_params(p, &job.tool, &job.hs, excess).map_err(refused)?.as_sheet())),
        _ => return Err(format!("'{name}' is a {label} operation - only the Plasma, Laser and Waterjet Profiles hold tabs")),
    };
    let kerf = match &cut {
        Cut::Plasma(p) => p.kerf,
        Cut::Sheet(p) => p.kerf,
    };
    let sketch = match job.sketch_plasma.take() {
        Some(plan) => Some(plan.map_err(refused)?),
        None => None,
    };
    let (loops, chains, overrides) = match (sketch, job.contour_sel.take()) {
        (Some(plan), _) => (plan.loops, plan.chains, plan.loop_overrides),
        (None, Some(sel)) => {
            let (loops, chains, _) = sel.map_err(refused)?;
            (loops, chains, Vec::new())
        }
        (None, None) => {
            let (mut picked, mut section) = (job.picked_region.take(), job.section_z.take());
            let base = super::job::region_for_job(&mut picked, &mut section, &job.src, &job.params, &job.material, None).map_err(refused)?;
            (base.loops().to_vec(), Vec::new(), Vec::new())
        }
    };
    let z = job.hs.top.filter(|z| z.is_finite()).ok_or_else(|| format!("{label}: the sheet's top must resolve"))?;
    Ok(Input { loops, chains, overrides, part, cut, kerf, z })
}

/// The refusal of a pick that the frames cannot hold: the viewport
/// picks in the active setup's frame, the tabs are stated in the
/// operation's.
fn frame_problem(world: &World, name: &str) -> Option<String> {
    let setup = model::find_by_name(world, name).and_then(|e| model::operation_of(world, &e)).and_then(|op| op.setup);
    let active = crate::setup::active(world);
    let (view, own) = (crate::setup_align::alignment(world, active.as_deref()), crate::setup_align::alignment(world, setup.as_deref()));
    (view != own).then(|| "the part is aligned differently in the active setup - activate this operation's setup to pick its tabs".to_owned())
}

/// The stated tabs of `params`, or why there are none.
fn stated<'a>(name: &str, params: &'a OpParams) -> Result<&'a JetTabsOp, String> {
    let label = params.kind().info().label;
    match tabs_of(params) {
        None => Err(format!("'{name}' is a {label} operation - only the Plasma, Laser and Waterjet Profiles hold tabs")),
        Some(None) => Err(format!("{label}: '{name}' holds no tabs - turn on Hold with tabs first")),
        Some(Some(t)) => Ok(t),
    }
}

/// Where the tabs of the operation `name` would lie with `params`.
pub fn sheet_tabs_of(world: &World, name: &str, params: &OpParams) -> Result<SheetTabView, String> {
    let t = stated(name, params)?;
    let label = params.kind().info().label;
    let input = input(world, name, params)?;
    let marks = input.marks(t).map_err(|e| format!("{label}: the tabs cannot be laid - {e}"))?;
    Ok(SheetTabView { marks, z: input.z, half: t.width * 0.5 + input.kerf * 0.5 })
}

/// One tab pick at world `at` on the operation `name` with `params`:
/// within `max(reach, half gap)` of an automatic tab's gap middle the
/// nearest one is suppressed; anywhere else a manual tab is placed at
/// `at`. Refused by name, changing nothing, when the generator's tab
/// rule cannot hold the result.
pub fn pick_sheet_tab(world: &World, name: &str, params: &OpParams, at: [f64; 2], reach: f64) -> Result<PickedTab, String> {
    let label = params.kind().info().label;
    let t = stated(name, params)?;
    if !(at[0].is_finite() && at[1].is_finite()) {
        return Err(format!("{label}: that pick has no finite position"));
    }
    if let Some(why) = frame_problem(world, name) {
        return Err(format!("{label}: {why}"));
    }
    let input = input(world, name, params)?;
    let now = input.marks(t).map_err(|e| format!("{label}: the tabs cannot be laid - {e}"))?;
    let half = t.width * 0.5 + input.kerf * 0.5;
    let reach = if reach.is_finite() { reach.max(half) } else { half };
    let mut next_tabs = t.clone();
    let (action, number, contour, xy) = match hit(&now, Point2::new(at[0], at[1]), reach, true).and_then(|i| now.get(i)) {
        Some(m) => {
            next_tabs.suppress.push([m.at.x, m.at.y]);
            (TabPickAction::Suppressed, m.no, Some(m.contour), [m.at.x, m.at.y])
        }
        None => {
            next_tabs.at.push(at);
            next_tabs.count = u32::try_from(next_tabs.at.len()).unwrap_or(u32::MAX);
            (TabPickAction::Placed, next_tabs.at.len(), None, at)
        }
    };
    let marks = input.marks(&next_tabs).map_err(|e| {
        let u = units::of(world);
        let what = match action {
            TabPickAction::Placed => "no tab is placed",
            TabPickAction::Suppressed => "no tab is suppressed",
        };
        format!("{label}: {what} at X{} Y{} {} - {e}", units::len(xy[0], u, 3), units::len(xy[1], u, 3), u.as_str())
    })?;
    let mut next = params.clone();
    if let Some(slot) = tabs_mut(&mut next) {
        *slot = Some(next_tabs);
    }
    Ok(PickedTab { params: next, action, number, contour, xy, view: SheetTabView { marks, z: input.z, half } })
}
