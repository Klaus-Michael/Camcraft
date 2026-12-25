//! The proofs of a V2 pocket with islands (#7791), read off its moves: the
//! contact angle of each cut after the entry (`v2_contact`), each move inside
//! the walls and off the islands, each plunge into cleared material, and no
//! material left where the tool can reach. Provenance: our own; the swept area of a disc (`Region::sweep`).

use super::islands::Areas;
use super::{GenError, geometry, refuse};
use crate::cl::{MoveKind, Toolpath};
use crate::geo2d::{Point2, Region};
use crate::machining2d::v2_shared::contact::largest;

/// How far (mm) a move may stand past the walls, and how thick the material
/// may be that the moves leave: the rounding of the arcs and of the chords.
const CUT_TOLERANCE: f64 = 0.008;
/// The chord error (mm) of an arc that is read as chords.
const CHORD: f64 = 0.001;
/// The area (mm2) under a plunge that is rounding and no material.
const PLUNGE_AREA: f64 = 1e-3;
/// The chords of one piece of the path when its swept area is read.
const PIECE: usize = 40;

/// The largest contact angle (deg) of the cuts of `path` after its entries,
/// and its place.
pub(super) fn load(areas: &Areas, walls: &Region, path: &Toolpath) -> Result<(f64, Point2), GenError> {
    let (deg, at) = largest(walls, path, areas.r);
    if !deg.is_finite() {
        return Err(refuse("is refused: the contact angle of its moves cannot be read"));
    }
    Ok((deg, at))
}

/// [`covers`] at each floor of `zs`: the last gate before a path is given out.
pub(super) fn proved(areas: &Areas, path: &Toolpath, zs: &[f64]) -> Result<(), GenError> {
    zs.iter().try_for_each(|&z| {
        crate::cancel::check_inner()?;
        covers(areas, path, z)
    })
}

/// Refuses a level at `z` with a move that cuts a wall or an island, with a
/// plunge into material that still stands, or that leaves material where the
/// tool can reach. Only a feed on the floor cuts.
pub(super) fn covers(areas: &Areas, path: &Toolpath, z: f64) -> Result<(), GenError> {
    let r = areas.r;
    let may = geometry(areas.finish.offset_fine(CUT_TOLERANCE, CHORD))?;
    let mut rest = geometry(areas.finish.offset_fine(r - CUT_TOLERANCE, CHORD))?;
    let mut walk: Vec<Point2> = Vec::new();
    let on = |q: f64| (q - z).abs() < 1e-6;
    let low = |q: f64| q < z + 1e-6;
    for m in &path.moves {
        let feed = m.kind != MoveKind::Rapid;
        if feed && on(m.to.z) && !on(m.from.z) && m.arc.is_none() {
            cut(&mut rest, &mut walk, r)?;
            let at = Point2::new(m.to.x, m.to.y);
            let disc = geometry(Region::sweep(&[vec![at]], r - 2.0 * CUT_TOLERANCE))?;
            if rest.area() - geometry(rest.difference(&disc))?.area() > PLUNGE_AREA {
                return Err(refuse(&format!("is refused: a plunge at X{:.3} Y{:.3} would go into material", at.x, at.y)));
            }
        }
        for (a, b) in m.segments3(CHORD) {
            let (pa, pb) = (Point2::new(a.x, a.y), Point2::new(b.x, b.y));
            if (low(a.z) || low(b.z)) && !(may.contains(pa) && may.contains(pb)) {
                return Err(refuse(&format!("is refused: a move at X{:.3} Y{:.3} would cut into a wall or an island", pb.x, pb.y)));
            }
            if !(feed && on(a.z) && on(b.z)) {
                cut(&mut rest, &mut walk, r)?;
                continue;
            }
            if walk.is_empty() {
                walk.push(pa);
            }
            walk.push(pb);
            if walk.len() > PIECE {
                cut(&mut rest, &mut walk, r)?;
                walk.push(pb);
            }
        }
    }
    cut(&mut rest, &mut walk, r)?;
    if let Some(q) = rest.loops().iter().find(|l| l.area() > 0.0).and_then(|l| l.points().first()) {
        return Err(refuse(&format!(
            "is refused: the moves leave {:.4} mm2 of material at Z{z:.3}, near X{:.3} Y{:.3}",
            rest.area(),
            q.x,
            q.y
        )));
    }
    Ok(())
}

/// Takes the area that the tool sweeps along `walk` off `rest`, and empties
/// the walk.
fn cut(rest: &mut Region, walk: &mut Vec<Point2>, r: f64) -> Result<(), GenError> {
    let walk = std::mem::take(walk);
    if walk.len() > 1 && !rest.loops().is_empty() {
        *rest = geometry(rest.difference(&geometry(Region::sweep(&[walk], r))?))?;
    }
    Ok(())
}
