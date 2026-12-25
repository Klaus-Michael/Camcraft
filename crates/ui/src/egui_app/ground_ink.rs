//! The light-viewport inks (#698): on a light ground the viewport's
//! overlay, wire and palette inks flip to darker sets that clear 3:1
//! (WCAG 1.4.11) against the ground, while the dark set stays the house
//! look byte for byte. The overlay and wire inks of both grounds are in
//! the line-ink table (`theme/line_inks.rs`, #4209), pinned by
//! `viewport_ground_tests`. The light-ground palettes are in the token
//! table (`theme/verdict.rs`, #1120).
//! Provenance: our own palette, specced from the WCAG 2.x contrast
//! definition `contrast` implements; no HSMWorks material consulted.

use egui::Color32;

use super::theme;
use super::theme::LineInks;

/// Whether a ground reads light. The test and its threshold moved to the
/// UI kit with the theme (#4394); the old path stays for the viewport.
pub use super::contrast::light_ground;

/// The wireframe edge ink for a ground (viewport `fs_edge`'s `gray`). On
/// a light viewport the dark ground's cool gray vanishes on paper, so the
/// light set has a dark ink (8:1 on the light viewport, pinned). The
/// values are in the line-ink table (#4209).
#[must_use]
pub const fn wire_ink(light: bool) -> [f32; 3] {
    LineInks::for_ground(light).edge_wire
}

/// The viewport overlay inks that were tuned against the dark ground.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Overlay {
    Region,
    Retract,
    Cut,
    Pick,
    Hover,
    /// The Geometry-list row hover (#1507): a hot magenta, apart from the violet pick and the yellow viewport hover.
    RowHover,
}

/// An overlay ink on a ground: the dark set as it was, or the light set
/// (each clears 3:1 on the light viewport; the test pins it). The values
/// are in the line-ink table (#4209).
#[must_use]
pub fn overlay_ink(o: Overlay, light: bool) -> [f32; 3] {
    let inks = LineInks::for_ground(light);
    match o {
        Overlay::Region => inks.region,
        Overlay::Retract => inks.retract,
        Overlay::Cut => inks.cut,
        Overlay::Pick => inks.pick,
        Overlay::Hover => inks.hover,
        Overlay::RowHover => inks.row_hover,
    }
}

/// The overlay ink for the live theme's viewport ground.
#[must_use]
pub fn overlay(o: Overlay) -> [f32; 3] {
    overlay_ink(o, light_ground(theme::current().viewport))
}

/// The viewport furniture's inks: the view cube, its nav buttons, the
/// corner hint and the playback tool marker. The surfaces wear the UI
/// kit's tokens (#5425): the cube sits on a panel-ink disc like the
/// kit's navigation card, its faces shade between the panel header and
/// the border ink, a hovered face takes the selection ink, and the nav
/// buttons are kit control fills. Edge, label, glyph, hint and marker
/// inks stay the theme keys that name them (#1120).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CubeInk {
    /// The bar's outline and handle rim.
    pub rim: Color32,
    /// The ribbon's ground, a button's fill, its hovered fill, and
    /// whether the button wears the rim outline.
    pub bar: Color32,
    pub button: Color32,
    pub button_hover: Color32,
    pub outline_buttons: bool,
    /// Button glyph when its toggle is on, and when off.
    pub glyph_on: Color32,
    pub glyph_off: Color32,
    /// The viewport's corner control hint.
    pub hint: Color32,
    /// The tool-position marker (stem, ring, centre dot) of playback.
    pub marker: [Color32; 3],
    /// The Axes button's X, Y, Z triad.
    pub triad: [Color32; 3],
}

/// The cube greys for a ground, with the inks of that ground's built-in
/// table.
#[must_use]
pub fn cube_ink(light: bool) -> CubeInk {
    cube_ink_on(if light { &theme::Tokens::LIGHT } else { &theme::Tokens::DARK }, light)
}

/// The cube inks for a ground, from a token table (#1120, #5425): the
/// kit's border and control tokens for the bar and handles, and the
/// remaining ink keys.
#[must_use]
pub fn cube_ink_on(t: &theme::Tokens, light: bool) -> CubeInk {
    CubeInk {
        rim: if light { t.border } else { theme::with_alpha(t.border, DARK_RIM_ALPHA) },
        bar: theme::with_alpha(t.ink, BAR_ALPHA),
        button: t.field_bg,
        button_hover: t.field_hover,
        outline_buttons: light,
        glyph_on: t.cube_glyph_on,
        glyph_off: t.cube_glyph_off,
        hint: t.viewport_hint,
        marker: [t.marker_stem, t.marker_ring, t.marker_dot],
        triad: [t.axis_x, t.axis_y, t.axis_z],
    }
}

/// The dark rim's alpha: a quiet line, not a bright ring (revD).
pub(crate) const DARK_RIM_ALPHA: u8 = 150;

/// The opacity of the nav ribbon's panel ground over the 3D view.
const BAR_ALPHA: u8 = 235;

/// The cube greys and inks for the live theme's viewport ground.
#[must_use]
pub fn cube() -> CubeInk {
    let t = theme::current();
    cube_ink_on(&t, light_ground(t.viewport))
}

/// The ink of the viewport's hint line (#5231): chosen against the
/// viewport ground that the line sits on, never against the panels. The
/// table's hint ink, laid over the ground, when it reads at the body tier
/// (`contrast::BODY`, 4.5:1); else the more readable of white and black on
/// that ground. A theme whose viewport differs from its panels so keeps a
/// readable hint.
#[must_use]
pub fn hint_ink(t: &theme::Tokens) -> Color32 {
    let ground = t.viewport;
    let ink = over(t.viewport_hint, ground);
    if super::contrast::ratio(ink, ground) >= super::contrast::BODY { ink } else { super::contrast::on_fill(ground) }
}

/// Text drawn on the 3D view (#5545) takes its ink from the line or mark
/// it labels, then clears the body tier (`contrast::BODY`, 4.5:1) against
/// the viewport ground, where the line itself only needs 3:1 (WCAG 1.4.11).
/// `text_ink` is the one door for the plane labels and the axis letters;
/// the corner hint has its own (`hint_ink`).
/// A line ink as text on `ground`: unchanged when it already reads at the
/// body tier, else blended toward the better pole (white or black) in
/// small steps until it does. Pure and finite: at the pole it stops.
#[must_use]
pub fn text_ink_on(ink: [f32; 3], ground: Color32) -> Color32 {
    let to8 = |v: f32| (v * 255.0).clamp(0.0, 255.0) as u8;
    let base = Color32::from_rgb(to8(ink[0]), to8(ink[1]), to8(ink[2]));
    if super::contrast::ratio(base, ground) >= super::contrast::BODY {
        return base;
    }
    let pole = super::contrast::on_fill(ground);
    let mix = |a: u8, b: u8, k: u16| {
        let v = (u16::from(a) * (64 - k) + u16::from(b) * k + 32) / 64;
        u8::try_from(v.min(255)).unwrap_or(u8::MAX)
    };
    let mut best = base;
    for k in 1..=64u16 {
        best = Color32::from_rgb(mix(base.r(), pole.r(), k), mix(base.g(), pole.g(), k), mix(base.b(), pole.b(), k));
        if super::contrast::ratio(best, ground) >= super::contrast::BODY {
            break;
        }
    }
    best
}

/// A line ink as text on the live theme's viewport ground.
#[must_use]
pub fn text_ink(ink: [f32; 3]) -> Color32 {
    text_ink_on(ink, theme::current().viewport)
}

/// `ink` (premultiplied, maybe translucent) laid over the opaque `ground`.
fn over(ink: Color32, ground: Color32) -> Color32 {
    let keep = 255 - u16::from(ink.a());
    let ch = |i: u8, g: u8| {
        let v = u16::from(i) + (u16::from(g) * keep + 127) / 255;
        u8::try_from(v.min(255)).unwrap_or(u8::MAX)
    };
    Color32::from_rgb(ch(ink.r(), ground.r()), ch(ink.g(), ground.g()), ch(ink.b(), ground.b()))
}

/// The alpha of the veil over a hovered facet of the machined part.
const FACET_VEIL_ALPHA: u8 = 90;

/// The veil over a hovered facet: the hover ink's own colour at
/// `FACET_VEIL_ALPHA`. `Color32` keeps its channels multiplied by alpha,
/// so the colour is read unmultiplied first: a theme's semi-transparent
/// `viewport_hover` must not darken twice (#3993 review).
#[must_use]
pub fn facet_veil(ink: Color32) -> Color32 {
    theme::with_alpha(ink, FACET_VEIL_ALPHA)
}

/// How much of its own colour an unselected path keeps on a light
/// ground: it fades toward the ground (a dimmed line on paper is a
/// paler one), never toward black, which turns every hue to ink.
const LIGHT_DIM_KEEP: f32 = 0.6;

/// A path colour dimmed by `dim` (1.0 = selected, untouched). The dark
/// ground scales toward black as it always did; a light ground fades
/// toward the ground itself, keeping the hue readable.
#[must_use]
pub fn dimmed(base: [f32; 3], dim: f32, ground: Color32) -> [f32; 3] {
    if dim >= 1.0 {
        return base;
    }
    if !light_ground(ground) {
        return [base[0] * dim, base[1] * dim, base[2] * dim];
    }
    faded(base, LIGHT_DIM_KEEP, ground)
}

/// How much of its own colour a rapid of an unselected path keeps on a light
/// ground: more than the other lines, or it ends at the grey of the part (#7557).
const LIGHT_RAPID_KEEP: f32 = 0.7;

/// The rapid ink `base` of an unselected path (`dim` below 1.0), #7557.
#[must_use]
pub(crate) fn other_rapid(base: [f32; 3], dim: f32, ground: Color32) -> [f32; 3] {
    if light_ground(ground) { faded(base, LIGHT_RAPID_KEEP, ground) } else { dimmed(base, dim, ground) }
}

/// `base` faded toward `ground`, keeping `keep` of its own colour: the
/// light ground's half of [`dimmed`], open to a caller that needs its own
/// share (#871: the refusal ghost keeps more, so it still clears 3:1).
#[must_use]
pub fn faded(base: [f32; 3], keep: f32, ground: Color32) -> [f32; 3] {
    let g = [ground.r(), ground.g(), ground.b()].map(|c| f32::from(c) / 255.0);
    let k = keep.clamp(0.0, 1.0);
    [0, 1, 2].map(|i| base[i] * k + g[i] * (1.0 - k))
}
