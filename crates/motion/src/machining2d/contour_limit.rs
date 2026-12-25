//! A Contour confined to a Limit boundary: the closed rings it would ride
//! are clipped to the boundary, and each stretch that is kept becomes an
//! open run, which the open-run contour cuts on its air side with its
//! leads past both ends. A ring wholly inside the boundary stays a closed
//! ring; a ring wholly outside is not cut. For example, a plate wider than
//! the machine's travel is cut in two setups turned 180 degrees, and each
//! setup cuts only its own part of the outline, past the joint by the
//! overlap the boundary takes in.
//!
//! Provenance: machining-region containment of published CAM practice
//! (a toolpath kept to a bounding region, trimmed open where it leaves
//! it); the clip is `geo2d`'s line-against-polygon clip. The laws are
//! ours. No vendor material consulted.

use crate::geo2d::{Loop, Point2, Region, RingClip};

use super::face::GenError;

/// A kept stretch shorter than this (mm) is a touch of the boundary,
/// not a cut.
const MIN_STRETCH: f64 = 1e-3;
/// How far (mm) off a kept ring the side probes stand.
const PROBE: f64 = 1e-3;
/// How far (mm) the Limit is grown before the clip, so a ring edge or a
/// run that lies on the Limit's own edge counts as inside it (the clip
/// alone decides such a stretch by the half-open ray rule and can drop
/// it). A kept stretch ends at most this far past the Limit.
const ON_LIMIT: f64 = 1e-4;

/// The rings and runs left inside a Limit boundary.
#[derive(Clone, Debug, PartialEq)]
pub struct Confined {
    /// The rings wholly inside the boundary, cut as closed rings. The
    /// input region unchanged when the boundary cuts nothing.
    pub rings: Region,
    /// The kept stretches of the clipped rings, then the kept stretches
    /// of the picked open runs, each in its source's order.
    pub runs: Vec<Vec<Point2>>,
    /// How many rings the boundary cut open.
    pub opened: usize,
    /// The path note that says what the boundary did; `None` when it cut
    /// nothing.
    pub note: Option<String>,
}

/// Confine a Contour's `rings` (the region whose loops it rides) and its
/// open `runs` to `limit`. A ring wholly inside stays a ring; a ring the
/// boundary crosses gives its inside stretches as open runs; a run keeps
/// its inside stretches. A stretch on the Limit's own edge is inside it
/// (the Limit is grown by [`ON_LIMIT`] first). Refused by name: an empty
/// boundary, nothing left inside it, and a ring kept whole whose material
/// side would change because a ring around it was cut open (a hole kept
/// while its outline is cut open).
pub fn confine_to_limit(rings: &Region, runs: &[Vec<Point2>], limit: &Region) -> Result<Confined, GenError> {
    if limit.is_empty() || limit.area().abs() <= 0.0 {
        return Err(GenError::Invalid("the Limit boundary encloses no area - pick a closed ring or face".into()));
    }
    let limit = &limit.offset_sharp(ON_LIMIT)?;
    let mut kept: Vec<Loop> = Vec::new();
    let mut out: Vec<Vec<Point2>> = Vec::new();
    let mut opened = 0usize;
    let mut dropped = 0usize;
    for l in rings.loops() {
        match limit.clip_ring(l.points(), true)? {
            RingClip::Whole => kept.push(l.clone()),
            RingClip::Pieces(pieces) => {
                let before = out.len();
                out.extend(pieces.into_iter().filter(|p| long_enough(p)));
                if out.len() > before {
                    opened += 1;
                } else {
                    dropped += 1;
                }
            }
        }
    }
    let ring_runs = out.len();
    let mut runs_cut = 0usize;
    for r in runs {
        let pieces = limit.clip_polyline(r, true)?;
        let whole = pieces.len() == 1 && pieces[0].first() == r.first() && pieces[0].last() == r.last();
        if !whole {
            runs_cut += 1;
        }
        out.extend(pieces.into_iter().filter(|p| long_enough(p)));
    }
    if opened == 0 && dropped == 0 && runs_cut == 0 {
        return Ok(Confined { rings: rings.clone(), runs: out, opened: 0, note: None });
    }
    let kept_region = if opened == 0 && dropped == 0 {
        rings.clone()
    } else if kept.is_empty() {
        Region::empty()
    } else {
        let r = Region::new(kept.clone())?;
        for l in &kept {
            same_side(l, rings, &r)?;
        }
        r
    };
    if kept_region.is_empty() && out.is_empty() {
        return Err(GenError::Empty(
            "the Limit boundary holds none of the contour's rings or runs - move it over the outline to cut".into(),
        ));
    }
    let mut said = Vec::new();
    if opened > 0 {
        said.push(format!(
            "{opened} ring(s) cut open into {ring_runs} stretch(es), each cut on its air side as an open run with its leads past both ends"
        ));
    }
    if !kept.is_empty() && opened + dropped > 0 {
        said.push(format!("{} ring(s) inside it cut whole", kept.len()));
    }
    if dropped > 0 {
        said.push(format!("{dropped} ring(s) outside it left uncut"));
    }
    if runs_cut > 0 {
        said.push(format!("{runs_cut} open run(s) trimmed to it"));
    }
    let note = Some(format!("contour: the Limit boundary keeps the cut inside it - {}", said.join("; ")));
    Ok(Confined { rings: kept_region, runs: out, opened, note })
}

fn long_enough(p: &[Point2]) -> bool {
    p.len() >= 2 && p.windows(2).map(|w| (w[1].x - w[0].x).hypot(w[1].y - w[0].y)).sum::<f64>() > MIN_STRETCH
}

/// A ring kept whole must keep its material on the side it had in the
/// full region: a hole whose outline was cut open would read as an
/// outline of its own, and its contour would stand on the wrong side.
fn same_side(l: &Loop, full: &Region, kept: &Region) -> Result<(), GenError> {
    let pts = l.points();
    let n = pts.len();
    let Some((a, b)) = (0..n)
        .map(|i| (pts[i], pts[(i + 1) % n]))
        .max_by(|(a, b), (c, d)| seg_len(*a, *b).total_cmp(&seg_len(*c, *d)))
    else {
        return Ok(());
    };
    let len = seg_len(a, b);
    if len <= 4.0 * PROBE {
        return Ok(());
    }
    let m = Point2::new((a.x + b.x) * 0.5, (a.y + b.y) * 0.5);
    let (nx, ny) = (-(b.y - a.y) / len * PROBE, (b.x - a.x) / len * PROBE);
    for q in [Point2::new(m.x + nx, m.y + ny), Point2::new(m.x - nx, m.y - ny)] {
        if full.contains(q) != kept.contains(q) {
            return Err(GenError::invalid_at(
                format!(
                    "the Limit boundary keeps the ring near ({:.3}, {:.3}) whole but cuts open the ring around it - \
                     its material side would change; cut it in an operation of its own, or move the boundary",
                    m.x, m.y
                ),
                crate::geometry::Point3::new(m.x, m.y, 0.0),
            ));
        }
    }
    Ok(())
}

fn seg_len(a: Point2, b: Point2) -> f64 {
    (b.x - a.x).hypot(b.y - a.y)
}

#[cfg(test)]
#[path = "contour_limit_tests.rs"]
mod tests;
