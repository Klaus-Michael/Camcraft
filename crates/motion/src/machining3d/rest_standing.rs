//! What stands under the tool where a 3-D ladder's descent goes down: the
//! plunge law's material top ([`rest_top`]), and the stock that stands NOW
//! (#8610, [`StockNow`]) - the stock before the operation, less what the
//! operation already cut. One rule reads the second: a descent starts over
//! the stock that stands now, and a straight feed takes at most one
//! stepdown of it ([`deep_bite`], [`feed_axial`]).
//!
//! Provenance: the shop practice that a rapid stops over the stock and a
//! plunge into uncut stock takes at most one stepdown (machine-tool
//! handbooks), read on this crate's own column stock. No vendor material.

use std::cell::{Cell, RefCell};

use super::feed::subtract_upright;
use super::level_ctx::LevelCtx;

use crate::approach::DEEP_PLUNGE_REFUSAL;
use crate::cl::{Move, MoveKind, PathBuilder};
use crate::geo2d::Point2;
use crate::geometry::Point3;
use crate::stock_sim::{Columns, Stock};

/// Height slack: stock on a plane does not stand over it.
const Z_EPS: f64 = 1e-6;

/// The chord tolerance an arc is read at (mm). The rim is read this much
/// inside the disc, so a cut's own arc, read in chords, still holds it.
const CHORD_TOL: f64 = 0.01;

/// Walk the columns that the box `lo..hi` touches until `see` (the column's
/// centre and its top) says stop. `None`: the box reaches off a lattice
/// that does not hold the whole stock, or has no finite extent - nothing
/// is proved there. `Some`: whether `see` stopped the walk.
fn walk(m: &Columns, whole: bool, lo: Point2, hi: Point2, mut see: impl FnMut(Point2, f64) -> bool) -> Option<bool> {
    let (c, o) = (m.cell(), m.origin());
    if !(c > 0.0 && [lo.x, lo.y, hi.x, hi.y].iter().all(|v| v.is_finite())) {
        return None;
    }
    let span = |lo: f64, hi: f64, o: f64, n: usize| {
        let (a, b) = (((lo - o) / c).floor(), ((hi - o) / c).ceil());
        (whole || (a >= 0.0 && b <= n as f64)).then(|| ((a.max(0.0) as usize).min(n), (b.max(0.0) as usize).min(n)))
    };
    let ((x0, x1), (y0, y1)) = (span(lo.x, hi.x, o.x, m.nx())?, span(lo.y, hi.y, o.y, m.ny())?);
    Some((y0..y1).any(|iy| (x0..x1).any(|ix| see(m.center(ix, iy), m.top_at(ix, iy)))))
}

/// The plunge law's material top where the run knows the stock it starts
/// from ([`LevelCtx::rest`]): where every column centred under the tool's
/// disc at `xy` stands no higher than `z`, the plunge bores into nothing
/// left standing, so the top is `z` itself; else `top` - no stock known,
/// material standing, a column with no verdict, or a disc reaching off a
/// lattice that does not hold the whole stock ([`LevelCtx::rest_whole`]).
/// The whole disc, not only the law's uncut core: a face mill's inserts
/// may not plunge into metal either. A column reads the stock at its
/// centre, the resolution a rest pass cuts by; a ring riding a wall keeps
/// the part's columns out of its disc. A face mill finishing after a rough
/// dives where the rough cleared, beside the wall it then rides, which its
/// own path cannot show.
pub(super) fn rest_top(lvl: &LevelCtx, xy: Point2, z: f64, top: f64) -> f64 {
    let Some(m) = lvl.rest else { return top };
    let r = lvl.p.tool_diameter * 0.5;
    if !(r > 0.0 && z.is_finite()) {
        return top;
    }
    let stands = walk(m, lvl.rest_whole, Point2::new(xy.x - r, xy.y - r), Point2::new(xy.x + r, xy.y + r), |q, zc| {
        (q.x - xy.x).hypot(q.y - xy.y) < r && zc.partial_cmp(&(z + 1e-9)).is_none_or(std::cmp::Ordering::is_gt)
    });
    if stands == Some(false) { z } else { top }
}

/// The ladder's stock as its own moves leave it (#8610): the stock it
/// starts from ([`LevelCtx::rest`]) with the moves up to the last
/// [`StockNow::mark`] cut out of it, by the simulation the rest leg reads.
/// Cut only when a descent finds the starting stock in its way, so a run
/// that never does pays nothing.
pub(super) struct StockNow {
    /// The posted moves a reading takes as cut. A trial descent's own
    /// moves come after it: they can be dropped again.
    upto: Cell<usize>,
    /// The cut stock, and how many moves are cut out of it.
    cut: RefCell<Option<(Stock, usize)>>,
}

impl StockNow {
    pub(super) fn new() -> Self {
        StockNow { upto: Cell::new(0), cut: RefCell::new(None) }
    }

    /// The moves of `b` are posted for good: the next reading sees them cut.
    pub(super) fn mark(&self, b: &PathBuilder) {
        self.upto.set(b.moves().len());
    }

    /// Read the stock with `posted` cut. `None` where the simulation
    /// refuses: the caller keeps the starting stock, which stands at least
    /// as high.
    fn read<T>(&self, lvl: &LevelCtx, posted: &[Move], f: impl FnOnce(&Columns) -> T) -> Option<T> {
        let start = lvl.rest?;
        let mut cut = self.cut.borrow_mut();
        let (stock, done) = cut.get_or_insert_with(|| (start.to_stock(), 0));
        let new = posted.get(*done..).unwrap_or(&[]);
        subtract_upright(stock, new, lvl.p.tool_diameter * 0.5, lvl.p.links.approach.tool_corner).ok()?;
        *done += new.len();
        Some(f(&stock.columns().ok()?))
    }
}

/// The tool's sweep in XY: along the points (one point: a straight
/// descent), or round the circle of radius `orbit` about the one point (a
/// helix).
struct Sweep<'a> {
    pts: &'a [Point2],
    orbit: f64,
}

impl Sweep<'_> {
    fn legs(&self) -> Vec<(Point2, Point2)> {
        match self.pts {
            [only] => vec![(*only, *only)],
            pts => pts.windows(2).map(|w| (w[0], w[1])).collect(),
        }
    }

    /// The tool axis on the leg `a -> e` nearest to `q`.
    fn axis(&self, (a, e): (Point2, Point2), q: Point2) -> Point2 {
        let c = nearest(a, e, q);
        let d = (q.x - c.x).hypot(q.y - c.y);
        if self.orbit > 0.0 && d > 0.0 {
            let k = self.orbit / d;
            return Point2::new(c.x + (q.x - c.x) * k, c.y + (q.y - c.y) * k);
        }
        Point2::new(c.x + self.orbit, c.y)
    }
}

/// The point of the segment `a -> e` nearest to `q`.
fn nearest(a: Point2, e: Point2, q: Point2) -> Point2 {
    let (dx, dy) = (e.x - a.x, e.y - a.y);
    let dd = dx * dx + dy * dy;
    let t = if dd > 0.0 { (((q.x - a.x) * dx + (q.y - a.y) * dy) / dd).clamp(0.0, 1.0) } else { 0.0 };
    Point2::new(a.x + dx * t, a.y + dy * t)
}

/// How high the tool's own surface stands over its tip, `d` off its axis.
fn lift(lvl: &LevelCtx, d: f64) -> f64 {
    let r = lvl.p.tool_diameter * 0.5;
    let corner = lvl.p.links.approach.tool_corner.clamp(0.0, r);
    let into = (d - (r - corner)).max(0.0);
    corner - (corner * corner - into * into).max(0.0).sqrt()
}

/// The highest that stock stands now under the tool swept along `pts` (or
/// round a helix's `orbit`), never below `base`. Read at the height of the
/// tool's own tip over each column, so the cusp a ball left under itself
/// is not in its way. `base` where the run knows no stock; Top Z or more
/// where the sweep leaves a lattice that may not hold all of it.
///
/// A column reads the stock at its centre, so one centred just outside the
/// disc, or just inside it, can still hold a sliver under the rim: the wall
/// steps of a rough leave them. A column that the rim crosses stands there
/// at its starting height until a posted move cut the very point of the rim
/// ([`cut_down_to`]): a ring that rides a wall does not find the wall in its
/// way again at each level.
pub(super) fn standing(b: &PathBuilder, lvl: &LevelCtx, pts: &[Point2], orbit: f64, base: f64) -> f64 {
    let (Some(start), Some(now)) = (lvl.rest, lvl.now) else { return base };
    let sweep = Sweep { pts, orbit };
    let first = highest(start, lvl, &sweep, base, |_, zc| zc);
    if first <= base {
        return base;
    }
    let posted = b.moves().get(..now.upto.get()).unwrap_or(b.moves());
    let near = near_cuts(lvl, posted, &sweep);
    let read = |m: &Columns| highest(m, lvl, &sweep, base, |rim, zc| rim.map_or(zc, |q| cut_down_to(lvl, &near, q, column_at(start, q).unwrap_or(zc))));
    now.read(lvl, posted, read).unwrap_or(first)
}

/// The top of the column of `m` that holds `q`, where the lattice does.
fn column_at(m: &Columns, q: Point2) -> Option<f64> {
    m.col(q).map(|(ix, iy)| m.top_at(ix, iy))
}

/// The chords of the feeds in `posted` that can reach under `sweep`.
fn near_cuts(lvl: &LevelCtx, posted: &[Move], sweep: &Sweep) -> Vec<(Point3, Point3)> {
    let reach = lvl.p.tool_diameter + sweep.orbit;
    let (mut lo, mut up) = (Point2::new(f64::INFINITY, f64::INFINITY), Point2::new(f64::NEG_INFINITY, f64::NEG_INFINITY));
    for q in sweep.pts {
        lo = Point2::new(lo.x.min(q.x - reach), lo.y.min(q.y - reach));
        up = Point2::new(up.x.max(q.x + reach), up.y.max(q.y + reach));
    }
    let feeds = posted.iter().filter(|m| m.kind != MoveKind::Rapid);
    feeds
        .flat_map(|m| m.segments3(CHORD_TOL))
        .filter(|(a, e)| a.x.min(e.x) <= up.x && a.x.max(e.x) >= lo.x && a.y.min(e.y) <= up.y && a.y.max(e.y) >= lo.y)
        .collect()
}

/// The height the `cuts` left at `q`, from `z` down: the tool stood at each
/// end of a chord and at the point of it nearest to `q`, and cut `q` from
/// where its disc held it.
fn cut_down_to(lvl: &LevelCtx, cuts: &[(Point3, Point3)], q: Point2, z: f64) -> f64 {
    let r = lvl.p.tool_diameter * 0.5;
    let from = |z: f64, at: Point3| {
        let d = (q.x - at.x).hypot(q.y - at.y);
        if d <= r + Z_EPS { z.min(at.z + lift(lvl, d.min(r))) } else { z }
    };
    cuts.iter().fold(z, |z, &(a, e)| {
        let (dx, dy) = (e.x - a.x, e.y - a.y);
        let dd = dx * dx + dy * dy;
        let t = if dd > 0.0 { (((q.x - a.x) * dx + (q.y - a.y) * dy) / dd).clamp(0.0, 1.0) } else { 1.0 };
        from(from(from(z, a), e), Point3::new(a.x + dx * t, a.y + dy * t, a.z + (e.z - a.z) * t))
    })
}

/// [`standing`] on the columns of `m`: `top` gives the height of each one
/// that the sweep meets, from the point of the rim over it (`None`: the disc
/// holds its centre) and its top in `m`.
fn highest(m: &Columns, lvl: &LevelCtx, sweep: &Sweep, base: f64, top: impl Fn(Option<Point2>, f64) -> f64) -> f64 {
    let (r, half) = (lvl.p.tool_diameter * 0.5, 0.5 * m.cell());
    let unknown = base.max(lvl.p.material_top());
    // A disc that rides the lattice's own edge is still on it.
    let grow = r + sweep.orbit - 0.01 * m.cell();
    let mut hi = base;
    for leg in sweep.legs() {
        let (a, e) = leg;
        let lo = Point2::new(a.x.min(e.x) - grow, a.y.min(e.y) - grow);
        let up = Point2::new(a.x.max(e.x) + grow, a.y.max(e.y) + grow);
        let seen = walk(m, lvl.rest_whole, lo, up, |q, zc| {
            let c = sweep.axis(leg, q);
            let d = (q.x - c.x).hypot(q.y - c.y);
            let gap = |v: f64, c: f64| ((v - c).abs() - half).max(0.0);
            if d < r || gap(q.x, c.x).hypot(gap(q.y, c.y)) < r {
                let at = (r - CHORD_TOL).max(0.0);
                let k = if d > 0.0 { at / d } else { 0.0 };
                let rim = Point2::new(c.x + (q.x - c.x) * k, c.y + (q.y - c.y) * k);
                let mut meet = |z: f64, d: f64| hi = hi.max(if z.is_nan() { unknown } else { z - lift(lvl, d) });
                if d < r {
                    meet(top(None, zc), d);
                }
                if d + half * std::f64::consts::SQRT_2 > r {
                    meet(top(Some(rim), zc), at);
                }
            }
            false
        });
        if seen.is_none() {
            hi = hi.max(unknown);
        }
    }
    hi
}

/// The stock a straight feed at `xy` down to `z_tip` would take, where that
/// is more than one stepdown (a shell's tip under its plane is the shell's
/// own allowance on top). `None`: the feed is legal, or no stock is known.
pub(super) fn deep_bite(b: &PathBuilder, lvl: &LevelCtx, xy: Point2, z_tip: f64) -> Option<f64> {
    let bite = standing(b, lvl, &[xy], 0.0, z_tip) - z_tip;
    (bite > lvl.p.stepdown + (lvl.z - z_tip).max(0.0) + Z_EPS).then_some(bite)
}

/// Said once per path where a plunge goes down in steps ([`feed_axial`]).
const STEPPED: &str = "entry: stock that no level above cut stands under a plunge, and no helix or ramp fits there - plunged in steps of one stepdown";

/// The axial feed at `xy` from where the tool stands down to `z_tip`. A
/// [`deep_bite`] goes down at the operation's stepdown (#8610): each feed
/// takes at most one stepdown, then a full lift out clears the chips and a
/// rapid goes back over the floor the step before left. A tool that is not
/// centre-cutting may not do that: the operation is refused by name.
pub(super) fn feed_axial(b: &mut PathBuilder, lvl: &LevelCtx, xy: Point2, z_tip: f64, feed: f64) {
    /// The most steps one plunge takes; past it the bite is refused.
    const MAX_STEPS: f64 = 10_000.0;
    let (step, ap) = (lvl.p.stepdown, &lvl.p.links.approach);
    if let Some(bite) = deep_bite(b, lvl, xy, z_tip) {
        let steps = (bite / step).ceil();
        if ap.center_cutting && steps <= MAX_STEPS {
            b.note_once(STEPPED);
            let (out, over) = (b.at().z, ap.plunge_height.clamp(0.0, step));
            let mut z = z_tip + bite - step;
            while z > z_tip + Z_EPS {
                b.push(MoveKind::Plunge, Point3::new(xy.x, xy.y, z), Some(feed));
                b.push(MoveKind::Rapid, Point3::new(xy.x, xy.y, out), None);
                if z + over < out {
                    b.push(MoveKind::Rapid, Point3::new(xy.x, xy.y, z + over), None);
                }
                z -= step;
            }
        } else {
            b.note_once(&format!(
                "{DEEP_PLUNGE_REFUSAL} - at ({:.3}, {:.3}) {bite:.3} mm stand over Z {z_tip:.3}, the stepdown is {step:.3} mm, and no \
                 helix or ramp fits there; cut that stock first, or use a centre-cutting tool",
                xy.x, xy.y
            ));
        }
    }
    b.push(MoveKind::Plunge, Point3::new(xy.x, xy.y, z_tip), Some(feed));
}

#[cfg(test)]
#[path = "rest_plunge_tests.rs"]
mod rest_plunge_tests;

#[cfg(test)]
#[path = "rest_standing_tests.rs"]
mod rest_standing_tests;
