//! One active viewport collector across setup, model and operation actions.
//! The collector that collects owns the viewport gestures (#5866): it
//! declares which ones it takes, and the click lock and the box select ask
//! it here instead of keeping their own lists of drafts.
//! Provenance: our own UI draft ownership rule (#4565 review, #5866).

use crate::state::State;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Collector {
    Axis,
    Plane,
    Wcs,
    Points,
    Cylinder,
    Origin,
    Locate,
    ModelAlign,
    TiltFace,
    StartExit,
    HolePick,
    SheetTabs,
    Text,
    WireSync,
    WcsAnchor,
    WcsCircle,
    Boundary,
    Measure,
}

pub(crate) const ALL: [Collector; 18] = [
    Collector::Axis,
    Collector::Plane,
    Collector::Wcs,
    Collector::Points,
    Collector::Cylinder,
    Collector::Origin,
    Collector::Locate,
    Collector::ModelAlign,
    Collector::TiltFace,
    Collector::StartExit,
    Collector::HolePick,
    Collector::SheetTabs,
    Collector::Text,
    Collector::WireSync,
    Collector::WcsAnchor,
    Collector::WcsCircle,
    Collector::Boundary,
    Collector::Measure,
];

/// A left-button gesture in the viewport.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Gesture {
    /// A click: one pick.
    Click,
    /// A Ctrl/Shift drag that would draw the box select. The box only
    /// adds to the open operation's machining geometry (`box_pick`).
    BoxDrag,
}

impl Collector {
    /// Does this collector take viewport picks now? A paused or disarmed
    /// draft does not (a Start/Exit pick off its Leads tab is paused).
    fn collecting(self, state: &State) -> bool {
        match self {
            Collector::Axis => crate::axis_pick::collecting(state),
            Collector::Plane => crate::plane_pick::collecting(state),
            Collector::Wcs => crate::wcs_pick::collecting(state),
            Collector::Points => state.points_pick.is_some(),
            Collector::Cylinder => crate::cylinder_pick::collecting(state),
            Collector::Origin => crate::origin_pick::collecting(state),
            Collector::Locate => state.locate_pick.is_some(),
            Collector::ModelAlign => crate::model_align_pick::collecting(state),
            Collector::TiltFace => crate::tilt_face_pick::collecting(state),
            Collector::StartExit => crate::start_exit_pick::collecting(state),
            Collector::HolePick => crate::hole_pick::collecting(state),
            Collector::SheetTabs => crate::sheet_tab_pick::collecting(state),
            Collector::Text => state.text_pick_collecting(),
            Collector::WireSync => state.wire_sync.armed,
            Collector::WcsAnchor => state.wcs_ui.pick_anchor,
            Collector::WcsCircle => state.wcs_ui.pick_circle,
            Collector::Boundary => state.boundary_pick.is_some(),
            Collector::Measure => crate::measure_pick::collecting(state),
        }
    }

    /// The gestures this collector takes. Every collector takes a click
    /// (`pick_at` routes it to the draft first). None takes the box drag:
    /// the box writes the operation's machining geometry, which is not a
    /// collector's draft, so while one collects the drag orbits instead.
    pub(crate) fn accepts(self, gesture: Gesture) -> bool {
        match gesture {
            Gesture::Click => true,
            Gesture::BoxDrag => false,
        }
    }
}

/// The collector that collects now, if any.
pub(crate) fn current(state: &State) -> Option<Collector> {
    ALL.into_iter().find(|c| c.collecting(state))
}

/// Does the collector that collects now take `gesture`? `None` when no
/// collector collects: the ordinary operation pick (and its tab lock) decides.
pub(crate) fn owner_accepts(state: &State, gesture: Gesture) -> Option<bool> {
    current(state).map(|c| c.accepts(gesture))
}

/// Retire incompatible drafts before an action starts collecting. Keep the
/// chosen draft so actions that support resuming keep their previous picks.
pub(crate) fn activate(state: &mut State, next: Collector) {
    if next != Collector::Axis {
        crate::axis_pick::disarm(state);
    }
    if next != Collector::Plane {
        crate::plane_pick::disarm(state);
    }
    if next != Collector::Wcs {
        crate::wcs_pick::disarm(state);
    }
    if next != Collector::Points {
        state.points_pick = None;
    }
    if next != Collector::Cylinder {
        state.cylinder_pick = None;
    }
    if next != Collector::Origin {
        state.origin_pick = None;
    }
    if next != Collector::Locate {
        crate::locate_pick::disarm(state);
    }
    if next != Collector::ModelAlign {
        state.model_align = None;
    }
    if next != Collector::TiltFace {
        crate::tilt_face_pick::disarm(state);
    }
    if next != Collector::StartExit {
        crate::start_exit_pick::disarm(state);
    }
    if next != Collector::HolePick {
        crate::hole_pick::disarm(state);
    }
    if next != Collector::SheetTabs {
        crate::sheet_tab_pick::disarm(state);
    }
    if next != Collector::Text && let Some(draft) = &mut state.sketch_ui.text {
        draft.picking = false;
    }
    if next != Collector::WireSync {
        crate::wire_sync_pick::disarm(state);
    }
    if next != Collector::WcsAnchor {
        state.wcs_ui.pick_anchor = false;
    }
    if next != Collector::WcsCircle {
        state.wcs_ui.pick_circle = false;
    }
    if next != Collector::Boundary {
        state.boundary_pick = None;
    }
    if next != Collector::Measure {
        crate::measure_pick::disarm(state);
    }
}

/// Start collecting an operation boundary through the same ownership guard.
pub(crate) fn arm_boundary(state: &mut State, target: crate::state::BoundaryPick) {
    activate(state, Collector::Boundary);
    state.boundary_pick = Some(target);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn arm(state: &mut State, collector: Collector) {
        match collector {
            Collector::Axis => {
                crate::axis_pick::arm(state, "Setup1", camcraft_app::pick::InPlaneAxis::X)
            }
            Collector::Plane => crate::plane_pick::arm(state, "Setup1"),
            Collector::Wcs => crate::wcs_pick::arm(state, "Setup1"),
            Collector::Points => crate::points_pick::arm(state, "Setup1"),
            Collector::Cylinder => crate::cylinder_pick::arm(state, "Setup1"),
            Collector::Origin => crate::origin_pick::arm(state, "Setup1"),
            Collector::Locate => crate::locate_pick::arm(state, "vise", Some("Block")),
            Collector::ModelAlign => crate::model_align_pick::arm(state, "Block"),
            Collector::TiltFace => crate::tilt_face_pick::arm(state),
            Collector::StartExit => {
                crate::start_exit_pick::arm(state, crate::start_exit_pick::StartExitRole::Start)
            }
            Collector::HolePick => crate::hole_pick::arm(state),
            Collector::SheetTabs => crate::sheet_tab_pick::arm(state),
            Collector::Text => {
                activate(state, collector);
                state.start_text_profile();
                state.sketch_ui.text.as_mut().expect("text draft").picking = true;
            }
            Collector::WireSync => crate::wire_sync_pick::arm(state),
            Collector::WcsAnchor => crate::wcs_circle_pick::arm_anchor(state),
            Collector::WcsCircle => crate::wcs_circle_pick::arm_circle(state),
            Collector::Boundary => arm_boundary(state, crate::state::BoundaryPick::Include),
            Collector::Measure => crate::measure_pick::arm(state),
        }
    }

    fn active(state: &State, collector: Collector) -> bool {
        match collector {
            Collector::Axis => state
                .axis_pick
                .as_ref()
                .is_some_and(|d| d.picking.is_some()),
            Collector::Plane => state.plane_pick.as_ref().is_some_and(|d| d.picking),
            Collector::Wcs => state.wcs_pick.as_ref().is_some_and(|d| d.picking),
            Collector::Points => state.points_pick.is_some(),
            Collector::Cylinder => state.cylinder_pick.as_ref().is_some_and(|d| d.picking),
            Collector::Origin => state.origin_pick.as_ref().is_some_and(|d| d.picking),
            Collector::Locate => state.locate_pick.is_some(),
            Collector::ModelAlign => state.model_align.as_ref().is_some_and(|d| d.picking),
            Collector::TiltFace => state.tilt_face.as_ref().is_some_and(|d| d.picking),
            Collector::StartExit => state.op_ui.start_exit_pick.is_some(),
            Collector::HolePick => state.op_ui.picks.holes,
            Collector::SheetTabs => state.op_ui.picks.sheet_tabs,
            Collector::Text => state.text_pick_collecting(),
            Collector::WireSync => state.wire_sync.armed,
            Collector::WcsAnchor => state.wcs_ui.pick_anchor,
            Collector::WcsCircle => state.wcs_ui.pick_circle,
            Collector::Boundary => state.boundary_pick.is_some(),
            Collector::Measure => crate::measure_pick::collecting(state),
        }
    }

    #[test]
    fn each_pick_action_retires_every_other_collector() {
        let mut state = State::new();
        for previous in ALL {
            for next in ALL {
                arm(&mut state, previous);
                arm(&mut state, next);
                for candidate in ALL {
                    assert_eq!(
                        active(&state, candidate),
                        candidate == next,
                        "only the newly armed action collects"
                    );
                }
            }
        }
    }

    #[test]
    fn every_collector_takes_clicks_and_no_collector_takes_the_box_drag() {
        for c in ALL {
            assert!(c.accepts(Gesture::Click), "{c:?} takes clicks");
            assert!(!c.accepts(Gesture::BoxDrag), "{c:?} leaves the box drag to the camera");
        }
        let state = State::new();
        assert_eq!(current(&state), None, "nothing collects in a fresh state");
        assert_eq!(owner_accepts(&state, Gesture::BoxDrag), None);
    }
}
