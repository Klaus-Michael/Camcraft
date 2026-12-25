//! The solid law: no sampled position of a move may put the tool
//! assembly - cutting atom (flat, ball, bull nose, point cone) plus
//! shank and holder - inside the finished part's SOLID. Read off the
//! mesh itself ([`super::probe`], [`super::solid_index`]), never off
//! plane sections: material a plane at the move's depth does not cut -
//! a blind floor between two levels, a slab overhanging the ring, the
//! underside of an undercut lip - is still steel the tool cannot enter.
//! Specced from the shop rule "never cut the part you keep" read
//! against the closed-shell solid (point-in-solid by ray parity and the
//! swept-atom distance law, both cited in [`super::swept`]). A straight
//! move is judged as one exact sweep, an XY arc by its chords' sweeps
//! with the cutter widened by their sagitta; only a vertical-plane arc
//! is sampled (every `step`), its stated limit. A move whose POSE
//! changes along it (M13.7's mid-move reading, [`super::midpose`]) is
//! judged at the end pose as above AND, interval by interval, at the
//! poses the controller lerps between its ends - so a lean that
//! passes through a wall at mid-travel is convicted, not only one that
//! ends in it. Constant-pose moves keep their verdict and cost.
//!
//! Two readers: [`super::verify`]'s model law (b2), with the square
//! stack of its `ToolGeom` - never smaller than the real cutter - and
//! the operation layer's depth law via [`solid_hits`], with the tool's
//! own tip. A cutting move that enters the solid is a [`Warning::Gouge`];
//! a rapid that does is a [`Warning::RapidInPart`] - steel at rapid feed
//! is a crash.

use super::corner_relief::CornerReliefZone;
use super::hole_wall::{HoleAxis, WallGrant};
use super::midpose;
use super::probe::{Atom, Cutter, Frame, Prof};
use super::solid_index::SolidIndex;
use super::thread_bore::ThreadBore;
use super::types::Warning;
use super::upright::is_upright;
use super::warning::{unjudged, EnvelopeUnjudgedWhy};
use crate::cl::{MoveKind, Toolpath, normalize_axis};
use crate::geometry::{Point3, Triangle};

/// How the solid law samples and what it excuses.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SolidLaw {
    /// Sample spacing along a vertical-plane arc, mm (every other move
    /// is swept exactly).
    pub step: f64,
    /// Penetration granted, radial and at the tip, mm: the gouge
    /// tolerance (plus any negative stock-to-leave the op asked for).
    pub allow: f64,
    /// The containment kinds (drill, bore, thread mill): their regions
    /// carry exact rims for the mesh's tessellated hole walls, so a
    /// facet of a ROUND wall about one of the holes the caller names
    /// ([`solid_hits_walled`]), entered only between vertices that stand
    /// outside the tool and by no more than its own sagitta about that
    /// hole's axis, is the rim, not a gouge ([`super::hole_wall`],
    /// #1205). The arc-sample widening on the declared wall is the
    /// sampler, not a cut (#7027). With no holes named nothing is excused.
    pub hole_walls: bool,
}

/// Sagitta of the chords an XY arc is swept along, mm; every atom is
/// widened by it, so the chord sweep encloses the arc's (conservative by
/// at most this much, never blind).
pub(super) const ARC_SAG: f64 = 0.002;

/// The swept pieces of one move as (start tip, end tip, widening): a
/// straight move is itself - one exact sweep; an XY arc or helix its
/// chords at [`ARC_SAG`]; a vertical-plane arc (whose chord deviation is
/// not horizontal) its on-arc points every `step`, the stated sampling
/// limit. Bounded, never an unbounded loop on absurd lengths.
pub(super) fn pieces(m: &crate::cl::Move, step: f64) -> Vec<(Point3, Point3, f64)> {
    match m.arc {
        None => vec![(m.from, m.to, 0.0)],
        Some(arc) if arc.plane.is_xy() => m.segments3(ARC_SAG).into_iter().map(|(a, b)| (a, b, ARC_SAG)).collect(),
        Some(arc) => {
            let len = arc.length(m.from, m.to).filter(|l| l.is_finite()).unwrap_or(0.0);
            let n = if step > 0.0 { ((len / step).ceil() as usize).clamp(1, 4096) } else { 1 };
            let mut v = vec![(m.from, m.from, 0.0)];
            for k in 1..=n {
                match arc.point_at(m.from, m.to, k as f64 / n as f64) {
                    Some(p) => v.push((p, p, 0.0)),
                    // Degenerate arc: its straight chords, swept exactly.
                    None => return m.segments3(ARC_SAG).into_iter().map(|(a, b)| (a, b, ARC_SAG)).collect(),
                }
            }
            v
        }
    }
}

/// One warning per move whose assembly enters the solid, ascending. A
/// mesh or tool that cannot be read honestly fails closed (#7156): an
/// [`Warning::EnvelopeUnjudged`] naming the refusal, never a pass or a false gouge.
pub fn solid_hits(path: &Toolpath, facets: &[Triangle], cutter: &Cutter, law: &SolidLaw) -> Vec<Warning> {
    solid_hits_walled(path, facets, cutter, law, &[])
}

/// [`solid_hits`] for a containment kind: `walls` are the holes it
/// declares (in the path's frame), whose round walls' tessellation
/// [`SolidLaw::hole_walls`] excuses. A hole axis that does not run along
/// a move's tool axis excuses nothing on that move.
pub fn solid_hits_walled(path: &Toolpath, facets: &[Triangle], cutter: &Cutter, law: &SolidLaw, walls: &[HoleAxis]) -> Vec<Warning> {
    solid_hits_threaded(path, facets, cutter, law, walls, &[])
}

/// [`solid_hits_walled`] for a thread mill: `bores` are the holes it
/// threads, whose minor walls the helix cuts into by design
/// ([`super::thread_bore`], #1071).
pub fn solid_hits_threaded(
    path: &Toolpath,
    facets: &[Triangle],
    cutter: &Cutter,
    law: &SolidLaw,
    walls: &[HoleAxis],
    bores: &[ThreadBore],
) -> Vec<Warning> {
    judged(path, facets, cutter, law, Exemptions { walls, bores, ..Exemptions::none() })
}

/// [`solid_hits`] for a pocket or slot with inside-corner relief zones (#2400).
pub fn solid_hits_relieved(
    path: &Toolpath,
    facets: &[Triangle],
    cutter: &Cutter,
    law: &SolidLaw,
    reliefs: &[CornerReliefZone],
) -> Vec<Warning> {
    judged(path, facets, cutter, law, Exemptions { reliefs, ..Exemptions::none() })
}

/// The stack's half of the solid law, for a kind whose cutting edge
/// answers to a law of its own (#1595's mark, which may lower the part
/// under the edge): a cutting move whose shank or holder enters the
/// solid is a [`Warning::ShankHit`] on the part whatever its edge does,
/// and a rapid that enters it with any of the assembly a
/// [`Warning::RapidInPart`]. The edge of a cutting move is not judged
/// here. One pose more is excused, and only that pose: on a straight
/// retract UP the tool's own axis from where a cutting move left it, the
/// edge where it already stands - the kerf that move made, which the
/// mesh does not show and the caller's law judged on that move. The
/// lift itself is judged ([`rise`]): the shank and holder over all
/// of it, and the column the edge rises through above its own top, so a
/// part overhang the retract carries the assembly into is a
/// `RapidInStock` on the lift. Fails closed as [`solid_hits`] does.
pub fn stack_hits(path: &Toolpath, facets: &[Triangle], cutter: &Cutter, law: &SolidLaw) -> Vec<Warning> {
    judged(path, facets, cutter, law, Exemptions { stack_only: true, ..Exemptions::none() })
}

/// Finished-part backstop for envelope paths, which do not take the
/// ordinary solid law (b2): EVERY rapid, vertical (#4062) or lateral and
/// posed (#4684), is swept with the whole stack - edge, shank and holder.
/// A sideways rapid under a lean carries the shank beside the ball, at
/// the height of its centre, where no column law reads it. Cutting moves
/// stay with the envelope's own laws. `finish_tol` is the envelope's
/// finish tolerance: the edge's budget on a rapid out of a cut.
pub(super) fn envelope_rapid_hits(
    path: &Toolpath, facets: &[Triangle], cutter: &Cutter, law: &SolidLaw, finish_tol: Option<f64>,
) -> Vec<Warning> {
    let edge_out_of_cut = finish_tol.filter(|t| t.is_finite() && *t > 0.0).unwrap_or(0.0);
    judged(path, facets, cutter, law, Exemptions { rapids_only: true, edge_out_of_cut, ..Exemptions::none() })
}

/// Off-axis travel a straight lift up the tool axis may carry, mm: the
/// rounding of `from + axis * h`, never a real sideways step.
const LIFT_TOL: f64 = 1e-6;

/// The height `h` of a straight move that runs up its own tool `axis`
/// (`None` upright), or `None` for any other move.
fn up_own_axis(m: &crate::cl::Move, axis: Option<[f64; 3]>) -> Option<f64> {
    if m.arc.is_some() {
        return None;
    }
    let a = axis.unwrap_or([0.0, 0.0, 1.0]);
    let d = [m.to.x - m.from.x, m.to.y - m.from.y, m.to.z - m.from.z];
    let h = d[0] * a[0] + d[1] * a[1] + d[2] * a[2];
    let off = [d[0] - a[0] * h, d[1] - a[1] * h, d[2] - a[2] * h];
    let off = (off[0] * off[0] + off[1] * off[1] + off[2] * off[2]).sqrt();
    (h.is_finite() && h >= 0.0 && off <= LIFT_TOL).then_some(h)
}

struct Exemptions<'a> {
    walls: &'a [HoleAxis],
    bores: &'a [ThreadBore],
    reliefs: &'a [CornerReliefZone],
    stack_only: bool,
    rapids_only: bool,
    /// The edge's penetration budget on a [`envelope_rapid_hits`] rapid
    /// out of a cut: the finish tolerance (0 for none).
    edge_out_of_cut: f64,
}

impl<'a> Exemptions<'a> {
    fn none() -> Self {
        Self { walls: &[], bores: &[], reliefs: &[], stack_only: false, rapids_only: false, edge_out_of_cut: 0.0 }
    }
}

/// The one walk both readings share; `stack_only` leaves a cutting
/// move's edge to its caller's own law.
fn judged(path: &Toolpath, facets: &[Triangle], cutter: &Cutter, law: &SolidLaw, ex: Exemptions<'_>) -> Vec<Warning> {
    let walls = if law.hole_walls { ex.walls } else { &[] };
    let bores = ex.bores;
    let reliefs = ex.reliefs;
    let stack_only = ex.stack_only;
    let first_cut = path.moves.iter().position(|m| m.kind != MoveKind::Rapid);
    let first_rapid = if ex.rapids_only {
        let Some(at) = path.moves.iter().position(|m| m.kind == MoveKind::Rapid) else {
            return Vec::new();
        };
        Some(at)
    } else {
        None
    };
    if facets.is_empty() {
        return Vec::new();
    }
    let atoms = cutter.atoms();
    let allow = if law.allow.is_finite() { law.allow.max(0.0) } else { 0.0 };
    let Some(mut index) = SolidIndex::build(facets) else {
        return unjudged(first_rapid.or(first_cut), EnvelopeUnjudgedWhy::ScanRefused);
    };
    if atoms.is_empty() {
        return unjudged(first_rapid.or(first_cut), EnvelopeUnjudgedWhy::Unjudgeable);
    }
    index.find_thread_openings(bores);
    // The fluted length is the cutting edge; the bands above it are the
    // shank and holder. A cut that only the bands make is not a gouge -
    // the edge never passed the finish surface - but steel rubbing the
    // part, said as such (ShankHit on the part), and said once.
    let fl = cutter.flute_len;
    // #3370: a pilot band is steel too; its contact is no cut. It is its
    // own query, so no grant of the shank hides it, and no relief is its.
    let top = cutter.pilot_top();
    let (pilot, rest): (Vec<_>, Vec<_>) = atoms.iter().copied().partition(|a| top > 0.0 && a.z1 <= top + 1e-9);
    let (edge, body): (Vec<_>, Vec<_>) = rest.into_iter().partition(|a| a.z0 < fl);
    let steel: [(&[Atom], &[CornerReliefZone]); 2] = [(&pilot, &[]), (&body, reliefs)];
    let cut: [(&[Atom], &[CornerReliefZone]); 1] = [(&edge, reliefs)];
    // The pose along each move by the modal rule (M13.7, mid-move):
    // a move whose pose CHANGES is also judged at the poses between
    // its ends, interval by interval; every other move pays nothing.
    let poses = midpose::poses(path);
    let reach = atoms.iter().map(|a| a.z1).fold(0.0, f64::max);
    let stopped = super::fine_bore::stopped_rapids(path, cutter.radius, cutter.shank_radius);
    let mut out = Vec::new();
    for (i, m) in path.moves.iter().enumerate() {
        if ex.rapids_only && m.kind != MoveKind::Rapid {
            continue;
        }
        if !(m.from.is_finite() && m.to.is_finite()) {
            continue; // the NonFinite law owns it
        }
        let axis = m.axis.and_then(normalize_axis).filter(|a| !is_upright(a));
        let mid = poses
            .get(i)
            .and_then(|&(f, t)| midpose::change(f, t))
            .map(|(a, b)| midpose::intervals(m, a, b, reach, ARC_SAG))
            .unwrap_or_default();
        let from_cut = i.checked_sub(1).and_then(|j| path.moves.get(j)).is_some_and(|c| c.kind != MoveKind::Rapid && c.to == m.from);
        // #4684: an envelope rapid out of a cut, under the pose that
        // cut held, starts with the edge where the finish law left it:
        // on the model, by up to the finish tolerance. #4855: the edge
        // keeps only that cut's own engagement along the rapid, its tip
        // and its flank each, never more, so a rapid that drives it
        // deeper is ours; the shank and the holder keep the gouge
        // tolerance. Read only for a rapid judged below (no lift, no
        // fine-bore stop).
        let edge_allow = if m.kind == MoveKind::Rapid && ex.rapids_only && from_cut && mid.is_empty()
            && up_own_axis(m, axis).is_none() && !stopped.contains(&i)
        {
            engagement(&mut index, &Frame::new(m.from, axis), &edge, allow, ex.edge_out_of_cut)
        } else {
            (allow, allow)
        };
        let grow_mid = if m.arc.is_some() { ARC_SAG } else { 0.0 };
        let mut hits = |sets: &[(&[Atom], &[CornerReliefZone])], (tip, allow): (f64, f64), cut_opening: bool| {
            sets.iter().any(|&(set, reliefs)| !set.is_empty()
                && (pieces(m, law.step).into_iter().any(|(a, b, grow)| {
                    let fr = Frame::new(a, axis);
                    index.hits_lo(&fr, fr.local(b), set, tip, allow, grow, &axes_in(&fr, walls), bores, cut_opening, reliefs)
                }) || mid.iter().any(|iv| {
                    // The interval's tip travel swept exactly under the
                    // pose held at its midpoint: the pose's own turn
                    // within the interval is the stated sampling limit
                    // (STEP of far-end travel), the same as the fixture
                    // laws' posed sweep.
                    let fr = Frame::new(iv.p0, normalize_axis(iv.am).filter(|a| !is_upright(a)));
                    index.hits_lo(&fr, fr.local(iv.p1), set, tip, allow, grow_mid, &axes_in(&fr, walls), bores, cut_opening, reliefs)
                })))
        };
        if m.kind == MoveKind::Rapid {
            if stopped.contains(&i) {
                // #1445: a fine bore's stopped rapid. Its edge zone stays in
                // the cylinder the feed in cut ([`super::fine_bore`]); the
                // shank and holder are read where the shift puts them.
                if hits(&steel, (allow, allow), false) {
                    out.push(Warning::RapidInPart { at: i });
                }
                continue;
            }
            // #4211: the envelope's rapid sweep (#4062, #4684) takes the
            // same rule. Its cut's end pose is judged by the finish law,
            // which lets the edge touch the model by the finish tolerance.
            // The envelope reads a lift up the tool's OWN axis, posed or
            // upright, with a pose that does not turn along it.
            let lift = if ex.rapids_only {
                up_own_axis(m, axis).filter(|_| mid.is_empty())
            } else if stack_only && axis.is_none() && m.arc.is_none() && m.from.x == m.to.x && m.from.y == m.to.y && m.to.z >= m.from.z {
                Some(m.to.z - m.from.z)
            } else {
                None
            };
            if let (Some(h), true) = (lift, from_cut) {
                // Out of the kerf that cut made: the edge's start pose is
                // the caller's; everything the lift enters is ours.
                let (fr, column) = (Frame::new(m.from, axis), rise(&edge, h));
                if hits(&steel, (allow, allow), false) || (!column.is_empty() && index.hits(&fr, [0.0; 3], &column, allow, 0.0, &[], &[], false, &[])) {
                    out.push(Warning::RapidInPart { at: i });
                }
                continue;
            }
            if hits(&steel, (allow, allow), false) || hits(&cut, edge_allow, false) {
                out.push(Warning::RapidInPart { at: i });
            }
        } else if !stack_only && hits(&cut, (allow, allow), m.arc.is_some()) {
            out.push(Warning::Gouge { at: i });
        } else if hits(&steel, (allow, allow), false) {
            out.push(Warning::ShankHit { at: i, part: true, point: None, short_mm: 0.0 });
        }
    }
    out
}

/// Resolution of [`engagement`], mm.
const ENGAGE_TOL: f64 = 1e-6;

/// The edge's budget on an envelope rapid out of a cut (#4855): the
/// engagement the cut left the edge standing at `fr`'s origin with, as
/// (tip, flank) allowances from `allow` up to `budget` (the finish
/// tolerance), read from above to [`ENGAGE_TOL`]. The tip's is the
/// least raise under which the start clears with the flank at
/// `budget`; the flank's the least under that raise. So a flank's bite
/// on a wall buys no dive into the floor, nor a tip's depth a step into
/// a wall. An edge the start does not clear at `budget` keeps `budget`
/// for both: judged as before (#4684), never more.
fn engagement(index: &mut SolidIndex, fr: &Frame, edge: &[Atom], allow: f64, budget: f64) -> (f64, f64) {
    let mut at = |tip: f64, a: f64| index.hits_lo(fr, [0.0; 3], edge, tip, a, 0.0, &[], &[], false, &[]);
    if budget <= allow {
        return (allow, allow);
    }
    if at(budget, budget) {
        return (budget, budget);
    }
    let tip = least(allow, budget, |t| !at(t, budget));
    (tip, least(allow, budget, |a| !at(tip, a)))
}

/// The least value from `lo` to `hi` that `clear` holds for, to
/// [`ENGAGE_TOL`] from above; `clear(hi)` is the caller's to know.
fn least(lo: f64, hi: f64, mut clear: impl FnMut(f64) -> bool) -> f64 {
    if clear(lo) {
        return lo;
    }
    let (mut lo, mut hi) = (lo, hi);
    while hi - lo > ENGAGE_TOL {
        let mid = 0.5 * (lo + hi);
        if clear(mid) { hi = mid } else { lo = mid }
    }
    hi
}

/// What a cutting edge enters, beyond the pose it starts in, on a
/// straight lift of `h` up its own axis: the column from its top to
/// where that top ends, at its largest radius, as an atom to be judged
/// standing still at the start. Exact for the edge's profile, which
/// never narrows upward ([`super::probe`]'s atoms): every point under
/// the top stays inside where the edge stood. Nothing for no edge or no
/// rise; an unreadable rise is read as the tallest column the index
/// takes, never as none.
fn rise(edge: &[Atom], h: f64) -> Vec<Atom> {
    let top = edge.iter().map(|a| a.z1).fold(0.0, f64::max);
    let r = edge.iter().map(Atom::rho_max).fold(0.0, f64::max);
    let h = if h.is_finite() { h } else { f64::MAX };
    if edge.is_empty() || !(h > 0.0 && r > 0.0) {
        return Vec::new();
    }
    vec![Atom { z0: top, z1: top + h, prof: Prof::Flat(r), cap: false, seat: false }]
}

/// The holes' axes in `fr`'s XY: those running along its tool axis.
/// The floor is in the same frame as the facets `wall_excuse` reads.
fn axes_in(fr: &Frame, walls: &[HoleAxis]) -> Vec<WallGrant> {
    walls
        .iter()
        .filter_map(|w| {
            let xy = fr.axis_xy(w.at, w.dir)?;
            let floor_z = fr.local(Point3::new(w.at.x, w.at.y, w.floor_z))[2];
            Some(WallGrant { xy, radius: w.radius, floor_z })
        })
        .collect()
}
