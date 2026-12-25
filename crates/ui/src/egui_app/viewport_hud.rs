//! The viewport's corner furniture: SolidCraft's view compass (top-right) and the bottom
//! control bar (`viewport_bar`, #1198), replacing the view cube (#5963).
//!
//! Provenance: the view compass is the SolidCraft UI kit's own component
//! (`solidcraft_ui_kit::view_compass`, used with the maintainers' permission, decision
//! 655-solidcraft-ui-kit); the camera it drives and the layout arithmetic are our own code.
//!
//! `Hud::new` lays the compass and the bar out from the pane rect alone - deterministic, so the
//! pointer layer and the tests agree on every pixel. `draw` shows the kit's compass with the
//! camera's own axes and returns what the person chose; `apply` turns that into the camera
//! command (the toolbar's own press door, so the command table stays the one place a view
//! action is named). A drag on the compass orbits the camera, exactly as a drag in the
//! viewport does. Everything it changes is view state (state.rs: never saved, not a command
//! of the document).

pub(crate) use super::viewport_bar::Nav;
#[cfg(test)]
pub(crate) use super::viewport_bar::pick_through_label;
use super::viewport_bar;
use super::viewport_toolbar;
use crate::state::State;
use crate::viewport::Camera;
use solidcraft_ui_kit::view_compass::{self, Compass, Drag, ViewAction, ViewAxes};

/// Side of the compass's pick footprint. A pane too small to host the furniture (narrow
/// docked window, the tiny harness before layout) gets no hud at all - the viewport keeps
/// every gesture it had.
pub(crate) const COMPASS_PX: f32 = 108.0;
const MARGIN: f32 = 10.0;
/// The kit's compass circle is 49.5 points in radius: a press inside it is the compass's.
const COMPASS_RADIUS: f32 = 49.5;

/// The narrowest pane that hosts the furniture: the wider of the compass and the ribbon,
/// plus the margin on each side.
#[must_use]
pub(crate) fn min_width() -> f32 {
    COMPASS_PX.max(viewport_bar::COMPACT_W) + 2.0 * MARGIN
}

pub(crate) struct Hud {
    /// The pick footprint: a click outside it never reaches the compass. The compass is
    /// centred on it.
    pub compass: egui::Rect,
    /// The bottom control ribbon (`viewport_bar`), grey background.
    pub bar: egui::Rect,
    nav: Vec<(Nav, egui::Rect)>,
    /// The upper Move / Rotate strip inside `bar`, when a handle mode is on.
    pub controls: Option<egui::Rect>,
}

impl Hud {
    /// Corner furniture of `pane`, or None when the pane is too small: the compass
    /// top-right and the control ribbon along the bottom. Pure arithmetic on the rect.
    #[cfg(test)]
    #[must_use]
    pub fn new(pane: egui::Rect) -> Option<Hud> {
        Self::with_controls(pane, false)
    }

    /// Corner furniture with optional expanded Move / Rotate strip in `bar`.
    #[must_use]
    pub fn with_controls(pane: egui::Rect, expanded: bool) -> Option<Hud> {
        Self::with_items(pane, expanded, &viewport_toolbar::DEFAULT)
    }

    /// The furniture with the person's toolbar buttons (#5892): the bar is
    /// as wide as its buttons, or the Display button alone when they do not fit.
    #[must_use]
    pub fn with_items(pane: egui::Rect, expanded: bool, items: &[Nav]) -> Option<Hud> {
        if pane.width() < min_width() || pane.height() < 260.0 {
            return None;
        }
        let compass = egui::Rect::from_min_size(
            egui::pos2(pane.max.x - MARGIN - COMPASS_PX, pane.min.y + MARGIN),
            egui::vec2(COMPASS_PX, COMPASS_PX),
        );
        let n = items.len();
        let base = viewport_bar::bar_rect_for(pane, n);
        let bar = viewport_bar::panel_rect_for(pane, expanded, n);
        let nav = viewport_bar::buttons_for(base, items);
        let controls = expanded.then(|| viewport_bar::controls_rect(bar));
        Some(Hud { compass, bar, nav, controls })
    }

    #[must_use]
    pub fn contains(&self, p: egui::Pos2) -> bool {
        self.compass.contains(p) || self.bar.contains(p)
    }

    /// True over the painted nav buttons (for the hand cursor; the kit's compass sets its own).
    #[must_use]
    pub fn nav_contains(&self, p: egui::Pos2) -> bool {
        self.nav.iter().any(|(_, r)| r.contains(p))
    }

    /// Where a nav button lives in this layout - the probes the
    /// gesture tests use to aim a click at one without recomputing the
    /// arithmetic, and the anchor of the Display menu (#2818).
    #[must_use]
    pub fn nav_rect(&self, kind: Nav) -> egui::Rect {
        self.nav
            .iter()
            .find(|(k, _)| *k == kind)
            .map_or(egui::Rect::ZERO, |(_, r)| *r)
    }

    /// The compass's centre: the pick footprint's centre.
    #[must_use]
    pub fn centre(&self) -> egui::Pos2 {
        self.compass.center()
    }

    /// #7556: true over the turn-around button, a widget of its own: the pane is not hovered there,
    /// yet the kit acts on that button only while it is handed the pointer.
    #[must_use]
    pub fn on_turn_button(&self, p: egui::Pos2) -> bool {
        egui::Rect::from_center_size(self.centre() + egui::vec2(37.0, -37.0), egui::vec2(18.0, 18.0)).contains(p)
    }

    /// True when `p` is on the compass circle (a press there may start an orbit).
    #[must_use]
    fn on_compass(&self, p: egui::Pos2) -> bool {
        p.distance(self.centre()) <= COMPASS_RADIUS
    }
}

/// The camera's own axes as the kit's compass poses them.
#[must_use]
pub(crate) fn view_axes(cam: &Camera) -> ViewAxes {
    let (right, up, fwd) = cam.view_basis();
    ViewAxes {
        right: [right.0, right.1, right.2],
        up: [up.0, up.1, up.2],
        back: [-fwd.0, -fwd.1, -fwd.2],
    }
}

/// The toolbar button of a standard view whose eye direction is `d`.
fn nav_of_dir(d: [f64; 3]) -> Option<Nav> {
    [Nav::Front, Nav::Back, Nav::Left, Nav::Right, Nav::Top, Nav::Bottom].into_iter().find(|k| {
        viewport_toolbar::view_dir(*k).is_some_and(|v| (0..3).all(|i| (v[i] - d[i]).abs() < 1e-9))
    })
}

/// A press on the nav buttons, resolved and dispatched - the pointer layer's single door into
/// the furniture. True = consumed: a press on the compass is the compass's (its own widgets
/// answer it while it is drawn), so it never arms a viewport gesture.
pub(crate) fn click(state: &mut State, h: &Hud, p: egui::Pos2) -> bool {
    for (kind, r) in &h.nav {
        if r.contains(p) {
            viewport_toolbar::press(state, *kind);
            return true;
        }
    }
    h.contains(p)
}

/// What the compass chose, run as the toolbar's own command: a tip looks along its axis
/// (a second click on the view that is already there turns to the opposite side, as the
/// tip's hover text says), Home reframes the document in the isometric view, the turn-around button
/// turns the view half a turn.
pub(crate) fn apply(state: &mut State, action: ViewAction) {
    match action {
        ViewAction::Snap { direction, .. } => {
            let eye = view_axes(&state.cam).back;
            let same = (0..3).map(|i| eye[i] * direction[i]).sum::<f64>() > 0.999;
            let d = if same { direction.map(|v| -v) } else { direction };
            if let Some(kind) = nav_of_dir(d) {
                viewport_toolbar::press(state, kind);
            }
        }
        ViewAction::Home => viewport_toolbar::press(state, Nav::Frame),
        ViewAction::TurnAround => turn_around(state),
    }
}

/// #7556: the half turn about the up axis of the orbit frame, as the compass button of SolidCraft.
fn turn_around(state: &mut State) {
    let yaw = state.cam.yaw + std::f64::consts::PI;
    let yaw = if yaw > std::f64::consts::PI { yaw - std::f64::consts::TAU } else { yaw };
    state.cam = state.cam.oriented(yaw, state.cam.pitch);
}

/// The tip's hover text mentions holding Shift to snap only when a drag here snaps: it does not
/// (the viewport's own orbit has no snap), so the hint stays off.
const SNAP_HINT: bool = false;

/// Install what the kit's compass draws from, once per process: the icon set (its Home
/// chip) with the shell's one text catalog (its hover texts, `layout/kit_text.rs`) and
/// SolidCraft's code-drawn glyphs (its axis ends).
fn ensure_kit_host() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        super::layout::ensure_kit_icons();
        solidcraft_look::glyphs::install();
    });
}

/// Show the furniture. `hover` (the pointer, when it may act on the hud) lights the compass
/// tip a click would take. Returns the compass's choice, which the caller runs with
/// [`apply`]; a drag on the compass orbits `state.cam` here, as a viewport drag does.
pub(crate) fn draw(
    ui: &mut egui::Ui,
    h: &Hud,
    state: &mut State,
    hover: Option<egui::Pos2>,
    font: egui::FontId,
) -> Option<ViewAction> {
    ensure_kit_host();
    let id = ui.scope_id().with("view_compass_drag");
    let mut drag: Drag = ui.data_mut(|d| d.get_temp(id)).unwrap_or_default();
    let may_start = hover.is_some() && state.drag.is_none();
    let orbit = view_compass::orbit(ui, &mut drag, may_start, |p| h.on_compass(p));
    ui.data_mut(|d| d.insert_temp(id, drag));
    if let Some(step) = orbit.step {
        // The kit's step is pointer travel in points; the camera takes the same.
        state.cam.orbit(step.dx as f32, step.dy as f32);
    }
    let compass = Compass {
        clip: h.compass,
        centre: h.centre(),
        axes: view_axes(&state.cam),
        hover: hover.filter(|p| h.compass.contains(*p)),
        orbiting: orbit.orbiting,
        snap_hint: SNAP_HINT,
        home_label: "Home".to_owned(),
        turn_around_label: Some("Turn around".to_owned()),
    };
    let action = view_compass::show(ui, &compass);
    let ink = super::ground_ink::hint_ink(&super::theme::current());
    // #5495: the caption under the compass names the WCS and the view.
    let max_w = 2.0 * (MARGIN + COMPASS_PX * 0.5);
    let text = caption::caption_fit(state, &state.cam, max_w, |t| {
        ui.painter().layout_no_wrap(t.to_owned(), font.clone(), ink).size().x
    });
    ui.painter().text(
        egui::pos2(h.centre().x, h.centre().y + COMPASS_RADIUS + 2.0),
        egui::Align2::CENTER_TOP,
        text,
        font,
        ink,
    );
    viewport_bar::draw(ui, h.bar, &h.nav, state, hover);
    action
}

#[path = "compass_caption.rs"]
pub(crate) mod caption;

#[cfg(test)]
#[path = "viewport_hud_tests.rs"]
mod tests;
