//! #4095: the note that a deepened start has no pilot hole. The move to the
//! deepened start is a feed at the pre-positioning feed, made for a tool that
//! already stands in a drilled hole. Where the stock the program ahead leaves
//! is not open down to that start, the feed cuts material, and the operation
//! says so: the hole is named, never dropped silently.
//!
//! Provenance: our own law, on the bore reading of [`super::bore_ahead`]; the
//! deepened start is the one of the HEIDENHAIN manuals 533 190-22 p. 348 and
//! 1303406-22 p. 100, read for behaviour only.

use super::bore_ahead::open_to;
use super::drill_prior::PriorCell;
use crate::cl::{DeepPeck, Toolpath};
use crate::drilling::Hole;
use crate::geometry::Triangle;
use crate::machining2d::GenError;
use crate::rest::DrillAhead;
use crate::units::{self, Unit};

/// One note for each hole whose deepened start is not open (the first
/// three named, then a count). Empty when the group states no deepened
/// start, or each start stands in a bore the stock ahead already has.
/// Refused by name: a pre-positioning feed above the plunge feed where the
/// start is not open (the feed would cut solid stock at a free feed).
#[allow(clippy::too_many_arguments)]
pub(super) fn notes(
    path: &Toolpath,
    holes: &[Hole],
    dp: &DeepPeck,
    d: f64,
    stock: Option<&[Triangle]>,
    prior: &mut PriorCell,
    revolved: bool,
    drills: &[DrillAhead],
    unit: Unit,
    plunge_feed: f64,
) -> Result<Vec<String>, GenError> {
    if dp.start_depth <= 0.0 {
        return Ok(Vec::new());
    }
    let u = unit.suffix();
    let l = |v: f64| units::len(v, unit, 3);
    let mut shut: Vec<String> = Vec::new();
    for (i, (h, c)) in holes.iter().zip(&path.cycles).enumerate() {
        if open_to(h, 0.5 * d, c.r_z - dp.start_depth, stock, prior, revolved, drills).is_err() {
            shut.push(format!("hole {} at ({}, {})", i + 1, l(h.xy.x), l(h.xy.y)));
        }
    }
    if shut.is_empty() {
        return Ok(Vec::new());
    }
    if let Some(f) = dp.preposition_feed.filter(|f| *f > plunge_feed) {
        return Err(GenError::Invalid(format!(
            "deep-hole pecking: the pre-positioning feed {} would feed into solid stock at a free feed (the plunge feed is {}) at the deepened start {} {u}: {}. \
             Set the pre-positioning feed to the plunge feed or less (or leave it empty), drill a pilot first, or set the deepened start to 0",
            units::feed(f, unit),
            units::feed(plunge_feed, unit),
            l(dp.start_depth),
            shut.iter().take(3).cloned().collect::<Vec<_>>().join("; ")
        )));
    }
    let shown = shut.iter().take(3).cloned().collect::<Vec<_>>().join("; ");
    let more = if shut.len() > 3 { format!(" and {} more", shut.len() - 3) } else { String::new() };
    Ok(vec![format!(
        "Deep-hole pecking: the deepened start {} {u} feeds into material with no pilot hole of this drill's diameter: {shown}{more}. \
         The feed to the start is at the pre-positioning feed - drill a pilot first, or set the deepened start to 0",
        l(dp.start_depth)
    )])
}
