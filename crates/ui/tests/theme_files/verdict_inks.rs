//! The verdict palettes are in the token table (#1120): the six
//! colour-vision sets and the house text inks keep the values that
//! `colorvision.rs` and `ground_ink.rs` wrote before the move. They stay
//! ours: no theme-file key sets them.
//! Provenance: our own tests over our own palette table; the expected
//! numbers are the literals of the two files before the move.
//!
//! A module of the `theme_files` suite (#3187: no new test binary).

use camcraft_ui::egui_app::colorvision::{Semantic, TextInks, palette_for};
use camcraft_ui::egui_app::theme_files as tf;
use camcraft_app::schema::ColorVision;
use egui::Color32;

const HOUSE: TextInks = TextInks {
    warn: Color32::from_rgb(255, 143, 0),
    error: Color32::from_rgb(0xFF, 0x59, 0x59),
    missing: Color32::from_rgb(0xB8, 0xB8, 0xC8),
};

/// #655 (sn3ro's pre-check, finding 4, and its follow-up): the house
/// inks on a light panel - SolidCraft's light `surface_ink`, `form_error`
/// and `icon`.
const HOUSE_LIGHT: TextInks = TextInks {
    warn: Color32::from_rgb(164, 80, 0),
    error: Color32::from_rgb(161, 52, 44),
    missing: Color32::from_rgb(70, 78, 92),
};

/// #7557: SolidCraft's `sel_face` (76, 127, 203) and `sel_edge`
/// (0, 127, 255) as display floats. The rows held the rest amber and its
/// remaps before; the selection is not a verdict colour any more.
const SEL_FACE: [f32; 3] = [76.0 / 255.0, 127.0 / 255.0, 203.0 / 255.0];
const SEL_EDGE: [f32; 3] = [0.0, 127.0 / 255.0, 1.0];

/// #7557: the rapid inks moved off the selection blue.
const RAPID_DARK: [f32; 3] = [0.95, 0.95, 0.95];
const RAPID_LIGHT: [f32; 3] = [0.05, 0.05, 0.12];

/// #8695: the faded rapids of the operations that are not selected, off the selection blue
/// and the grey of the part.
const OTHERS_DARK: [f32; 3] = [1.00, 0.90, 0.60];
const OTHERS_LIGHT: [f32; 3] = [0.45, 0.30, 0.00];

const OFF: Semantic = Semantic {
    clean: [0.42, 0.50, 0.62],
    rest: [0.98, 0.72, 0.20],
    gouge: [0.90, 0.18, 0.14],
    unjudged: [0.45, 0.46, 0.48],
    feed: [0.20, 0.85, 0.35],
    rapid: RAPID_DARK,
    rapid_others: OTHERS_DARK,
    plunge: [0.92, 0.30, 0.25],
    arrow: [0.10, 0.78, 0.82],
    select_hot: SEL_FACE,
    select_warm: SEL_EDGE,
    bound_include: [0.20, 0.75, 0.95],
    bound_exclude: [0.92, 0.25, 0.60],
    bound_open: [0.98, 0.62, 0.12],
    text_dark: HOUSE,
    text_light: HOUSE_LIGHT,
};

const RED_GREEN: Semantic = Semantic {
    clean: [0.42, 0.50, 0.62],
    rest: [0.98, 0.85, 0.20],
    gouge: [0.75, 0.10, 0.10],
    unjudged: [0.80, 0.80, 0.80],
    feed: [0.95, 0.85, 0.25],
    rapid: RAPID_DARK,
    rapid_others: OTHERS_DARK,
    plunge: [0.75, 0.30, 0.00],
    arrow: [0.00, 0.70, 0.85],
    select_hot: SEL_FACE,
    select_warm: SEL_EDGE,
    bound_include: [0.60, 0.50, 0.50],
    bound_exclude: [0.95, 0.90, 0.30],
    bound_open: [0.70, 0.55, 0.20],
    text_dark: TextInks {
        warn: Color32::from_rgb(255, 230, 51),
        error: Color32::from_rgb(204, 140, 255),
        missing: Color32::from_rgb(255, 230, 51),
    },
    text_light: TextInks {
        warn: Color32::from_rgb(140, 77, 0),
        error: Color32::from_rgb(140, 0, 217),
        missing: Color32::from_rgb(140, 77, 0),
    },
};

const TRITAN: Semantic = Semantic {
    clean: [0.42, 0.50, 0.62],
    rest: [1.00, 0.45, 0.70],
    gouge: [0.80, 0.05, 0.05],
    unjudged: [0.80, 0.80, 0.80],
    feed: [0.20, 0.85, 0.35],
    rapid: RAPID_DARK,
    rapid_others: OTHERS_DARK,
    plunge: [0.92, 0.30, 0.25],
    arrow: [0.60, 0.65, 0.70],
    select_hot: SEL_FACE,
    select_warm: SEL_EDGE,
    bound_include: [0.35, 0.90, 0.95],
    bound_exclude: [0.90, 0.15, 0.20],
    bound_open: [0.95, 0.75, 0.75],
    text_dark: TextInks {
        warn: Color32::from_rgb(77, 217, 217),
        error: Color32::from_rgb(255, 128, 128),
        missing: Color32::from_rgb(77, 217, 217),
    },
    text_light: TextInks {
        warn: Color32::from_rgb(0, 107, 107),
        error: Color32::from_rgb(179, 0, 26),
        missing: Color32::from_rgb(0, 107, 107),
    },
};

const OFF_LIGHT_GROUND: Semantic = Semantic {
    feed: [0.08, 0.36, 0.12],
    rapid: RAPID_LIGHT,
    rapid_others: OTHERS_LIGHT,
    plunge: [0.90, 0.13, 0.13],
    arrow: [0.00, 0.42, 0.47],
    bound_include: [0.10, 0.80, 1.00],
    bound_exclude: [1.00, 0.20, 0.70],
    bound_open: [1.00, 0.65, 0.05],
    ..OFF
};

const RED_GREEN_LIGHT_GROUND: Semantic = Semantic {
    feed: [0.55, 0.42, 0.00],
    rapid: [0.35, 0.36, 0.38],
    rapid_others: OTHERS_LIGHT,
    plunge: [0.22, 0.08, 0.00],
    arrow: [0.00, 0.45, 0.75],
    bound_include: [0.05, 0.00, 0.50],
    bound_exclude: [0.55, 0.42, 0.00],
    bound_open: [0.10, 0.10, 0.10],
    ..RED_GREEN
};

const TRITAN_LIGHT_GROUND: Semantic = Semantic {
    feed: [0.08, 0.36, 0.12],
    rapid: [0.05, 0.05, 0.12],
    rapid_others: OTHERS_LIGHT,
    plunge: [0.90, 0.13, 0.13],
    arrow: [0.40, 0.05, 0.80],
    bound_include: [0.00, 0.30, 0.35],
    bound_exclude: [0.80, 0.05, 0.10],
    bound_open: [0.30, 0.15, 0.15],
    ..TRITAN
};

#[test]
fn each_colour_vision_palette_keeps_its_values_in_the_token_table() {
    assert_eq!(TextInks::HOUSE, HOUSE, "the house text inks");
    assert_eq!(TextInks::HOUSE_LIGHT, HOUSE_LIGHT, "the house text inks on a light panel");
    for (name, got, want) in [
        ("OFF", Semantic::OFF, OFF),
        ("RED_GREEN", Semantic::RED_GREEN, RED_GREEN),
        ("TRITAN", Semantic::TRITAN, TRITAN),
        ("OFF_LIGHT_GROUND", Semantic::OFF_LIGHT_GROUND, OFF_LIGHT_GROUND),
        ("RED_GREEN_LIGHT_GROUND", Semantic::RED_GREEN_LIGHT_GROUND, RED_GREEN_LIGHT_GROUND),
        ("TRITAN_LIGHT_GROUND", Semantic::TRITAN_LIGHT_GROUND, TRITAN_LIGHT_GROUND),
    ] {
        assert_eq!(got, want, "{name}");
    }
    // Each mode on each ground still wears the same set.
    for (mode, dark, light) in [
        (ColorVision::Off, OFF, OFF_LIGHT_GROUND),
        (ColorVision::Protan, RED_GREEN, RED_GREEN_LIGHT_GROUND),
        (ColorVision::Deutan, RED_GREEN, RED_GREEN_LIGHT_GROUND),
        (ColorVision::Tritan, TRITAN, TRITAN_LIGHT_GROUND),
    ] {
        assert_eq!(*palette_for(mode, false), dark, "{mode:?} on a dark viewport");
        assert_eq!(*palette_for(mode, true), light, "{mode:?} on a light viewport");
    }
}

#[test]
fn no_theme_key_sets_a_verdict_colour() {
    for key in ["clean", "rest", "gouge", "unjudged", "feed", "rapid", "plunge", "select_hot", "bound_include", "text_dark", "warn", "error", "missing"] {
        let text = format!(r##"{{"format":"camcraft-theme/1","descriptor":{{"name":"V"}},"base":"dark","colors":{{"{key}":"#123456"}}}}"##);
        let err = tf::parse_text(&text, "verdict").err().unwrap_or_default();
        assert!(err.contains(&format!("unknown token \"{key}\"")), "{key}: the verdict colours stay ours: {err}");
    }
}

/// #655 (sn3ro's pre-check, finding 4, and its follow-up): the warning,
/// refusal and missing-reference inks are body text (the stale line, the
/// refusal lines, the missing chip's label), so each house ink of each
/// built-in theme reads at 4.5:1 on the grounds the pages sit on, and
/// egui's warn and error slots carry the same inks. On the light panel
/// the old literals read 2.2, 3.0 and 1.9:1.
#[test]
fn the_house_text_inks_read_as_body_text_on_both_themes() {
    use camcraft_ui_kit::contrast;
    use camcraft_ui_kit::theme::Tokens;
    let off = palette_for(ColorVision::Off, false);
    for (name, t) in [("dark", Tokens::DARK), ("light", Tokens::LIGHT)] {
        let inks = off.text_on(t.ink);
        assert_eq!(t.visuals().warn_fg_color, inks.warn, "{name}: egui's warn slot is the house warn");
        if name == "light" {
            // The dark theme keeps egui's own error slot (pure red).
            assert_eq!(t.visuals().error_fg_color, inks.error, "{name}: egui's error slot is the house error");
        }
        for (role, c) in [("warning", inks.warn), ("error", inks.error), ("missing", inks.missing)] {
            // The dark header is left out: the house red reads 4.06:1 there,
            // and SolidCraft's own dark error 3.98:1 (decision 655 note).
            let grounds: &[(&str, egui::Color32)] = if name == "light" {
                &[("ink", t.ink), ("ink_alt", t.ink_alt), ("field", t.field_bg)]
            } else {
                &[("ink", t.ink), ("field", t.field_bg)]
            };
            for &(ground, bg) in grounds {
                let r = contrast::ratio(c, bg);
                assert!(r >= contrast::BODY, "{name}: {role} text on {ground} reads {r:.2}:1");
            }
        }
    }
}
