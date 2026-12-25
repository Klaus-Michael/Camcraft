//! The SolidCraft skin (#659, `docs/decisions/659-solidcraft-look.md`):
//! the built-in `Tokens::DARK` and `Tokens::LIGHT` are SolidCraft's own
//! dark and light palettes (`solidcraft_theme::Tokens`), mapped onto this
//! table's names at compile time. One place maps the chrome: grounds, text,
//! hairlines, accent, field fills, selection, the viewport ground and the
//! corner radii. The CAM-only groups (viewport furniture, overlays, tool
//! drawings with their refusal and warning inks, mount marks, the window
//! close button) and the
//! dense geometry (row and control heights, ribbon metrics, spacing) stay
//! CamCraft's own, from the classic table of the same ground.
//! Provenance: our own mapping over SolidCraft's public token contract
//! (`crates/theme`, used with the maintainers' permission, LICENSE-BRAND
//! 3a, recorded in decision 655); no HSMWorks material.

use egui::Color32;
use solidcraft_theme::Tokens as Sc;

use super::Tokens;

mod accent_fill;

/// The warning ink on a light ground (#655, sn3ro's pre-check on #4245):
/// SolidCraft's light `surface_ink`, the orange family of egui's warning,
/// 5.4:1 on the light panel (egui's orange read 2.2:1 there).
pub const LIGHT_WARN: Color32 = Sc::light().surface_ink;

/// The refusal (error) ink on a light ground (#655): SolidCraft's light
/// `form_error`, 6.6:1 on the light panel (the house `#FF5959` read 3.0:1).
pub const LIGHT_ERROR: Color32 = Sc::light().form_error;

/// The missing-reference ink on a light ground (#655): SolidCraft's light
/// `icon` grey, 8.1:1 on the light panel (the house `#B8B8C8` read 1.9:1).
/// The chip label is text, so it takes the body tier.
pub const LIGHT_MISSING: Color32 = Sc::light().icon;

/// The light theme's warning and refusal inks in egui's slots (#655):
/// both are body text; a dark ground keeps egui's own.
pub fn light_text_inks(v: &mut egui::Visuals, ink: Color32) {
    if crate::contrast::light_ground(ink) {
        v.warn_fg_color = LIGHT_WARN;
        v.error_fg_color = LIGHT_ERROR;
    }
}

/// `a` moved toward `b` by `num`/256 per channel, at compile time.
const fn mix(a: Color32, b: Color32, num: u16) -> Color32 {
    const fn ch(x: u8, y: u8, n: u16) -> u8 {
        let (x, y) = (x as u16, y as u16);
        let v = if y >= x { x + (y - x) * n / 256 } else { x - (x - y) * n / 256 };
        v as u8
    }
    Color32::from_rgb(ch(a.r(), b.r(), num), ch(a.g(), b.g(), num), ch(a.b(), b.b(), num))
}

/// The ribbon geometry of the built-in tables: the SolidCraft kit ribbon's
/// own numbers (#5889; crates/ui pins them against the kit): the folded row,
/// the labelled button's height and widest width. The row is 86 points.
pub const REVD_TAB_ROW: f32 = 30.0;
pub const REVD_CELL_H: f32 = 60.0;
pub const REVD_CELL_W: f32 = 76.0;
/// The kit's labelled group (86) less its button (60): the label row.
pub const REVD_LABEL_ROW: f32 = 26.0;

/// Map SolidCraft palette `sc` onto CamCraft's token names. `base` is the
/// classic table of the same ground: it gives every CAM-only colour and
/// all geometry except the corner radii.
#[must_use]
pub const fn from_solidcraft(sc: &Sc, base: Tokens, dark: bool) -> Tokens {
    let mut t = base;
    t.ink = sc.panel;
    t.ink_alt = sc.panel_header;
    t.well = sc.field;
    t.text = sc.text;
    t.text_dim = sc.text_dim;
    // SolidCraft has no third text step: the faint ink sits between the
    // dim ink and the panel, for disabled painted text only.
    t.text_faint = mix(sc.text_dim, sc.panel, 80);
    t.border = sc.border;
    t.accent = sc.accent;
    t.accent_hover = if dark { mix(sc.accent, Color32::WHITE, 48) } else { mix(sc.accent, Color32::BLACK, 40) };
    t.field_bg = sc.control_fill;
    t.field_hover = sc.hover;
    t.field_active = sc.accent_soft;
    t.selection_bg = sc.accent_soft;
    t.selection_stroke = sc.accent;
    t.viewport = sc.viewport_top;
    t.ribbon_ink = sc.icon;
    // SolidCraft's horizontal egui spacing (its `apply`) and its type sizes
    // for the painted rows and captions. Control and row heights stay
    // egui's 18 / CamCraft's 20, which SolidCraft's own egui widgets use too
    // (its kit form rows bring their own 28-point height).
    // Vertical spacing stays CamCraft's (3 / 1): with SolidCraft's 4 / 3 the
    // property pages no longer fit at 1280x720 (decision 655).
    t.item_spacing_x = sc.space_6;
    t.button_padding_x = sc.space_6;
    t.font_row = sc.font_label;
    t.font_row_suffix = sc.font_small;
    t.font_label = sc.font_small;
    t.font_label_min = sc.font_micro;
    t.font_caption = sc.font_panel;
    t.radius_widget = sc.radius_sm / 2;
    // SolidCraft's window surface (`Container`, `Surface::Window`).
    t.radius_window = sc.radius_xl;
    // #5889, flow slice 21: the ribbon row is the kit's labelled group: the
    // button (60 tall, 76 wide at most, a 26-point icon) and the group label
    // row under it (26), 86 points in all; folded, it is 30 high. The ribbon
    // draws with the kit's constants; these tokens say the same numbers.
    t.ribbon_tab_h = REVD_TAB_ROW;
    t.ribbon_cell_top_gap = 0.0;
    t.cell_h = REVD_CELL_H;
    t.cell_w = REVD_CELL_W;
    t.glyph_px = 26.0;
    t.ribbon_caption_gap = 0.0;
    t.ribbon_caption_row_h = REVD_LABEL_ROW;
    t.ribbon_bottom_gap = 0.0;
    t.radius_menu = sc.radius_md;
    t
}

impl Tokens {
    /// The built-in dark theme: SolidCraft's dark palette.
    pub const DARK: Tokens = from_solidcraft(&Sc::dark(), Tokens::CLASSIC_DARK, true);
    /// The built-in light theme: SolidCraft's light palette.
    pub const LIGHT: Tokens = from_solidcraft(&Sc::light(), Tokens::CLASSIC_LIGHT, false);

    /// True for the two built-in (SolidCraft) tables: SolidCraft's own
    /// kit controls then draw with its palette as it is, without an
    /// accent of a theme file.
    #[must_use]
    pub fn is_built_in(&self) -> bool {
        *self == Tokens::DARK || *self == Tokens::LIGHT
    }
}

/// The ink of text on an accent fill (a selected operation tab):
/// SolidCraft's `on_accent` (white) on the built-in tables. Painted on
/// [`Tokens::accent_fill`] it reads the 4.5:1 body tier (#5546; on the
/// bare accent it would read 3.54:1 dark, 4.39:1 light). A
/// theme file gets the better of white and black on its own accent
/// (`contrast::on_fill`), which clears the 4.5:1 body tier on any fill.
#[must_use]
pub fn on_accent(t: &Tokens) -> Color32 {
    if t.is_built_in() {
        let sc = if crate::contrast::light_ground(t.ink) { Sc::light() } else { Sc::dark() };
        sc.on_accent
    } else {
        crate::contrast::on_fill(t.accent)
    }
}

/// SolidCraft's window chrome (its `Surface::Window` frame): the dialog
/// hairline, the window shadow (`shell_shadow`) and the menu shadow (its
/// `Container::menu_frame`). The fill is the panel ground and the corner
/// radius is `radius_window` (both in the table).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WindowChrome {
    pub stroke: egui::Stroke,
    pub window_shadow: egui::Shadow,
    pub popup_shadow: egui::Shadow,
}

/// The SolidCraft palette that table `t` wears as it is: the palette of
/// its ground for the two built-in tables, the kit theme's own palette for
/// a kit built-in theme (#5964), `None` for a theme file.
#[must_use]
pub fn solidcraft_palette(t: &Tokens) -> Option<Sc> {
    if t.is_built_in() {
        Some(if crate::contrast::light_ground(t.ink) { Sc::light() } else { Sc::dark() })
    } else {
        crate::theme_files::kit_palette_of(t)
    }
}

/// [`WindowChrome`] for the built-in tables and the kit's themes; `None`
/// for a theme file, which keeps egui's own shadows and the table's border.
#[must_use]
pub fn window_chrome(t: &Tokens) -> Option<WindowChrome> {
    let sc = solidcraft_palette(t)?;
    let menu = egui::Shadow {
        offset: [0, sc.space_14 as i8],
        blur: (sc.space_24 + sc.space_12) as u8,
        spread: 0,
        color: sc.app_bar.gamma_multiply(0.18),
    };
    Some(WindowChrome { stroke: sc.primary_border(sc.dialog_border), window_shadow: sc.shell_shadow(), popup_shadow: menu })
}

/// The application bar's inks (SolidCraft's dark top bar, in both themes).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AppBar {
    pub fill: Color32,
    pub text: Color32,
    pub hover: Color32,
    pub open: Color32,
}

/// The menu bar's inks for table `t`: SolidCraft's app bar for the two
/// built-in tables and the kit's themes; a theme file keeps the strip
/// ground and its own text, as before the skin (the file format has no app
/// bar keys).
#[must_use]
pub fn app_bar(t: &Tokens) -> AppBar {
    if let Some(sc) = solidcraft_palette(t) {
        AppBar { fill: sc.app_bar, text: sc.app_bar_text, hover: sc.app_bar_hover, open: sc.app_bar_tab_active }
    } else {
        AppBar { fill: t.strip_fill(), text: t.text, hover: t.field_hover, open: t.field_active }
    }
}

/// SolidCraft's palette of the same ground with a theme file's table over
/// it: every colour and size that the kit controls read (the checkbox, the
/// number and text fields, the drop-down, the buttons) comes from `t`, as
/// the native controls draw it (decision 655, the theme-file contract).
/// The other SolidCraft tokens stay the built-in ones of that ground.
#[must_use]
pub fn kit_palette(t: &Tokens) -> Sc {
    let dark = !crate::contrast::light_ground(t.ink);
    let base = if dark { Sc::dark() } else { Sc::light() };
    let mut k = base.with_accent(t.accent, dark);
    let stroke = t.visuals().widgets.inactive.bg_stroke;
    k.panel = t.ink;
    k.panel_header = t.ink_alt;
    k.field = t.well;
    k.text = t.text;
    k.text_dim = t.text_dim;
    k.border = t.border;
    k.icon = t.ribbon_ink;
    // The controls: the native field fill, hover and stroke, no bevel (the
    // bevel would fill an input with `field`, not `field_bg`).
    k.control_fill = t.field_bg;
    k.control_border = stroke.color;
    k.borders.control = Some(stroke);
    k.borders.bevel = None;
    k.hover = t.field_hover;
    k.selected_bg = t.field_active;
    k.selected_ink = t.text;
    k.form_primary = t.accent_hover;
    k.form_primary_fill = t.accent;
    k.on_accent = on_accent(t);
    k.form_ink = t.text;
    k.form_dim = t.text_dim;
    // A theme file has no card fill of its own: SolidCraft's default for a
    // theme file that omits it, from the ink above and the built-in
    // `dialog_body` of this ground (no CamCraft surface draws it yet, #5956).
    k.card_fill = k.derived_card_fill();
    k.font_label = t.font_label;
    k.space_14 = t.style(&egui::Style::default()).spacing.icon_width;
    k.radius_sm = t.radius_widget.min((0.3 * k.space_14).round() as u8);
    k
}

/// Publish the theme to SolidCraft's kit (its per-thread state): dark or
/// light from the ground. A built-in table draws with SolidCraft's own
/// palette; a kit theme publishes the kit's palette of that theme as it is
/// (#5964); a theme file publishes its whole palette (`kit_palette`), so
/// each colour that it gives the native controls reaches the kit controls
/// too. The kit controls CamCraft draws then match the table on screen.
pub fn publish(t: &Tokens) {
    let dark = !crate::contrast::light_ground(t.ink);
    solidcraft_theme::set_dark(dark);
    let custom = (!t.is_built_in()).then(|| solidcraft_theme::Custom {
        dark,
        tokens: crate::theme_files::kit_palette_of(t).unwrap_or_else(|| kit_palette(t)),
    });
    solidcraft_theme::set_custom(custom);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_built_in_tables_are_solidcraft_palettes() {
        for (t, sc) in [(Tokens::DARK, Sc::dark()), (Tokens::LIGHT, Sc::light())] {
            assert_eq!(t.ink, sc.panel);
            assert_eq!(t.ink_alt, sc.panel_header);
            assert_eq!(t.text, sc.text);
            assert_eq!(t.border, sc.border);
            assert_eq!(t.accent, sc.accent);
            assert_eq!(t.field_bg, sc.control_fill);
            assert_eq!(t.selection_bg, sc.accent_soft);
            assert_eq!(t.radius_window, sc.radius_xl);
        }
    }

    #[test]
    fn the_cam_groups_and_the_dense_geometry_stay_camcraft_s() {
        for (t, c) in [(Tokens::DARK, Tokens::CLASSIC_DARK), (Tokens::LIGHT, Tokens::CLASSIC_LIGHT)] {
            assert_eq!(t.tool_ground, c.tool_ground);
            assert_eq!(t.cube_label, c.cube_label);
            assert_eq!(t.overlay_panel, c.overlay_panel);
            assert_eq!(t.control_height, c.control_height);
            assert_eq!(t.row_height, c.row_height);
            // Flow slice 21: the ribbon row is the kit's labelled group, 86 points tall.
            assert_eq!(t.cell_h, REVD_CELL_H);
            assert!((crate::theme::ribbon_h(&t) - 86.0).abs() < f32::EPSILON);
        }
    }

    #[test]
    fn the_app_bar_is_solidcraft_s_on_the_built_ins_only() {
        assert_eq!(app_bar(&Tokens::DARK).fill, Sc::dark().app_bar);
        assert_eq!(app_bar(&Tokens::LIGHT).fill, Sc::light().app_bar);
        let mut file = Tokens::LIGHT;
        file.ink_alt = Color32::from_rgb(240, 240, 240);
        assert_eq!(app_bar(&file).fill, file.ink_alt);
        // Its text reads on its fill in both themes.
        for t in [Tokens::DARK, Tokens::LIGHT] {
            let bar = app_bar(&t);
            assert!(crate::contrast::ratio(bar.text, bar.fill) >= 4.5);
        }
    }

    #[test]
    fn text_on_the_accent_reads_at_the_tier_of_its_face() {
        // Built-in: white on the accent fill is body text, the 4.5:1 tier
        // (#5546: the labels are 12.5 to 13 point, not large text).
        for t in [Tokens::DARK, Tokens::LIGHT] {
            let r = crate::contrast::ratio(on_accent(&t), t.accent_fill());
            assert!(r >= crate::contrast::BODY, "text on the accent fill reads {r:.2}:1");
        }
        // A theme file: the better of white and black, the body tier.
        for base in [Tokens::DARK, Tokens::LIGHT] {
            for accent in [(200, 90, 40), (120, 160, 220), (90, 90, 90), (240, 200, 60)] {
                let mut file = base;
                file.accent = Color32::from_rgb(accent.0, accent.1, accent.2);
                let r = crate::contrast::ratio(on_accent(&file), file.accent);
                assert!(r >= crate::contrast::BODY, "{accent:?}: {r:.2}:1");
            }
        }
    }

    #[test]
    fn publish_follows_the_ground() {
        publish(&Tokens::LIGHT);
        assert!(!solidcraft_theme::is_dark());
        assert_eq!(solidcraft_theme::custom(), None);
        let mut file = Tokens::DARK;
        file.accent = Color32::from_rgb(200, 90, 40);
        publish(&file);
        assert!(solidcraft_theme::is_dark());
        assert_eq!(Sc::get().accent, file.accent);
        assert_eq!(Sc::get().form_primary_fill, file.accent);
        assert_eq!(Sc::get().card_fill, kit_palette(&file).derived_card_fill());
        publish(&Tokens::DARK);
        assert_eq!(solidcraft_theme::custom(), None);
    }

    /// The tokens that each kit control paints with (SolidCraft
    /// `checks.rs` `paint_box`, `fields.rs` editor and drop-down,
    /// `actions.rs` buttons) carry a theme file's values.
    #[test]
    fn a_theme_file_s_colours_reach_the_kit_controls() {
        for base in [Tokens::DARK, Tokens::LIGHT] {
            let mut file = base;
            file.field_bg = Color32::from_rgb(0x10, 0x10, 0x10);
            file.field_hover = Color32::from_rgb(0x20, 0x24, 0x28);
            file.text = Color32::from_rgb(0xE8, 0xE0, 0xD0);
            file.text_dim = Color32::from_rgb(0xA0, 0x98, 0x90);
            file.border = Color32::from_rgb(0x70, 0x40, 0x40);
            file.accent = Color32::from_rgb(0x30, 0x90, 0x60);
            file.radius_widget = 1;
            publish(&file);
            let k = Sc::get();
            let stroke = file.visuals().widgets.inactive.bg_stroke;
            // Checkbox: fill, hover fill, border, checked fill and mark.
            assert_eq!(k.control_fill, file.field_bg);
            assert_eq!(k.hover, file.field_hover);
            assert_eq!(k.control_border, stroke.color);
            assert_eq!(k.form_primary_fill, file.accent);
            assert_eq!(k.on_accent, on_accent(&file));
            assert_eq!(k.radius_sm, 1);
            // Number and text field: the editor fill (no bevel) and size.
            assert_eq!(k.input_fill(), file.field_bg);
            assert!(k.borders.bevel.is_none());
            assert_eq!(k.font_label, file.font_label);
            // Drop-down: its ink and its arrow.
            assert_eq!(k.form_ink, file.text);
            assert_eq!(k.text_dim, file.text_dim);
            assert_eq!(k.text, file.text);
            assert_eq!(k.border, file.border);
        }
        publish(&Tokens::DARK);
    }
}
