//! The rapid proof of a posed path (#6264): a rapid that holds a lean at
//! either end is proved in air for its WHOLE move by a rapid model, not
//! only at its two ends. The tip-linear model of a cut
//! ([`super::stamp_between`]) is not the model of a rapid: many controls
//! move G0 as a dogleg (each axis at its own rate), and the plan's
//! tolerance does not bound a rapid.
//!
//! The model: a posed rapid posts under tool-tip control (the posts
//! refuse a tilted move without it), so the control moves the TIP on the
//! programmed axes X, Y and Z of the part frame. Each programmed axis
//! runs monotone from its start to its end: a straight G0 and each
//! dogleg order are such paths. So the tip stays in the axis-aligned box
//! `B` of the move's two ends, whatever the control does.
//!
//! - **A held pose**: the rapid ends on the bit-identical axis it starts
//!   on ([`same_pose`]), so the post reads the same angle words and its
//!   one joint rule (`cl::tilt_chain`) keeps the joints it holds. No
//!   angular epsilon reads as held: two axes a hair apart can round to
//!   two angle words on the two sides of a joint branch (a travel limit),
//!   and the machine then swings a rotary half a turn between them (the
//!   second review of PR #6282). Such a pair is a turn. The flute's
//!   column of each tip `x` in
//!   `B` is `x + s a`, `s` in `[r, r + L]` from the ball centre out to
//!   past the part's shell. The union of the columns is the zonotope
//!   `Z = B + [r a, (r + L) a]` (a Minkowski sum). A facet comes nearer
//!   than the floor `r - tol` to `Z` only if a vertex of it is in `Z`, or
//!   it comes that near to the boundary of `Z`. Each face of `Z` is a face
//!   of `B` moved to one end of the segment, or an edge of `B` swept along
//!   it, so the boundary is in those 24 parallelograms. Their distance to
//!   each facet is the exact triangle-triangle distance of `stamp_sweep`:
//!   no sample spacing, so no edge or vertex of the part hides between
//!   samples.
//! - **A pose turn**: the axis path between the two poses is the
//!   machine's: its rotary joints can swing the axis through a downward
//!   direction between two upward poses while the control holds the
//!   tip, so the ends' poses bound nothing. The plan knows no joint, so
//!   the proof bounds no axis: the whole tool (flute, shank and holder
//!   as the tool's stack states them, [`Shank`]) stands within its reach
//!   `rho` of the tip ([`reach`]), whatever its axis. The turn is proved
//!   only where every facet stands `rho - tol` off `B`. A stack with no
//!   finite length proves no turn. [`lift_turns`] lifts a turn that is
//!   not proved where it stands over the part by that reach.
//!
//! Not covered (decision file): a control without tool-tip control that
//! runs a dogleg in its own machine frame under a turned table. Its
//! path leaves `B`; the post's joint mode owns that case. The spindle
//! head above the holder is not in the stack, as in each tool law of
//! the crate.
//!
//! A move not proved is refused by name ([`rapid_refusal`]); the caller
//! fails closed, never posts it.
//!
//! Provenance: the Minkowski sum of a box and a segment (a zonotope) and
//! its faces are elementary convex geometry; dogleg (non-interpolated)
//! G0 is documented machine-tool practice (RS-274 leaves the G0 path to
//! the control). Our own design notes; no vendor material consulted.

use crate::cl::{Move, MoveKind, Toolpath};
use crate::geometry::{Point3, Triangle};
use crate::machining2d::GenError;

use super::avoid::Shank;
use super::retip::UP;
use super::stamp_between::{facet_boxes, Motion, Sweep, SLACK};
use super::stamp_flank::unit_axis;
use super::stamp_pose::Mesh;
use super::stamp_sweep::tri_tri_gap;

/// Whether a rapid from pose `a` to pose `b` holds its pose: the two
/// axes are the same bits, so every pure reading of them (the setup's
/// turn, the angle words, the joint solution chosen from the held
/// joints) is the same. Anything else is a turn, however small: the
/// plan knows no joint branch, so it never reads "nearly the same axis"
/// as "the same joints".
pub(super) fn same_pose(a: [f64; 3], b: [f64; 3]) -> bool {
    (0..3).all(|i| a[i].to_bits() == b[i].to_bits())
}

/// The angle between two unit axes, exact near zero (`atan2` of the
/// cross and dot products, not `acos`).
fn angle(a: [f64; 3], b: [f64; 3]) -> f64 {
    let c = [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
    let s = (c[0] * c[0] + c[1] * c[1] + c[2] * c[2]).sqrt();
    s.atan2(a[0] * b[0] + a[1] * b[1] + a[2] * b[2])
}

fn xyz(p: Point3) -> [f64; 3] {
    [p.x, p.y, p.z]
}

fn pt(v: [f64; 3]) -> Point3 {
    Point3::new(v[0], v[1], v[2])
}

/// The tool's reach from its tip (#6264): each point of the tool - the
/// ball, the flute, the shank and the holder of `stack` - stands within
/// it of the tip (and of the ball centre), whatever the axis: the
/// stack's length plus its widest radius. `None` where the stack states
/// no finite, positive length: no reach is ever assumed.
pub(super) fn reach(stack: &Shank, r: f64) -> Option<f64> {
    let s = stack;
    let parts = [s.flute_len, s.shank_len, s.holder_len, s.shank_r, s.holder_r, r];
    let len = s.flute_len + s.shank_len + s.holder_len;
    if !(parts.iter().all(|v| v.is_finite() && *v >= 0.0) && len > 0.0) {
        return None;
    }
    let rho = len.max(2.0 * r) + r.max(s.shank_r).max(s.holder_r);
    rho.is_finite().then_some(rho)
}

/// Prove the rapid `m` (ball radius `r`, tool `stack`) in air to `tol`
/// on `mesh` under the rapid model of the module: [`Sweep::Clear`] or
/// [`Sweep::Unproved`].
pub(super) fn rapid_proved(m: Motion, r: f64, tol: f64, stack: &Shank, mesh: &Mesh) -> Sweep {
    let finite = |p: Point3| p.x.is_finite() && p.y.is_finite() && p.z.is_finite();
    if !(unit_axis(m.a0) && unit_axis(m.a1) && finite(m.tip0) && finite(m.tip1) && r.is_finite() && r > 0.0) {
        return Sweep::Unproved;
    }
    let tol = if tol.is_finite() { tol.max(0.0) } else { return Sweep::Unproved };
    let floor = r - tol;
    if !(floor.is_finite() && floor > 0.0) { return Sweep::Unproved; }
    let b = &mesh.bounds;
    if mesh.facets.is_empty() {
        return Sweep::Clear;
    }
    if !b.iter().all(|v| v.is_finite()) {
        return Sweep::Unproved;
    }
    let (p0, p1) = (xyz(m.tip0), xyz(m.tip1));
    let lo = [p0[0].min(p1[0]), p0[1].min(p1[1]), p0[2].min(p1[2])];
    let hi = [p0[0].max(p1[0]), p0[1].max(p1[1]), p0[2].max(p1[2])];
    if !same_pose(m.a0, m.a1) {
        // A turn: the joints may swing the axis anywhere between the two
        // poses (two up poses can pass a down one), so no axis is bounded.
        // The tip stays in the box, and the tool within its reach of the
        // tip: the box grown by the reach must clear each facet.
        let Some(rho) = reach(stack, r) else { return Sweep::Unproved };
        let need = (rho - tol).max(floor);
        let bx = Zono { lo, hi, s0: [0.0; 3], seg: [0.0; 3] };
        return if need.is_finite() && bx.clear(mesh, need) { Sweep::Clear } else { Sweep::Unproved };
    }
    let a = m.a0;
    // The column's length: past the farthest corner of the shell grown
    // by the floor, from each corner of the box's first column point.
    let mut len = 0.0f64;
    for k in 0..8 {
        let c = [if k & 1 == 0 { lo[0] } else { hi[0] }, if k & 2 == 0 { lo[1] } else { hi[1] }, if k & 4 == 0 { lo[2] } else { hi[2] }];
        for j in 0..8 {
            let q = [
                if j & 1 == 0 { b[0] - floor } else { b[3] + floor },
                if j & 2 == 0 { b[1] - floor } else { b[4] + floor },
                if j & 4 == 0 { b[2] - floor } else { b[5] + floor },
            ];
            let d: f64 = (0..3).map(|i| (q[i] - c[i] - a[i] * r).powi(2)).sum();
            len = len.max(d.sqrt());
        }
    }
    if !len.is_finite() {
        return Sweep::Unproved;
    }
    let z = Zono { lo, hi, s0: [a[0] * r, a[1] * r, a[2] * r], seg: [a[0] * len, a[1] * len, a[2] * len] };
    if z.clear(mesh, floor) { Sweep::Clear } else { Sweep::Unproved }
}

/// The swept columns of a held-pose rapid: the box `[lo, hi]` of tips
/// plus the segment `s0 + t seg`, `t` in `[0, 1]`. With a zero segment
/// it is the box itself (the tips of a turn).
struct Zono {
    lo: [f64; 3],
    hi: [f64; 3],
    s0: [f64; 3],
    seg: [f64; 3],
}

impl Zono {
    /// Whether `p` is in the zonotope (its border included): some `t` in
    /// `[0, 1]` puts `p - s0 - t seg` in the box.
    fn holds(&self, p: Point3) -> bool {
        let p = xyz(p);
        // A point that is not finite fails closed: it reads as in.
        if !p.iter().all(|v| v.is_finite()) {
            return true;
        }
        let (mut t0, mut t1) = (0.0f64, 1.0f64);
        #[allow(clippy::needless_range_loop)] // `i` walks five parallel arrays
        for i in 0..3 {
            let (a, b) = (p[i] - self.s0[i] - self.hi[i], p[i] - self.s0[i] - self.lo[i]);
            let d = self.seg[i];
            if d.abs() <= 1e-15 {
                if !(a <= 0.0 && b >= 0.0) {
                    return false;
                }
            } else {
                let (u, v) = (a / d, b / d);
                t0 = t0.max(u.min(v));
                t1 = t1.min(u.max(v));
            }
        }
        // A NaN bound fails closed: the point reads as in.
        t0 <= t1 || t0.is_nan() || t1.is_nan()
    }

    /// The boundary of the zonotope as parallelograms `(o, u, v)`: the six
    /// box faces at each end of the segment, and the twelve box edges
    /// swept along it.
    fn faces(&self) -> Vec<([f64; 3], [f64; 3], [f64; 3])> {
        let ext = [self.hi[0] - self.lo[0], self.hi[1] - self.lo[1], self.hi[2] - self.lo[2]];
        let unit = |i: usize, l: f64| {
            let mut v = [0.0; 3];
            v[i] = l;
            v
        };
        let shift = |p: [f64; 3], d: [f64; 3]| [p[0] + d[0], p[1] + d[1], p[2] + d[2]];
        let end = shift(self.s0, self.seg);
        let mut out = Vec::with_capacity(24);
        for i in 0..3 {
            let (j, k) = ((i + 1) % 3, (i + 2) % 3);
            for side in [self.lo[i], self.hi[i]] {
                let mut o = self.lo;
                o[i] = side;
                for s in [self.s0, end] {
                    out.push((shift(o, s), unit(j, ext[j]), unit(k, ext[k])));
                }
            }
            // The four edges along axis `i`, swept along the segment.
            for (cj, ck) in [(self.lo[j], self.lo[k]), (self.lo[j], self.hi[k]), (self.hi[j], self.lo[k]), (self.hi[j], self.hi[k])] {
                let mut o = self.lo;
                o[j] = cj;
                o[k] = ck;
                out.push((shift(o, self.s0), unit(i, ext[i]), self.seg));
            }
        }
        out
    }

    /// Whether every facet stands at least `need` from the zonotope.
    fn clear(&self, mesh: &Mesh, need: f64) -> bool {
        let faces = self.faces();
        let add = |p: [f64; 3], d: [f64; 3]| [p[0] + d[0], p[1] + d[1], p[2] + d[2]];
        let halves: Vec<[Point3; 3]> = faces
            .iter()
            .flat_map(|&(o, u, v)| {
                let (ou, ov) = (add(o, u), add(o, v));
                let (o, ou, ouv, ov) = (pt(o), pt(ou), pt(add(ou, v)), pt(ov));
                [[o, ou, ouv], [o, ouv, ov]]
            })
            .collect();
        let (mut lo, mut hi) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
        for h in &halves {
            for c in h {
                for (i, x) in xyz(*c).into_iter().enumerate() {
                    if !x.is_finite() { return false; }
                    lo[i] = lo[i].min(x);
                    hi[i] = hi[i].max(x);
                }
            }
        }
        // The box gap by `hypot`, not a sum of squares: a finite gap past
        // 1e154 squares to infinity, which read as clear (#6282). A NaN
        // side or a gap that is not finite fails closed.
        let gap = |bx: &[f64; 6]| {
            let mut d = [0.0f64; 3];
            for (i, di) in d.iter_mut().enumerate() {
                let (a, b) = (bx[i] - hi[i], lo[i] - bx[i + 3]);
                if a.is_nan() || b.is_nan() {
                    return f64::NAN;
                }
                *di = a.max(b).max(0.0);
            }
            d[0].hypot(d[1]).hypot(d[2])
        };
        for (f, bx) in mesh.facets.iter().zip(mesh.boxes) {
            let g = gap(bx);
            if !g.is_finite() {
                return false;
            }
            if g >= need {
                continue;
            }
            if !self.near_clear(f, &halves, need) {
                return false;
            }
        }
        true
    }

    /// One facet near the zonotope's box: no vertex in it, and each half of
    /// each face at least `need` away (positive gap, bounded slack, NaN fails closed).
    fn near_clear(&self, f: &Triangle, halves: &[[Point3; 3]], need: f64) -> bool {
        if !(need.is_finite() && need > 0.0) { return false; }
        if [f.a, f.b, f.c].into_iter().any(|p| self.holds(p)) {
            return false;
        }
        let slack = SLACK.min(need * 0.5);
        let tri = [f.a, f.b, f.c];
        halves.iter().all(|h| {
            let d = tri_tri_gap(h, &tri);
            d.is_finite() && d > 0.0 && d >= need - slack
        })
    }
}

/// Whether the posed rapid from `from` (pose `a0`) to `to` (pose `a1`),
/// ball radius `r`, tool `stack`, is proved in air to `tol` on `facets`
/// under the rapid model of the module - the test of the swarf guard
/// (#6264).
#[allow(clippy::too_many_arguments)] // one rapid's flat read
pub fn rapid_in_air(from: Point3, a0: [f64; 3], to: Point3, a1: [f64; 3], facets: &[Triangle], r: f64, tol: f64, stack: &Shank) -> bool {
    let boxes = facet_boxes(facets);
    let mesh = Mesh::new(facets, &boxes);
    rapid_proved(Motion { tip0: from, a0, tip1: to, a1 }, r, tol, stack, &mesh) == Sweep::Clear
}

/// The margin (mm) a lifted turn stands over the tool's reach, so that
/// the guard's proof of it never rides its own rounding.
pub(super) const LIFT: f64 = 0.01;

/// The turn lift of a swarf path (#6264): each rapid that turns its pose
/// where [`rapid_proved`] does not prove it (to the ball's full radius)
/// rises straight up under the pose it holds until its lower tip stands
/// the tool's reach over the part's top (both ends rise by the same
/// height, so a swing keeps its pivot), turns there, and comes straight
/// down under its new pose. A straight rise or descent under a held pose
/// is one axis, so the guard proves it exactly (or refuses it by name);
/// the turn up there is proved by the reach. A turn with no finite reach
/// stays where it stands, and the guard refuses it by name. Returns the
/// lifted path and the number of turns lifted.
pub(super) fn lift_turns(path: &Toolpath, facets: &[Triangle], r: f64, stack: &Shank) -> (Toolpath, usize) {
    let boxes = facet_boxes(facets);
    let mesh = Mesh::new(facets, &boxes);
    let top = reach(stack, r).map(|rho| mesh.bounds[5] + rho + LIFT).filter(|z| z.is_finite());
    let mut out: Vec<Move> = Vec::with_capacity(path.moves.len());
    let (mut held, mut stated, mut lifts) = (UP, None, 0usize);
    for mv in &path.moves {
        let a1 = mv.axis.unwrap_or(held);
        let m = Motion { tip0: mv.from, a0: held, tip1: mv.to, a1 };
        let turns = mv.kind == MoveKind::Rapid && !same_pose(held, a1);
        held = a1;
        let before = stated;
        stated = mv.axis.or(stated);
        let dz = match top {
            Some(z) if turns && rapid_proved(m, r, 0.0, stack, &mesh) != Sweep::Clear => (z - mv.from.z.min(mv.to.z)).max(0.0),
            _ => {
                out.push(*mv);
                continue;
            }
        };
        // Both ends rise by one height: a swing about the ball centre
        // keeps its pivot up there.
        let up = |t: Point3| Point3::new(t.x, t.y, t.z + dz);
        // The rise restates the pose before (none if none was stated).
        if dz > 0.0 {
            let mut rise = Move::new(MoveKind::Rapid, mv.from, up(mv.from), None);
            rise.axis = before;
            out.push(rise);
        }
        let mut turn = *mv;
        (turn.from, turn.to) = (up(mv.from), up(mv.to));
        out.push(turn);
        if dz > 0.0 {
            let mut down = Move::new(MoveKind::Rapid, up(mv.to), mv.to, None);
            down.axis = mv.axis;
            out.push(down);
            lifts += 1;
        }
    }
    let mut lifted = Toolpath::new(out);
    path.copy_notes_to(&mut lifted);
    (lifted, lifts)
}

/// The refusal of a rapid that [`rapid_proved`] does not prove.
pub(super) fn rapid_refusal(mv: usize, m: Motion, tol: f64) -> GenError {
    let turn = angle(m.a0, m.a1).to_degrees();
    let why = if !same_pose(m.a0, m.a1) && turn < 0.05 {
        "restates its pose on an axis that is not the one it holds (a turn under the angle word's step), \
         within the tool's reach of the part (or with no tool length stated): the post may solve the two \
         poses on two rotary joint branches, so the machine may swing the tool through any direction"
    } else if !same_pose(m.a0, m.a1) {
        "turns its pose within the tool's reach of the part (or with no tool length stated), where the \
         machine's rotary joints may swing the tool through any direction"
    } else {
        "is not proved in air for each straight or dogleg path between its ends"
    };
    GenError::Invalid(format!(
        "swarf rapid between its move ends at move {mv} (tip {:.3}, {:.3}, {:.3} to {:.3}, {:.3}, {:.3}, \
         pose turn {turn:.1} deg): the flute {why} (tolerance {tol}) - refused: a rapid under a lean is \
         proved for its whole move, not only at its ends",
        m.tip0.x, m.tip0.y, m.tip0.z, m.tip1.x, m.tip1.y, m.tip1.z
    ))
}

#[cfg(test)]
#[path = "stamp_rapid_tests.rs"]
mod tests;
#[cfg(test)]
#[path = "stamp_rapid_branch_tests.rs"]
mod branch_tests;
