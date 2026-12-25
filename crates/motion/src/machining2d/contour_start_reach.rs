//! The nearest ring within reach of a user pick (#1448, #1473): which
//! closed contour ring a start or exit point belongs to, refused by name
//! when the pick sits farther than the wall offset plus one tool diameter
//! from every ring; the whole-model contour defers such a miss to a later
//! band (#2539). Split out of `contour_start.rs` (400-line law).
//! Provenance: first principles - the closest point on a polyline; no
//! vendor material consulted.

use crate::geo2d::{Loop, Point2};

use super::contour_params::ContourParams;
use super::contour_start::nearest_on_ring;
use super::face::GenError;

/// The farthest a pick may sit from the cutter-centre ring it starts:
/// the wall's own offset (radius plus stock to leave) and one tool
/// diameter of slack for a click beside the wall.
pub(super) fn reach(p: &ContourParams) -> f64 {
    p.tool_diameter * 1.5 + p.stock_to_leave
}

/// A pick that ring `.0` takes at `.1`, or a miss refused by name.
pub(super) type Picked = Result<(usize, Point2), GenError>;

/// The ring (index into `loops`) nearest the pick `q`, refused by name
/// when it lies farther than [`reach`] from every ring. `at` names the
/// pick, `what` is "start" or "exit".
pub(super) fn nearest_ring(loops: &[&Loop], q: Point2, at: &str, what: &str, p: &ContourParams) -> Result<(usize, Point2), GenError> {
    let best = loops
        .iter()
        .enumerate()
        .filter_map(|(i, l)| nearest_on_ring(l.points(), q).map(|(_, _, d2)| (i, d2)))
        .min_by(|a, b| a.1.total_cmp(&b.1));
    let Some((i, d2)) = best else {
        return Err(GenError::Invalid(format!("{at}: no contour ring to {what} on")));
    };
    let d = d2.sqrt();
    let lim = reach(p);
    if d.is_nan() || d > lim {
        return Err(GenError::Invalid(format!(
            "{at} is {d:.3} mm from the nearest cutter path, farther than the {lim:.3} mm a \
             {what} point may sit from it - pick on or beside the wall to cut"
        )));
    }
    Ok((i, q))
}
