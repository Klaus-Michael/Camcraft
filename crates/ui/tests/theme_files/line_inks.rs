//! The viewport line inks are in the token table (#4209): the grid, the
//! heights planes, the overlays, the sketch and envelope lines and the
//! edge inks keep the values that their plain-number consts had before
//! the move, on a dark and on a light viewport ground, in each built-in
//! theme and in each colour-vision mode. They stay ours: no theme-file
//! key sets them.
//! Provenance: our own tests over our own ink table; the expected numbers
//! are the literals of the consts before the move.
//!
//! A module of the `theme_files` suite (#3187: no new test binary).

use camcraft_app::schema::ColorVision;
use camcraft_ui::egui_app::colorvision::palette_for;
use camcraft_ui::egui_app::ground_ink::{Overlay, light_ground, overlay_ink, wire_ink};
use camcraft_ui::egui_app::theme::{LineInks, Tokens};
use camcraft_ui::egui_app::theme_files as tf;

/// The consts of `interact.rs`, `sketch_overlay.rs`, `work_envelope.rs`,
/// `boundary_viz.rs`, `align_pick_viz.rs`, `colorvision.rs` and the dark
/// arms of `ground_ink::overlay_ink`, before the move.
const DARK: LineInks = LineInks {
    grid_fade: [0.09, 0.10, 0.12],
    grid_minor: [0.16, 0.17, 0.20],
    grid_major: [0.23, 0.25, 0.29],
    region: [0.95, 0.58, 0.15],
    clearance: [0.55, 0.60, 0.68],
    retract: [0.40, 0.70, 0.95],
    cut: [0.90, 0.35, 0.30],
    pick: [0.72, 0.44, 0.86],
    pick8: [184, 112, 219],
    sketch: [0.35, 0.85, 0.95],
    open_end: [0.95, 0.25, 0.80],
    envelope: [0.35, 0.55, 0.70],
    machine: [0.50, 0.56, 0.62],
    hover: [1.0, 0.85, 0.40],
    row_hover: [1.00, 0.25, 0.75],
    edge_dark: [0.06, 0.07, 0.09],
    edge_wire: [0.72, 0.76, 0.82],
};

/// The light arms of `overlay_ink` and `EDGE_WIRE_LIGHT` (#698); each
/// other row had no light value and keeps the dark one.
const LIGHT: LineInks = LineInks {
    region: [0.70, 0.35, 0.00],
    retract: [0.05, 0.40, 0.75],
    cut: [0.70, 0.12, 0.10],
    pick: [0.45, 0.15, 0.62],
    hover: [0.70, 0.40, 0.00],
    row_hover: [0.85, 0.00, 0.50],
    edge_wire: [0.20, 0.23, 0.28],
    ..DARK
};

const OVERLAYS: [Overlay; 6] = [
    Overlay::Region,
    Overlay::Retract,
    Overlay::Cut,
    Overlay::Pick,
    Overlay::Hover,
    Overlay::RowHover,
];

/// What `overlay_ink` drew for an overlay, read from an expected set.
fn want(o: Overlay, set: &LineInks) -> [f32; 3] {
    match o {
        Overlay::Region => set.region,
        Overlay::Retract => set.retract,
        Overlay::Cut => set.cut,
        Overlay::Pick => set.pick,
        Overlay::Hover => set.hover,
        Overlay::RowHover => set.row_hover,
    }
}

#[test]
fn each_line_ink_keeps_its_value_in_the_token_table() {
    assert_eq!(LineInks::DARK_GROUND, DARK, "the dark-ground line inks");
    assert_eq!(LineInks::LIGHT_GROUND, LIGHT, "the light-ground line inks");
    assert_eq!(*LineInks::for_ground(false), DARK);
    assert_eq!(*LineInks::for_ground(true), LIGHT);
}

#[test]
fn each_theme_draws_the_line_inks_of_its_ground() {
    for (name, t, light) in [
        ("DARK", Tokens::DARK, false),
        ("LIGHT", Tokens::LIGHT, true),
        ("CLASSIC_DARK", Tokens::CLASSIC_DARK, false),
        ("CLASSIC_LIGHT", Tokens::CLASSIC_LIGHT, true),
    ] {
        assert_eq!(
            light_ground(t.viewport),
            light,
            "{name}: the ground reads {}",
            if light { "light" } else { "dark" }
        );
        let set = if light { LIGHT } else { DARK };
        for o in OVERLAYS {
            assert_eq!(
                overlay_ink(o, light_ground(t.viewport)),
                want(o, &set),
                "{name}: {o:?}"
            );
        }
        assert_eq!(
            wire_ink(light_ground(t.viewport)),
            set.edge_wire,
            "{name}: the wire"
        );
    }
}

#[test]
fn each_colour_vision_mode_keeps_the_edge_inks_of_its_gate() {
    for mode in ColorVision::ALL {
        for light in [false, true] {
            let pairs = palette_for(mode, light).must_distinguish();
            let edge = pairs
                .iter()
                .find(|p| p.0 == "selected/plain edge")
                .map(|p| p.2);
            let wire = pairs
                .iter()
                .find(|p| p.0 == "selected/plain wire")
                .map(|p| p.2);
            assert_eq!(
                edge,
                Some(DARK.edge_dark),
                "{mode:?}, light {light}: the shaded edge"
            );
            assert_eq!(
                wire,
                Some(DARK.edge_wire),
                "{mode:?}, light {light}: the wire"
            );
            // The overlay inks do not follow the mode: one set per ground.
            let set = if light { LIGHT } else { DARK };
            for o in OVERLAYS {
                assert_eq!(overlay_ink(o, light), want(o, &set), "{mode:?}: {o:?}");
            }
        }
    }
}

#[test]
fn no_theme_key_sets_a_line_ink() {
    for key in [
        "grid_fade",
        "grid_minor",
        "grid_major",
        "region",
        "clearance",
        "retract",
        "cut",
        "pick",
        "pick8",
        "sketch",
        "open_end",
        "envelope",
        "machine",
        "row_hover",
        "edge_dark",
        "edge_wire",
    ] {
        let text = format!(
            r##"{{"format":"camcraft-theme/1","descriptor":{{"name":"L"}},"base":"dark","colors":{{"{key}":"#123456"}}}}"##
        );
        let err = tf::parse_text(&text, "line").err().unwrap_or_default();
        assert!(
            err.contains(&format!("unknown token \"{key}\"")),
            "{key}: the line inks stay ours: {err}"
        );
    }
}
