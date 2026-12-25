//! Implements the note of an outside contour on two parts nearer to each other than the tool (#8495; the closest pair of two polygons, `loop_gap`; our own design record `docs/decisions/8495-contour-part-gap.md`).

use super::loop_gap::loop_gaps;
use crate::Region;

/// How many gaps the note names by place; the rest are counted.
const NAMED: usize = 4;

/// The text that names each gap between two parts of `parts` that a tool of
/// `diameter` cannot enter with `leave` kept on each part (mm), the
/// narrowest first; `None` when the tool enters each one.
#[must_use]
pub fn part_gap_text(parts: &Region, diameter: f64, leave: f64) -> Option<String> {
    let gaps = loop_gaps(parts, diameter + 2.0 * leave);
    if gaps.is_empty() {
        return None;
    }
    let mut places: Vec<String> =
        gaps.iter().take(NAMED).map(|g| format!("({:.3}, {:.3}), {:.3} mm wide", g.at.x, g.at.y, g.width)).collect();
    if gaps.len() > NAMED {
        places.push(format!("and {} more", gaps.len() - NAMED));
    }
    let with = if leave == 0.0 { String::new() } else { format!(" with {leave:.3} mm stock to leave on each part") };
    Some(format!(
        "stock stays between two parts and their walls there are not cut: the {diameter:.3} mm tool{with} does not go into the gap at {} - use a smaller tool, or cut the gap in a different operation",
        places.join("; ")
    ))
}
