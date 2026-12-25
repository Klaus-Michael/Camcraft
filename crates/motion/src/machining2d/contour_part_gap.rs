//! Two parts nearer to each other than the tool (#8495): the grown outlines
//! of an Outside contour join, the tool goes round the pair, and stock stays
//! in the gap. The path is right and does not change; this names the gap.
//! Provenance: our own, from the closest pair of two polygons
//! (`recipe_contour::loop_gap` of the kernel); no vendor material consulted.

use crate::geo2d::Region;

use super::contour_entry::say;
use super::contour_params::{ContourParams, Side};

/// Add one note that names each gap between two parts of `walked` (the
/// outlines of each depth band) that the tool of `p` cannot enter at the
/// stock to leave. Nothing for an Inside contour, whose picks are walls round
/// the cut. The text is that of the kernel (`recipe_contour`), so the two
/// planners say the same.
pub(super) fn say_part_gaps(notes: &mut Vec<String>, walked: &[Region], p: &ContourParams) {
    if p.side == Side::Inside {
        return;
    }
    for region in walked {
        if let Some(n) = camcraft_pathkernel::recipe_contour::part_gap_text(region, p.tool_diameter, p.stock_to_leave) {
            say(notes, format!("contour: {n}"));
        }
    }
}
