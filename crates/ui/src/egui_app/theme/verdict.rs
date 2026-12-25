//! The verdict palette table (#1120): the colours that carry meaning -
//! the Deviate verdict classes, the move kinds, the selection inks, the
//! boundary roles and the warning / error / missing text inks - for each
//! colour-vision mode, on a dark and on a light viewport. They are part
//! of the token table, but they stay ours: no theme-file key sets them,
//! because each set is held to the CIEDE2000 gate of `colorvision`.
//! Values moved unchanged out of `colorvision.rs` and `ground_ink.rs`;
//! `theme_files::verdict_inks` pins each one.
//! Provenance: our own palette numbers (M13.4, #698); no vendor material
//! consulted.

use egui::Color32;

use crate::egui_app::colorvision::{self, Semantic, TextInks};

/// #7557: the selection inks are SolidCraft's tokens `sel_face` and
/// `sel_edge` of the built-in table, so a selected face and edge look the
/// same in both apps. The tokens do not move with the colour-vision mode;
/// `colorvision::selection_inks` reads the live ones (a theme file or an
/// accent can change them), and these rows are only the built-in default.
const SEL_FACE: [f32; 3] = colorvision::ink3(solidcraft_theme::Tokens::dark().sel_face);
const SEL_EDGE: [f32; 3] = colorvision::ink3(solidcraft_theme::Tokens::dark().sel_edge);

/// #7557: the rapid ink lies over faces too, and the old blues
/// (0.30, 0.50, 0.95) and (0.01, 0.31, 0.90) sat 4 to 16 units from the
/// selection blue. Near-white on the dark ground and near-black on the
/// light one keep it 20 or more apart from `sel_face` and `sel_edge` in
/// every mode; a rapid is the line without a hue (feed is green, plunge
/// red, the cut ink is orange).
const RAPID_DARK: [f32; 3] = [0.95, 0.95, 0.95];
const RAPID_LIGHT: [f32; 3] = [0.05, 0.05, 0.12];

/// #7557: `rapid_others` on the dark ground. A faded white is the grey of the part, and
/// the blue that the rapids had is the blue of a selected part (14 apart). A pale sand, at the
/// 0.45 fade, reads 2:1 or more against the dark ground as each eye sees it and is 20 or more
/// from a plain part, a selected part, both selection blues and the selected rapid in all four
/// modes (#8695). It is drawn dashed, as every rapid is.
const RAPID_OTHERS_DARK: [f32; 3] = [1.00, 0.90, 0.60];

/// #8695: `rapid_others` on the light ground, in every mode: a brown that, faded
/// to 0.7 of itself, reads 3:1 or more against the light ground and is 20 or more from a plain part, a selected part, both selection
/// blues and the selected rapid in all four modes (the near-black was 19.7 from the
/// near-black rapid; the blue of protan and deutan was 5 to 8 from the selection).
const RAPID_OTHERS_LIGHT: [f32; 3] = [0.45, 0.30, 0.00];

impl TextInks {
    /// The house inks, exactly what the pages drew before: egui's own
    /// dark-visuals warning (the theme builds on `Visuals::dark()` and
    /// never respells it), the page red and the chip grey.
    pub const HOUSE: TextInks = TextInks {
        warn: Color32::from_rgb(255, 143, 0),
        error: Color32::from_rgb(0xFF, 0x59, 0x59),
        missing: Color32::from_rgb(0xB8, 0xB8, 0xC8),
    };

    /// The house inks on a light panel (#655, sn3ro's pre-check and its
    /// follow-up): SolidCraft's light warning, refusal and grey inks
    /// (`camcraft_ui_kit::theme::LIGHT_*`). Each is body text and reads
    /// 4.5:1 or more on the light grounds; the house literals read 1.9 to
    /// 3.0:1 there.
    pub const HOUSE_LIGHT: TextInks = TextInks {
        warn: camcraft_ui_kit::theme::LIGHT_WARN,
        error: camcraft_ui_kit::theme::LIGHT_ERROR,
        missing: camcraft_ui_kit::theme::LIGHT_MISSING,
    };
}

impl Semantic {
    /// The house palette, exactly what the shell drew before M13.4
    /// (the overlay's own consts and the shaders' literals). The move
    /// kinds were `interact`'s `FEED_RGB`, `RAPID_RGB` and `PLUNGE_RGB`
    /// (#4209).
    pub const OFF: Semantic = Semantic {
        clean: [0.42, 0.50, 0.62],
        rest: [0.98, 0.72, 0.20],
        gouge: [0.90, 0.18, 0.14],
        unjudged: [0.45, 0.46, 0.48],
        feed: [0.20, 0.85, 0.35],
        rapid: RAPID_DARK,
        rapid_others: RAPID_OTHERS_DARK,
        plunge: [0.92, 0.30, 0.25],
        arrow: [0.10, 0.78, 0.82],
        select_hot: SEL_FACE,
        select_warm: SEL_EDGE,
        bound_include: [0.20, 0.75, 0.95],
        bound_exclude: [0.92, 0.25, 0.60],
        bound_open: [0.98, 0.62, 0.12],
        text_dark: TextInks::HOUSE,
        text_light: TextInks::HOUSE_LIGHT,
    };

    /// Protan and deutan share the red-green confusion line, so one
    /// remap serves both (each is still gated under its own eye):
    /// rest goes lemon, gouge a dark oxblood, feed yellow against the
    /// near-white rapid, plunge a dark burnt orange - lightness
    /// does the work the lost red-green axis did - and the unjudged
    /// grey lifts clear of the steel.
    pub const RED_GREEN: Semantic = Semantic {
        clean: [0.42, 0.50, 0.62],
        rest: [0.98, 0.85, 0.20],
        gouge: [0.75, 0.10, 0.10],
        unjudged: [0.80, 0.80, 0.80],
        feed: [0.95, 0.85, 0.25],
        rapid: RAPID_DARK,
        rapid_others: RAPID_OTHERS_DARK,
        plunge: [0.75, 0.30, 0.00],
        arrow: [0.00, 0.70, 0.85],
        select_hot: SEL_FACE,
        select_warm: SEL_EDGE,
        bound_include: [0.60, 0.50, 0.50],
        bound_exclude: [0.95, 0.90, 0.30],
        bound_open: [0.70, 0.55, 0.20],
        // Warning on the yellow end, refusal on the violet end of the
        // surviving blue-yellow axis; the missing chip reads as a warning.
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

    /// Tritan loses blue-yellow: rest moves to pink (red-cyan survives),
    /// gouge to a deeper red; the rapid is the near-white of every mode, so the
    /// arrow and the open boundary leave white (#8695).
    pub const TRITAN: Semantic = Semantic {
        clean: [0.42, 0.50, 0.62],
        rest: [1.00, 0.45, 0.70],
        gouge: [0.80, 0.05, 0.05],
        unjudged: [0.80, 0.80, 0.80],
        feed: Semantic::OFF.feed,
        rapid: RAPID_DARK,
        rapid_others: RAPID_OTHERS_DARK,
        plunge: Semantic::OFF.plunge,
        arrow: [0.60, 0.65, 0.70],
        select_hot: SEL_FACE,
        select_warm: SEL_EDGE,
        bound_include: [0.35, 0.90, 0.95],
        bound_exclude: [0.90, 0.15, 0.20],
        bound_open: [0.95, 0.75, 0.75],
        // Red-cyan survives: warning goes cyan, refusal stays red.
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

    /// The house palette on a light viewport: the move kinds and the
    /// boundary roles as tuned on screen (#698). Verdict and selection
    /// inks are unchanged: they paint the stock and the selected part,
    /// not lines on the ground.
    pub const OFF_LIGHT_GROUND: Semantic = Semantic {
        feed: [0.08, 0.36, 0.12],
        rapid: RAPID_LIGHT,
        rapid_others: RAPID_OTHERS_LIGHT,
        plunge: [0.90, 0.13, 0.13],
        arrow: [0.00, 0.42, 0.47],
        bound_include: [0.10, 0.80, 1.00],
        bound_exclude: [1.00, 0.20, 0.70],
        bound_open: [1.00, 0.65, 0.05],
        ..Semantic::OFF
    };

    /// Protan/deutan on a light viewport: the same blue-yellow axis as
    /// `RED_GREEN`, darkened to clear 3:1 - gold feed and exclude against
    /// the grey rapid and a navy include; plunge and open go near-black, the
    /// lightness end the dark ground's pale inks held.
    pub const RED_GREEN_LIGHT_GROUND: Semantic = Semantic {
        feed: [0.55, 0.42, 0.00],
        rapid: [0.35, 0.36, 0.38],
        rapid_others: RAPID_OTHERS_LIGHT,
        plunge: [0.22, 0.08, 0.00],
        arrow: [0.00, 0.45, 0.75],
        bound_include: [0.05, 0.00, 0.50],
        bound_exclude: [0.55, 0.42, 0.00],
        bound_open: [0.10, 0.10, 0.10],
        ..Semantic::RED_GREEN
    };

    /// Tritan on a light viewport: red-cyan survives - the deep green
    /// feed, red plunge and exclude, a dark teal include; the rapid is near-black,
    /// the open boundary a dark maroon and the arrow a violet (it sits on the green feed, and a grey is
    /// under 20 from it in the normal eye) (#8695).
    pub const TRITAN_LIGHT_GROUND: Semantic = Semantic {
        feed: [0.08, 0.36, 0.12],
        rapid: [0.05, 0.05, 0.12],
        rapid_others: RAPID_OTHERS_LIGHT,
        plunge: [0.90, 0.13, 0.13],
        arrow: [0.40, 0.05, 0.80],
        bound_include: [0.00, 0.30, 0.35],
        bound_exclude: [0.80, 0.05, 0.10],
        bound_open: [0.30, 0.15, 0.15],
        ..Semantic::TRITAN
    };
}
