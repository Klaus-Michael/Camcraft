//! #853 Part 2: the CJK interface face on the SolidCraft UI kit (decision
//! 659-solidcraft-look).
//!
//! The kit's faces (IBM Plex Sans in its weight families, Plex Mono) stay in
//! place; the bundled Noto Sans CJK SC subset is added behind them as a
//! fallback for the characters IBM Plex lacks, so a translated label renders
//! in Chinese while the kit's Latin faces keep their glyphs.
//!
//! The face is added with egui's own [`egui::Context::add_font`] (no second
//! loader) at the lowest priority of the proportional and monospace families,
//! right after `solidcraft_look::fonts::install` in `theme::apply`. `add_font`
//! skips a name already present, so the add is idempotent; the frame-edge
//! [`sync`] restores it if a re-theme (`set_fonts`) replaced the definitions.
//! The fallback is always installed so a language picker showing `简体中文`
//! cannot panic on a missing glyph even before a language is picked.
//!
//! Provenance: our own glue over `solidcraft_look::fonts::install` and
//! `egui::Context::add_font` (MIT OR Apache-2.0 / OFL-1.1); the bundled TTF is
//! a subset of Noto Sans CJK SC (OFL 1.1, `assets/ui/fonts/OFL.txt`).

use egui::{FontData, FontFamily, FontInsert, FontPriority, InsertFontFamily};

/// The bundled CJK subset, covering every non-ASCII character in
/// `assets/i18n/zh-CN.toml` (structural test below).
pub(crate) const CJK_FONT_BYTES: &[u8] =
    include_bytes!("../../../../../assets/ui/fonts/NotoSansSC-Regular-Subset.ttf");

/// The name we give the bundled face in egui's definitions.
pub(crate) const CJK_FAMILY: &str = "camcraft-cjk";

/// Add the bundled face to `ctx` as the lowest-priority fallback of the
/// proportional and monospace families. Idempotent: `Context::add_font`
/// skips a name already present, so a re-theme and a frame-edge [`sync`] can
/// both call it without adding the face twice.
pub(crate) fn add(ctx: &egui::Context) {
    ctx.add_font(FontInsert::new(
        CJK_FAMILY,
        FontData::from_static(CJK_FONT_BYTES),
        vec![
            InsertFontFamily { family: FontFamily::Proportional, priority: FontPriority::Lowest },
            InsertFontFamily { family: FontFamily::Monospace, priority: FontPriority::Lowest },
        ],
    ));
}

/// Frame-edge sync: put the CJK face back when the kit's base was installed
/// without it (startup, or a re-theme via `theme::apply`). `add` is
/// idempotent, so this only pays on the change edge.
pub(crate) fn sync(ctx: &egui::Context) {
    if !ctx.fonts(|f| f.definitions().font_data.contains_key(CJK_FAMILY)) {
        add(ctx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Parse a TTF `cmap` (format 4 and 12) to check that every non-ASCII
    /// character in the shipped catalogue has a glyph. No font library in
    /// the build: a small, honest reader for the subset we ship.
    fn cmap_codepoints(ttf: &[u8]) -> Vec<u32> {
        let u16_at = |off: usize| -> u16 {
            u16::from_be_bytes([ttf[off], ttf[off + 1]])
        };
        let u32_at = |off: usize| -> u32 {
            u32::from_be_bytes([ttf[off], ttf[off + 1], ttf[off + 2], ttf[off + 3]])
        };
        assert_eq!(&ttf[..4], &[0x00, 0x01, 0x00, 0x00], "the bundled face must be TrueType (glyf), not CFF/OTTO");
        let num_tables = u16_at(4) as usize;
        let mut cmap_off = None;
        for i in 0..num_tables {
            let rec = 12 + i * 16;
            if &ttf[rec..rec + 4] == b"cmap" {
                cmap_off = Some(u32_at(rec + 8) as usize);
                break;
            }
        }
        let cmap = cmap_off.expect("cmap table");
        let num_sub = u16_at(cmap + 2) as usize;
        let mut out = Vec::new();
        for i in 0..num_sub {
            let rec = cmap + 4 + i * 8;
            let platform = u16_at(rec);
            let encoding = u16_at(rec + 2);
            let sub_off = cmap + u32_at(rec + 4) as usize;
            let format = u16_at(sub_off);
            if !((platform == 3 && (encoding == 1 || encoding == 10)) || platform == 0) {
                continue;
            }
            match format {
                4 => {
                    let seg_count = u16_at(sub_off + 6) as usize / 2;
                    let end = sub_off + 14;
                    let start = end + seg_count * 2 + 2;
                    let delta = start + seg_count * 2;
                    let range_off = delta + seg_count * 2;
                    for s in 0..seg_count {
                        let end_code = u16_at(end + s * 2);
                        let start_code = u16_at(start + s * 2);
                        let id_delta = u16_at(delta + s * 2);
                        let id_range = u16_at(range_off + s * 2);
                        if start_code == 0xFFFF {
                            continue;
                        }
                        for cp in start_code..=end_code {
                            let gid = if id_range == 0 {
                                cp.wrapping_add(id_delta)
                            } else {
                                let ro = range_off + s * 2 + id_range as usize
                                    + (cp - start_code) as usize * 2;
                                let g = u16_at(ro);
                                if g == 0 { 0 } else { g.wrapping_add(id_delta) }
                            };
                            if gid != 0 {
                                out.push(u32::from(cp));
                            }
                        }
                    }
                }
                12 => {
                    let groups = u32_at(sub_off + 12) as usize;
                    for g in 0..groups {
                        let rec = sub_off + 16 + g * 12;
                        let start = u32_at(rec);
                        let end = u32_at(rec + 4);
                        if u32_at(rec + 8) != 0 {
                            out.extend(start..=end);
                        }
                    }
                }
                _ => {}
            }
        }
        out
    }

    #[test]
    fn bundled_face_covers_every_non_ascii_catalogue_character() {
        let cmap = cmap_codepoints(CJK_FONT_BYTES);
        assert!(!cmap.is_empty(), "cmap has glyphs");
        let catalogue = include_str!("../../../../../assets/i18n/zh-CN.toml");
        let missing: Vec<char> = catalogue
            .chars()
            .filter(|c| !c.is_ascii() && !cmap.contains(&(*c as u32)))
            .collect();
        assert!(missing.is_empty(), "the bundled face is missing: {}", missing.iter().collect::<String>());
    }

    #[test]
    fn the_face_is_added_at_the_lowest_priority_of_proportional_and_monospace() {
        let ctx = egui::Context::default();
        ctx.run_ui(egui::RawInput::default(), |_| {}).textures_delta.clear();
        solidcraft_look::fonts::install(&ctx);
        add(&ctx);
        ctx.run_ui(egui::RawInput::default(), |_| {}).textures_delta.clear();
        let defs = ctx.fonts(|f| f.definitions().clone());
        assert!(defs.font_data.contains_key(CJK_FAMILY));
        for family in [FontFamily::Proportional, FontFamily::Monospace] {
            let list = &defs.families[&family];
            assert_eq!(list.last().map(String::as_str), Some(CJK_FAMILY), "{family:?}: CJK is the fallback");
            assert_ne!(list.first().map(String::as_str), Some(CJK_FAMILY), "{family:?}: the kit's face stays first");
        }
    }

    #[test]
    fn the_add_is_idempotent_and_a_theme_swap_does_not_lose_the_face() {
        let ctx = egui::Context::default();
        ctx.run_ui(egui::RawInput::default(), |_| {}).textures_delta.clear();
        solidcraft_look::fonts::install(&ctx);
        add(&ctx);
        add(&ctx); // idempotent: no second face
        ctx.run_ui(egui::RawInput::default(), |_| {}).textures_delta.clear();
        // A theme swap re-installs the kit's base definitions; the frame-edge
        // sync puts the CJK fallback back.
        solidcraft_look::fonts::install(&ctx);
        ctx.run_ui(egui::RawInput::default(), |_| {}).textures_delta.clear();
        assert!(!ctx.fonts(|f| f.definitions().font_data.contains_key(CJK_FAMILY)), "the theme swap reset the defs");
        sync(&ctx);
        ctx.run_ui(egui::RawInput::default(), |_| {}).textures_delta.clear();
        assert!(ctx.fonts(|f| f.definitions().font_data.contains_key(CJK_FAMILY)), "sync restores the fallback");
    }
}
