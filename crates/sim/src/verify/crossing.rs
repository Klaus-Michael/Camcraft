//! Law (a), Feed-Feed crossings by the orientation predicate - textbook computational geometry (O'Rourke, "Computational Geometry in C", public material) (split from `engine.rs` by M13.7; structure only), grid-bucketed by the uniform-grid broad phase (Franklin 1989, "Uniform grids: a technique for intersection detection on serial and parallel machines", Auto-Carto 9; M11.4 C round 4).
//!
//! Every Feed chord is filed into the uniform grid cells its bounding
//! box covers, and only chords sharing a cell are tested - a proper
//! crossing puts both chords' boxes over one point, so no crossing pair
//! is missed, and each pair is tested once, in the first cell their
//! boxes share (the lowest-corner rule). The predicate is the law's own
//! (`proper_cross_touch` at a shared depth, an end resting on the other
//! chord a rounding off read as a touch, #6233; a joint under a tenth of
//! the gouge tolerance apart where the walks only touch, #7035); the pair set it
//! reports is the all-pairs law's exactly ([`crossed_pairs_all`], kept
//! as the reference the equivalence tests hold it to).

use super::crossing_apart::Proofs;
use super::crossing_arcs::{planar_circles_non_crossing, planar_feed_runs};
use super::crossing_joint::{VERTEX_SNAP_SHARE, joint_touch};
use super::crossing_meet::{Along, DESCENT_DEPTH_TOL, along, meet_depths};
use super::laws::{CROSSING_TOUCH, dist2_seg, orient, proper_cross_touch};
use super::types::{Mode, VerifyContext, Warning};

use crate::cl::{MoveKind, Toolpath};
use crate::geo2d::Point2;

/// A Feed chord: its move, its XY ends, the move's Z ends, and how its
/// depth is read along it (#7122 straight moves, #8220 XY arcs).
type Chord = (usize, Point2, Point2, f64, f64, Along);

/// A chord's walk far points, before its start and after its end.
type Ends = [Option<Point2>; 2];

/// A chord covering more cells than this is tested against every chord
/// instead (one long move must not flood the grid).
const WIDE_CELLS: usize = 256;

/// Cells per axis at most (the grid stays a small table).
const MAX_SIDE: f64 = 4096.0;

/// (a) Crossing: Feed-Feed pairs, proper XY crossings at shared depth.
/// Each feed contributes its chords (one for a straight move, so a
/// straight path walks exactly the pair set it always did); reports
/// are per move pair, ascending and deduped - indices hold stable
/// whatever the chord count.
pub(super) fn crossings(path: &Toolpath, cx: &VerifyContext, chord_tol: f64) -> Vec<Warning> {
    // Mode::Envelope stands this law down by design (M2.2c): a
    // crossed raster pattern makes two Feed chords cross in XY at
    // shared depth wherever its two families share a point, and the
    // stepover's own overlap already has neighboring lines covering
    // the same material - that intersection is the pattern's
    // substance, not a path defect. The waterline ring never made a
    // proper crossing, so only the multi-direction patterns reveal
    // the predicate's limits. What a harmful chord would be - one
    // biting into the surface or sailing above it - law (f) measures
    // directly, on the swept ball against the model, move by move.
    // Mode::Revolve stands it down too (M5.2 C): a turning path's
    // radial plunges all share the axis in XY, so every pair of
    // centers in a groove's ladder "crosses" at the very line the
    // part spins on - the XY reading of the predicate says nothing
    // true about a meridian path, which the revolve verdict judges.
    // Mode::Radial stands it down too (M5.2 F2): two live-tool holes
    // drilled at one height across one another ARE the cross-drilled
    // intersection the part asks for - the crossing point is kerf in
    // both bores, not a collision.
    // Mode::Carve stands it down too (#1443): a V-carve rides each
    // branch of the medial axis from its two walls, and the two rides
    // lie on one another within the chord tolerance.
    if matches!(cx.mode, Mode::Envelope | Mode::Revolve | Mode::Radial | Mode::Rotary | Mode::Carve | Mode::Undercut) {
        return Vec::new();
    }
    // #5811: an op whose source is open drawn centre-line chains runs the
    // drawing's own centre-lines. Two runs may cross each other - a
    // plus-shaped slot, a grid of oil grooves, a slot with a branch - and
    // that crossing is the drawing's substance, not a path defect: the
    // same reading the stand-downs above carry. The gouge and solid laws
    // still judge the cut against the region and the mesh, and the stock
    // check still reads the result against the part, so nothing unsafe
    // passes unseen. The app sets this only where every source chain is
    // an open drawn run; a closed profile keeps law (a) in force.
    if cx.open_centerline {
        return Vec::new();
    }
    verify_crossed_pairs(path, chord_tol)
        .into_iter()
        .map(|moves| Warning::Crossing { moves })
        .collect()
}

/// Every Feed chord of `path` at `chord_tol`, in move order.
fn chords(path: &Toolpath, chord_tol: f64) -> Vec<Chord> {
    let mut feeds = Vec::new();
    for (i, m) in path.moves.iter().enumerate() {
        if m.kind != MoveKind::Feed {
            continue;
        }
        let cs = m.chords(chord_tol);
        // A straight move is its one chord, Z linear along it (#7122); an
        // XY arc is read by its whole curve (#8220).
        let whole = cs.len() == 1
            && cs
                .first()
                .is_some_and(|(a, b)| a.x == m.from.x && a.y == m.from.y && b.x == m.to.x && b.y == m.to.y);
        let k = along(m, whole);
        for (a, b) in cs {
            feeds.push((i, a, b, m.from.z, m.to.z, k));
        }
    }
    feeds
}

/// The walk's far point on each side of a chord: `[before its start,
/// after its end]`. It is the far end of the joined neighbour chord (its
/// joint within [`CROSSING_TOUCH`]), past any neighbour shorter than the
/// touch; `None` where the walk breaks there (a rapid, the path's end, a
/// gap), or after [`DEGENERATE_RUN`] such stubs.
fn walk_ends(feeds: &[Chord]) -> Vec<Ends> {
    let near = |p: Point2, q: Point2| (p.x - q.x).hypot(p.y - q.y) <= CROSSING_TOUCH;
    let far = |k: usize, back: bool| {
        let (mut j, mut joint) = (k, if back { feeds.get(k)?.1 } else { feeds.get(k)?.2 });
        let origin = joint;
        for _ in 0..DEGENERATE_RUN {
            j = if back { j.checked_sub(1)? } else { j + 1 };
            let c = feeds.get(j)?;
            let (from, to) = if back { (c.2, c.1) } else { (c.1, c.2) };
            if !near(from, joint) {
                return None;
            }
            if !near(to, origin) {
                return Some(to);
            }
            joint = to;
        }
        None
    };
    (0..feeds.len()).map(|k| [far(k, true), far(k, false)]).collect()
}

/// Neighbour chords shorter than the touch skipped at most, looking for
/// the walk's far point (a run of stubs that long keeps the exact sign).
const DEGENERATE_RUN: usize = 8;

/// Whether chord end `p` (other end `u`, walk's far point past it `w`)
/// RESTS on the interior of chord `q0`-`q1` (#6233): within
/// [`CROSSING_TOUCH`] of it, and the walk does not pass through it there -
/// `u` and `w` do not stand on opposite sides farther than the touch, the
/// test `arc_wall` already makes for a vertex on a trace (#1659). Such an
/// end is a touch a rounding off: a ring that ends on the link back to the
/// centre, turned by an angle no f64 sine carries exactly. A walk that
/// passes through (the #1134 pass-through probe), an end with no joined
/// walk past it, and a degenerate `q0`-`q1` keep the exact reading.
fn rests(p: Point2, u: Point2, w: Option<Point2>, q0: Point2, q1: Point2) -> bool {
    let Some(w) = w else { return false };
    let touch2 = CROSSING_TOUCH * CROSSING_TOUCH;
    let len2 = (q1.x - q0.x).powi(2) + (q1.y - q0.y).powi(2);
    // Orientation is distance times length: keep the touch band in mm.
    let band = CROSSING_TOUCH * len2.sqrt();
    let (su, sw) = (orient(q0, q1, u), orient(q0, q1, w));
    let through = (su > band && sw < -band) || (sw > band && su < -band);
    len2 > touch2 && dist2_seg(p, q0, q1) <= touch2 && !through
}

/// The law's pair predicate: two chords of different moves cross in XY
/// at a shared depth, `Some(true)` when only a proof that their moves
/// are apart over their whole curves clears them (#8220). `na` and `nb`
/// are the chords' [`walk_ends`]; `snap` is the verifier's joint reach
/// (`None`: the exact law the generators check by).
fn crosses(a: &Chord, b: &Chord, na: Ends, nb: Ends, snap: Option<f64>) -> Option<bool> {
    let (ia, a0, a1, za0, za1, wa) = *a;
    let (ib, b0, b1, zb0, zb1, wb) = *b;
    if ia == ib {
        return None; // chords of one move share their joints
    }
    // Two planar chords cross only at a shared plane, exactly as
    // always. When a chord descends (a ramp diagonal, a helix arc
    // chord), a Z-interval that touches the other's plane at a single
    // endpoint is a GRAZE of the already-cut floor at the dive's own
    // start or end depth - which is what every 3-D entry does by
    // construction, over XY the level law already proved open. For a
    // non-planar pair only a shared depth RANGE (two descents whose
    // bands overlap) counts as crossing. (M2.1a's superset law is what
    // makes the graze safe; without it this would be a gouge.)
    let planar_pair = za0 == za1 && zb0 == zb1;
    let z_hit = if planar_pair {
        za0 == zb0
    } else {
        za0.max(za1).min(zb0.max(zb1)) - za0.min(za1).max(zb0.min(zb1)) > 0.0
    };
    // Two descents whose bands overlap can still pass their XY meeting
    // points at different depths: a later entry ramping in air over a
    // track an earlier one cut deeper (#7122), or two helices of one
    // rest-rough pocket stacked over each other (#8220). As for two
    // planes, that is no crossing. Two straight chords meet once and read
    // their exact depths there; a pair with an XY arc is cleared only by
    // the proof over both whole moves (`crossing_apart`), never by this
    // chord pair alone. Near-parallel straight pairs and vertical-plane
    // arcs keep the band.
    let (read, straight) = (!planar_pair && wa != Along::Band && wb != Along::Band, (wa, wb) == (Along::Line, Along::Line));
    let z_hit = z_hit && !(read && straight && meet_depths((a0, a1, za0, za1), (b0, b1, zb0, zb1)).is_some_and(|(za, zb)| (za - zb).abs() > DESCENT_DEPTH_TOL));
    let unless_apart = read && !straight;
    // A shared vertex a rounding apart (within `CROSSING_TOUCH`) is a
    // touch, as an exact one always was (#1129).
    // An end that rests on the other chord's interior a rounding off,
    // the walk not passing through there, is a touch too (#6233).
    let hit = z_hit
        && proper_cross_touch(a0, a1, b0, b1)
        && !rests(a0, a1, na[0], b0, b1)
        && !rests(a1, a0, na[1], b0, b1)
        && !rests(b0, b1, nb[0], a0, a1)
        && !rests(b1, b0, nb[1], a0, a1)
        // In the verifier only: a joint a tenth of the gouge tolerance
        // apart, the walks only touching there, is a touch too (#7035).
        && !snap.is_some_and(|s| joint_touch([(a0, a1, na[0]), (a1, a0, na[1])], [(b0, b1, nb[0]), (b1, b0, nb[1])], s));
    hit.then_some(unless_apart)
}

/// Pair crossing predicate shared by both [`crossed_pairs`] and
/// [`crossed_pairs_all`] so the grid broad phase and all-pairs reference agree.
/// Each chord comes with its [`walk_ends`].
fn crosses_moves(path: &Toolpath, (runs, proofs): (&[usize], &mut Proofs), (chord_tol, snap): (f64, Option<f64>), (a, na): (&Chord, Ends), (b, nb): (&Chord, Ends)) -> bool {
    let Some(unless_apart) = crosses(a, b, na, nb, snap) else {
        return false;
    };
    if let (Some(ra), Some(rb), Some(ma), Some(mb)) = (runs.get(a.0), runs.get(b.0), path.moves.get(a.0), path.moves.get(b.0))
        && ra == rb
        && planar_circles_non_crossing(ma, mb, chord_tol)
    {
        return false;
    }
    !(unless_apart && proofs.apart(&path.moves, (a.0, b.0), chord_tol))
}

/// The crossing move pairs, ascending and deduped, testing all chord
/// pairs: the quadratic reference the bucketed law is held to.
#[doc(hidden)]
#[must_use]
pub fn crossed_pairs_all(path: &Toolpath, chord_tol: f64) -> Vec<[usize; 2]> {
    pairs_all(path, (chord_tol, None))
}

/// [`crossed_pairs_all`] with the verifier's joint rule (#7035): the
/// reference [`verify_crossed_pairs`] is held to.
#[doc(hidden)]
#[must_use]
pub fn verify_crossed_pairs_all(path: &Toolpath, chord_tol: f64) -> Vec<[usize; 2]> {
    pairs_all(path, (chord_tol, Some(VERTEX_SNAP_SHARE * chord_tol)))
}

/// All chord pairs at `chord_tol`, with the joint reach `snap`.
fn pairs_all(path: &Toolpath, (chord_tol, snap): (f64, Option<f64>)) -> Vec<[usize; 2]> {
    let feeds = chords(path, chord_tol);
    let ends = walk_ends(&feeds);
    let runs = planar_feed_runs(path);
    let mut proofs = Proofs::default();
    let mut crossed = Vec::new();
    for (k, (a, na)) in feeds.iter().zip(&ends).enumerate() {
        for (b, nb) in feeds.iter().zip(&ends).skip(k + 1) {
            if crosses_moves(path, (&runs, &mut proofs), (chord_tol, snap), (a, *na), (b, *nb)) {
                crossed.push([a.0.min(b.0), a.0.max(b.0)]);
            }
        }
    }
    crossed.sort_unstable();
    crossed.dedup();
    crossed
}

/// Whether a chord's XY ends are all finite (only those are gridded).
fn finite(c: &Chord) -> bool {
    c.1.x.is_finite() && c.1.y.is_finite() && c.2.x.is_finite() && c.2.y.is_finite()
}

/// The grid: origin, cell size, cells per axis.
struct Grid {
    lo: Point2,
    cell: f64,
    nx: usize,
    ny: usize,
}

impl Grid {
    /// The grid over the finite chords' bounds; the cell about the mean
    /// chord, or the bounds over the root of the count, whichever is
    /// larger - capped at [`MAX_SIDE`] cells per axis.
    fn over(feeds: &[Chord]) -> Self {
        let mut lo = Point2::new(f64::INFINITY, f64::INFINITY);
        let mut hi = Point2::new(f64::NEG_INFINITY, f64::NEG_INFINITY);
        let (mut total, mut n) = (0.0f64, 0usize);
        for c in feeds.iter().filter(|c| finite(c)) {
            lo = Point2::new(lo.x.min(c.1.x).min(c.2.x), lo.y.min(c.1.y).min(c.2.y));
            hi = Point2::new(hi.x.max(c.1.x).max(c.2.x), hi.y.max(c.1.y).max(c.2.y));
            total += (c.2.x - c.1.x).hypot(c.2.y - c.1.y);
            n += 1;
        }
        let (w, h) = (hi.x - lo.x, hi.y - lo.y);
        let mut cell = if n > 0 { (total / n as f64).max((w * h / n as f64).sqrt()) } else { 1.0 };
        let side = w.max(h);
        if !(cell.is_finite() && cell > 0.0) {
            cell = side.max(1.0);
        }
        cell = cell.max(side / MAX_SIDE).max(1e-9);
        // Saturating float-to-int casts: NaN and negatives read 0.
        let nx = ((w / cell).floor() as usize).min(MAX_SIDE as usize).saturating_add(1);
        let ny = ((h / cell).floor() as usize).min(MAX_SIDE as usize).saturating_add(1);
        Grid { lo, cell, nx, ny }
    }

    /// A chord's cell index box `[x0, y0, x1, y1]`; `None` = tested
    /// against every chord (non-finite, or wider than [`WIDE_CELLS`]).
    fn span(&self, c: &Chord) -> Option<[usize; 4]> {
        if !finite(c) {
            return None;
        }
        let ix = |x: f64| (((x - self.lo.x) / self.cell).floor().max(0.0) as usize).min(self.nx - 1);
        let iy = |y: f64| (((y - self.lo.y) / self.cell).floor().max(0.0) as usize).min(self.ny - 1);
        let s = [ix(c.1.x.min(c.2.x)), iy(c.1.y.min(c.2.y)), ix(c.1.x.max(c.2.x)), iy(c.1.y.max(c.2.y))];
        let cells = s[2]
            .saturating_sub(s[0])
            .saturating_add(1)
            .saturating_mul(s[3].saturating_sub(s[1]).saturating_add(1));
        (cells <= WIDE_CELLS).then_some(s)
    }
}

/// The crossing move pairs, ascending and deduped, by the grid broad
/// phase: the same set as [`crossed_pairs_all`].
#[doc(hidden)]
#[must_use]
pub fn crossed_pairs(path: &Toolpath, chord_tol: f64) -> Vec<[usize; 2]> {
    pairs_bucketed(path, (chord_tol, None))
}

/// [`crossed_pairs`] with the verifier's joint rule (#7035, module
/// `crossing_joint`): what law (a) of `verify` reports. The generators
/// check by [`crossed_pairs`], so their output never moves with it.
#[doc(hidden)]
#[must_use]
pub fn verify_crossed_pairs(path: &Toolpath, chord_tol: f64) -> Vec<[usize; 2]> {
    pairs_bucketed(path, (chord_tol, Some(VERTEX_SNAP_SHARE * chord_tol)))
}

/// The grid broad phase at `chord_tol`, with the joint reach `snap`.
fn pairs_bucketed(path: &Toolpath, (chord_tol, snap): (f64, Option<f64>)) -> Vec<[usize; 2]> {
    let feeds = chords(path, chord_tol);
    let ends = walk_ends(&feeds);
    let runs = planar_feed_runs(path);
    let grid = Grid::over(&feeds);
    let spans: Vec<Option<[usize; 4]>> = feeds.iter().map(|c| grid.span(c)).collect();
    let mut cells: Vec<Vec<usize>> = vec![Vec::new(); grid.nx.saturating_mul(grid.ny)];
    let mut wide: Vec<usize> = Vec::new();
    for (k, s) in spans.iter().enumerate() {
        match s {
            Some(s) => {
                for y in s[1]..=s[3] {
                    for x in s[0]..=s[2] {
                        if let Some(list) = cells.get_mut(x + y * grid.nx) {
                            list.push(k);
                        }
                    }
                }
            }
            None => wide.push(k),
        }
    }
    let mut crossed = Vec::new();
    let mut proofs = Proofs::default();
    let mut test = |p: usize, q: usize| {
        let (lo, hi) = (p.min(q), p.max(q));
        if let (Some(a), Some(b), Some(na), Some(nb)) = (feeds.get(lo), feeds.get(hi), ends.get(lo), ends.get(hi))
            && crosses_moves(path, (&runs, &mut proofs), (chord_tol, snap), (a, *na), (b, *nb))
        {
            crossed.push([a.0.min(b.0), a.0.max(b.0)]);
        }
    };
    for (ci, list) in cells.iter().enumerate() {
        let (cx, cy) = (ci % grid.nx, ci / grid.nx);
        for (u, &p) in list.iter().enumerate() {
            let Some(Some(sp)) = spans.get(p) else { continue };
            for &q in list.iter().skip(u + 1) {
                let Some(Some(sq)) = spans.get(q) else { continue };
                // Tested once: in the first cell both boxes cover.
                if sp[0].max(sq[0]) == cx && sp[1].max(sq[1]) == cy {
                    test(p, q);
                }
            }
        }
    }
    for (u, &p) in wide.iter().enumerate() {
        // Wide against every narrow chord, and wide pairs once.
        for (q, s) in spans.iter().enumerate() {
            if s.is_some() {
                test(p, q);
            }
        }
        for &q in wide.iter().skip(u + 1) {
            test(p, q);
        }
    }
    crossed.sort_unstable();
    crossed.dedup();
    crossed
}
