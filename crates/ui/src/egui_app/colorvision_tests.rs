//! M13.4, the ColorVision law: under each remap every must-distinguish
//! pair keeps a CIEDE2000 distance of at least `MIN_DE00` as that eye
//! sees it (Machado 2009 simulation), both built-in token tables still
//! pass the WCAG readability gate through that eye, Off is the house
//! palette exactly, and the pick rides the command law (undo puts the
//! previous mode back; a refused mode never enters the history).
//! Provenance: our own tests over our own palettes.

use camcraft_app::commands::{color_vision_of, theme_of};
use camcraft_app::schema::ThemeRef;
use camcraft_app::schema::ColorVision;

use super::colorvision::{self, MIN_DE00, Semantic};
use super::{contrast, cvd, theme::Tokens};
use crate::state::{CommandKind, State};

const REMAPS: [ColorVision; 3] = [ColorVision::Protan, ColorVision::Deutan, ColorVision::Tritan];

fn wide(c: [f32; 3]) -> [f64; 3] {
    [f64::from(c[0]), f64::from(c[1]), f64::from(c[2])]
}

#[test]
fn every_remap_keeps_each_must_distinguish_pair_apart() {
    for mode in REMAPS {
        for (name, a, b) in colorvision::palette(mode).must_distinguish() {
            let d = cvd::seen_apart(wide(a), wide(b), mode);
            assert!(d >= MIN_DE00, "{mode:?} {name}: CIEDE2000 {d:.1} < {MIN_DE00}");
        }
        let (_, weakest) = colorvision::weakest_pair(mode);
        assert!(weakest >= MIN_DE00, "{mode:?}: weakest pair {weakest:.1}");
    }
}

/// The remaps are not decoration: the house palette, seen by each
/// deficient eye, has a pair under the floor that the remap lifts
/// (deutan's feed/plunge is the textbook green/red collapse).
#[test]
fn the_house_palette_needs_the_remap() {
    let off = Semantic::OFF;
    let d = cvd::seen_apart(wide(off.feed), wide(off.plunge), ColorVision::Deutan);
    assert!(d < MIN_DE00, "deutan feed/plunge on the house palette reads {d:.1}");
    let rg = colorvision::palette(ColorVision::Deutan);
    assert!(cvd::seen_apart(wide(rg.feed), wide(rg.plunge), ColorVision::Deutan) >= MIN_DE00);
}

#[test]
fn both_built_in_tables_read_through_every_eye() {
    for mode in ColorVision::ALL {
        for (col, t) in [("dark", Tokens::DARK), ("light", Tokens::LIGHT)] {
            let seen = colorvision::seen_tokens(&t, mode);
            assert_eq!(contrast::readable(&seen), None, "{mode:?} {col}");
            assert_eq!(colorvision::gate(mode, &t), None, "{mode:?} {col}: the gate admits it");
            // The selection line still stands off its strip for that eye.
            let d = cvd::seen_apart(
                [f64::from(t.selection_stroke.r()) / 255.0, f64::from(t.selection_stroke.g()) / 255.0, f64::from(t.selection_stroke.b()) / 255.0],
                [f64::from(t.ink_alt.r()) / 255.0, f64::from(t.ink_alt.g()) / 255.0, f64::from(t.ink_alt.b()) / 255.0],
                mode,
            );
            assert!(d >= MIN_DE00, "{mode:?} {col}: selection_stroke/ink_alt {d:.1}");
        }
    }
}

/// Off changes nothing: the palette is the literals the shaders and
/// the rings carried before M13.4, the token table is its own image,
/// and a fresh world is Off.
#[test]
fn off_is_the_house_look_exactly() {
    let off = colorvision::palette(ColorVision::Off);
    assert_eq!(*off, Semantic::OFF);
    assert_eq!(off.clean, [0.42, 0.50, 0.62]);
    assert_eq!(off.rest, [0.98, 0.72, 0.20]);
    assert_eq!(off.gouge, [0.90, 0.18, 0.14]);
    assert_eq!(off.unjudged, [0.45, 0.46, 0.48]);
    // #7557: the selection is no longer the rest amber; it is SolidCraft's
    // `sel_face` (76, 127, 203) and `sel_edge` (0, 127, 255).
    assert_eq!(colorvision::ink(off.select_hot), egui::Color32::from_rgb(76, 127, 203));
    assert_eq!(colorvision::ink(off.select_warm), egui::Color32::from_rgb(0, 127, 255));
    assert_eq!(off.feed, [0.20, 0.85, 0.35]);
    assert_eq!(off.rapid, [0.95, 0.95, 0.95], "#7557: apart from the selection blue");
    assert_eq!(off.plunge, [0.92, 0.30, 0.25]);
    assert_eq!(colorvision::ink(off.rest), egui::Color32::from_rgb(250, 184, 51));
    assert_eq!(colorvision::ink(off.gouge), egui::Color32::from_rgb(230, 46, 36));
    for t in [Tokens::DARK, Tokens::LIGHT] {
        assert_eq!(colorvision::seen_tokens(&t, ColorVision::Off), t);
    }
    assert_eq!(color_vision_of(&State::new().session_prefs), ColorVision::Off);
}

/// The pick is queued and gated, then worn; since #877 it is the
/// user's preference, so it is not on the history: undo leaves it, and
/// re-picking the live mode changes nothing.
#[test]
fn switching_is_a_preference_outside_undo() {
    let mut state = State::new();
    let run = |state: &mut State, k: CommandKind| {
        state.pending.push_back(k);
        state.drain_actions();
    };
    run(&mut state, CommandKind::SelectColorVision(ColorVision::Protan));
    assert_eq!(color_vision_of(&state.session_prefs), ColorVision::Protan);
    assert!(state.status.contains("Protanopia"), "{}", state.status);
    run(&mut state, CommandKind::SelectColorVision(ColorVision::Tritan));
    assert_eq!(color_vision_of(&state.session_prefs), ColorVision::Tritan);
    run(&mut state, CommandKind::Undo);
    assert_eq!(color_vision_of(&state.session_prefs), ColorVision::Tritan, "undo leaves the mode");
    run(&mut state, CommandKind::SelectColorVision(ColorVision::Tritan));
    assert_eq!(color_vision_of(&state.session_prefs), ColorVision::Tritan, "a re-pick changes nothing");
    run(&mut state, CommandKind::SelectColorVision(ColorVision::Off));
    assert_eq!(color_vision_of(&state.session_prefs), ColorVision::Off);
}

fn rgb(c: egui::Color32) -> [f64; 3] {
    [f64::from(c.r()) / 255.0, f64::from(c.g()) / 255.0, f64::from(c.b()) / 255.0]
}

/// The M13.4 owed item: the page's warning / error / missing text inks
/// are remapped too. Under each remap, on each built-in table, every ink
/// reads at body contrast on both page grounds as that eye sees them,
/// and error vs warning vs body text keep the separation floor.
#[test]
fn every_remap_keeps_warning_and_error_text_readable_and_apart() {
    for mode in REMAPS {
        for (col, t) in [("dark", Tokens::DARK), ("light", Tokens::LIGHT)] {
            assert_eq!(text_failures(mode, col, &t), Vec::<String>::new());
        }
    }
}

/// The colour-vision text gate of one table under one remap: each failing
/// check by name (WCAG body tier for the warning, refusal and missing inks
/// on both page grounds; CIEDE2000 `MIN_DE00` for the text pairs).
fn text_failures(mode: ColorVision, col: &str, t: &Tokens) -> Vec<String> {
    let mut out = Vec::new();
    if let Some(why) = colorvision::text_gate(mode, t) {
        out.push(format!("{mode:?} {col}: {why}"));
    }
    let inks = colorvision::palette(mode).text_on(t.ink);
    for c in [inks.warn, inks.error, inks.missing] {
        for bg in [t.ink, t.ink_alt] {
            let r = contrast::ratio(colorvision::seen_ink(c, mode), colorvision::seen_ink(bg, mode));
            if r < contrast::BODY {
                out.push(format!("{mode:?} {col}: {c:?} on {bg:?} reads {r:.2}:1"));
            }
        }
    }
    for (name, a, b) in colorvision::palette(mode).text_pairs(t) {
        let d = cvd::seen_apart(rgb(a), rgb(b), mode);
        if d < MIN_DE00 {
            out.push(format!("{mode:?} {col} {name}: CIEDE2000 {d:.1}"));
        }
    }
    out
}

/// #5964: the colour-vision gate holds on every theme the switcher can
/// wear. Dark, Light and each committed theme file clear it under each
/// remap; each kit theme reads in Off, and under a remap it either clears
/// the gate or the shell refuses to wear it there, by name, keeping the
/// current look (no kit colour is changed locally).
#[test]
fn every_theme_clears_the_colour_vision_gate() {
    use super::theme_files;
    theme_files::install();
    let mut house: Vec<(String, Tokens)> = vec![("dark".into(), Tokens::DARK), ("light".into(), Tokens::LIGHT)];
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/themes");
    let (files, _) = theme_files::discover(&dir);
    assert!(files.len() >= 2, "the committed theme files are found in {dir:?}");
    for path in files {
        let theme = theme_files::load(&path).unwrap_or_else(|e| panic!("{e}"));
        house.push((path.display().to_string(), theme.tokens));
    }
    let mut failures = Vec::new();
    for mode in REMAPS {
        for (col, t) in &house {
            failures.extend(text_failures(mode, col, t));
        }
    }
    assert!(failures.is_empty(), "{} failures:\n{}", failures.len(), failures.join("\n"));

    let kit = theme_files::kit_themes();
    let refused = theme_files::builtin_refusals().len();
    assert_eq!(kit.len() + refused, solidcraft_look::themes::BUILTIN.len(), "every kit theme is listed or refused");
    let ctx = egui::Context::default();
    for k in kit {
        assert_eq!(colorvision::gate(ColorVision::Off, &k.tokens), None, "{} reads in Off", k.id);
        for mode in REMAPS {
            let mut state = State::new();
            camcraft_app::commands::color_vision_set(&mut state.session_prefs, mode);
            super::theme::set_current(&Tokens::DARK);
            pick(&mut state, ThemeRef::Named(k.id.clone()));
            state.sync_theme(&ctx);
            if colorvision::gate(mode, &k.tokens).is_none() {
                assert_eq!(theme_of(&state.session_prefs), ThemeRef::Named(k.id.clone()), "{} picked under {mode:?}", k.id);
                assert_eq!(super::theme::current(), k.tokens, "{} worn under {mode:?}", k.id);
            } else {
                // Refused at the pick: nothing is set, the look stays,
                // and the refusal is on the Issues card, by name.
                assert_eq!(theme_of(&state.session_prefs), ThemeRef::Dark, "{} not set under {mode:?}", k.id);
                assert_eq!(super::theme::current(), Tokens::DARK, "{} not worn under {mode:?}", k.id);
                let Some((_, why)) = &state.feedback else { panic!("{} under {mode:?}: no refusal", k.id) };
                assert!(why.starts_with("theme not selected: "), "{}: {why}", k.id);
                assert_eq!(color_vision_of(&state.session_prefs), mode, "the remap stays");
            }
        }
    }
}

/// Queue a theme pick through the real command, as the switcher does.
fn pick(state: &mut State, theme: ThemeRef) {
    state.pending.push_back(CommandKind::SelectTheme(theme));
    state.drain_actions();
}

/// #5964: a kit theme is picked through `SelectTheme`, written to the
/// preferences, and worn again after a restart (the document law knows
/// the kit's ids); a refused pick under a remap writes nothing.
#[test]
fn a_kit_theme_is_picked_stored_and_restored() {
    use super::theme_files;
    theme_files::install();
    let dir = std::env::temp_dir().join(format!("camcraft_kit_theme_prefs_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap_or_else(|e| panic!("{e}"));
    let path = dir.join(camcraft_app::prefs::FILE_NAME);
    let Some(k) = theme_files::kit_themes().iter().find(|k| k.id == "nord") else { panic!("nord is listed") };
    let mut state = State::new();
    state.load_prefs_from(path.clone());
    pick(&mut state, ThemeRef::Named(k.id.clone()));
    assert_eq!(state.feedback, None, "{}", state.status);
    assert_eq!(theme_of(&state.session_prefs), ThemeRef::Named("nord".into()));
    let mut again = State::new();
    again.load_prefs_from(path.clone());
    assert_eq!(theme_of(&again.session_prefs), ThemeRef::Named("nord".into()), "restored: {}", again.status);
    // Under Deutan nord's refusal text reads 4.3:1 on its panel header:
    // the pick of nord from Dark is refused and the file keeps Dark.
    let mut third = State::new();
    third.load_prefs_from(path.clone());
    pick(&mut third, ThemeRef::Dark);
    third.pending.push_back(CommandKind::SelectColorVision(ColorVision::Deutan));
    third.drain_actions();
    assert_eq!(color_vision_of(&third.session_prefs), ColorVision::Deutan);
    pick(&mut third, ThemeRef::Named("nord".into()));
    assert_eq!(theme_of(&third.session_prefs), ThemeRef::Dark, "refused: nothing set");
    let (stored, _) = camcraft_app::prefs::load(&path);
    assert_eq!(stored.theme, ThemeRef::Dark, "refused: nothing stored");
    assert_eq!(stored.color_vision, ColorVision::Deutan, "the remap is kept");
    let _ = std::fs::remove_dir_all(&dir);
}

/// The text remap is not decoration either: the house warning orange and
/// refusal red sit under the floor for the red-green eyes.
#[test]
fn the_house_text_inks_need_the_remap() {
    let h = colorvision::TextInks::HOUSE;
    for mode in [ColorVision::Protan, ColorVision::Deutan] {
        let d = cvd::seen_apart(rgb(h.warn), rgb(h.error), mode);
        assert!(d < MIN_DE00, "{mode:?}: house warn/error reads {d:.1}");
    }
}

/// Off keeps every text pixel: the house inks are egui's own warning
/// (what both tables' visuals carry), the page red and the chip grey, on
/// either ground; and a remap picks its set by the panel's lightness.
#[test]
fn off_text_inks_are_the_house_literals() {
    let off = colorvision::palette(ColorVision::Off);
    assert_eq!(off.text_dark, colorvision::TextInks::HOUSE);
    // #655: a light panel takes the light theme's darker warning ink.
    assert_eq!(off.text_light, colorvision::TextInks::HOUSE_LIGHT);
    for (t, house) in [(Tokens::DARK, colorvision::TextInks::HOUSE), (Tokens::LIGHT, colorvision::TextInks::HOUSE_LIGHT)] {
        assert_eq!(off.text_on(t.ink), house);
        assert_eq!(t.visuals().warn_fg_color, house.warn, "warn_fg is the house warn of its ground");
    }
    assert_eq!(colorvision::TextInks::HOUSE.error, egui::Color32::from_rgb(0xFF, 0x59, 0x59));
    assert_eq!(colorvision::TextInks::HOUSE.missing, egui::Color32::from_rgb(0xB8, 0xB8, 0xC8));
    let rg = colorvision::palette(ColorVision::Deutan);
    assert_eq!(rg.text_on(Tokens::DARK.ink), rg.text_dark);
    assert_eq!(rg.text_on(Tokens::LIGHT.ink), rg.text_light);
}
