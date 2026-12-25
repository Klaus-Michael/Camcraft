//! What one fixture is to one other one, face by face (#8329).
//!
//! Provenance: our own reading of two meshes; see [`super`] for the laws.

use super::plan::{Face, over};
use super::{CONTACT_TOL, Steel};

/// A face is level, and two faces are parallel, when the height (or the
/// distance) changes by no more than this, mm for each mm. A contact within
/// [`CONTACT_TOL`] is then a strip of 10 mm or more, or the whole face.
const LEVEL: f64 = 0.002;
/// The distance to a face steeper than this, mm for each mm (45 degrees), is a
/// side clearance before it is a gap.
const SIDE: f64 = 1.01;

/// Why a fixture is asked about another one, the best reading first.
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
pub(super) enum Dist {
    /// Under a level face: the seat of the fixture.
    Level(f64),
    /// It touches on a line or on a slope, and is over the other one beside it.
    Line,
    /// Under a face that is not level.
    Slope(f64),
    /// To or from a side face only.
    Side(f64),
}

impl Dist {
    /// The distance, mm; 0 for a contact that is no seat.
    pub(super) fn mm(self) -> f64 {
        match self {
            Self::Level(g) | Self::Slope(g) | Self::Side(g) => g,
            Self::Line => 0.0,
        }
    }
}

/// The faces of one fixture that point down, read against the faces of
/// another one that point up.
#[derive(Clone, Debug, Default)]
pub(super) struct Pair {
    /// It rests on the other one with a flat, level face.
    pub(super) seat: bool,
    /// It touches in another way, or it reaches in.
    pub(super) into: bool,
    /// The distance, when it does not rest.
    pub(super) gap: Option<Dist>,
    /// Each other distance between two level faces, mm.
    pub(super) also: Vec<f64>,
}

fn least(old: &mut Option<f64>, gap: f64) {
    *old = Some(old.map_or(gap, |n| n.min(gap)));
}

/// Reads `up` over `low`; `None` when the budget is spent.
pub(super) fn read(up: &Steel, low: &Steel, pairs: &mut usize) -> Option<Pair> {
    let mut out = Pair::default();
    let highest = up.down.iter().flat_map(|t| [t.a.z, t.b.z, t.c.z]).fold(up.solid.min.z, f64::max);
    if !over(&up.solid, &low.solid) || low.solid.min.z >= highest + CONTACT_TOL {
        return Some(out);
    }
    let down: Vec<Face> = up.down.iter().map(Face::new).collect();
    let (mut level, mut slope, mut side) = (None, None, None);
    let mut steps: Vec<f64> = Vec::new();
    let (mut line, mut air, mut pierced) = (false, false, false);
    for t in &low.up {
        *pairs = pairs.checked_sub(down.len())?;
        let top = Face::new(t);
        for d in &down {
            let Some((gap, most)) = d.heights_over(&top) else { continue };
            let is_level = d.steep() <= LEVEL;
            if gap < -CONTACT_TOL {
                out.into = true;
                pierced |= !is_level || top.steep() > LEVEL;
            } else if gap > CONTACT_TOL {
                let to = if d.steep().max(top.steep()) > SIDE {
                    &mut side
                } else if is_level {
                    &mut level
                } else {
                    &mut slope
                };
                least(to, gap);
                if is_level && top.steep() <= LEVEL && !steps.iter().any(|s| (s - gap).abs() <= CONTACT_TOL) {
                    steps.push(gap);
                }
            } else if is_level && top.steep() <= LEVEL {
                return Some(Pair { seat: true, ..Pair::default() });
            } else {
                out.into = true;
                line = true;
                air |= most > CONTACT_TOL; // beside the line, in the same triangle
            }
        }
    }
    // No contact but a seat takes a distance away: it changes the name of the
    // reading only. A slope that goes through the other one is near it at the
    // crossing by the mesh, so a level face says the distance.
    out.gap = match (level, slope) {
        (Some(a), Some(b)) if !pierced && !line => Some(Dist::Level(f64::min(a, b))),
        (Some(a), _) => Some(Dist::Level(a)),
        (None, Some(_)) if line && !pierced => Some(Dist::Line),
        (None, Some(b)) => Some(Dist::Slope(b)),
        (None, None) if air && !pierced => Some(Dist::Line),
        (None, None) => side.map(Dist::Side),
    };
    if let Some(first) = out.gap {
        steps.retain(|s| (s - first.mm()).abs() > CONTACT_TOL);
        steps.sort_by(f64::total_cmp);
        out.also = steps;
    }
    Some(out)
}
