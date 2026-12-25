//! The theme's single token table (M6.1 A): every colour, radius, spacing
//! and size the shell shows is a named field here - widget path and
//! painted path read the SAME struct, so a retheme is one table and the
//! two render paths cannot drift. The law is adopted from a sibling
//! project's proven design at the user's direction (ROADMAP M6.1); the
//! values are ours - the dark column carries today's `Palette::DARK`
//! numbers verbatim so the snapshots stay meaningful through the change.
//!
//! The drift guard is structural, not a checklist: the const block below
//! destructures EVERY `Tokens` field without a `..` arm, so adding a
//! field without wiring it (or explicitly resting it in the painted
//! path) fails to build - the sibling repo's exhaustiveness pattern,
//! restated for a table that paints as well as widgets.
//! Since #4394 the table lives in the `camcraft-ui-kit` crate; the
//! process-wide live table (`current`, `set_current`, `apply`) stays in
//! `camcraft-ui`, which owns the running shell.
//! Provenance: our own module (graduated from the spike and the M6.1 A
//! rework), specced from the imgui theme we already ship, the egui
//! Visuals docs, and the sibling architecture at the user's direction;
//! no HSMWorks material.

use egui::{Color32, CornerRadius, Margin, Stroke, Style, Visuals, vec2};

use crate::contrast;

pub mod clamp;
mod dropdown;
mod legal;
mod skin;
mod tables;
pub use skin::{
    AppBar, LIGHT_ERROR, LIGHT_MISSING, LIGHT_WARN, REVD_CELL_H, REVD_CELL_W, REVD_TAB_ROW, app_bar, from_solidcraft, kit_palette, on_accent, publish, solidcraft_palette,
};
pub use dropdown::DropGeom;

/// One theme's whole truth: colours, then geometry.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tokens {
    // -- colours: the old Palette, names unchanged (M6.1 B keys on them).
    /// Window/panel ground.
    pub ink: Color32,
    /// Ribbon / browser / header ground (one step above ink).
    pub ink_alt: Color32,
    /// Input fields and empty recesses (one step below ink).
    pub well: Color32,
    pub text: Color32,
    pub text_dim: Color32,
    pub text_faint: Color32,
    pub border: Color32,
    /// The selection/hover accent (steel blue).
    pub accent: Color32,
    pub accent_hover: Color32,
    /// Widget-field ground, by interaction state.
    pub field_bg: Color32,
    pub field_hover: Color32,
    pub field_active: Color32,
    /// Text selection and combo-open highlight.
    pub selection_bg: Color32,
    pub selection_stroke: Color32,
    /// The viewport's 3D ground (the render pass clear colour).
    pub viewport: Color32,
    /// Ink of a plain ribbon glyph, read against `strip_fill` (#2021).
    pub ribbon_ink: Color32,
    /// Viewport handles (#1120): the shadow under a move or turn handle,
    /// its readout and the origin triads, and the readout text over the
    /// viewport.
    pub handle_shade: Color32,
    pub handle_text: Color32,
    /// Rim of a picked point's disc in the viewport (#1120).
    pub pick_rim: Color32,
    /// The viewport furniture (#1120): view cube, nav buttons, corner
    /// hint, playback marker, axis triad and the hover gold. Each table
    /// holds the set for its own viewport ground; a theme file that turns
    /// the ground light or dark gets the matching set (`theme_files`).
    pub cube_edge: Color32,
    pub cube_label: Color32,
    pub cube_glyph_on: Color32,
    pub cube_glyph_off: Color32,
    pub viewport_hint: Color32,
    pub marker_stem: Color32,
    pub marker_ring: Color32,
    pub marker_dot: Color32,
    pub axis_x: Color32,
    pub axis_y: Color32,
    pub axis_z: Color32,
    pub viewport_hover: Color32,
    /// The viewport overlays (#1120): the generate progress panel, the
    /// file drop hint, the empty-view text, the pick halo, the fixture
    /// plate marks and the selected G-code move. Both tables hold the
    /// values the draw sites wrote before.
    pub overlay_panel: Color32,
    pub overlay_edge: Color32,
    pub overlay_text: Color32,
    pub overlay_track: Color32,
    pub drop_veil: Color32,
    pub empty_hint: Color32,
    pub pick_halo: Color32,
    pub plate_hole: Color32,
    pub plate_dowel: Color32,
    pub gcode_line: Color32,
    /// The tool drawings (#1120): the tool, holder and profile previews,
    /// the library thumbnails, the tool body page, and the refusal and
    /// warning inks of the tool pages. The previews keep their own dark
    /// ground in both tables, as before.
    pub tool_ground: Color32,
    pub tool_axis: Color32,
    pub tool_grid: Color32,
    pub tool_flute: Color32,
    pub tool_shank: Color32,
    pub tool_body: Color32,
    pub tool_edge: Color32,
    pub tool_holder: Color32,
    pub tool_note: Color32,
    pub tool_dim: Color32,
    pub thumb_flute: Color32,
    /// #4452: the 3D tool preview's parts - the cutting part (flutes),
    /// the shank and the holder - each shaded by its facet's light.
    pub tool_model_flute: Color32,
    pub tool_model_shank: Color32,
    pub tool_model_holder: Color32,
    pub bad_ink: Color32,
    pub warn_ink: Color32,
    pub mount_axis: Color32,
    pub mount_radial: Color32,
    pub mount_tip: Color32,
    pub mount_origin: Color32,
    pub mount_hint: Color32,
    /// A floating window's close button: its hover fill and the cross on it.
    pub close_hover: Color32,
    pub close_ink: Color32,
    // -- geometry: the Phase-6 complaint made themeable - ribbon size,
    // input fields and button size are tokens, not literals.
    /// Corner radius of widget rects and painted cells/rows.
    pub radius_widget: u8,
    /// Corner radius of egui windows.
    pub radius_window: u8,
    /// Corner radius of menus and combo dropdowns.
    pub radius_menu: u8,
    /// egui item spacing, x/y.
    pub item_spacing_x: f32,
    pub item_spacing_y: f32,
    /// egui button padding, x/y.
    pub button_padding_x: f32,
    pub button_padding_y: f32,
    /// Input-field/combo minimum height (egui's `interact_size.y`).
    pub control_height: f32,
    /// Browser tree row height (painted::tree).
    pub row_height: f32,
    /// Ribbon cell height (painted cell box; RIBBON_H follows it).
    pub cell_h: f32,
    /// Ribbon cell width cap (panes' flow clamp; floor is geometry).
    pub cell_w: f32,
    /// Ribbon glyph edge (the PNG and the painted fallback ride it).
    pub glyph_px: f32,
    /// Cell caption size under the ribbon glyph.
    pub font_label: f32,
    /// Group caption size.
    pub font_caption: f32,
    /// Browser row label size.
    pub font_row: f32,
    /// Browser row suffix size.
    pub font_row_suffix: f32,
    /// Ribbon rows (#2021): the tab row, then the gap to the cells.
    pub ribbon_tab_h: f32,
    pub ribbon_cell_top_gap: f32,
    /// Gap from the cell box to the caption row, the row, the bottom gap.
    pub ribbon_caption_gap: f32,
    pub ribbon_caption_row_h: f32,
    pub ribbon_bottom_gap: f32,
    /// Shell metrics (#2064): window inner margin, status strip height, and
    /// ribbon tab horizontal padding, gap and active underline thickness.
    pub window_margin: f32,
    pub status_h: f32,
    pub ribbon_tab_pad_x: f32,
    pub ribbon_tab_gap: f32,
    pub ribbon_tab_stroke: f32,
    /// Minimum point size when shrinking an overflowing ribbon cell label.
    pub font_label_min: f32,
    /// Browser tree & pane (#2066): glyph edge, root left inset, per-depth indent.
    pub tree_glyph_px: f32,
    pub tree_inset_x: f32,
    pub tree_indent: f32,
    /// Eye reserve width, header/row pad x/y, label-to-suffix gap, header font boost.
    pub tree_eye_reserve: f32,
    pub tree_pad_x: f32,
    pub tree_pad_y: f32,
    pub tree_suffix_gap: f32,
    pub tree_header_boost: f32,
    /// Active rule / row highlight / drop-target stroke thickness (px).
    pub highlight_stroke_px: f32,
    /// Dropdown width, trigger gap and row inset in points (#2065).
    pub menu_width: f32,
    pub menu_gap: f32,
    pub menu_pad_x: f32,
}

/// The height of the ribbon's one labelled row: the gap above the cell box,
/// the box, the caption gap, the caption row and the bottom gap, all from
/// the theme (86 at the built-in tables, the kit's labelled group). The
/// folded ribbon is `ribbon_tab_h` high.
#[must_use]
pub const fn ribbon_h(t: &Tokens) -> f32 {
    t.ribbon_cell_top_gap
        + t.cell_h
        + t.ribbon_caption_gap
        + t.ribbon_caption_row_h
        + t.ribbon_bottom_gap
}

/// Bottom status strip height (px), tracking typography and controls (#2064).
#[must_use]
pub const fn status_h(t: &Tokens) -> f32 {
    let a = if t.control_height + 4.0 > t.status_h { t.control_height + 4.0 } else { t.status_h };
    if t.font_row * 1.3 + 4.0 > a { t.font_row * 1.3 + 4.0 } else { a }
}

impl Tokens {
    /// Validated popup widths and row spacing shared by every dropdown.
    #[must_use]
    pub fn dropdown(&self) -> DropGeom {
        DropGeom::from_tokens(self)
    }

    /// The panel ground behind the ribbon/browser strips (painted.rs).
    #[must_use]
    pub const fn strip_fill(&self) -> Color32 {
        self.ink_alt
    }

    /// Build the egui Visuals from the tokens: every default-egui colour
    /// and corner the shell shows is named here, so the widget path and
    /// the painted path cannot disagree about what the theme is.
    #[must_use]
    pub fn visuals(&self) -> Visuals {
        // The destructuring arm: every COLOUR is named here and nowhere
        // else; a new colour field without a wiring line is a build
        // error, not default-egui grey. (Geometry routes through
        // `style()`; the const guard below covers those names.)
        let Tokens {
            ink, ink_alt, well, text, text_dim, text_faint, border, accent: _,
            accent_hover, field_bg, field_hover, field_active, selection_bg,
            selection_stroke, viewport: _, ribbon_ink: _,
            handle_shade: _, handle_text: _, pick_rim: _,
            cube_edge: _, cube_label: _, cube_glyph_on: _, cube_glyph_off: _, viewport_hint: _, marker_stem: _, marker_ring: _, marker_dot: _, axis_x: _, axis_y: _, axis_z: _, viewport_hover: _,
            overlay_panel: _, overlay_edge: _, overlay_text: _, overlay_track: _, drop_veil: _, empty_hint: _, pick_halo: _, plate_hole: _, plate_dowel: _, gcode_line: _,
            tool_ground: _, tool_axis: _, tool_grid: _, tool_flute: _, tool_shank: _, tool_body: _, tool_edge: _, tool_holder: _, tool_note: _, tool_dim: _, thumb_flute: _, tool_model_flute: _, tool_model_shank: _, tool_model_holder: _, bad_ink: _, warn_ink: _, mount_axis: _, mount_radial: _, mount_tip: _, mount_origin: _, mount_hint: _,
            close_hover: _, close_ink: _,
            radius_widget, radius_window, radius_menu,
            item_spacing_x: _, item_spacing_y: _,
            button_padding_x: _, button_padding_y: _,
            control_height: _, row_height: _, cell_h: _, cell_w: _,
            glyph_px: _, font_label: _, font_caption: _,
            font_row: _, font_row_suffix: _, ribbon_tab_h: _,
            ribbon_cell_top_gap: _, ribbon_caption_gap: _,
            ribbon_caption_row_h: _, ribbon_bottom_gap: _,
            window_margin: _, status_h: _, ribbon_tab_pad_x: _,
            ribbon_tab_gap: _, ribbon_tab_stroke: _,
            font_label_min: _, tree_glyph_px: _, tree_inset_x: _,
            tree_indent: _, tree_eye_reserve: _, tree_pad_x: _, tree_pad_y: _,
            tree_suffix_gap: _, tree_header_boost: _, highlight_stroke_px: _,
            menu_width: _, menu_gap: _, menu_pad_x: _,
        } = *self;
        // #655: the SolidCraft skinning model - windows on the panel ground with a hairline, header
        // fills one step up, hover and pressed fills that keep the ink.
        let mut v = Visuals::dark();
        v.panel_fill = ink;
        v.window_fill = ink;
        v.window_stroke = Stroke::new(1.0, border);
        // #655: SolidCraft's window chrome on its own tables: the dialog
        // hairline, its window shadow and its menu shadow.
        if let Some(chrome) = skin::window_chrome(self) {
            v.window_stroke = chrome.stroke;
            (v.window_shadow, v.popup_shadow) = (chrome.window_shadow, chrome.popup_shadow);
        }
        v.faint_bg_color = ink_alt;
        v.extreme_bg_color = well;
        v.code_bg_color = well;
        v.override_text_color = Some(text);
        v.weak_text_color = Some(text_dim);
        // #655: warnings and refusals are body text (4.5:1) on a light ground too.
        skin::light_text_inks(&mut v, ink);
        v.hyperlink_color = accent_hover;
        v.window_corner_radius = CornerRadius::same(radius_window);
        v.menu_corner_radius = CornerRadius::same(radius_menu);
        v.selection = egui::style::Selection {
            bg_fill: selection_bg,
            stroke: Stroke::new(v.selection.stroke.width, selection_stroke),
        };
        let stroke_1px = Stroke::new(1.0, border);
        let r = CornerRadius::same(radius_widget);
        v.widgets.noninteractive.bg_fill = ink_alt;
        v.widgets.noninteractive.weak_bg_fill = Color32::TRANSPARENT;
        v.widgets.noninteractive.bg_stroke = stroke_1px;
        v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, text);
        v.widgets.noninteractive.corner_radius = r;
        v.widgets.inactive.bg_fill = field_bg;
        v.widgets.inactive.weak_bg_fill = ink_alt;
        v.widgets.inactive.bg_stroke = stroke_1px;
        v.widgets.inactive.fg_stroke = Stroke::new(1.0, text);
        v.widgets.inactive.corner_radius = r;
        v.widgets.hovered.bg_fill = field_hover;
        // #698: hovers take field_hover, not the accent (egui's bare title
        // glyphs took white-on-accent ink); #655: dark too, as SolidCraft.
        let hover = field_hover;
        v.widgets.hovered.weak_bg_fill = hover;
        v.widgets.hovered.bg_stroke = Stroke::new(1.0, accent_hover);
        // Glyphs ride the hover fill (M6.1 D): WHITE on steel blue, black on pale.
        v.widgets.hovered.fg_stroke = Stroke::new(1.0, contrast::on_fill(hover));
        v.widgets.hovered.corner_radius = r;
        v.widgets.active.bg_fill = field_active;
        // #4655: egui 0.36 reads strong text (`ui.strong`, `.strong()`)
        // from the pressed ink, so that ink must read on every panel,
        // not only on the pressed fill. The pressed fill is therefore
        // the pressed FIELD fill, where the body text reads (10:1 dark,
        // 13:1 light); the accent stays on its outline. Before, the
        // fill was the hover accent with black ink: strong text drew
        // black on the dark panels (1.6:1, #4612, #4537), and button
        // labels (always `text`, the override) read 2.7:1 when pressed.
        v.widgets.active.weak_bg_fill = field_active;
        v.widgets.active.bg_stroke = Stroke::new(1.0, accent_hover);
        v.widgets.active.fg_stroke = Stroke::new(1.0, text);
        v.widgets.active.corner_radius = r;
        // #4538: the text cursor is the body text ink. egui's dark
        // default (a pale blue) vanished on the light theme's white field.
        v.text_cursor.stroke = Stroke::new(2.0, text);
        v.widgets.open.bg_fill = field_bg;
        // egui reads the open fill for a window's title bar: header ground.
        (v.widgets.open.weak_bg_fill, v.widgets.open.fg_stroke) = (ink_alt, Stroke::new(1.0, text));
        v.widgets.open.bg_stroke = stroke_1px;
        v.widgets.open.corner_radius = r;
        for exp in [
            &mut v.widgets.noninteractive.expansion,
            &mut v.widgets.inactive.expansion,
            &mut v.widgets.hovered.expansion,
            &mut v.widgets.active.expansion,
            &mut v.widgets.open.expansion,
        ] {
            *exp = 0.0; // flat chrome: hovered widgets must not bleed past their bounds
        }
        let _ = text_faint; // read by the painted path's disabled ink, not Visuals
        v
    }

    /// The style spacing the table owns: item gaps, button padding, the
    /// field height. Defaults equal egui's own numbers, so wiring the
    /// tokens in changes no pixels until a theme file overrides them.
    #[must_use]
    pub fn style(&self, base: &Style) -> Style {
        let mut s = base.clone();
        // Clamp at the seam (the M6.1 law's other half): the const guard
        // proves the built-in tables are in range; a file-supplied
        // overlay is checked here, where it can no longer hurt.
        s.spacing.item_spacing =
            vec2(clamp::range(self.item_spacing_x, clamp::SPACING), clamp::range(self.item_spacing_y, clamp::SPACING));
        s.spacing.button_padding =
            vec2(clamp::range(self.button_padding_x, clamp::SPACING), clamp::range(self.button_padding_y, clamp::SPACING));
        s.spacing.interact_size =
            vec2(s.spacing.interact_size.x, clamp::range(self.control_height, clamp::CONTROL_H));
        s.spacing.window_margin =
            Margin::same(clamp::range(self.window_margin, clamp::WINDOW_MARGIN).round() as i8);
        s
    }
}

/// `c`'s own colour at `alpha` (#1120). `Color32` keeps its channels
/// multiplied by alpha, so the colour is read unmultiplied first: a
/// partly transparent token must not darken a second time.
#[must_use]
pub fn with_alpha(c: Color32, alpha: u8) -> Color32 {
    let [r, g, b, _] = c.to_srgba_unmultiplied();
    Color32::from_rgba_unmultiplied(r, g, b, alpha)
}

/// Install a token table into a context: visuals and spacing together,
/// so no theme can half-apply (Prime Directive, chrome edition). BOTH of
/// egui's theme slots get the table (#506): egui follows the OS
/// appearance, and writing only the slot active at startup (dark, before
/// the first input names the system theme) left a light-mode Mac on
/// egui's stock light visuals while the painted tree drew this table's
/// ink on it. The document's theme is the only theme; the OS never picks.
pub fn apply_to(ctx: &egui::Context, t: &Tokens) {
    publish(t);
    let visuals = t.visuals();
    for slot in [egui::Theme::Dark, egui::Theme::Light] {
        let mut style = t.style(&ctx.style_of(slot));
        style.visuals = visuals.clone();
        ctx.set_style_of(slot, style);
    }
}
