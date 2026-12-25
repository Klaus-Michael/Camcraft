//! Law (d5), the ramp limit (#5447): a feed move that goes down steeper than the tool's maximum ramp angle while stock stands under the cutter's flat - from the maximum ramping angle a cutting-tool catalogue states for a tool (ISO 13399's RMPX property) and the shop rule that an entry into stock, a ramp, a helix or a plunge, goes no steeper than it (machine-tool handbooks), read on our own rest model; no vendor source was consulted.
//!
//! The angle is the move's descent over its run in XY: a straight
//! move's own slope (90 for a plunge), a helix's exact pitch angle
//! (its arc length, never a chord's, which reads steeper), and a
//! vertical arc's slope chord by chord. A descent within
//! [`ANGLE_TOL`] of the limit is the limit.
//!
//! The stock is the face the maker's limit protects: the cutter's
//! flat out to its corner radius, read at the tool's own profile
//! height there ([`Cutter::lift_at`]); stock only under the corner
//! or beside the side is the periphery cutting. Each station along a
//! steep segment reads [`super::rapids::footprint`]'s rings of the
//! flat against the rest model's surface before this move, capped at
//! the descent's start the way law (d3) caps it: what stands above the
//! start is the level's side cut, not this descent. Steep feeds that
//! follow each other are one descent ([`descents`]), so a ramp or a
//! ring cut into short chords reads the depth it reads as one move,
//! however little each chord goes down. A bite deeper
//! than the gouge tolerance convicts, once per move, at its deepest
//! station, and the program ahead's own surface acquits it as it
//! acquits a plunge ([`acquit_ramp_by_prior`]).
//!
//! Advisory by the #3525 pattern: nothing gouges and nothing
//! collides, the risk is the tool, so the finding names the move and
//! the collision laws alone decide if the post is held. The gate is
//! [`VerifyContext::max_ramp_deg`]: `None`, a tool that states no
//! limit, keeps the law silent and every stored verdict
//! byte-identical. The law judges the kinds that cut levels and
//! their entries (`Mode::Area`, `Mode::Boundary`); every other mode
//! goes down by design (a mark, a cone ride, a finish on the part's
//! surface, the turned and posed families) and stands it down, and so
//! does a move whose tool axis leans off the upright. A reading that
//! cannot be compared - a limit or a bite no number can read -
//! convicts when the move takes stock, never passes it.

use super::prior::prior_surface;
use super::probe::Cutter;
use super::rapids::footprint;
use super::rest::Rest;
use super::types::{Mode, VerifyContext, Warning};
use super::upright::is_upright;

use crate::cl::{Move, MoveKind, Toolpath};
use crate::geo2d::Point2;
use crate::geometry::Point3;
use crate::stock_sim::Columns;

/// Degrees over the limit that still read as the limit: a path
/// generated at exactly the tool's angle reads it back through
/// floating point, and the shop's own checks allow the same.
pub(super) const ANGLE_TOL: f64 = 0.05;

/// The most stations one segment is read at; a longer segment is read
/// at a wider spacing, so an absurd length cannot hang the verifier.
const MAX_STATIONS: usize = 1 << 16;

/// The closest two stations stand, mm: a ball's flat is its tip alone.
const MIN_STEP: f64 = 0.05;

/// (d5) The ramp limit (#5447): every feed move that goes down steeper
/// than [`VerifyContext::max_ramp_deg`] and takes stock under the
/// cutter's flat, named once at its deepest station. See the module
/// doc for the reading and the advisory law.
pub(super) fn ramp_limit(path: &Toolpath, cx: &VerifyContext, rest: &Rest, cutter: &Cutter, warns: &mut Vec<Warning>) {
    let Some(limit) = cx.max_ramp_deg else {
        return; // the unstated-limit law: no limit, no judgement
    };
    if !matches!(cx.mode, Mode::Area | Mode::Boundary) {
        return;
    }
    let flat = flat_radius(cx);
    for (i, Descent { start, steep }) in descents(path, cx, limit).into_iter().enumerate() {
        let mut worst: Option<(f64, f64)> = None;
        for (deg, a, b) in steep {
            for (p, z) in stations(a, b, flat) {
                for (q, rho) in footprint(p, flat) {
                    if !rest.in_stock(q) {
                        continue;
                    }
                    let bite = start.min(rest.surface_before(q, i)) - (z + cutter.lift_at(rho));
                    if bite.partial_cmp(&cx.gouge_tol).is_none_or(|o| o.is_gt()) {
                        worst = Some(match worst {
                            // The deepest bite is the named one; a NaN
                            // reading stays named until a finite bite
                            // that also convicts replaces it.
                            Some(w) if !w.0.is_nan() && bite <= w.0 => w,
                            _ => (bite, deg),
                        });
                    }
                }
            }
        }
        if let Some((mm, deg)) = worst {
            warns.push(Warning::RampTooSteep { at: i, deg, limit_deg: limit, mm });
        }
    }
}

/// `warns` without the ramp law's convictions that the program ahead
/// of this operation already made safe (#5447): the law reads this
/// op's own rest, and the operations ahead in the same setup have cut
/// too. A conviction stands while, at some station of a steep segment,
/// the prior surface under the flat - the HIGHEST grid column the disc
/// covers ([`prior_surface`]), capped at the descent's start - stands
/// above the cutter by more than the gouge tolerance, and it then
/// names the smaller of its two depths: each reading leaves stock
/// that the other's cuts removed, so neither can be short. A station
/// whose flat stands wholly past the stock is over air, as the law
/// itself reads it, and a flat whose rim stands in a boundary cell
/// short of the cell's centre answers to that cell, read one cell
/// out. A prior that cannot be read leaves the conviction as it was
/// found: an unknown prior is the raw stock.
pub fn acquit_ramp_by_prior(path: &Toolpath, cx: &VerifyContext, prior: &Columns<'_>, warns: &mut Vec<Warning>) {
    let flat = flat_radius(cx);
    // The descents as the law reads them: a lower start here would acquit
    // what the law finds. One path has one limit.
    let Some(limit) = warns.iter().find_map(|w| match w {
        Warning::RampTooSteep { limit_deg, .. } => Some(*limit_deg),
        _ => None,
    }) else {
        return;
    };
    let descents = descents(path, cx, limit);
    warns.retain_mut(|w| {
        let Warning::RampTooSteep { at, mm, .. } = w else { return true };
        let Some(Descent { start, steep }) = descents.get(*at) else { return true };
        let mut deepest: Option<f64> = None;
        for &(_, a, b) in steep {
            for (p, z) in stations(a, b, flat) {
                if !footprint(p, flat).any(|(q, _)| in_stock(cx, q)) {
                    continue; // over air past the stock: nothing to take
                }
                // The prior proves only the stock it holds: a flat whose
                // in-stock part reaches past the prior's lattice stands
                // over unknown stock, and unknown stock is the raw stock.
                if footprint(p, flat).any(|(q, _)| in_stock(cx, q) && !on_lattice(prior, q)) {
                    return true;
                }
                let read = prior_surface(prior, p, flat).or_else(|| prior_surface(prior, p, flat + prior.cell()));
                let Some(top) = read else { return true };
                let bite = start.min(top) - z;
                if bite.is_nan() {
                    return true; // a bite no number can read stands as found
                }
                deepest = Some(deepest.map_or(bite, |d| d.max(bite)));
            }
        }
        // No station read is no proof (fail closed).
        let Some(deepest) = deepest else { return true };
        if deepest.partial_cmp(&cx.gouge_tol).is_none_or(|o| o.is_gt()) {
            *mm = mm.min(deepest);
            return true;
        }
        false
    });
}

/// Whether the prior's lattice holds `q`, read one cell out as the
/// acquittal reads a rim in a boundary cell: false past it, and false
/// for a `q` no number can read (fail closed).
fn on_lattice(prior: &Columns<'_>, q: Point2) -> bool {
    let (o, c) = (prior.origin(), prior.cell());
    let (x1, y1) = (o.x + prior.nx() as f64 * c, o.y + prior.ny() as f64 * c);
    q.x >= o.x - c && q.x <= x1 + c && q.y >= o.y - c && q.y <= y1 + c
}

/// Whether `q` stands in the stock's footprint: the stock prism when
/// given, the region standing in for it otherwise (the rest model's
/// own reading).
fn in_stock(cx: &VerifyContext, q: Point2) -> bool {
    cx.stock.map_or_else(|| cx.region.contains(q), |s| s.contains(q))
}

/// The radius of the cutter's flat: its radius less its corner radius,
/// tightened as the gouge law tightens (#904), never below the centre.
fn flat_radius(cx: &VerifyContext) -> f64 {
    let f = cx.tool.radius - cx.tool.nose_radius.max(0.0) - cx.tightened(cx.gouge_tol);
    if f.is_finite() { f.max(0.0) } else { 0.0 }
}

/// The descent that is open at a point of the path: steep feeds that
/// follow each other with nothing but this descent between them.
#[derive(Clone, Copy)]
struct Open {
    /// The Z the descent started at: what stands above it is side cut.
    top: f64,
    /// The drop and the run of its last steep feed, with the shallow
    /// steps after it.
    drop: f64,
    run: f64,
}

/// What the law reads of one move: the Z its descent started at, and the
/// segments that go down too steeply, each with its angle in degrees.
struct Descent {
    start: f64,
    steep: Vec<(f64, Point3, Point3)>,
}

/// The descents of `path`, one entry for each move, for the law and for
/// the program ahead's acquittal alike (review of PR #5626).
///
/// A feed that drops less than the gouge tolerance can never convict from
/// its own start, so a ramp or a ring written in short chords went past
/// the law however deep it ended. Steep feeds that follow each other are
/// one descent here, read from its start. A drop within the gouge
/// tolerance also carries the descent over the level or shallow steps that
/// follow, as long as the drop and those steps together are still steeper
/// than the limit, and the law reads those steps at that slope: a ramp on
/// rounded coordinates is such a staircase, and its treads take the stock.
/// A rapid, a lift, a leaning move or a shallow pass closes the descent.
fn descents(path: &Toolpath, cx: &VerifyContext, limit: f64) -> Vec<Descent> {
    let mut open: Option<Open> = None;
    path.moves
        .iter()
        .map(|m| {
            let steep = steep_segments(m, cx, limit);
            let (Some((_, first, _)), Some((_, a, b))) = (steep.first(), steep.last()) else {
                open = open.and_then(|o| carried(o, m, cx, limit));
                let Some(o) = open else { return Descent { start: m.from.z, steep } };
                let deg = slope_deg(o.drop, o.run);
                let steep = m.segments3(cx.gouge_tol).into_iter().map(|(a, b)| (deg, a, b)).collect();
                return Descent { start: o.top, steep };
            };
            let start = open.filter(|_| same_point(*first, m.from)).map_or(m.from.z, |o| o.top.max(m.from.z));
            // A vertical arc is as steep as its last chord, and one that
            // turns up again ends its own descent.
            let (from, run) = if is_vertical_arc(m) { (*a, (b.x - a.x).hypot(b.y - a.y)) } else { (m.from, xy_run(m)) };
            open = same_point(*b, m.to).then_some(Open { top: start, drop: from.z - m.to.z, run });
            Descent { start, steep }
        })
        .collect()
}

/// The descent `open` carried over `m`, a move that is not steep alone:
/// `None` where `m` closes it.
fn carried(open: Open, m: &Move, cx: &VerifyContext, limit: f64) -> Option<Open> {
    if m.kind == MoveKind::Rapid || is_vertical_arc(m) || m.axis.is_some_and(|a| !is_upright(&a)) {
        return None;
    }
    let (drop, run) = (m.from.z - m.to.z, xy_run(m));
    let next = Open { drop: open.drop + drop, run: open.run + run, ..open };
    let dwell = drop == 0.0 && run == 0.0;
    (dwell || (open.drop <= cx.gouge_tol && drop >= 0.0 && is_steep(slope_deg(next.drop, next.run), limit))).then_some(next)
}

/// The length of `m` in XY: a helix's own arc, not its chord.
fn xy_run(m: &Move) -> f64 {
    m.arc.filter(|a| a.plane.is_xy()).map_or_else(
        || (m.to.x - m.from.x).hypot(m.to.y - m.from.y),
        |a| {
            let (r, sweep) = a.radius_sweep(m.from, m.to);
            r * sweep
        },
    )
}

/// Whether `m` is an arc in a vertical plane (G18, G19).
fn is_vertical_arc(m: &Move) -> bool {
    m.arc.is_some_and(|a| !a.plane.is_xy())
}

/// Whether two points are one point of the path, through the rounding of
/// an arc's chords.
fn same_point(a: Point3, b: Point3) -> bool {
    (a.x - b.x).abs() <= 1e-6 && (a.y - b.y).abs() <= 1e-6 && (a.z - b.z).abs() <= 1e-6
}

/// Whether `deg` goes past `limit`; an angle no number can read does.
fn is_steep(deg: f64, limit: f64) -> bool {
    deg.partial_cmp(&(limit + ANGLE_TOL)).is_none_or(|o| o.is_gt())
}

/// The 3-D segments of `m` that go down steeper than `limit`, each with
/// its angle in degrees: none for a rapid, a leaning move or a move
/// that does not go down. A vertical-plane arc (G18, G19) is read chord
/// by chord whatever its ends do: it can dip through stock and end
/// level or higher. A limit or an angle no number can read is steep
/// (fail closed).
fn steep_segments(m: &Move, cx: &VerifyContext, limit: f64) -> Vec<(f64, Point3, Point3)> {
    if m.kind == MoveKind::Rapid || m.axis.is_some_and(|a| !is_upright(&a)) {
        return Vec::new(); // law (d) owns the rapids; a leaning move is not the column's
    }
    if !(m.from.z.is_finite() && m.to.z.is_finite()) {
        return Vec::new(); // a Z no number can read (NonFinite's)
    }
    if !is_vertical_arc(m) && m.to.z >= m.from.z {
        return Vec::new(); // a lift or a flat pass: Z is monotone along it
    }
    // A helix keeps its exact pitch angle: its chords run shorter than
    // its arc and read steeper.
    let helix = m.arc.filter(|a| a.plane.is_xy()).map(|_| slope_deg(m.from.z - m.to.z, xy_run(m)));
    m.segments3(cx.gouge_tol)
        .into_iter()
        // A chord that rises or runs level is no descent (a NaN chord
        // stays: fail closed).
        .filter(|(a, b)| (a.z - b.z).partial_cmp(&0.0).is_none_or(|o| o.is_gt()))
        .map(|(a, b)| (helix.unwrap_or_else(|| slope_deg(a.z - b.z, (b.x - a.x).hypot(b.y - a.y))), a, b))
        .filter(|(deg, ..)| is_steep(*deg, limit))
        .collect()
}

/// The descent angle of a drop `dz` over an XY run, degrees: 90 for no run.
fn slope_deg(dz: f64, run: f64) -> f64 {
    if run > 0.0 { dz.atan2(run).to_degrees() } else { 90.0 }
}

/// The stations of segment `a -> b`: the tip's XY and Z, no further
/// apart than an eighth of the flat (the footprint's ring spacing),
/// both ends included.
fn stations(a: Point3, b: Point3, flat: f64) -> impl Iterator<Item = (Point2, f64)> {
    let step = (flat / 8.0).max(MIN_STEP);
    let spans = (b.x - a.x).hypot(b.y - a.y) / step;
    // `spans` is finite or the move is NonFinite's; the cast saturates.
    let n = if spans.is_finite() { (spans.ceil() as usize).clamp(1, MAX_STATIONS) } else { 1 };
    (0..=n).map(move |k| {
        let t = k as f64 / n as f64;
        (Point2::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t), a.z + (b.z - a.z) * t)
    })
}
