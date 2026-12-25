//! The links of the V2 2D Pocket between passes and between levels (#7796).
//! The kernel emitter crosses each hop at the clearance plane; this module
//! keeps that hop for the clearance link (and Auto, which only 2D Contour
//! reads), crosses it at the retract plane for the retract link, and for
//! the keep-down link stays at depth on a line whose whole tool disc stays
//! in material that the cuts of that level cleared, within the maximum
//! stay-down length; a keep-down link between levels then descends by the
//! rest of the level's own helix. A link that is not proved lifts to the
//! retract plane with a named note. Provenance: our own design record
//! `docs/decisions/7796-v2-pocket-links.md`; the dilation-erosion of polygon
//! geometry (Minkowski operations, de Berg et al., Computational Geometry,
//! ch. 13).

use crate::cl::{Move, MoveKind, Toolpath};
use crate::entry::Entry3D;
use crate::geo2d::{Point2, Region};
use crate::geometry::Point3;
use crate::links::{Link, Links, NOT_PROVED, TOO_LONG};

use super::{GenError, PocketParams};

/// The longest piece of a keep-down line outside the cleared area (mm).
const OUTSIDE: f64 = 1e-3;
/// Two heights closer than this are one level (mm).
const SAME_Z: f64 = 1e-6;

/// The refusal text (after the operation's lead) of the first level or pass
/// link that the V2 pocket does not plan.
pub(super) fn supported(links: &Links) -> Result<(), &'static str> {
    match links.transition {
        None | Some(Entry3D::Helix) => Ok(()),
        Some(Entry3D::Plunge) => Err("does not plan a plunge level transition yet: it enters each level by a helix"),
        Some(Entry3D::Ramp) => Err("does not plan a ramp level transition yet: it enters each level by a helix"),
        Some(_) => Err("does not plan this level transition yet: it enters each level by a helix"),
    }
}

/// `path` with each hop between two cuts planned by the link of its kind:
/// `links.level` where the next cut is deeper, else `links.pass`.
pub(super) fn relink(path: Toolpath, p: &PocketParams) -> Result<Toolpath, GenError> {
    let moves = path.moves.clone();
    let mut out: Vec<Move> = Vec::with_capacity(moves.len());
    let mut notes = Vec::new();
    let mut i = 0;
    while i < moves.len() {
        let Some(hop) = Hop::at(&moves, i) else {
            out.push(moves[i]);
            i += 1;
            continue;
        };
        let kind = if hop.deeper(&moves) { p.links.level } else { p.links.pass };
        let planned = match kind {
            Link::KeepDown => match keep_down(p, &moves, &out, &hop) {
                Ok(m) => Some(m),
                Err(why) => {
                    let a = moves[hop.up].from;
                    notes.push(format!(
                        "V2 pocket: the keep-down link from ({:.3}, {:.3}) at Z{:.3} lifts to the retract plane: it is {why}",
                        a.x, a.y, a.z
                    ));
                    None
                }
            },
            _ => None,
        };
        match (planned, kind) {
            (Some(m), _) => out.extend(m),
            (None, Link::Clearance | Link::Auto) => out.extend_from_slice(&moves[hop.up..hop.end]),
            (None, _) => out.extend(retract(p, &moves, &hop)),
        }
        i = hop.end;
    }
    let mut path = path;
    path.moves = out;
    path.notes.extend(notes);
    Ok(path)
}

/// One hop of the emitted path: the rapids up from a cut and across at the
/// clearance plane, then the descent (plunges, then the helix of a level) to
/// the first flat cut. `up..across+1` are the rapids; `across+1..end` the
/// descent; `end` is the first flat cut after it.
struct Hop {
    up: usize,
    across: usize,
    end: usize,
}

impl Hop {
    fn at(moves: &[Move], i: usize) -> Option<Hop> {
        let rising = |m: &Move| m.kind == MoveKind::Rapid && m.to.z > m.from.z + SAME_Z;
        let flat = |m: &Move| m.kind == MoveKind::Rapid && (m.to.z - m.from.z).abs() <= SAME_Z;
        if i == 0 || !rising(&moves[i]) || !flat(moves.get(i + 1)?) {
            return None;
        }
        let across = i + 1;
        let cut = |m: &Move| m.kind == MoveKind::Feed && (m.to.z - m.from.z).abs() <= SAME_Z;
        let end = (across + 1..moves.len()).find(|&k| cut(&moves[k]))?;
        let descends = moves[across + 1..end].iter().all(|m| m.kind != MoveKind::Rapid && m.to.z <= m.from.z + SAME_Z);
        descends.then_some(Hop { up: i, across, end })
    }

    /// The next cut is below the one that the hop leaves.
    fn deeper(&self, moves: &[Move]) -> bool {
        moves[self.end].from.z < moves[self.up].from.z - SAME_Z
    }
}

/// The hop of `hop` at the retract plane (the clearance plane without one):
/// up, across, and the descent from there.
///
/// Only a first descent move that is a straight plunge is shortened (or
/// dropped where the retract plane is at its foot). Each other descent (the
/// helix of a level, with no plunge before it) is kept whole: the hop
/// crosses no lower than its start, and a plunge joins the two. A hop with
/// no descent is kept as emitted (#7952 audit).
fn retract(p: &PocketParams, moves: &[Move], hop: &Hop) -> Vec<Move> {
    let descent = &moves[hop.across + 1..hop.end];
    let Some(first) = descent.first() else {
        return moves[hop.up..hop.end].to_vec();
    };
    let plunge = first.arc.is_none() && (first.to.x - first.from.x).hypot(first.to.y - first.from.y) <= SAME_Z;
    let foot = if plunge { first.to.z } else { first.from.z };
    let h = p.retract_z.unwrap_or(p.clearance_z).max(foot).min(p.clearance_z);
    let a = moves[hop.up].from;
    let b = first.from;
    let mut out = vec![
        rapid(a, Point3::new(a.x, a.y, h)),
        rapid(Point3::new(a.x, a.y, h), Point3::new(b.x, b.y, h)),
    ];
    if plunge {
        let m = Move { from: Point3::new(b.x, b.y, h), ..*first };
        if (m.from.z - m.to.z).abs() > SAME_Z {
            out.push(m);
        }
        out.extend_from_slice(&descent[1..]);
    } else {
        if h > b.z + SAME_Z {
            out.push(Move { kind: MoveKind::Plunge, from: Point3::new(b.x, b.y, h), to: b, feed: Some(p.plunge_feed), arc: None, axis: None, rotary: None });
        }
        out.extend_from_slice(descent);
    }
    out
}

fn rapid(from: Point3, to: Point3) -> Move {
    Move { kind: MoveKind::Rapid, from, to, feed: None, arc: None, axis: None, rotary: None }
}

/// The keep-down link of `hop`: a line at the depth of the cut that it
/// leaves to where the descent reaches that depth, then the rest of the
/// descent. `done` is the path so far, whose cuts at that depth clear the
/// line.
fn keep_down(p: &PocketParams, moves: &[Move], done: &[Move], hop: &Hop) -> Result<Vec<Move>, &'static str> {
    let a = moves[hop.up].from;
    let descent = &moves[hop.across + 1..hop.end];
    let k = descent.iter().position(|m| m.to.z < a.z - SAME_Z);
    let (to, rest): (Point3, Vec<Move>) = match k {
        // The descent ends at this depth: the line goes to its foot.
        None => (moves[hop.end].from, Vec::new()),
        Some(k) => {
            let m = descent[k];
            let (at, tail) = split(&m, a.z).ok_or(NOT_PROVED)?;
            let mut rest = vec![tail];
            rest.extend_from_slice(&descent[k + 1..]);
            (at, rest)
        }
    };
    let (a2, b2) = (Point2::new(a.x, a.y), Point2::new(to.x, to.y));
    if !p.links.within_stay_down((b2.x - a2.x).hypot(b2.y - a2.y)) {
        return Err(TOO_LONG);
    }
    let r = p.tool_diameter * 0.5;
    let cut: Vec<Vec<Point2>> = done.iter().filter(|m| m.kind == MoveKind::Feed && (m.from.z - a.z).abs() <= SAME_Z && (m.to.z - a.z).abs() <= SAME_Z).map(sampled).collect();
    if cut.is_empty() {
        return Err(NOT_PROVED);
    }
    let cleared = Region::sweep(&cut, r).and_then(|u| u.offset(-r)).map_err(|_| NOT_PROVED)?;
    let out = cleared.clip_polyline(&[a2, b2], false).map_err(|_| NOT_PROVED)?;
    let outside: f64 = out.iter().flat_map(|s| s.windows(2)).map(|w| (w[1].x - w[0].x).hypot(w[1].y - w[0].y)).sum();
    if outside > OUTSIDE {
        return Err(NOT_PROVED);
    }
    let mut line = vec![Move { kind: MoveKind::Feed, from: a, to: Point3::new(to.x, to.y, a.z), feed: Some(p.feed), arc: None, axis: None, rotary: None }];
    line.extend(rest);
    Ok(line)
}

/// The angle that move `m` sweeps about its arc centre `c`: a helix turn
/// that ends over its start sweeps a whole turn; a flat arc does not (the
/// emitter writes no flat full turn as one move).
fn sweep_of(m: &Move, c: Point2, ccw: bool) -> f64 {
    let tau = std::f64::consts::TAU;
    let a0 = (m.from.y - c.y).atan2(m.from.x - c.x);
    let a1 = (m.to.y - c.y).atan2(m.to.x - c.x);
    let s = if ccw { (a1 - a0).rem_euclid(tau) } else { -(a0 - a1).rem_euclid(tau) };
    if s.abs() < 1e-12 && (m.from.z - m.to.z).abs() > SAME_Z {
        if ccw { tau } else { -tau }
    } else {
        s
    }
}

/// Move `m` cut where it passes height `z`: the point there, and the rest
/// of `m` from it. A helix arc keeps its centre (its height is linear in
/// its angle); a straight move is cut on its line.
fn split(m: &Move, z: f64) -> Option<(Point3, Move)> {
    let dz = m.from.z - m.to.z;
    if !(dz > SAME_Z && m.from.z >= z - SAME_Z && z >= m.to.z - SAME_Z) {
        return None;
    }
    let t = ((m.from.z - z) / dz).clamp(0.0, 1.0);
    let at = match &m.arc {
        None => Point3::new(m.from.x + t * (m.to.x - m.from.x), m.from.y + t * (m.to.y - m.from.y), z),
        Some(arc) => {
            let c = arc.center;
            let a0 = (m.from.y - c.y).atan2(m.from.x - c.x);
            let rad = (m.from.x - c.x).hypot(m.from.y - c.y);
            let a = a0 + t * sweep_of(m, c, arc.ccw);
            Point3::new(c.x + rad * a.cos(), c.y + rad * a.sin(), z)
        }
    };
    Some((at, Move { from: at, ..*m }))
}

/// The points of the flat cut `m`, an arc at most 0.05 mm apart.
fn sampled(m: &Move) -> Vec<Point2> {
    let Some(arc) = &m.arc else {
        return vec![Point2::new(m.from.x, m.from.y), Point2::new(m.to.x, m.to.y)];
    };
    let c = arc.center;
    let a0 = (m.from.y - c.y).atan2(m.from.x - c.x);
    let rad = (m.from.x - c.x).hypot(m.from.y - c.y);
    let s = sweep_of(m, c, arc.ccw);
    let n = ((s.abs() * rad / 0.05).ceil() as usize).clamp(2, 4096);
    (0..=n).map(|k| a0 + s * (k as f64) / (n as f64)).map(|a| Point2::new(c.x + rad * a.cos(), c.y + rad * a.sin())).collect()
}
