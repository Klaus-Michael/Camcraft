//! The ink pairs of the palette gate that need the viewport ground (#8695): the faded rapid of the
//! operations that are not selected is a line over the ground, so its pairs are judged with the
//! ground of the live theme. A second `impl Semantic`, apart from `colorvision.rs` (400 lines).
//! Provenance: our own gate over our own palette; WCAG 2.1 contrast and CIEDE2000 as the rest of
//! the gate reads them; no HSMWorks material consulted.

use super::colorvision::{Semantic, ink3};

/// The drawn faces of a plain part from the start view (the top and a flank) and the light
/// that `fs_main` gives each: the plain part is `(0.66, 0.70, 0.76)` times the light, the
/// selected one `sel_face` times it.
const PART_TOP_LIGHT: f32 = 0.79;
const PART_FLANK_LIGHT: f32 = 0.88;
/// The base colour of a plain part in `fs_main`, as the three channels.
const PART_BASE: (f32, f32, f32) = (0.66, 0.70, 0.76);
fn part_lit(k: f32) -> [f32; 3] {
    [PART_BASE.0 * k, PART_BASE.1 * k, PART_BASE.2 * k]
}

impl Semantic {
    /// The pairs that need the viewport ground, because one side is a faded line (#8695):
    /// the rapids of the operations that are not selected (`rapid_others`, faded as
    /// `ground_ink::other_rapid` fades them) against a plain part, a selected part, both
    /// selection inks and the rapid of the selected operation. The part's drawn faces are
    /// the top and a flank of the plain part from the start view, and the same two lights
    /// on the selected part (`fs_main`: `base` or `sel_face` times the light).
    #[must_use]
    pub fn must_distinguish_on_ground(&self, light: bool) -> [(&'static str, [f32; 3], [f32; 3]); 7] {
        let ground = if light { super::theme::Tokens::LIGHT.viewport } else { super::theme::Tokens::DARK.viewport };
        let other = super::ground_ink::other_rapid(self.rapid_others, crate::path_overlay::OTHERS_DIM, ground);
        let lit = |c: [f32; 3], k: f32| c.map(|v| v * k);
        [
            ("other rapid/plain part top", other, part_lit(PART_TOP_LIGHT)),
            ("other rapid/plain part flank", other, part_lit(PART_FLANK_LIGHT)),
            ("other rapid/selected part top", other, lit(self.select_hot, PART_TOP_LIGHT)),
            ("other rapid/selected part flank", other, lit(self.select_hot, PART_FLANK_LIGHT)),
            ("other rapid/selected face", other, self.select_hot),
            ("other rapid/selected edge", other, self.select_warm),
            ("other rapid/selected rapid", other, self.rapid),
        ]
    }

    /// The lines that must be seen against the viewport ground (#8695): the faded rapid of the
    /// other operations, and the include boundary, the open boundary and the arrow. The gate reads
    /// them as the ratio of WCAG 2.1 (3:1 for a graphic) of the two colours as the eye sees them;
    /// the house inks of `Off` keep their old values on the light ground, so only the first holds
    /// there.
    #[must_use]
    pub fn must_stand_off_ground(&self, light: bool) -> [(&'static str, [f32; 3], [f32; 3]); 4] {
        let ground = if light { super::theme::Tokens::LIGHT.viewport } else { super::theme::Tokens::DARK.viewport };
        let other = super::ground_ink::other_rapid(self.rapid_others, crate::path_overlay::OTHERS_DIM, ground);
        let g = ink3(ground);
        [
            ("other rapid/ground", other, g),
            ("include boundary/ground", self.bound_include, g),
            ("open boundary/ground", self.bound_open, g),
            ("direction arrow/ground", self.arrow, g),
        ]
    }
}
