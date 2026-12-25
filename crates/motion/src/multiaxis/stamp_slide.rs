//! The axial link of a swarf path (#6265): where the moves between two
//! cuts (the link law's retract along the contact normal, the plan's
//! retract to the clearance plane, a swing, a plunge) are not proved in
//! air for their whole length, the tool leaves along its OWN axis.
//!
//! A swarf tool lies with its flank along the ruling. Inside an open
//! tube a retract along the contact normal, or straight up, carries that
//! flank through the wall across the bore (#6265: 2.95 mm at the rims).
//! A slide along the tool's own axis sweeps no new space: under a held
//! pose the column of each tip on the slide is the start column, which
//! the rapid proof already reads out past the part's shell. So the link
//! becomes:
//!
//! 1. a stand-off along the contact normal at the exit, a fraction of the
//!    ball radius, under the outgoing pose;
//! 2. a slide back along the outgoing axis until the tip stands past the
//!    part's farthest vertex along that axis (the whole tool is then on
//!    the far side of a plane that the part does not cross);
//! 3. the swing to the mirror point of the entry, under the incoming pose
//!    (a turn not proved where it stands is lifted over the part by the
//!    tool's reach, `stamp_rapid::lift_turns`);
//! 4. the slide in along the incoming axis to the entry's stand-off;
//! 5. a plunge along the entry's contact normal onto the entry tip.
//!
//! The route replaces the old moves only when each of its moves is proved
//! by the same proofs as the guard (`stamp_between::guard_between`): the
//! rapid model of #6264 for a rapid, the swept flank for the plunge, and
//! for a turn the lift of `lift_turns`. Otherwise the old moves stay, and
//! the guard refuses them by name. Nothing here weakens a proof.
//!
//! Provenance: retract and re-approach along the tool axis is general
//! multi-axis practice (machine-tool handbooks); the half-space argument
//! is elementary geometry. Our own design notes; no vendor material.

use crate::cl::{is_vertical, Move, MoveKind, Toolpath};
use crate::geometry::{Point3, Triangle};

use super::avoid::Shank;
use super::retip::{along, UP};
use super::stamp_between::{facet_boxes, sweep_proved, Motion, Sweep};
use super::stamp_link::contact_normal;
use super::stamp_pose::Mesh;
use super::stamp_rapid::{rapid_proved, reach, same_pose, LIFT};

/// The stand-offs along the contact normal that the route tries, as
/// fractions of the ball radius: the largest proved one wins.
const STAND_OFF: [f64; 3] = [1.0, 0.5, 0.25];

/// The most rapid legs one slide is cut into.
const MAX_LEGS: usize = 32;

/// A move from `a` to `b` that holds the pose `x`.
fn held(a: Point3, b: Point3, x: [f64; 3]) -> Motion {
    Motion { tip0: a, a0: x, tip1: b, a1: x }
}

/// A rapid from `a` to `b` that states the pose `x`.
fn rapid(a: Point3, b: Point3, x: [f64; 3]) -> Move {
    let mut m = Move::new(MoveKind::Rapid, a, b, None);
    m.axis = Some(x);
    m
}

/// The proof context of one path.
struct Ctx<'a> {
    mesh: Mesh<'a>,
    verts: Vec<Point3>,
    r: f64,
    tol: f64,
    stack: &'a Shank,
    top: Option<f64>,
}

impl Ctx<'_> {
    /// Whether one move is proved as `guard_between` proves it.
    fn proved(&self, kind: MoveKind, arc: bool, m: Motion) -> bool {
        if is_vertical(&m.a0) && is_vertical(&m.a1) {
            return true;
        }
        if kind == MoveKind::Rapid {
            return rapid_proved(m, self.r, self.tol, self.stack, &self.mesh) == Sweep::Clear;
        }
        !arc && sweep_proved(m, self.r, self.tol, self.mesh.facets, self.mesh.boxes, &self.mesh.bounds) == Sweep::Clear
    }

    /// The slide along `a` from tip `t` that puts the tip past every
    /// vertex of the part along `a` (zero when it already stands there).
    /// `None` when it is not finite.
    fn slide(&self, t: Point3, a: [f64; 3]) -> Option<f64> {
        let far = self
            .verts
            .iter()
            .map(|v| (v.x - t.x) * a[0] + (v.y - t.y) * a[1] + (v.z - t.z) * a[2])
            .fold(f64::NEG_INFINITY, f64::max);
        let l = (far + LIFT).max(0.0);
        l.is_finite().then_some(l)
    }

    /// Whether the swing from `e` (pose `p`) to `s` (pose `q`) is proved,
    /// where it stands or lifted as `lift_turns` lifts it.
    fn swing_proved(&self, e: Point3, p: [f64; 3], s: Point3, q: [f64; 3]) -> bool {
        let here = Motion { tip0: e, a0: p, tip1: s, a1: q };
        if same_pose(p, q) || rapid_proved(here, self.r, 0.0, self.stack, &self.mesh) == Sweep::Clear {
            return self.proved(MoveKind::Rapid, false, here);
        }
        let Some(top) = self.top else { return false };
        let dz = (top - e.z.min(s.z)).max(0.0);
        let up = |t: Point3| Point3::new(t.x, t.y, t.z + dz);
        [
            Motion { tip0: e, a0: p, tip1: up(e), a1: p },
            Motion { tip0: up(e), a0: p, tip1: up(s), a1: q },
            Motion { tip0: up(s), a0: q, tip1: s, a1: q },
        ]
        .into_iter()
        .all(|m| self.proved(MoveKind::Rapid, false, m))
    }

    /// The slide from `a` to `b` under the held pose `x` as rapid legs,
    /// each proved: one leg, else 2, 4, ... [`MAX_LEGS`] equal legs (a
    /// rapid may run as a dogleg inside the box of its ends, so a slide
    /// across the axes is proved in legs whose boxes stay near the line).
    /// Empty when `a` is `b`; `None` when no count proves.
    fn legs(&self, a: Point3, b: Point3, x: [f64; 3]) -> Option<Vec<(Point3, Point3)>> {
        if a == b {
            return Some(Vec::new());
        }
        let mut n = 1usize;
        while n <= MAX_LEGS {
            let at = |k: usize| {
                let t = k as f64 / n as f64;
                Point3::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t, a.z + (b.z - a.z) * t)
            };
            let legs: Vec<(Point3, Point3)> = (0..n).map(|k| (at(k), if k + 1 == n { b } else { at(k + 1) })).collect();
            if legs.iter().all(|&(p, q)| self.proved(MoveKind::Rapid, false, held(p, q, x))) {
                return Some(legs);
            }
            n *= 2;
        }
        None
    }

    /// The axial route from the cut end `e` (pose `p`) to the cut start
    /// `s` (pose `q`), every move proved, or `None`.
    fn route(&self, e: Point3, p: [f64; 3], s: Point3, q: [f64; 3], plunge_feed: f64) -> Option<Vec<Move>> {
        let (ne, _) = contact_normal(along(e, p, self.r), self.mesh.facets, self.mesh.boxes);
        let (ns, _) = contact_normal(along(s, q, self.r), self.mesh.facets, self.mesh.boxes);
        for k in STAND_OFF {
            let d = k * self.r;
            let (e1, s1) = (along(e, ne, d), along(s, ns, d));
            let (Some(l0), Some(l1)) = (self.slide(e1, p), self.slide(s1, q)) else { return None };
            let (e2, s2) = (along(e1, p, l0), along(s1, q, l1));
            if !(self.swing_proved(e2, p, s2, q) && self.proved(MoveKind::Plunge, false, held(s1, s, q))) {
                continue;
            }
            // The stand-off and the slide out under `p`, the slide in under `q`.
            let Some(away) = self.legs(e, e1, p) else { continue };
            let Some(out_legs) = self.legs(e1, e2, p) else { continue };
            let Some(in_legs) = self.legs(s2, s1, q) else { continue };
            let mut out: Vec<Move> = away.into_iter().chain(out_legs).map(|(a, b)| rapid(a, b, p)).collect();
            out.push(rapid(e2, s2, q));
            out.extend(in_legs.into_iter().map(|(a, b)| rapid(a, b, q)));
            let mut plunge = Move::new(MoveKind::Plunge, s1, s, Some(plunge_feed));
            plunge.axis = Some(q);
            out.push(plunge);
            return Some(out);
        }
        None
    }
}

/// The axial link law over a linked swarf path (module doc): each run of
/// moves between two feeds that holds a move not proved to `tol` (ball
/// radius `r`, tool `stack`) is replaced by the axial route where each
/// move of that route is proved. Returns the path and the number of runs
/// replaced.
pub(super) fn slide_links(path: &Toolpath, facets: &[Triangle], r: f64, tol: f64, stack: &Shank, plunge_feed: f64) -> (Toolpath, usize) {
    let boxes = facet_boxes(facets);
    let mesh = Mesh::new(facets, &boxes);
    let top = reach(stack, r).map(|rho| mesh.bounds[5] + rho + LIFT).filter(|z| z.is_finite());
    let verts: Vec<Point3> = facets.iter().flat_map(|f| [f.a, f.b, f.c]).collect();
    let ctx = Ctx { mesh, verts, r, tol, stack, top };
    let mv = &path.moves;
    // The pose held at the end of each move (the modal law, upright first).
    let mut poses = Vec::with_capacity(mv.len());
    let mut held = UP;
    for m in mv {
        held = m.axis.unwrap_or(held);
        poses.push(held);
    }
    let pose_before = |i: usize| if i == 0 { UP } else { poses[i - 1] };
    let mut out: Vec<Move> = Vec::with_capacity(mv.len());
    let (mut i, mut swaps) = (0usize, 0usize);
    while i < mv.len() {
        let starts_run = i > 0 && mv[i].kind != MoveKind::Feed && mv[i - 1].kind == MoveKind::Feed;
        let end = if starts_run { (i..mv.len()).find(|&j| mv[j].kind == MoveKind::Feed) } else { None };
        let Some(end) = end else {
            out.push(mv[i]);
            i += 1;
            continue;
        };
        let run = &mv[i..end];
        // A rapid turn is judged as `lift_turns` will pose it (where it
        // stands, or lifted over the part).
        let all_proved = run.iter().enumerate().all(|(k, m)| {
            let (a0, a1) = (pose_before(i + k), poses[i + k]);
            if m.kind == MoveKind::Rapid && !same_pose(a0, a1) {
                return ctx.swing_proved(m.from, a0, m.to, a1);
            }
            ctx.proved(m.kind, m.arc.is_some(), Motion { tip0: m.from, a0, tip1: m.to, a1 })
        });
        let (p, q) = (pose_before(i), poses[end - 1]);
        let feed_ok = plunge_feed.is_finite() && plunge_feed > 0.0;
        let route = if all_proved || !feed_ok { None } else { ctx.route(run[0].from, p, run[run.len() - 1].to, q, plunge_feed) };
        match route {
            Some(r) => {
                out.extend(r);
                swaps += 1;
            }
            None => out.extend_from_slice(run),
        }
        i = end;
    }
    let mut slid = Toolpath::new(out);
    path.copy_notes_to(&mut slid);
    (slid, swaps)
}

#[cfg(test)]
#[path = "stamp_slide_tests.rs"]
mod tests;
