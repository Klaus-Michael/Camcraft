//! #6549: the stock top a staged Face reads, under every place its final path cuts.
//! Provenance: our own rule; the reading is #5641's remaining-stock maximum over a
//! region, read over the disc swept by the tool (the Minkowski sum of `Region::sweep`).

use super::super::{GenError, Point2, Region};
use super::face_floor::{Floors, FLANK};
use crate::cl::{MoveKind, Toolpath};

/// How many times the Face is staged again before it refuses.
const SETTLE_TRIES: usize = 4;

/// The chord tolerance (mm) of the arcs of the path when it is swept. A
/// chord lies inside its arc by at most this, so the sweep radius grows by
/// it too: the swept region never misses a place the tool reaches.
const CHORD_TOL: f64 = 0.005;

/// The facer's own (turned) region, turned back: where the first try reads
/// the stock (#8152). Rows, overrun, turns and a run-on to air that leave
/// it are read by [`settle`] over the path itself.
pub(in crate::operation) fn face_seed(laid: &Region, turn: f64) -> Result<Region, GenError> {
    super::super::boundary_turn::turn_region(laid, -turn)
}

/// Where `path` can meet material: the disc of radius `r` swept along
/// every move that is not a rapid, and along every rapid that goes down
/// (#8152: the tool's own footprint, not a box round it, so stock that
/// stands beside the path and that the tool never reaches is not read).
/// `None` for a path with no such move.
fn swept(path: &Toolpath, r: f64) -> Result<Option<Region>, GenError> {
    let mut runs: Vec<Vec<Point2>> = Vec::new();
    let mut last: Option<Point2> = None;
    for m in path.moves.iter().filter(|m| m.kind != MoveKind::Rapid || m.to.z < m.from.z) {
        for (a, b) in m.chords(CHORD_TOL) {
            match runs.last_mut() {
                Some(run) if last == Some(a) => run.push(b),
                _ => runs.push(vec![a, b]),
            }
            last = Some(b);
        }
    }
    if runs.is_empty() {
        return Ok(None);
    }
    Ok(Some(Region::sweep(&runs, r + CHORD_TOL)?))
}

/// The staged Face (#6549 review): `face(top)` is the whole Face, run-on
/// to air included, staged from stock top `top`. The first try reads the
/// stock that earlier operations left over `seed` (`read`; `None` reads
/// as the raw top `raw`). The stock is then read again under every place
/// the final path cuts: the disc of the tool radius `r` swept along it;
/// when that stands higher, the Face is staged again from it. So no level
/// bites deeper than the stepdown into stock that the tool meets, and
/// stock beside the path that the tool never meets refuses nothing (#8152).
///
/// When that refuses the Face and `floors` (the floors the cuts ahead
/// cleared) are given, the Face is staged again from the floor under
/// `seed`, and kept only when the floors prove every stock top under the
/// final path that the grid read put over its top ([`Floors::proved`]).
/// Otherwise the first refusal stands. A Face that the grid read stages
/// keeps its path byte for byte.
pub(in crate::operation) fn settle(
    seed: &Region,
    r: f64,
    raw: Option<f64>,
    mut read: impl FnMut(&Region) -> Option<f64>,
    floors: Option<&Floors>,
    mut face: impl FnMut(Option<f64>) -> Result<Toolpath, GenError>,
) -> Result<Toolpath, GenError> {
    let refused = match stage(read(seed).or(raw), r, raw, &mut read, None, &mut face) {
        Ok(path) => return Ok(path),
        Err(e) => e,
    };
    let Some(floors) = floors else { return Err(refused) };
    let first = match seed.offset(-FLANK).map(|inner| floors.under(&inner)) {
        Ok(Ok(Some(z))) => read(seed).or(raw).map_or(z, |top| top.min(z)),
        _ => return Err(refused),
    };
    let mut path = stage(Some(first), r, raw, &mut read, Some(floors), &mut face).map_err(|_| refused)?;
    path.notes.push(crate::rest::ahead::FACE_FLOOR_NOTE.to_owned());
    Ok(path)
}

/// [`settle`] from the stock top `top`, the floors read only by a retry.
fn stage(
    mut top: Option<f64>,
    r: f64,
    raw: Option<f64>,
    read: &mut impl FnMut(&Region) -> Option<f64>,
    floors: Option<&Floors>,
    face: &mut impl FnMut(Option<f64>) -> Result<Toolpath, GenError>,
) -> Result<Toolpath, GenError> {
    for _ in 0..SETTLE_TRIES {
        let path = face(top)?;
        let Some(cut) = swept(&path, r)? else { return Ok(path) };
        let mut over = read(&cut).or(raw);
        if over.is_none() && top.is_some() {
            return Err(GenError::Invalid("Face cannot read the stock top under its entry run-on".into()));
        }
        if over > top
            && let Some(f) = floors
            && let Some(z) = f.proved(&path, r, raw, read)?
        {
            over = over.map(|o| o.min(z));
        }
        // `None` (no stock top known) is the lowest: a known top restages.
        if over <= top {
            return Ok(path);
        }
        top = over;
    }
    Err(GenError::Invalid("Face cannot settle the stock top under its entry run-on: the stock that earlier operations left keeps rising".into()))
}
