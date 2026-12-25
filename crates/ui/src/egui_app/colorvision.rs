//! The ColorVision layer (M13.4, DONE M6.1's named follow-on): protan,
//! deutan and tritan remaps of the colours that CARRY MEANING - the
//! Deviate verdict classes (clean / rest / gouge / unjudged), the
//! toolpath move kinds (feed / rapid / plunge), the viewport's
//! selection lift and the pages' warning / error / missing text inks
//! (per panel ground, gated against the body text and the panel
//! itself), applied on top of whatever theme is live. The
//! chrome tokens are not remapped: they are a blue-on-neutral
//! luminance design every dichromacy already reads, and the gate below
//! proves that per mode instead of trusting it.
//!
//! The law: under each remap, every pair that must be told apart stays
//! at least [`MIN_DE00`] apart (CIEDE2000 of the two colours as the
//! deficient eye sees them, simulated with Machado, Oliveira &
//! Fernandes 2009 - see `cvd`), and the live token table, seen through
//! the same eye, still passes `contrast::readable` (WCAG 2.1). A mode
//! that fails is refused at the pick, never rendered. `Off` is the
//! house palette byte for byte - the default changes no pixel.
//! The palette numbers are in the token table (`theme/verdict.rs`, #1120);
//! this module keeps the types, the gate and the maths.
//! Provenance: our own module and numbers; the simulation and the
//! metric are the published models cited in `cvd`; the remap's shape
//! (meaning on the blue-yellow and lightness axes for the red-green
//! deficiencies, on red-cyan and lightness for tritan) is general
//! colour-science practice. No vendor material consulted.

use camcraft_app::commands::color_vision_of;
use camcraft_app::prefs::SessionPrefs;
use camcraft_app::schema::ColorVision;
use egui::{Color32, Ui};

use super::{contrast, cvd, ground_ink::light_ground, theme, theme::Tokens};

/// The separation floor every must-distinguish pair keeps under its
/// mode, in CIEDE2000 units. 20 is well past "obviously different"
/// (a just-noticeable difference is ~1-2, and categorical palettes are
/// commonly held to 10-20); the shipped remaps clear it by >= 4.
pub const MIN_DE00: f64 = 20.0;

/// The meaning-carrying colours, display sRGB 0..1 as the shaders and
/// the overlay lines consume them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Semantic {
    /// Stock with no deviation (the steel tint; also plain stock).
    pub clean: [f32; 3],
    /// Material left behind.
    pub rest: [f32; 3],
    /// Material cut too deep.
    pub gouge: [f32; 3],
    /// No verdict rendered (never a clean bill).
    pub unjudged: [f32; 3],
    pub feed: [f32; 3],
    pub rapid: [f32; 3],
    /// The rapids of the operations that are not selected, before their fade
    /// (`ground_ink::other_rapid`, #7557).
    pub rapid_others: [f32; 3],
    pub plunge: [f32; 3],
    /// The filled direction arrows on the feed moves (#2261): a second
    /// colour, so the marks never read as part of the path they sit on.
    pub arrow: [f32; 3],
    /// Selected face fill and selected edges in wireframe: SolidCraft's
    /// `sel_face` (#7557).
    pub select_hot: [f32; 3],
    /// Selected edges over shaded faces and the selected stock fill:
    /// SolidCraft's `sel_edge`.
    pub select_warm: [f32; 3],
    /// Boundary roles (M11.5 UX): picked include / exclude / open
    /// boundary edges in the viewport and their page labels.
    pub bound_include: [f32; 3],
    pub bound_exclude: [f32; 3],
    pub bound_open: [f32; 3],
    /// The page's meaning-carrying TEXT inks (M13.4 owed item), one set
    /// per ground: a remap picks by the panel's luminance, since no one
    /// ink reads at 4.5:1 on both a dark and a light panel.
    pub text_dark: TextInks,
    pub text_light: TextInks,
}

/// The warning / error / missing-reference text inks of the op page,
/// the status refusals and the boundary notes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextInks {
    /// Warnings (egui's `warn_fg_color` slot: preview refusals, the
    /// not-judged header line).
    pub warn: Color32,
    /// Refusals (the status-line red of a refused command).
    pub error: Color32,
    /// A geometry chip whose feature no longer resolves.
    pub missing: Color32,
}


/// The alpha of plain and of selected stock in `fs_stock`.
pub const STOCK_ALPHA: f32 = 0.30;
pub const STOCK_ALPHA_SELECTED: f32 = 0.70;

/// An 8-bit token colour as the display floats of the palette tables.
#[must_use]
pub const fn ink3(c: Color32) -> [f32; 3] {
    [c.r() as f32 / 255.0, c.g() as f32 / 255.0, c.b() as f32 / 255.0]
}

/// The selection inks, SolidCraft's `sel_face` and `sel_edge` of the live
/// theme (#7557): the built-in tables, or the theme file's palette that
/// `theme::publish` handed to the kit, on the viewport's own dark or
/// light. Read each frame, so a theme switch needs no restart.
#[must_use]
pub fn selection_inks(mode: ColorVision, light: bool) -> ([f32; 3], [f32; 3]) {
    let sc_mode = match mode {
        ColorVision::Off => solidcraft_theme::ColorVision::Off,
        ColorVision::Protan => solidcraft_theme::ColorVision::Protan,
        ColorVision::Deutan => solidcraft_theme::ColorVision::Deutan,
        ColorVision::Tritan => solidcraft_theme::ColorVision::Tritan,
    };
    let t = solidcraft_theme::Tokens::themed(!light, sc_mode);
    (ink3(t.sel_face), ink3(t.sel_edge))
}

/// The palette the viewport draws with: the session's palette with the
/// live selection inks.
#[must_use]
pub fn palette_live(session: &SessionPrefs) -> Semantic {
    let mode = color_vision_of(session);
    let light = light_ground(theme::current().viewport);
    let (hot, warm) = selection_inks(mode, light);
    palette_for(mode, light).with_selection(hot, warm)
}

/// The unselected edge inks the selection must stand off from: the
/// shaded-mode edge and the wireframe line (viewport `fs_edge`). The
/// values are rows of the line-ink table (#4209).
const EDGE_DARK: [f32; 3] = super::theme::LineInks::DARK_GROUND.edge_dark;
const EDGE_WIRE: [f32; 3] = super::theme::LineInks::DARK_GROUND.edge_wire;

impl Semantic {
    /// The pairs whose difference IS the message (the boundary roles since
/// M11.5's pick UX), named for the gate's
    /// refusal sentence.
    #[must_use]
    pub fn must_distinguish(&self) -> [(&'static str, [f32; 3], [f32; 3]); 22] {
        [
            ("clean/rest", self.clean, self.rest),
            ("clean/gouge", self.clean, self.gouge),
            ("rest/gouge", self.rest, self.gouge),
            ("unjudged/clean", self.unjudged, self.clean),
            ("unjudged/rest", self.unjudged, self.rest),
            ("unjudged/gouge", self.unjudged, self.gouge),
            ("feed/rapid", self.feed, self.rapid),
            ("feed/plunge", self.feed, self.plunge),
            ("rapid/plunge", self.rapid, self.plunge),
            // #2261: an arrow sits on a feed, or on a warned feed in gouge.
            ("arrow/feed", self.arrow, self.feed),
            ("arrow/gouge", self.arrow, self.gouge),
            ("selected/plain stock", self.stock_drawn(true), self.stock_drawn(false)),
            ("selected/plain edge", self.select_warm, EDGE_DARK),
            ("selected/plain wire", self.select_hot, EDGE_WIRE),
            ("selected/unjudged", self.select_warm, self.unjudged),
            ("include/exclude boundary", self.bound_include, self.bound_exclude),
            ("include/open boundary", self.bound_include, self.bound_open),
            ("exclude/open boundary", self.bound_exclude, self.bound_open),
            // #8695: the rapid line runs over the boundary edges and beside the arrows, and
            // a boundary edge is drawn over a selected face and edge.
            ("rapid/open boundary", self.rapid, self.bound_open),
            ("rapid/direction arrow", self.rapid, self.arrow),
            ("selected face/include boundary", self.select_hot, self.bound_include),
            ("selected edge/include boundary", self.select_warm, self.bound_include),
        ]
    }

    /// The stock fill as `fs_stock` draws it over the dark ground, lit at
    /// full key: the tint at its alpha (0.30 plain, 0.70 selected) over
    /// the ground. The selection tokens are blues like the steel tint, so
    /// the pair is judged on what is drawn: tint and density. Selected
    /// stock wears `sel_edge` (the brighter blue) at 0.70: with `sel_face`
    /// at 0.55 the pair read 13 apart (#7557).
    #[must_use]
    pub fn stock_drawn(&self, selected: bool) -> [f32; 3] {
        let (tint, alpha) = if selected { (self.select_warm, STOCK_ALPHA_SELECTED) } else { (self.clean, STOCK_ALPHA) };
        let g = super::theme::LineInks::DARK_GROUND.grid_fade;
        [0, 1, 2].map(|i| tint[i] * alpha + g[i] * (1.0 - alpha))
    }

    /// The selection inks on top of this palette (#7557).
    #[must_use]
    pub const fn with_selection(mut self, hot: [f32; 3], warm: [f32; 3]) -> Semantic {
        self.select_hot = hot;
        self.select_warm = warm;
        self
    }

    /// The text inks for a panel ground: the light set on a light
    /// panel, the dark set otherwise (WCAG luminance past mid-grey).
    #[must_use]
    pub fn text_on(&self, ground: Color32) -> TextInks {
        if light_ground(ground) { self.text_light } else { self.text_dark }
    }

    /// The text pairs that must stay apart on this theme's panel:
    /// error, warning and the body text, each against the others.
    #[must_use]
    pub fn text_pairs(&self, t: &Tokens) -> [(&'static str, Color32, Color32); 4] {
        let i = self.text_on(t.ink);
        [
            ("error/warning text", i.error, i.warn),
            ("error/body text", i.error, t.text),
            ("warning/body text", i.warn, t.text),
            ("missing/body text", i.missing, t.text),
        ]
    }
}


/// The palette a mode wears.
#[must_use]
pub const fn palette(mode: ColorVision) -> &'static Semantic {
    match mode {
        ColorVision::Off => &Semantic::OFF,
        ColorVision::Protan | ColorVision::Deutan => &Semantic::RED_GREEN,
        ColorVision::Tritan => &Semantic::TRITAN,
    }
}

/// The palette for a mode on a ground: on a light viewport every mode
/// wears its light-ground set (#698), whose line inks clear 3:1 there
/// and whose pairs pass the same CIEDE2000 gate as the dark sets.
#[must_use]
pub const fn palette_for(mode: ColorVision, light: bool) -> &'static Semantic {
    match (mode, light) {
        (ColorVision::Off, true) => &Semantic::OFF_LIGHT_GROUND,
        (ColorVision::Protan | ColorVision::Deutan, true) => &Semantic::RED_GREEN_LIGHT_GROUND,
        (ColorVision::Tritan, true) => &Semantic::TRITAN_LIGHT_GROUND,
        (_, false) => palette(mode),
    }
}

/// The palette the session's view preference selects (#6893), on the
/// live theme's viewport ground.
#[must_use]
pub fn palette_of(session: &SessionPrefs) -> &'static Semantic {
    palette_for(color_vision_of(session), light_ground(theme::current().viewport))
}

/// A palette colour as egui ink (the located-verdict rings). Half-up
/// with a 1e-4 nudge, so a channel rounds as the decimal it was typed
/// as: f32's 0.90 is 229.49999.. x 255, and the ring was always 230.
#[must_use]
pub fn ink(c: [f32; 3]) -> Color32 {
    let u = |v: f32| (f64::from(v.clamp(0.0, 1.0)) * 255.0 + 0.5 + 1e-4).floor().min(255.0) as u8;
    Color32::from_rgb(u(c[0]), u(c[1]), u(c[2]))
}

/// The page text inks the session's colour-vision mode gives for this
/// panel (the live ground is the visuals' panel fill, the theme's ink).
#[must_use]
pub fn text_inks(ui: &Ui, session: &SessionPrefs) -> TextInks {
    palette_of(session).text_on(ui.visuals().panel_fill)
}

fn rgb(c: Color32) -> [f64; 3] {
    [f64::from(c.r()) / 255.0, f64::from(c.g()) / 255.0, f64::from(c.b()) / 255.0]
}

/// One ink as the given eye sees it, back on the 8-bit grid.
#[must_use]
pub fn seen_ink(c: Color32, mode: ColorVision) -> Color32 {
    let v = cvd::simulate(rgb(c), mode);
    let u = |x: f64| (x.clamp(0.0, 1.0) * 255.0).round() as u8;
    Color32::from_rgba_unmultiplied(u(v[0]), u(v[1]), u(v[2]), c.a())
}

fn wide(c: [f32; 3]) -> [f64; 3] {
    [f64::from(c[0]), f64::from(c[1]), f64::from(c[2])]
}

/// The token table as the given eye sees it (every colour field run
/// through the simulation; geometry untouched) - what the readability
/// gate reads under a remap.
#[must_use]
pub fn seen_tokens(t: &Tokens, mode: ColorVision) -> Tokens {
    let s = |c: Color32| seen_ink(c, mode);
    Tokens {
        ink: s(t.ink),
        ink_alt: s(t.ink_alt),
        well: s(t.well),
        text: s(t.text),
        text_dim: s(t.text_dim),
        text_faint: s(t.text_faint),
        border: s(t.border),
        accent: s(t.accent),
        accent_hover: s(t.accent_hover),
        field_bg: s(t.field_bg),
        field_hover: s(t.field_hover),
        field_active: s(t.field_active),
        selection_bg: s(t.selection_bg),
        selection_stroke: s(t.selection_stroke),
        ..*t
    }
}

/// The weakest must-distinguish pair under the mode: its name and its
/// simulated CIEDE2000 distance.
#[must_use]
pub fn weakest_pair(mode: ColorVision) -> (&'static str, f64) {
    palette(mode)
        .must_distinguish()
        .iter()
        .map(|(name, a, b)| (*name, cvd::seen_apart(wide(*a), wide(*b), mode)))
        .fold(("", f64::INFINITY), |w, p| if p.1 < w.1 { p } else { w })
}

/// The gate a pick must pass: `None` when the mode's palette keeps
/// every pair apart and the live table still reads through that eye;
/// `Some(sentence)` naming the first failure. `Off` is the house look,
/// not a remap - it owes the theme's readability, not the separation
/// floor (the remaps are what promise it).
#[must_use]
pub fn gate(mode: ColorVision, tokens: &Tokens) -> Option<String> {
    if mode != ColorVision::Off {
        let (name, d) = weakest_pair(mode);
        if d < MIN_DE00 {
            return Some(format!(
                "{name} sits {d:.1} apart (CIEDE2000) for {} - under the {MIN_DE00} floor",
                mode.label()
            ));
        }
        if let Some(why) = text_gate(mode, tokens) {
            return Some(why);
        }
    }
    contrast::readable(&seen_tokens(tokens, mode)).map(|why| format!("{}: {why}", mode.label()))
}

/// The text half of a remap's gate: on this theme's panel, every
/// warning/error/missing ink reads at body contrast against both
/// grounds the pages sit on, and the text pairs keep the floor - all as
/// the mode's eye sees them. `None` = admitted.
#[must_use]
pub fn text_gate(mode: ColorVision, tokens: &Tokens) -> Option<String> {
    let p = palette(mode);
    let inks = p.text_on(tokens.ink);
    for (role, c) in [("error", inks.error), ("warning", inks.warn), ("missing", inks.missing)] {
        for (ground, bg) in [("ink", tokens.ink), ("ink_alt", tokens.ink_alt)] {
            let r = contrast::ratio(seen_ink(c, mode), seen_ink(bg, mode));
            if r < contrast::BODY {
                return Some(format!(
                    "{role} text on {ground} reads {r:.1}:1 for {}, under the {}:1 floor",
                    mode.label(),
                    contrast::BODY
                ));
            }
        }
    }
    for (name, a, b) in p.text_pairs(tokens) {
        let d = cvd::seen_apart(rgb(a), rgb(b), mode);
        if d < MIN_DE00 {
            return Some(format!(
                "{name} sits {d:.1} apart (CIEDE2000) for {} - under the {MIN_DE00} floor",
                mode.label()
            ));
        }
    }
    None
}

