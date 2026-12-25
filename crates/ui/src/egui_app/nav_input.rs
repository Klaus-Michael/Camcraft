//! #7549: the 3D view's mouse buttons follow the chosen mouse mapping
//! (`nav_presets`). The shell's pointer law (`shell::viewport_panel`) asks
//! here what a middle or right press, a left drag and a two-button middle
//! drag do. A latched viewport-bar tool and direct touch keep their own law
//! (#5941): the shell does not ask here for them.
//!
//! Provenance: our own code. The chord and chord-release behaviour follows
//! SolidCraft's `crates/ui-egui/src/navigation.rs` (the `chord`,
//! `nav_chord_release` and `chord_latched` steps of its drag handling) at
//! commit feb7a6ceaafe7c436fd439ac3932cfeb60b3b636 (MIT OR Apache-2.0).

use super::nav_presets::{self, NavButton, NavPreset};
use crate::state::{DragMode, State};

/// #7558: the mouse wheel and zoom law of the 3D view.
pub(crate) mod wheel;
/// #7558: the arrow and page keys of the 3D view.
pub(crate) mod keys;

/// The mapping in force.
pub(crate) fn preset_of(state: &State) -> &'static NavPreset {
    nav_presets::preset(state.mouse_mapping.as_deref())
}

/// A middle drag in work: the mode its press chose, and whether a chord
/// button was held during it (CATIA's release-to-zoom). View state only.
#[derive(Clone, Copy, Debug, Default)]
struct MiddleDrag {
    base: Option<DragMode>,
    latched: bool,
}

fn middle_id() -> egui::Id {
    egui::Id::unique("camcraft-nav-middle-drag")
}

/// A middle or right press over the view: start the drag that the mapping
/// binds to that button and the keys held. A button with no binding starts
/// no drag.
pub(crate) fn press(ctx: &egui::Context, state: &mut State, mid_press: bool, right_press: bool) {
    let mods = ctx.input(|i| i.modifiers);
    let preset = preset_of(state);
    if mid_press {
        let base = preset.mode(NavButton::Middle, mods);
        ctx.data_mut(|d| d.insert_temp(middle_id(), MiddleDrag { base, latched: false }));
        state.drag = base;
    }
    if right_press && let Some(mode) = preset.mode(NavButton::Right, mods) {
        state.drag = Some(mode);
    }
}

/// What a left drag past the click travel does when no tool owns it: the
/// mapping's left binding for the keys held, or `None` when the mapping has
/// none (the shell then keeps its own law: the pick box or an orbit).
pub(crate) fn left_binding(ctx: &egui::Context, state: &State) -> Option<DragMode> {
    let mods = ctx.input(|i| i.modifiers);
    preset_of(state).mode(NavButton::Left, mods)
}

/// What a left drag past the click travel starts, when no tool owns it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LeftDrag {
    /// The pick box (#979).
    Box,
    /// This camera move.
    Camera(DragMode),
    /// Nothing: the left button moves no camera in this mapping (#7559).
    Nothing,
}

/// #7559: the left-drag law. The mapping's left binding wins. Then a
/// Ctrl/Shift drag draws the pick box where a box can add operation
/// geometry (#979). In CamCraft's own mapping (and OpenSCAD's) any other
/// left drag orbits, as before. In each other mapping shared with SolidCraft
/// a plain left drag draws the box where a box can add geometry and moves no
/// camera elsewhere, as in SolidCraft.
pub(crate) fn left_drag(ctx: &egui::Context, state: &State, mods: crate::interact::Mods) -> LeftDrag {
    if let Some(mode) = left_binding(ctx, state) {
        return LeftDrag::Camera(mode);
    }
    if crate::box_pick::armed(state, mods) {
        return LeftDrag::Box;
    }
    if preset_of(state).orbits_unbound_left() {
        LeftDrag::Camera(DragMode::Orbit)
    } else if crate::box_pick::armed_plain(state) {
        LeftDrag::Box
    } else {
        LeftDrag::Nothing
    }
}

/// Whether a left press now belongs to a middle drag's chord, so it must
/// not start a pick (NX, CATIA, FreeCAD).
pub(crate) fn left_is_chord(ctx: &egui::Context, state: &State) -> bool {
    let middle = ctx.input(|i| i.pointer.button_down(egui::PointerButton::Middle));
    middle && state.nav_tool.is_none() && preset_of(state).chord(NavButton::Left).is_some()
}

/// Once a frame, after the releases: while the middle button drags, a
/// second button held switches the drag to the mapping's chord, and letting
/// it go goes back to the middle drag's own mode (or, in CATIA, to its
/// release mode). Does nothing for a mapping without chords, for a latched
/// tool or under touch.
pub(crate) fn chord(ctx: &egui::Context, state: &mut State, touch: bool) {
    let (middle, left, right) = ctx.input(|i| {
        let p = &i.pointer;
        (
            p.button_down(egui::PointerButton::Middle),
            p.button_down(egui::PointerButton::Primary) || p.button_pressed(egui::PointerButton::Primary),
            p.button_down(egui::PointerButton::Secondary) || p.button_pressed(egui::PointerButton::Secondary),
        )
    });
    let preset = preset_of(state);
    let Some(mut drag) = ctx.data(|d| d.get_temp::<MiddleDrag>(middle_id())) else { return };
    if !middle || touch || state.nav_tool.is_some() || !preset.has_chords() {
        if !middle {
            ctx.data_mut(|d| d.remove::<MiddleDrag>(middle_id()));
        }
        return;
    }
    let held = if right {
        preset.chord(NavButton::Right)
    } else if left {
        preset.chord(NavButton::Left)
    } else {
        None
    };
    if held.is_some() && preset.chord_release.is_some() {
        drag.latched = true;
    }
    let release = preset.chord_release.filter(|_| drag.latched);
    state.drag = held.or(release).or(drag.base);
    ctx.data_mut(|d| d.insert_temp(middle_id(), drag));
}

/// Move the camera for one frame of a drag. Creo's mapping zooms in on a
/// downward drag; a latched zoom tool keeps the usual direction.
pub(crate) fn drag(state: &mut State, mode: DragMode, motion: egui::Vec2) {
    match mode {
        DragMode::Orbit => state.cam.orbit(motion.x, motion.y),
        DragMode::Pan => state.cam.pan(motion.x, motion.y),
        DragMode::Zoom => {
            // #7558: the wheel's reverse setting flips the drag too, so with
            // Creo's own flip the two cancel.
            let reverse = (state.nav_tool.is_none() && preset_of(state).reverse_drag_zoom) != state.wheel.zoom_reverse;
            let sign = if reverse { 1.0 } else { -1.0 };
            state.cam.zoom(sign * motion.y * 0.05);
        }
    }
}
