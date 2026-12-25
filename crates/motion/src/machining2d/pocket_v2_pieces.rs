//! The pieces of a V2 2D Pocket (#7791): each pocket outline with its own
//! islands is planned as one pocket, with its own entry, and the tool goes
//! from one to the next in rapids at the clearance plane. No piece is left
//! out: a piece that V2 refuses refuses the operation.
//! Provenance: our own design record `docs/decisions/7791-v2-islands.md`;
//! the nesting is that of plane regions (even and odd).

use super::{geometry, refuse};
use crate::cl::{MoveKind, PathBuilder, Toolpath};
use crate::geo2d::{Loop, Point2, Region};
use crate::geometry::Point3;
use crate::machining2d::face::GenError;

/// The pieces of `walls`, from the one with the lowest X on: each outer loop
/// with the holes that stand straight inside it. A pocket inside an island
/// is a piece of its own.
pub(super) fn of(walls: &Region) -> Result<Vec<Region>, GenError> {
    let (outer, holes): (Vec<&Loop>, Vec<&Loop>) = walls.loops().iter().partition(|l| l.area() > 0.0);
    let mut shells = Vec::with_capacity(outer.len());
    for o in outer {
        shells.push((geometry(Region::new(vec![o.clone()]))?, vec![o.clone()], o.area()));
    }
    for h in holes {
        let inside = |s: &Region| h.points().iter().all(|q| s.contains(*q));
        let home = shells.iter_mut().filter(|(s, _, _)| inside(s)).min_by(|a, b| a.2.total_cmp(&b.2));
        let Some((_, loops, _)) = home else {
            return Err(refuse("is refused: an island stands in no pocket"));
        };
        loops.push(h.clone());
    }
    let low = |loops: &[Loop]| {
        let pts = loops.first().map(|l| l.points()).unwrap_or(&[]);
        let least = |f: fn(&Point2) -> f64| pts.iter().map(f).fold(f64::INFINITY, f64::min);
        (least(|q| q.x), least(|q| q.y))
    };
    shells.sort_by(|a, b| {
        let (p, q) = (low(&a.1), low(&b.1));
        p.0.total_cmp(&q.0).then(p.1.total_cmp(&q.1))
    });
    shells.into_iter().map(|(_, loops, _)| geometry(Region::new(loops))).collect()
}

/// The paths of the pieces as one: up to `clearance` after each one, over to
/// the start of the next, and on.
pub(super) fn joined(paths: Vec<Toolpath>, clearance: f64) -> Result<Toolpath, GenError> {
    let mut out: Option<Toolpath> = None;
    for path in paths {
        let Some(whole) = out.as_mut() else {
            out = Some(path);
            continue;
        };
        let (Some(end), Some(next)) = (whole.end(), path.start()) else {
            return Err(refuse("is refused: the path of a pocket has no move"));
        };
        if (next.z - clearance).abs() > 1e-6 {
            return Err(refuse("is refused: the path of a pocket does not start at the clearance plane"));
        }
        let mut b = PathBuilder::new(end);
        for to in [Point3::new(end.x, end.y, clearance), next] {
            if b.at() != to {
                b.push(MoveKind::Rapid, to, None);
            }
        }
        whole.moves.extend(b.finish().moves);
        whole.moves.extend(path.moves);
        let new: Vec<String> = path.notes.into_iter().filter(|n| !whole.notes.contains(n)).collect();
        whole.notes.extend(new);
    }
    out.ok_or_else(|| GenError::Empty("the pocket has no outline".into()))
}
