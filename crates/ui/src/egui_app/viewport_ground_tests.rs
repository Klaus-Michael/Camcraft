//! #698 pinning: the viewport ground follows the live theme, the dark
//! column keeps the house inks byte for byte, the light ground's overlay,
//! move, wire and axis inks clear WCAG 1.4.11's 3:1 against it, and the
//! hand-tuned light set (paths, cube, hover) is pinned as chosen.
//! Provenance: our own tests over our own palettes (`ground_ink`).

use egui::Color32;

use super::colorvision::{MIN_DE00, Semantic, ink, palette_for};
use super::ground_ink::{Overlay, cube_ink, dimmed, hint_ink, light_ground, overlay_ink, text_ink_on, wire_ink};
use super::{contrast, cvd, theme::Tokens};
use camcraft_app::schema::ColorVision;

const OVERLAYS: [Overlay; 5] = [Overlay::Region, Overlay::Retract, Overlay::Cut, Overlay::Pick, Overlay::Hover];

/// WCAG 1.4.11: graphical objects need 3:1 against their ground.
const GRAPHIC: f64 = 3.0;

#[test]
fn the_light_viewport_is_light_and_the_dark_one_stays_dark() {
    assert!(light_ground(Tokens::LIGHT.viewport), "light column's viewport must read light");
    assert!(!light_ground(Tokens::DARK.viewport), "dark column's viewport must stay dark");
    assert_ne!(Tokens::LIGHT.viewport, Tokens::DARK.viewport);
    // #655: the dark ground is SolidCraft's dark viewport.
    assert_eq!(Tokens::DARK.viewport, solidcraft_theme::Tokens::dark().viewport_top);
}

#[test]
fn every_overlay_ink_clears_3_to_1_on_the_light_viewport() {
    let ground = Tokens::LIGHT.viewport;
    for o in OVERLAYS {
        let r = contrast::ratio(ink(overlay_ink(o, true)), ground);
        assert!(r >= GRAPHIC, "{o:?} on the light viewport reads {r:.2}:1, under {GRAPHIC}:1");
    }
}

#[test]
fn the_light_palette_move_inks_clear_3_to_1() {
    let p = &Semantic::OFF_LIGHT_GROUND;
    let ground = Tokens::LIGHT.viewport;
    for (name, c) in [("feed", p.feed), ("rapid", p.rapid), ("plunge", p.plunge), ("arrow", p.arrow)] {
        let r = contrast::ratio(ink(c), ground);
        assert!(r >= GRAPHIC, "{name} on the light viewport reads {r:.2}:1, under {GRAPHIC}:1");
    }
}

/// #2261: the direction arrows wear a second colour in every set: it
/// clears 3:1 on its own viewport ground and stands apart from the feed
/// it sits on for normal vision too (the remaps hold it for their eyes
/// through `must_distinguish`). The house set is the teal the maintainer
/// asked for.
#[test]
fn every_arrow_ink_reads_on_its_ground_and_apart_from_the_feed() {
    for light in [false, true] {
        let ground = if light { Tokens::LIGHT.viewport } else { Tokens::DARK.viewport };
        for mode in [ColorVision::Off, ColorVision::Protan, ColorVision::Deutan, ColorVision::Tritan] {
            let p = palette_for(mode, light);
            let r = contrast::ratio(ink(p.arrow), ground);
            assert!(r >= GRAPHIC, "{mode:?} light {light}: the arrow reads {r:.2}:1");
            let wide = |c: [f32; 3]| [f64::from(c[0]), f64::from(c[1]), f64::from(c[2])];
            let d = cvd::seen_apart(wide(p.arrow), wide(p.feed), ColorVision::Off);
            assert!(d >= MIN_DE00, "{mode:?} light {light}: arrow/feed CIEDE2000 {d:.1}");
        }
    }
    assert_eq!(Semantic::OFF.arrow, [0.10, 0.78, 0.82], "teal on the dark ground");
    assert_eq!(Semantic::OFF_LIGHT_GROUND.arrow, [0.00, 0.42, 0.47], "deep teal on the light ground");
}

#[test]
fn the_light_palette_is_the_hand_tuned_set() {
    // Chosen on screen with the reporter (#698): a deep feed green, the
    // rapid blue and plunge red measured off their hand-drawn strokes,
    // and saturated boundary roles (these trade 3:1 for hue; see the
    // decision note).
    let p = &Semantic::OFF_LIGHT_GROUND;
    assert_eq!(p.feed, [0.08, 0.36, 0.12]);
    assert_eq!(p.rapid, [0.05, 0.05, 0.12]);
    assert_eq!(p.plunge, [0.90, 0.13, 0.13]);
    assert_eq!(p.bound_include, [0.10, 0.80, 1.00]);
    assert_eq!(p.bound_exclude, [1.00, 0.20, 0.70]);
    assert_eq!(p.bound_open, [1.00, 0.65, 0.05]);
}

#[test]
fn a_dimmed_path_fades_toward_a_light_ground_and_darkens_on_a_dark_one() {
    let red = [0.90, 0.13, 0.13];
    assert_eq!(dimmed(red, 1.0, Tokens::LIGHT.viewport), red, "a selected path is untouched");
    assert_eq!(dimmed(red, 0.45, Tokens::DARK.viewport), [0.90 * 0.45, 0.13 * 0.45, 0.13 * 0.45]);
    let faded = dimmed(red, 0.45, Tokens::LIGHT.viewport);
    let g = Tokens::LIGHT.viewport;
    let ground = [g.r(), g.g(), g.b()].map(|c| f32::from(c) / 255.0);
    for i in 0..3 {
        let (lo, hi) = (red[i].min(ground[i]), red[i].max(ground[i]));
        assert!(faded[i] >= lo && faded[i] <= hi, "channel {i} lies between the ink and the ground");
    }
    assert!(faded[0] > faded[1] + 0.2, "the faded red is still red: {faded:?}");
}

/// Relative luminance of an ink, for "darker than" between surfaces.
fn lum(c: Color32) -> f64 {
    contrast::luma(c)
}

#[test]
fn the_light_cube_sits_a_step_under_the_viewport_with_darker_edges() {
    let k = cube_ink(true);
    let ground = Tokens::LIGHT.viewport;
    assert_eq!(k.rim, Tokens::LIGHT.border, "light rim uses border token");
    assert_ne!(k.button_hover, k.button, "a hovered button is not the idle button");
    for (what, c) in [("glyph_on", k.glyph_on), ("glyph_off", k.glyph_off)] {
        let r = contrast::ratio(c, k.button);
        assert!(r >= GRAPHIC, "{what} on the light bar button reads {r:.2}:1");
    }
    let r = contrast::ratio(k.hint, ground);
    assert!(r >= contrast::BODY, "the corner hint reads {r:.2}:1 on the light viewport");
    for m in k.marker {
        assert!(contrast::ratio(m, ground) >= GRAPHIC, "the tool marker reads on the light viewport");
    }
}

#[test]
fn the_dark_cube_wears_the_kit_surfaces_and_keeps_its_inks() {
    // #5425: the surfaces are the kit's tokens; the inks stay the cube
    // keys of the token table, byte for byte.
    let (k, t) = (cube_ink(false), Tokens::DARK);
    assert_eq!(k.rim, super::theme::with_alpha(t.border, super::ground_ink::DARK_RIM_ALPHA), "a quiet rim");
    assert_eq!((k.button, k.button_hover), (t.field_bg, t.field_hover), "kit control fills");
    assert_eq!(k.hint, Color32::from_white_alpha(200));
    assert_eq!(k.marker, [Color32::from_gray(225), Color32::from_gray(240), Color32::WHITE]);
    assert!(!k.outline_buttons);
    assert!(contrast::ratio(k.glyph_on, k.button) >= GRAPHIC, "active glyph reads on dark button");
    assert!(contrast::ratio(k.glyph_off, k.button) >= GRAPHIC, "idle glyph reads on dark button");
}

#[test]
fn the_dark_disc_is_darker_than_the_viewport_ground() {
    let k = cube_ink(false);
    assert!(lum(k.bar) < lum(Tokens::DARK.viewport), "the dark bar sits under the ground");
    let l = cube_ink(true);
    assert_eq!(l.rim, Tokens::LIGHT.border, "the light rim uses the border token");
    assert_ne!(k.bar, l.bar, "light and dark bars are distinct");
}

#[test]
fn light_hover_is_solidcraft_s_hover_with_dark_ink_and_dark_too() {
    let light = Tokens::LIGHT.visuals();
    // #655: SolidCraft's hover fill, in both themes.
    assert_eq!(Tokens::LIGHT.field_hover, solidcraft_theme::Tokens::light().hover);
    assert_eq!(light.widgets.hovered.weak_bg_fill, Tokens::LIGHT.field_hover);
    let r = contrast::ratio(light.widgets.hovered.fg_stroke.color, light.widgets.hovered.weak_bg_fill);
    assert!(r >= contrast::BODY, "light hover ink reads {r:.2}:1");
    // Title bars wear the window fill, never egui's dark default grey.
    assert_eq!(light.widgets.open.weak_bg_fill, Tokens::LIGHT.ink_alt);
    let dark = Tokens::DARK.visuals();
    assert_eq!(dark.widgets.hovered.weak_bg_fill, Tokens::DARK.field_hover);
    let r = contrast::ratio(dark.widgets.hovered.fg_stroke.color, dark.widgets.hovered.weak_bg_fill);
    assert!(r >= contrast::BODY, "dark hover ink reads {r:.2}:1");
}

#[test]
fn the_light_wireframe_and_axis_inks_clear_3_to_1() {
    let ground = Tokens::LIGHT.viewport;
    let r = contrast::ratio(ink(wire_ink(true)), ground);
    assert!(r >= GRAPHIC, "light wire reads {r:.2}:1");
    for (rgb, _) in crate::interact::AXES_LIGHT {
        let r = contrast::ratio(ink(rgb), ground);
        assert!(r >= GRAPHIC, "light axis reads {r:.2}:1");
    }
}

#[test]
fn the_dark_ground_keeps_the_house_inks() {
    assert_eq!(overlay_ink(Overlay::Region, false), [0.95, 0.58, 0.15]);
    assert_eq!(overlay_ink(Overlay::Retract, false), [0.40, 0.70, 0.95]);
    assert_eq!(overlay_ink(Overlay::Cut, false), [0.90, 0.35, 0.30]);
    assert_eq!(overlay_ink(Overlay::Pick, false), [0.72, 0.44, 0.86]);
    assert_eq!(overlay_ink(Overlay::Hover, false), [1.0, 0.85, 0.40]);
    assert_eq!(wire_ink(false), [0.72, 0.76, 0.82]);
    assert_eq!(palette_for(ColorVision::Off, false), &Semantic::OFF);
}

/// #4209: each line-colour const that stays now reads a row of the
/// line-ink table, and the move kinds are verdict rows; each keeps the
/// number it was written as. The overlay inks are pinned above.
#[test]
fn each_line_colour_const_keeps_its_value_after_the_table_move() {
    use crate::interact as i;
    for (name, got, want) in [
        ("CLEARANCE_RGB", i::CLEARANCE_RGB, [0.55, 0.60, 0.68]),
        ("RETRACT_RGB", i::RETRACT_RGB, [0.40, 0.70, 0.95]),
        ("OFF.feed", Semantic::OFF.feed, [0.20, 0.85, 0.35]),
        ("OFF.rapid", Semantic::OFF.rapid, [0.95, 0.95, 0.95]),
        ("OFF.plunge", Semantic::OFF.plunge, [0.92, 0.30, 0.25]),
        ("SKETCH_RGB", crate::sketch_overlay::SKETCH_RGB, [0.35, 0.85, 0.95]),
        ("OPEN_END_RGB", crate::sketch_overlay::OPEN_END_RGB, [0.95, 0.25, 0.80]),
        ("ENVELOPE_RGB", crate::work_envelope::ENVELOPE_RGB, [0.35, 0.55, 0.70]),
        ("wire_ink(dark)", wire_ink(false), [0.72, 0.76, 0.82]),
        ("wire_ink(light)", wire_ink(true), [0.20, 0.23, 0.28]),
        ("RowHover(dark)", overlay_ink(Overlay::RowHover, false), [1.00, 0.25, 0.75]),
        ("RowHover(light)", overlay_ink(Overlay::RowHover, true), [0.85, 0.00, 0.50]),
    ] {
        assert_eq!(got, want, "{name}");
    }
    assert_eq!(crate::align_pick_viz::PICK_RGB8, [184, 112, 219]);
}

#[test]
fn every_mode_wears_its_light_set_on_a_light_ground() {
    assert_eq!(palette_for(ColorVision::Off, true), &Semantic::OFF_LIGHT_GROUND);
    assert_eq!(palette_for(ColorVision::Protan, true), &Semantic::RED_GREEN_LIGHT_GROUND);
    assert_eq!(palette_for(ColorVision::Deutan, true), &Semantic::RED_GREEN_LIGHT_GROUND);
    assert_eq!(palette_for(ColorVision::Tritan, true), &Semantic::TRITAN_LIGHT_GROUND);
    for mode in ColorVision::ALL {
        assert_eq!(palette_for(mode, false), super::colorvision::palette(mode), "{mode:?} dark is unchanged");
    }
}

/// The reviewer's case on PR #838: a colour-vision user on the light
/// theme must not get unreadable lines. Each remap's light set keeps
/// every must-distinguish pair apart for its own eye(s) (the M13.4
/// CIEDE2000 floor) and every line ink clears 3:1 on the ground.
#[test]
fn the_light_colour_vision_sets_pass_the_cvd_gate_and_clear_3_to_1() {
    let wide = |c: [f32; 3]| [f64::from(c[0]), f64::from(c[1]), f64::from(c[2])];
    let ground = Tokens::LIGHT.viewport;
    for mode in [ColorVision::Protan, ColorVision::Deutan, ColorVision::Tritan] {
        let p = palette_for(mode, true);
        for (name, a, b) in p.must_distinguish() {
            let d = cvd::seen_apart(wide(a), wide(b), mode);
            assert!(d >= MIN_DE00, "{mode:?} light {name}: CIEDE2000 {d:.1} < {MIN_DE00}");
        }
        for (name, c) in [
            ("feed", p.feed),
            ("rapid", p.rapid),
            ("plunge", p.plunge),
            ("arrow", p.arrow),
            ("bound include", p.bound_include),
            ("bound exclude", p.bound_exclude),
            ("bound open", p.bound_open),
        ] {
            let r = contrast::ratio(ink(c), ground);
            assert!(r >= GRAPHIC, "{mode:?} light {name} reads {r:.2}:1 on the light viewport");
        }
    }
}

#[test]
fn the_dark_title_bar_wears_the_header_ground() {
    // #655: SolidCraft's model - title bars on the header ground, body ink.
    let dark = Tokens::DARK.visuals();
    assert_eq!(dark.widgets.open.weak_bg_fill, Tokens::DARK.ink_alt);
    assert_eq!(dark.widgets.open.fg_stroke.color, Tokens::DARK.text);
}

/// #5231: the hint line under the Display pill reads at the body tier
/// (4.5:1) on the viewport ground, in both built-in themes, and also when a
/// table's viewport ground does not match its own hint ink (a light table
/// with a dark viewport, a dark table with a light one).
#[test]
fn the_hint_line_reads_at_the_body_tier_on_the_viewport_ground() {
    let mut cases = vec![("dark", Tokens::DARK), ("light", Tokens::LIGHT)];
    let mut light_on_dark = Tokens::LIGHT;
    light_on_dark.viewport = Tokens::DARK.viewport;
    let mut dark_on_light = Tokens::DARK;
    dark_on_light.viewport = Tokens::LIGHT.viewport;
    cases.push(("light table, dark viewport", light_on_dark));
    cases.push(("dark table, light viewport", dark_on_light));
    for (what, t) in cases {
        let ink = hint_ink(&t);
        assert_eq!(ink.a(), 255, "{what}: the hint ink is opaque over the ground");
        let r = contrast::ratio(ink, t.viewport);
        assert!(r >= contrast::BODY, "{what}: the hint reads {r:.2}:1 on the viewport ground");
    }
    // The built-in tables keep their own hint inks.
    assert_eq!(hint_ink(&Tokens::LIGHT), Tokens::LIGHT.viewport_hint);
}

/// The line inks that the shell draws as text on the 3D view, as the
/// draw sites take them: the height planes' `overlay_ink` and
/// `CLEARANCE_RGB` (`interact::height_planes`) and the axis set
/// (`interact::axes`), for a ground.
fn text_line_inks(light: bool) -> Vec<(&'static str, [f32; 3])> {
    let axes = if light { crate::interact::AXES_LIGHT } else { crate::interact::AXES_DARK };
    vec![
        ("Clearance", crate::interact::CLEARANCE_RGB),
        ("Retract", overlay_ink(Overlay::Retract, light)),
        ("Top", overlay_ink(Overlay::Region, light)),
        ("Bottom", overlay_ink(Overlay::Cut, light)),
        ("axis X", axes[0].0),
        ("axis Y", axes[1].0),
        ("axis Z", axes[2].0),
    ]
}

/// #5545: every text on the 3D view clears the body tier (4.5:1) against
/// the viewport ground of each built-in table, from tokens only.
#[test]
fn every_viewport_text_ink_clears_the_body_tier_on_both_builtins() {
    for (name, t) in [("dark", &Tokens::DARK), ("light", &Tokens::LIGHT)] {
        let light = light_ground(t.viewport);
        for (what, rgb) in text_line_inks(light) {
            let r = contrast::ratio(text_ink_on(rgb, t.viewport), t.viewport);
            assert!(r >= contrast::BODY, "{name} {what} reads {r:.2}:1 on the viewport ground");
        }
        let r = contrast::ratio(hint_ink(t), t.viewport);
        assert!(r >= contrast::BODY, "{name} hint reads {r:.2}:1 on the viewport ground");
    }
}

/// The live shell's label inks are the ones the test walks: the height
/// planes of the seeded document, on the live (dark) table.
#[test]
fn the_live_plane_label_inks_are_in_the_walked_set() {
    let mut sh = crate::state::State::new();
    super::world::seed(&mut sh);
    sh.drain_actions();
    let walked: Vec<[f32; 3]> = text_line_inks(light_ground(Tokens::DARK.viewport)).into_iter().map(|(_, c)| c).collect();
    for plane in crate::interact::height_planes(&sh) {
        assert!(walked.contains(&plane.rgb), "{} wears an ink outside the walked set", plane.name);
    }
}

#[test]
fn a_viewport_text_ink_that_already_reads_is_left_alone() {
    let ground = Tokens::DARK.viewport;
    let retract = crate::interact::RETRACT_RGB;
    let kept = text_ink_on(retract, ground);
    assert_eq!(kept, Color32::from_rgb(0x66, 0xB2, 0xF2), "the dark house ink is not touched");
}

#[test]
fn a_viewport_text_ink_that_fails_moves_toward_the_readable_pole() {
    // The clearance grey was made for the dark ground; on the light one it read 2.2:1.
    let ground = Tokens::LIGHT.viewport;
    let raw = ink(crate::interact::CLEARANCE_RGB);
    assert!(contrast::ratio(raw, ground) < contrast::BODY, "the raw grey fails on the light ground");
    let fixed = text_ink_on(crate::interact::CLEARANCE_RGB, ground);
    assert!(contrast::ratio(fixed, ground) >= contrast::BODY);
    assert!(lum(fixed) < lum(raw), "darker, away from the light ground");
}

/// A degenerate ground still ends: the blend stops at the pole.
#[test]
fn text_ink_ends_on_a_mid_grey_ground() {
    let ground = Color32::from_gray(128);
    let out = text_ink_on([0.5, 0.5, 0.5], ground);
    assert_ne!(out, ground, "the ink left the ground colour");
    assert!(contrast::ratio(out, ground) >= contrast::BODY, "the better pole reaches the body tier here");
}

/// #5964: a kit theme drives the chrome, never the viewport ground. Its
/// viewport is the built-in table's of the same ground, so every move,
/// arrow, overlay and wire ink - fixed sets, chosen by that ground - reads
/// on it exactly as on the built-in table, in each colour-vision mode, and
/// clears 3:1 wherever it does there (SolidCraft 95's own teal viewport
/// dropped a rapid move to 1.3:1).
#[test]
fn every_kit_theme_keeps_the_built_in_viewport_ground() {
    super::theme_files::install();
    let kit = super::theme_files::kit_themes();
    assert!(!kit.is_empty(), "the kit's themes are installed");
    for k in kit {
        let light = light_ground(k.tokens.viewport);
        let built_in = if light { Tokens::LIGHT } else { Tokens::DARK };
        assert_eq!(k.tokens.viewport, built_in.viewport, "{}: the viewport ground is the built-in one", k.id);
        assert_eq!(light, contrast::light_ground(k.tokens.ink), "{}: one ground for the CAM groups and the inks", k.id);
        for mode in [ColorVision::Off, ColorVision::Protan, ColorVision::Deutan, ColorVision::Tritan] {
            let p = palette_for(mode, light);
            let mut inks: Vec<(String, [f32; 3])> = vec![
                ("feed".into(), p.feed),
                ("rapid".into(), p.rapid),
                ("plunge".into(), p.plunge),
                ("arrow".into(), p.arrow),
                ("wire".into(), wire_ink(light)),
            ];
            inks.extend(OVERLAYS.iter().map(|o| (format!("{o:?}"), overlay_ink(*o, light))));
            for (name, c) in inks {
                let here = contrast::ratio(ink(c), k.tokens.viewport);
                let there = contrast::ratio(ink(c), built_in.viewport);
                assert!(here >= there.min(GRAPHIC), "{} {mode:?}: {name} reads {here:.2}:1", k.id);
            }
        }
    }
}
