//! The theme seam of the shell: the token table, its clamps and its
//! visuals live in the `camcraft-ui-kit` crate (#4394) and are re-exported
//! here, so every `egui_app::theme::...` path keeps working. This module
//! keeps what belongs to the running shell: the process-wide live table
//! (`current`, `set_current`) and `apply`, which installs it.
//! Provenance: our own module (the M6.1 A token law, split for the UI kit
//! crate of #4245); no HSMWorks material.

pub use camcraft_ui_kit::theme::*;

mod live;
pub use live::{current, set_current};

// The light-ground verdict palettes and text inks (#1120): impls on the
// shell's colour-vision types, so they stay in this crate, not the kit.
mod verdict;

// The viewport line inks on each ground (#4209): GPU floats that stay ours.
mod line_inks;
pub use line_inks::LineInks;

/// Install the live theme. Called per Context (windowed); the switcher
/// re-calls it on change (M6.1 C).
pub fn apply(ctx: &egui::Context) {
    // #655: SolidCraft's interface faces - IBM Plex Sans in the kit's four
    // weight families, Plex Mono, egui's faces behind them and Hack last
    // for the symbols they lack (U+2192 of the stitched-ring and post trace
    // labels, #4626) - and its semibold headings.
    solidcraft_look::fonts::install(ctx);
    // #853 Part 2: the bundled CJK subset rides behind the kit's faces, added
    // with egui's own `Context::add_font` (not a second loader) at the lowest
    // priority of the proportional and monospace families, so a re-theme that
    // calls `apply` again never loses it and `add_font`'s name check never
    // adds it twice.
    super::workspace::cjk_fonts::add(ctx);
    // SolidCraft's type sizes for egui's text styles: body and buttons at
    // its body size, small at its small size, headings at its heading size.
    let t = solidcraft_theme::Tokens::get();
    ctx.all_styles_mut(|s| {
        use egui::{FontId, TextStyle};
        for (style, font) in [
            (TextStyle::Body, FontId::proportional(t.font_body)),
            (TextStyle::Button, FontId::proportional(t.font_body)),
            (TextStyle::Small, FontId::proportional(t.font_small)),
            (TextStyle::Monospace, FontId::monospace(t.font_body)),
        ] {
            s.text_styles.insert(style, font);
        }
        if let Some(h) = s.text_styles.get_mut(&TextStyle::Heading) {
            h.size = t.font_heading;
        }
    });
    apply_to(ctx, &current());
}

#[cfg(test)]
mod live_tests;
