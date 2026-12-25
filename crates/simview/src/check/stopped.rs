//! The stopped-spindle probe of the stock check (#7966): whether the flute of a feed, a
//! plunge, an arc or a cycle move can remove stock. It reads the full tool radius and has
//! three answers: the move cuts, the move is proved clear, or the stock field cannot tell
//! (a cut or a touch below its resolution), which the caller names not judged.
//! Provenance: a signed distance changes by at most the length of a step (it is
//! 1-Lipschitz, textbook), so reads that are all more than their spacing clear of material
//! prove the points between them clear. The ring disc and the column are those of `posed`.

use camcraft_sim::geometry::Point3;
use camcraft_sim::stock_sim::Stock;

use super::posed::{ring_least, Column};

/// A read deeper in material than this many cells proves a cut (over √3 / 2).
const DEEP: f64 = 0.9;
/// Reads that are all clearer of material than this many cells prove no cut (over √3 / 2 + 1).
const CLEAR: f64 = 1.9;

/// What one watched move does to the stock.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cut {
    /// No point of the flute is in material.
    Clear,
    /// The flute is in material at this tip point, deeper than the field's error.
    Hit(Point3),
    /// The flute is within the field's resolution of material at this tip point.
    Unsure(Point3),
}

/// Judge the flute (radius `r`, from the tip up to `flute_top` over it) at the tip points
/// `pts` of one move, about one cell apart. `z` is the stock's Z span. `column` is `None`
/// for the upright read (see `stock::Probe::run`), else the column along the tool axis.
///
/// The field answers a read with the distance at the centre of the read's cell, which is
/// at most half a cell diagonal (0.87 cell) from the read. The reads of a disc are at most
/// one cell apart, and so are the tip points and the planes of a column: a point of the
/// flute is at most one cell from a read. Thus
/// - a read deeper than `DEEP` cells is a cut: a point of the flute is then in material,
///   and a tool that only touches a surface that it cut before reads no deeper than 0.87;
/// - reads that are all more than `CLEAR` cells (0.87 + 1, rounded up) clear of material
///   prove the move clear;
/// - each other move is not decided.
///
/// A ball or bull end is narrower than its radius near the tip, so only a read within
/// `core` of the tool axis (the flat bottom: `r` for a flat end, 0 for a ball) can prove
/// a cut.
///
/// # Errors
/// `Err(())` when the reads exceed `reads`.
#[allow(clippy::too_many_arguments)] // the stock, the move's points, the tool and the read frame
pub fn judge(
    st: &Stock, pts: &[Point3], r: f64, core: f64, flute_top: f64, z: [f64; 2], column: Option<&Column>, reads: &mut usize,
) -> Result<Cut, ()> {
    let res = st.cell().max(0.01);
    let (deep, clear) = (DEEP * res, CLEAR * res);
    // The lowest plane that shows the material over the stock bottom (as the rapid probe).
    let floor = z[0] + (1.25 * res).min(0.5 * (z[1] - z[0]));
    let mut unsure = None;
    for &p in pts {
        let (all, inner) = match column {
            Some(c) => c.least(st, p, (0.0, flute_top), r, core, reads)?,
            None => {
                let top = p.z + flute_top;
                // Wholly over the stock top or under its bottom: nothing to cut.
                if p.z > z[1] || top <= z[0] {
                    continue;
                }
                // Upright cuts remove material from above only: the flute meets material
                // where its lowest readable plane in the stock does.
                let at = Point3::new(p.x, p.y, p.z.max(floor.min(top)));
                ring_least(st, at, ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0]), r, core, reads)?
            }
        };
        if inner < -deep {
            return Ok(Cut::Hit(p));
        }
        if unsure.is_none() && all <= clear {
            unsure = Some(p);
        }
    }
    Ok(unsure.map_or(Cut::Clear, Cut::Unsure))
}
