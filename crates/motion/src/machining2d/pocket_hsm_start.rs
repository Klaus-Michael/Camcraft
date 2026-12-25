//! "Pass starts at" for the planar Adaptive pocket (#3355): how the HSM
//! plan honours the shared `PassStart` of #3316. Provenance: our own law
//! from general machining practice (an adaptive cut starts from open
//! air or grows from its own bore, never with a full-width slot along a
//! wall) and the air-side plan of #1950 (Held 1991); no vendor material
//! consulted.

use crate::geo2d::Region;

use super::face::GenError;
use super::adaptive_method::AdaptiveMethod;
use super::level_rings::ring_plan;
use super::pass_start::{PassStart, StartSide, pass_start_fallbacks, uncounted};
use super::pocket::{PocketParams, PocketStrategy};
use super::pocket_hsm::{FeedScales, Planned, RINGS_FALLBACK, adaptive_ordered_with_feeds};

/// The Adaptive pocket's passes under `side`. `side.stock` is the stock
/// outline in the area's own frame (`None`: not known here).
///
/// - Auto: [`super::pocket_hsm::adaptive_passes`] with no stock, the plan
///   every earlier file cut, byte for byte.
/// - Outside: each piece is cut from the air past the stock edge inward
///   and ends on its holes' walls (the #1950 air plan). Where a piece
///   has no air side, the Offset rings cut the area from its outer
///   boundary in, and the note says why.
/// - Inside: an area without holes is the growth plan itself - it
///   starts at its bore in the core and walks out to the outer wall. An
///   area with holes cannot start on a hole wall without a full-width
///   slot, so the Offset rings cut it from its holes out, said.
///
/// Every ring fallback is `level_rings::ring_plan`'s (#3316), so it
/// takes that planner's order and its completeness guard. The trochoid
/// fallback is tried only under Auto: its loops follow the medial line
/// and have no ring order.
pub(crate) fn adaptive_passes_from(
    region: &Region,
    center: &Region,
    p: &PocketParams,
    what: &str,
    side: &StartSide,
) -> Result<Planned, GenError> {
    adaptive_passes_from_with_feeds(region, center, p, what, side).map(|(pl, _)| pl)
}

pub(crate) fn adaptive_passes_from_with_feeds(
    region: &Region,
    center: &Region,
    p: &PocketParams,
    what: &str,
    side: &StartSide,
) -> Result<(Planned, FeedScales), GenError> {
    let thin_stock = side.stock.as_ref().filter(|s| !s.is_empty());
    match side.start {
        PassStart::Auto => {
            adaptive_ordered_with_feeds(None, center, p, what, true, None, thin_stock, side.start, side.around_part, None, None)
        }
        PassStart::Outside => match thin_stock {
            Some(st) => adaptive_ordered_with_feeds(
                Some(region),
                center,
                p,
                what,
                false,
                Some(st),
                Some(st),
                side.start,
                side.around_part,
                None,
                None,
            ),
            None => Ok((rings(region, center, p, what, side, "has no stock outline to start from in the air")?, Vec::new())),
        },
        PassStart::Inside if center.loops().iter().any(|l| l.area() < 0.0) => {
            Ok((rings(region, center, p, what, side, "cannot start on a hole wall without a full-width slot")?, Vec::new()))
        }
        PassStart::Inside => {
            adaptive_ordered_with_feeds(Some(region), center, p, what, false, None, None, side.start, side.around_part, None, None)
        }
    }
}

/// Why the Trochoidal method refuses `start` (#3355), or `None`. Its
/// loops follow the area's medial line and have no ring order, so Inside
/// and Outside are refused by name, never ignored.
#[must_use]
pub fn trochoidal_pass_start_refusal(method: AdaptiveMethod, start: PassStart) -> Option<String> {
    (method == AdaptiveMethod::Trochoidal && start != PassStart::Auto).then(|| {
        format!(
            "Pass starts at {} is not available with the Trochoidal method - its loops follow the medial line and have no ring order; use Auto or Spiral",
            start.label()
        )
    })
}

/// The Offset rings in the order `side` asks, with the note that names
/// the switch (an order is never changed in silence).
fn rings(
    region: &Region,
    center: &Region,
    p: &PocketParams,
    what: &str,
    side: &StartSide,
    why: &str,
) -> Result<Planned, GenError> {
    let s = PocketStrategy::OffsetRings;
    let note = format!(
        "adaptive: Pass starts at {} - the HSM plan {why}{RINGS_FALLBACK}{what} in that order instead",
        side.start.label()
    );
    let (passes, ring_notes) = ring_plan(region, center, p, s, side)?;
    Ok((passes, area_notes(note, ring_notes), s, None, Vec::new()))
}

/// The notes of one area that the Offset rings cut in place of the HSM
/// plan (#3622). `note` names the fallback, and it is the one note that
/// [`super::pocket_hsm::rings_fallbacks`] counts for the area. Where the
/// completeness guard of the rings fell back too (`ring_notes`), `note`
/// names the Auto order that was cut, and the guard's note loses its
/// counted words: one area counts one time.
pub(super) fn area_notes(note: String, ring_notes: Vec<String>) -> Vec<String> {
    let note = match note.strip_suffix(IN_THAT_ORDER) {
        Some(head) if pass_start_fallbacks(&ring_notes) > 0 => format!("{head} in the Auto order instead"),
        _ => note,
    };
    std::iter::once(note).chain(ring_notes.into_iter().map(uncounted)).collect()
}

/// The last words of an Adaptive fallback note under Inside or Outside.
const IN_THAT_ORDER: &str = " in that order instead";

#[cfg(test)]
#[path = "pocket_hsm_start_tests.rs"]
mod tests;
