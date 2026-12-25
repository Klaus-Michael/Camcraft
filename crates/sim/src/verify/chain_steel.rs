//! The fixture laws (c2)/(d2) under a turning chain (#1973): a table-
//! table trunnion turns the work on an A cradle carrying a C platter,
//! and the fixed steel (the table, the trunnion bridge, the stanchions)
//! stays put. Two readings over the chain's track (the post's own solved
//! stretches, joints linear between each stretch's ends):
//!
//! - **The tool against the fixed steel.** On a table-table machine the
//!   spindle never tilts: every stretch the post solves stands the tool
//!   upright in the machine frame, and the machine drives the tip on the
//!   straight line between the stretch's ends placed through the chain.
//!   Each stretch is therefore judged as the upright move it is on the
//!   machine, by the prismatic laws themselves ([`super::laws`]) - the
//!   same sums as every upright program. A stretch whose joints do not
//!   stand its pose upright is no reading of this machine and is not
//!   judged: the move keeps its path-frame verdict (the caller's), never
//!   a clear one. A move no stretch covers is the same.
//! - **The turning steel against the fixed steel** ([`chain_work_hits`]):
//!   every turning box posed through the chain along each stretch - cuts,
//!   rapid reorientations, a C unwind at the safe Z - against every fixed
//!   box. The stretch is walked in steps whose every point moves at most
//!   [`STEP_MM`]; each step's box is read at its middle joints and grown
//!   by the farthest any of its points travels within the step, so the
//!   reading ENCLOSES the swept volume (a graze over-reported, never a
//!   crash hidden between samples). The bound on that travel is the
//!   joint change times each link's reach: a point's distance from the
//!   last link's line, and for a parent the distance from the last
//!   link's anchor plus the anchors' spacing (rigid motion keeps both).
//!
//! Provenance: rigid motion about fixed lines (Craig, "Introduction to
//! Robotics"; Rodrigues' formula); the oriented-box separating-axis test
//! (Gottschalk, Lin and Manocha 1996; Ericson, "Real-Time Collision
//! Detection"). Our own design; no vendor source consulted.

use crate::cl::{Move, MoveKind, Toolpath};
use crate::fixture::{FixtureBox, FIXTURE_HIT_TOL};
use crate::geometry::Point3;
use crate::tools::ToolGeom;
use camcraft_tools::holder_profile::HolderStack;

use super::laws::{bands_vs_fixtures_held, rapids_vs_fixtures_held};
use super::posed_steel::{off_axis, Verdict};
use super::turning_chain::{ChainSpan, TurningChain};
use super::types::Warning;

/// How far (mm) any point of a turning box may travel between two
/// readings of a stretch.
pub const STEP_MM: f64 = 0.5;
/// Readings per stretch cap: a longer swing is read coarser, with the
/// growth that keeps it enclosed - never an unbounded loop.
const MAX_STEPS: usize = 4096;
/// A machine-frame tool axis this close to +Z is upright.
const UPRIGHT_TOL: f64 = 1e-6;

/// The chain's per-move verdict of the tool against `fixed`, in the
/// machine frame: `Hit` at the first stretch struck, `Clear` when every
/// stretch of the move is judged clear, `Unjudged` when a stretch cannot
/// be read or no stretch covers the move. Moves of the other kind
/// (`rapids`) are `Unjudged` - not this call's.
#[allow(clippy::too_many_arguments)]
pub(super) fn chain_sweep(
    path: &Toolpath,
    tool: &ToolGeom,
    holder: &HolderStack,
    fixed: &[FixtureBox],
    chain: &TurningChain,
    spindle: Option<(f64, f64)>,
    chord_tol: f64,
    rapids: bool,
) -> Vec<Verdict> {
    let n = path.moves.len();
    let mut out: Vec<Option<Verdict>> = vec![None; n];
    for s in &chain.track {
        let Some(m) = path.moves.get(s.at) else { continue };
        if (m.kind == MoveKind::Rapid) != rapids {
            continue;
        }
        let v = match machine_move(chain, s, m) {
            None => Verdict::Unjudged,
            Some(mm) => {
                let one = Toolpath::new(vec![mm]);
                let w = if rapids {
                    rapids_vs_fixtures_held(&one, tool, holder, fixed, spindle)
                } else {
                    bands_vs_fixtures_held(&one, tool, holder, fixed, spindle, chord_tol)
                };
                match w.first() {
                    Some(Warning::FixtureHit { fixture_part, .. }) => Verdict::Hit(*fixture_part),
                    _ => Verdict::Clear,
                }
            }
        };
        if let Some(slot) = out.get_mut(s.at) {
            *slot = Some(match (*slot, v) {
                (None, v) | (Some(Verdict::Clear), v) => v,
                (Some(Verdict::Hit(p)), _) => Verdict::Hit(p),
                (Some(_), Verdict::Hit(p)) => Verdict::Hit(p),
                (Some(old), _) => old,
            });
        }
    }
    out.into_iter().map(|v| v.unwrap_or(Verdict::Unjudged)).collect()
}

/// The stretch `s` of move `m` as the machine runs it: the tip placed
/// through the chain at each end, the tool upright. None when the
/// joints do not stand both ends' poses upright or anything is unplaced.
fn machine_move(chain: &TurningChain, s: &ChainSpan, m: &Move) -> Option<Move> {
    for (j, a) in s.joints.iter().zip(s.axis) {
        let up = chain.turn(j, a)?;
        let len = (up[0] * up[0] + up[1] * up[1] + up[2] * up[2]).sqrt();
        if !(len.is_finite() && len > 0.0 && up[0].hypot(up[1]) <= UPRIGHT_TOL * len && up[2] > 0.0) {
            return None;
        }
    }
    let from = chain.place(&s.joints[0], s.tip[0])?;
    let to = chain.place(&s.joints[1], s.tip[1])?;
    Some(Move::new(m.kind, from, to, m.feed))
}

/// One turning box meeting one fixed box along the track.
#[derive(Clone, Debug, PartialEq)]
pub struct WorkHit {
    /// The path move whose stretch strikes.
    pub at: usize,
    /// The turning box (index into `turning`).
    pub turning: usize,
    /// The fixed box (index into `fixed`).
    pub fixed: usize,
    /// The joints (radians, parent first) of the first reading struck;
    /// empty when the stretch could not be read (failed closed).
    pub joints: Vec<f64>,
}

/// Every turning box posed through `chain` along its track against every
/// fixed box, closer than `margin` (mm) counting as struck: one
/// [`WorkHit`] per move, turning box and fixed box, at the first reading
/// struck, track order. A stretch whose joints do not match the links,
/// or a box nobody can place, fails closed: struck against every fixed
/// box with no joints.
#[must_use]
pub fn chain_work_hits(turning: &[FixtureBox], fixed: &[FixtureBox], chain: &TurningChain, margin: f64) -> Vec<WorkHit> {
    let mut out: Vec<WorkHit> = Vec::new();
    if turning.is_empty() || fixed.is_empty() {
        return out;
    }
    let margin = if margin.is_finite() && margin > 0.0 { margin } else { 0.0 };
    let put = |h: WorkHit, out: &mut Vec<WorkHit>| {
        if !out.iter().any(|o| (o.at, o.turning, o.fixed) == (h.at, h.turning, h.fixed)) {
            out.push(h);
        }
    };
    for s in &chain.track {
        for (ti, t) in turning.iter().enumerate() {
            let Some(steps) = walk(chain, s, t) else {
                for fi in 0..fixed.len() {
                    put(WorkHit { at: s.at, turning: ti, fixed: fi, joints: Vec::new() }, &mut out);
                }
                continue;
            };
            for (j, grow) in steps {
                let posed = Posed::of(chain, &j, t);
                for (fi, f) in fixed.iter().enumerate() {
                    if posed.as_ref().is_none_or(|o| o.meets(f, grow + margin)) {
                        put(WorkHit { at: s.at, turning: ti, fixed: fi, joints: j.clone() }, &mut out);
                    }
                }
            }
        }
    }
    out
}

/// The readings of box `b` along stretch `s`: the middle joints of each
/// step and the growth that encloses the step. None when the stretch
/// cannot be walked.
fn walk(chain: &TurningChain, s: &ChainSpan, b: &FixtureBox) -> Option<Vec<(Vec<f64>, f64)>> {
    let [j0, j1] = &s.joints;
    let k = chain.links.len();
    if k == 0 || j0.len() != k || j1.len() != k || !j0.iter().chain(j1).all(|t| t.is_finite()) {
        return None;
    }
    let corners = corners(b)?;
    let travel: f64 = (0..k).map(|i| (j1[i] - j0[i]).abs() * reach(chain, i, &corners)).sum();
    if !travel.is_finite() {
        return None;
    }
    let n = ((travel / STEP_MM).ceil() as usize).clamp(1, MAX_STEPS);
    let grow = travel / (2.0 * n as f64);
    Some(
        (0..n)
            .map(|q| {
                let t = (q as f64 + 0.5) / n as f64;
                (j0.iter().zip(j1).map(|(a, b)| a + (b - a) * t).collect(), grow)
            })
            .collect(),
    )
}

/// The farthest any corner can sit from link `i`'s line, over every
/// pose: the last link's own distance; a parent's, the distance from
/// the last link's anchor plus the anchors' spacing down the chain.
fn reach(chain: &TurningChain, i: usize, corners: &[Point3; 8]) -> f64 {
    let last = chain.links.len() - 1;
    let Some(tail) = chain.links.get(last) else { return f64::INFINITY };
    if i == last {
        return corners.iter().map(|c| off_axis(&tail.line, *c)).fold(0.0, f64::max);
    }
    let spacing: f64 = chain.links[i..].windows(2).map(|w| dist(w[0].line.origin, w[1].line.origin)).sum();
    corners.iter().map(|c| dist(*c, tail.line.origin)).fold(0.0, f64::max) + spacing
}

fn corners(b: &FixtureBox) -> Option<[Point3; 8]> {
    if !(b.min.is_finite() && b.max.is_finite()) {
        return None;
    }
    let (l, h) = (b.min, b.max);
    Some([
        Point3::new(l.x, l.y, l.z),
        Point3::new(h.x, l.y, l.z),
        Point3::new(l.x, h.y, l.z),
        Point3::new(h.x, h.y, l.z),
        Point3::new(l.x, l.y, h.z),
        Point3::new(h.x, l.y, h.z),
        Point3::new(l.x, h.y, h.z),
        Point3::new(h.x, h.y, h.z),
    ])
}

fn dist(a: Point3, b: Point3) -> f64 {
    (b.x - a.x).hypot(b.y - a.y).hypot(b.z - a.z)
}

/// A turning box carried to the machine frame: its centre, its three
/// unit edge directions and half extents.
struct Posed {
    c: [f64; 3],
    u: [[f64; 3]; 3],
    h: [f64; 3],
}

impl Posed {
    fn of(chain: &TurningChain, j: &[f64], b: &FixtureBox) -> Option<Self> {
        let mid = Point3::new((b.min.x + b.max.x) * 0.5, (b.min.y + b.max.y) * 0.5, (b.min.z + b.max.z) * 0.5);
        let c = chain.place(j, mid)?;
        let u = [
            chain.turn(j, [1.0, 0.0, 0.0])?,
            chain.turn(j, [0.0, 1.0, 0.0])?,
            chain.turn(j, [0.0, 0.0, 1.0])?,
        ];
        let h = [(b.max.x - b.min.x).abs() * 0.5, (b.max.y - b.min.y).abs() * 0.5, (b.max.z - b.min.z).abs() * 0.5];
        Some(Self { c: [c.x, c.y, c.z], u, h })
    }

    /// Does this box, grown by `pad`, reach into `f` deeper than the hit
    /// tolerance? Separating-axis test over the 15 box axes; each
    /// projection of the grown box widened by `pad` (a ball's shadow).
    /// Anything not finite strikes.
    fn meets(&self, f: &FixtureBox, pad: f64) -> bool {
        if !(f.min.is_finite() && f.max.is_finite() && pad.is_finite()) {
            return true;
        }
        let ac = [(f.min.x + f.max.x) * 0.5, (f.min.y + f.max.y) * 0.5, (f.min.z + f.max.z) * 0.5];
        let ah = [(f.max.x - f.min.x).abs() * 0.5, (f.max.y - f.min.y).abs() * 0.5, (f.max.z - f.min.z).abs() * 0.5];
        let d = [self.c[0] - ac[0], self.c[1] - ac[1], self.c[2] - ac[2]];
        let world = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        let mut axes: Vec<[f64; 3]> = world.to_vec();
        axes.extend(self.u);
        for e in world {
            for u in self.u {
                axes.push(cross(e, u));
            }
        }
        for l in axes {
            let n = dot(l, l).sqrt();
            if !n.is_finite() {
                return true;
            }
            if n < 1e-9 {
                continue; // parallel edges: a face axis already covers it
            }
            let l = [l[0] / n, l[1] / n, l[2] / n];
            let ro: f64 = (0..3).map(|k| self.h[k] * dot(self.u[k], l).abs()).sum();
            let ra: f64 = (0..3).map(|k| ah[k] * l[k].abs()).sum();
            let depth = ro + ra + pad - dot(d, l).abs();
            if !depth.is_finite() {
                return true;
            }
            if depth < FIXTURE_HIT_TOL {
                return false;
            }
        }
        true
    }
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
