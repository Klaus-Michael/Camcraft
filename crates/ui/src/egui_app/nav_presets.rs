//! #7549: the mouse mappings of the 3D view, shared with SolidCraft. A
//! person who models in SolidCraft and makes the program in CamCraft picks
//! the same mapping in both apps (Settings > Navigation).
//!
//! Provenance: the table, `NavKeys::held` and `NavPreset::mode` are ported
//! from SolidCraft's `crates/ui-egui/src/prefs.rs` (`NAV_PRESETS`, `bind`,
//! `NavPreset`) at commit feb7a6ceaafe7c436fd439ac3932cfeb60b3b636, the rev
//! CamCraft pins for the kit (MIT OR Apache-2.0, decision 655). The same
//! ids, bindings and chords; the `camcraft` row is our own. SolidCraft's
//! `touchpad` row is left out: CamCraft's own touchpad law stays (#5941).
//! The table lives in SolidCraft's app crate, not in its UI kit; a move to
//! the kit upstream would let both apps share one copy.

use crate::state::DragMode;

/// The mapping a person who never chose one gets (#7549, option a: the
/// maintainer decides). Switch it to `"fusion"` for SolidCraft's default.
pub(crate) const DEFAULT_PRESET: &str = CAMCRAFT;

/// CamCraft's own mapping: middle drag orbits, right drag pans.
pub(crate) const CAMCRAFT: &str = "camcraft";

/// OpenSCAD's mapping: a plain left drag orbits (`orbits_unbound_left`).
const OPENSCAD: &str = "openscad";

/// A mouse button that can drag the camera.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum NavButton {
    Left,
    Middle,
    Right,
}

/// Modifier keys a binding needs held (others may be held too).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct NavKeys {
    shift: bool,
    ctrl: bool,
    alt: bool,
}

impl NavKeys {
    const NONE: NavKeys = NavKeys { shift: false, ctrl: false, alt: false };
    const SHIFT: NavKeys = NavKeys { shift: true, ctrl: false, alt: false };
    const CTRL: NavKeys = NavKeys { shift: false, ctrl: true, alt: false };
    const ALT: NavKeys = NavKeys { shift: false, ctrl: false, alt: true };
    const SHIFT_ALT: NavKeys = NavKeys { shift: true, ctrl: false, alt: true };
    const SHIFT_CTRL: NavKeys = NavKeys { shift: true, ctrl: true, alt: false };

    /// All of these keys are held (Ctrl is Cmd on macOS).
    fn held(self, m: egui::Modifiers) -> bool {
        (!self.shift || m.shift) && (!self.ctrl || m.ctrl || m.command) && (!self.alt || m.alt)
    }
}

/// One camera binding: dragging `button` with `keys` held does `mode`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct NavBinding {
    button: NavButton,
    keys: NavKeys,
    mode: DragMode,
}

const fn bind(button: NavButton, keys: NavKeys, mode: DragMode) -> NavBinding {
    NavBinding { button, keys, mode }
}

/// A mouse mapping: its bindings, most specific first (the first one whose
/// button is dragged with all its keys held wins).
pub(crate) struct NavPreset {
    /// The id in the preferences file, the same as SolidCraft's.
    pub(crate) id: &'static str,
    /// The name in the Settings list.
    pub(crate) label: &'static str,
    /// What the mouse does, under the list.
    pub(crate) help: &'static str,
    /// Dragging down zooms in instead of out.
    pub(crate) reverse_drag_zoom: bool,
    /// #7558: choosing this mapping turns "Reverse zoom direction" on.
    pub(crate) reverse_wheel: bool,
    bindings: &'static [NavBinding],
    /// While the middle button drags, holding one of these buttons too does
    /// its mode instead (NX: middle + right pans, middle + left zooms).
    chords: &'static [(NavButton, DragMode)],
    /// A chord's button let go while the middle button stays down switches
    /// the rest of that middle drag to this mode (CATIA: zoom).
    pub(crate) chord_release: Option<DragMode>,
}

impl NavPreset {
    /// What dragging `button` with `mods` held does, if anything.
    pub(crate) fn mode(&self, button: NavButton, mods: egui::Modifiers) -> Option<DragMode> {
        self.bindings.iter().find(|b| b.button == button && b.keys.held(mods)).map(|b| b.mode)
    }

    /// What a middle drag does while `other` is held too, if anything.
    pub(crate) fn chord(&self, other: NavButton) -> Option<DragMode> {
        self.chords.iter().find(|(b, _)| *b == other).map(|(_, m)| *m)
    }

    /// Whether a second button held during a middle drag does something.
    pub(crate) fn has_chords(&self) -> bool {
        !self.chords.is_empty()
    }

    /// #7559: whether a left drag that no binding takes orbits: CamCraft's
    /// own mapping, as before, and OpenSCAD's, whose plain left drag orbits in
    /// SolidCraft's table too. In each other mapping shared with SolidCraft
    /// the left button moves no camera unless a binding says so, as in
    /// SolidCraft: a plain left drag draws the pick box instead.
    pub(crate) fn orbits_unbound_left(&self) -> bool {
        self.id == CAMCRAFT || self.id == OPENSCAD
    }

    /// The mouse controls in one line, for the viewport's hint line: what
    /// each button does with no key held. A button that this mapping leaves
    /// alone is not named. A plain left drag orbits in CamCraft's own mapping
    /// and in a mapping that binds it to orbit, else it draws the pick box.
    pub(crate) fn legend(&self) -> String {
        let left = if self.orbits_unbound_left() || self.mode(Left, egui::Modifiers::NONE) == Some(Orbit) {
            "orbit"
        } else {
            "box"
        };
        let mut line = format!("Mouse: left pick/{left}");
        for (button, name) in [(Middle, "middle"), (Right, "right")] {
            let word = match self.mode(button, egui::Modifiers::NONE) {
                Some(Orbit) => "orbit",
                Some(Pan) => "pan",
                Some(Zoom) => "zoom",
                None => continue,
            };
            line.extend([" · ", name, " ", word]);
        }
        line.push_str(" · wheel zoom · F fit");
        line
    }
}

/// The preset with this id; the default for `None` or an unknown id.
pub(crate) fn preset(id: Option<&str>) -> &'static NavPreset {
    let find = |id: &str| NAV_PRESETS.iter().find(|p| p.id == id);
    id.and_then(find).or_else(|| find(DEFAULT_PRESET)).unwrap_or(&OWN)
}

/// The stored id as the session keeps it: an id this build does not know
/// (a newer build wrote it) is the default, named in the note.
pub(crate) fn checked(stored: Option<String>) -> (Option<String>, Option<String>) {
    match stored {
        Some(id) if !NAV_PRESETS.iter().any(|p| p.id == id) => {
            (None, Some(format!("mouse mapping '{id}' is not known - using {}", preset(None).label)))
        }
        other => (other, None),
    }
}

use DragMode::{Orbit, Pan, Zoom};
use NavButton::{Left, Middle, Right};

/// One row with no chords.
const fn row(
    id: &'static str,
    label: &'static str,
    help: &'static str,
    bindings: &'static [NavBinding],
) -> NavPreset {
    NavPreset { id, label, help, reverse_drag_zoom: false, reverse_wheel: false, bindings, chords: &[], chord_release: None }
}

/// CamCraft's own mapping, as it was before #7549.
const OWN: NavPreset = row(
    CAMCRAFT,
    "CamCraft (Middle orbit, right pan)",
    "Middle drag orbits, right drag pans; left drag on the view orbits",
    &[bind(Middle, NavKeys::NONE, Orbit), bind(Right, NavKeys::NONE, Pan)],
);

/// The mouse mappings, in SolidCraft's order, CamCraft's own first. In
/// CamCraft's own mapping a left drag that no binding takes orbits, as
/// before. In each other mapping it draws the pick box where a box can add
/// operation geometry, and moves no camera elsewhere (#7559).
pub(crate) const NAV_PRESETS: &[NavPreset] = &[
    OWN,
    row(
        "fusion",
        "Fusion (Middle pan, Shift orbit)",
        "Middle drag pans, Shift+middle orbits, Ctrl+Shift+middle zooms, right drag orbits",
        &[
            bind(Middle, NavKeys::SHIFT_CTRL, Zoom),
            bind(Middle, NavKeys::SHIFT, Orbit),
            bind(Middle, NavKeys::NONE, Pan),
            bind(Right, NavKeys::NONE, Orbit),
        ],
    ),
    row(
        "right-drag-orbit",
        "Onshape (Right-drag orbit)",
        "Right drag orbits; middle drag or Ctrl/Cmd+right drag pans; wheel zooms",
        &[bind(Right, NavKeys::CTRL, Pan), bind(Right, NavKeys::NONE, Orbit), bind(Middle, NavKeys::NONE, Pan)],
    ),
    NavPreset {
        reverse_wheel: true,
        ..row(
            "solidworks",
            "SolidWorks (Middle orbit, Shift zoom)",
            "Middle drag orbits, Ctrl+middle pans, Shift+middle zooms, right drag orbits",
            &[
                bind(Middle, NavKeys::CTRL, Pan),
                bind(Middle, NavKeys::SHIFT, Zoom),
                bind(Middle, NavKeys::NONE, Orbit),
                bind(Right, NavKeys::NONE, Orbit),
            ],
        )
    },
    NavPreset {
        reverse_drag_zoom: true,
        ..row(
            "creo",
            "Creo (Reverse middle-drag zoom)",
            "Middle drag orbits, Shift+middle pans, Ctrl+middle drag vertically zooms (down to zoom in); scroll the wheel to zoom",
            &[bind(Middle, NavKeys::CTRL, Zoom), bind(Middle, NavKeys::SHIFT, Pan), bind(Middle, NavKeys::NONE, Orbit)],
        )
    },
    NavPreset {
        chords: &[(Left, Orbit), (Right, Orbit)],
        chord_release: Some(Zoom),
        ..row(
            "catia",
            "CATIA (Middle pan, two-button orbit)",
            "Middle drag pans; hold middle and hold left or right to orbit; let that button go with middle still held to zoom; Shift+middle orbits and Ctrl+middle zooms",
            &[bind(Middle, NavKeys::SHIFT, Orbit), bind(Middle, NavKeys::CTRL, Zoom), bind(Middle, NavKeys::NONE, Pan)],
        )
    },
    NavPreset {
        chords: &[(Right, Pan), (Left, Zoom)],
        ..row(
            "nx",
            "NX (Two-button pan and zoom)",
            "Middle drag orbits, middle + right drag or Shift+middle pans, middle + left drag or Ctrl+middle zooms; right drag leaves the camera",
            &[bind(Middle, NavKeys::SHIFT, Pan), bind(Middle, NavKeys::CTRL, Zoom), bind(Middle, NavKeys::NONE, Orbit)],
        )
    },
    row(
        "inventor",
        "Inventor (Middle pan, Ctrl zoom)",
        "Middle drag pans, Shift+middle orbits, Ctrl+middle zooms, right drag orbits",
        &[
            bind(Middle, NavKeys::SHIFT, Orbit),
            bind(Middle, NavKeys::CTRL, Zoom),
            bind(Middle, NavKeys::NONE, Pan),
            bind(Right, NavKeys::NONE, Orbit),
        ],
    ),
    row(
        "alias",
        "Alias (Shift+Alt mouse navigation)",
        "Shift+Alt+left drag orbits, Shift+Alt+middle pans, Shift+Alt+right zooms; middle drag also pans and right drag orbits",
        &[
            bind(Left, NavKeys::SHIFT_ALT, Orbit),
            bind(Middle, NavKeys::SHIFT_ALT, Pan),
            bind(Right, NavKeys::SHIFT_ALT, Zoom),
            bind(Middle, NavKeys::CTRL, Zoom),
            bind(Middle, NavKeys::NONE, Pan),
            bind(Right, NavKeys::NONE, Orbit),
        ],
    ),
    row(
        "maya",
        "Maya (Alt mouse navigation)",
        "Alt+left drag orbits, Alt+middle pans, Alt+right zooms; middle drag also pans",
        &[
            bind(Left, NavKeys::ALT, Orbit),
            bind(Middle, NavKeys::ALT, Pan),
            bind(Right, NavKeys::ALT, Zoom),
            bind(Middle, NavKeys::NONE, Pan),
        ],
    ),
    row(
        "blender",
        "Blender (Middle orbit, Shift pan)",
        "Middle drag orbits, Shift+middle pans, Ctrl+middle zooms; right drag leaves the camera alone",
        &[bind(Middle, NavKeys::SHIFT, Pan), bind(Middle, NavKeys::CTRL, Zoom), bind(Middle, NavKeys::NONE, Orbit)],
    ),
    row(
        "tinkercad",
        "Tinkercad (Right orbit, Shift pan)",
        "Right drag orbits, middle or Shift+right drag pans",
        &[bind(Right, NavKeys::SHIFT, Pan), bind(Right, NavKeys::NONE, Orbit), bind(Middle, NavKeys::NONE, Pan)],
    ),
    row(
        OPENSCAD,
        "OpenSCAD (Left-drag orbit)",
        "Left drag orbits; right or middle drag pans, Shift+right or Shift+middle drag zooms",
        // SolidCraft's plain left binding is left out: a binding with no keys
        // also matches a Ctrl/Shift drag (`NavKeys::held`), which keeps the
        // pick box (#979). The left drag orbits through
        // `orbits_unbound_left` instead.
        &[
            bind(Right, NavKeys::SHIFT, Zoom),
            bind(Middle, NavKeys::SHIFT, Zoom),
            bind(Right, NavKeys::NONE, Pan),
            bind(Middle, NavKeys::NONE, Pan),
        ],
    ),
    NavPreset {
        chords: &[(Left, Orbit), (Right, Orbit)],
        ..row(
            "freecad",
            "FreeCAD (Middle pan, two-button orbit)",
            "Middle drag pans, middle + left or middle + right drag orbits; right drag leaves the camera",
            &[bind(Middle, NavKeys::NONE, Pan)],
        )
    },
    row(
        "hfss",
        "HFSS (Alt+left pan)",
        "Alt+left drag pans, Shift+Alt+left zooms",
        &[bind(Left, NavKeys::SHIFT_ALT, Zoom), bind(Left, NavKeys::ALT, Pan)],
    ),
];
