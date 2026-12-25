//! The station split of a swarf cut (#6265): a straight cut whose pose
//! turns a few degrees between its two stations (near the rims of an open
//! tube, where the lean law hands over to the ruling) can stand its flank
//! a few microns past the tolerance between the two ends, although each
//! end is proved. Such a cut gets one more station on its own ball line,
//! with a pose that the swept flank proves on both halves: the turn then
//! happens early or late in the move instead of evenly.
//!
//! The ball centre of the new station lies on the straight centre line of
//! the two planned centres (the pivot law: the ball cuts what the plan
//! says). A cut is split only when both halves are proved by the same
//! proof as the guard (`stamp_between::sweep_proved`); otherwise it stays
//! as it is, and the guard refuses it by name.
//!
//! Provenance: inserting a station to bound the interpolation error of
//! the tool axis is general multi-axis practice; our own design notes, no
//! vendor material consulted.

use crate::cl::{is_vertical, Move, MoveKind, Toolpath};
use crate::geometry::{Point3, Triangle};

use super::retip::{along, UP};
use super::stamp_between::{facet_boxes, sweep_proved, Motion, Sweep};
use super::stamp_pose::Mesh;

/// Where the new station may stand, as fractions of the move, in the
/// order tried.
const AT: [f64; 5] = [0.5, 0.25, 0.75, 0.125, 0.875];

/// The station split over a posed path (module doc): each straight feed
/// that holds a lean at an end and whose swept flank is not proved to
/// `tol` (ball radius `r`) is cut in two at a proved station where one
/// exists. Returns the path and the number of cuts split.
pub(super) fn split_turns(path: &Toolpath, facets: &[Triangle], r: f64, tol: f64) -> (Toolpath, usize) {
    let boxes = facet_boxes(facets);
    let mesh = Mesh::new(facets, &boxes);
    let proved = |m: Motion| sweep_proved(m, r, tol, mesh.facets, mesh.boxes, &mesh.bounds) == Sweep::Clear;
    let mut out: Vec<Move> = Vec::with_capacity(path.moves.len());
    let (mut held, mut splits) = (UP, 0usize);
    for mv in &path.moves {
        let a0 = held;
        let a1 = mv.axis.unwrap_or(held);
        held = a1;
        let m = Motion { tip0: mv.from, a0, tip1: mv.to, a1 };
        let lean = !(is_vertical(&a0) && is_vertical(&a1));
        if mv.kind != MoveKind::Feed || mv.arc.is_some() || !lean || proved(m) {
            out.push(*mv);
            continue;
        }
        match station(m, r, &proved) {
            Some((tip, a)) => {
                let mut first = *mv;
                first.to = tip;
                first.axis = Some(a);
                let mut second = *mv;
                second.from = tip;
                second.axis = Some(a1);
                out.push(first);
                out.push(second);
                splits += 1;
            }
            None => out.push(*mv),
        }
    }
    let mut split = Toolpath::new(out);
    path.copy_notes_to(&mut split);
    (split, splits)
}

/// The first station (tip and pose) on the ball line of `m` whose two
/// halves are both proved: the pose of the end, then of the start, at
/// each fraction of [`AT`].
fn station(m: Motion, r: f64, proved: &impl Fn(Motion) -> bool) -> Option<(Point3, [f64; 3])> {
    let (c0, c1) = (along(m.tip0, m.a0, r), along(m.tip1, m.a1, r));
    for t in AT {
        let c = Point3::new(c0.x + (c1.x - c0.x) * t, c0.y + (c1.y - c0.y) * t, c0.z + (c1.z - c0.z) * t);
        for a in [m.a1, m.a0] {
            let tip = along(c, a, -r);
            if proved(Motion { tip1: tip, a1: a, ..m }) && proved(Motion { tip0: tip, a0: a, ..m }) {
                return Some((tip, a));
            }
        }
    }
    None
}
