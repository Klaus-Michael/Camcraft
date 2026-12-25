//! Where steel meets the held stock (#8305): heights over a footprint, and
//! the side faces across a pair of jaws at any angle seen from above.
//! Provenance: plain bisection over the body's own exact ray reads, as
//! `Body::holding_bounds` does it for the axes.

use super::{Held, TOL, boxed, uncut_faces as uncut};
use crate::geometry::{Aabb, Point3, quat_rotate_point};
use crate::schema::Location;
use crate::stock_sim::Body;

/// A closed range along one axis.
pub type Range = (f64, f64);
/// No limit along an axis.
pub const ALL: Range = (f64::NEG_INFINITY, f64::INFINITY);

/// An upright frame seen from above: `along` the jaws (its x axis) and
/// across them (its y axis), from the point `at`.
#[derive(Clone, Copy, Debug)]
pub struct Plan {
    at: (f64, f64),
    along: (f64, f64),
}

impl Plan {
    /// The world's own X and Y.
    pub const WORLD: Plan = Plan { at: (0.0, 0.0), along: (1.0, 0.0) };
    /// The world turned a quarter: across it runs along -X.
    const TURNED: Plan = Plan { at: (0.0, 0.0), along: (0.0, 1.0) };

    /// The frame that stands at `pose`; `None` when it is tilted.
    #[must_use]
    pub fn of(pose: &Location) -> Option<Self> {
        let up = quat_rotate_point(pose.rot, Point3::new(0.0, 0.0, 1.0));
        let x = quat_rotate_point(pose.rot, Point3::new(1.0, 0.0, 0.0));
        let long = x.x.hypot(x.y);
        (up.z > 1.0 - 1e-9 && long > 0.5).then(|| Plan { at: (pose.pos.x, pose.pos.y), along: (x.x / long, x.y / long) })
    }

    /// The frame at `a` that runs along the line to `b`.
    pub(crate) fn through(a: (f64, f64), b: (f64, f64)) -> Option<Self> {
        let (x, y) = (b.0 - a.0, b.1 - a.1);
        let long = x.hypot(y);
        (long > 1e-9).then(|| Plan { at: a, along: (x / long, y / long) })
    }

    /// (along, across) of a world point.
    #[must_use]
    pub fn local(&self, x: f64, y: f64) -> (f64, f64) {
        let (dx, dy) = (x - self.at.0, y - self.at.1);
        (dx * self.along.0 + dy * self.along.1, dy * self.along.0 - dx * self.along.1)
    }

    /// The world point of (along, across).
    #[must_use]
    pub fn world(&self, along: f64, across: f64) -> (f64, f64) {
        let (u, v) = self.along;
        (self.at.0 + along * u - across * v, self.at.1 + along * v + across * u)
    }

    /// Do two frames run the same way, or opposite ways?
    #[must_use]
    pub fn parallel_to(&self, other: &Plan) -> bool {
        (self.along.0 * other.along.1 - self.along.1 * other.along.0).abs() < 1e-6
    }
}

/// Do two footprints lie over each other, by more than a touch? Two rectangles
/// do not when one side of one of them parts them.
#[must_use]
pub fn overlap(a: (&Plan, Foot), b: (&Plan, Foot)) -> bool {
    let corners = |(plan, f): (&Plan, Foot)| {
        [(f.0.0, f.1.0), (f.0.1, f.1.0), (f.0.1, f.1.1), (f.0.0, f.1.1)].map(|(x, y)| plan.world(x, y))
    };
    let apart = |of: (&Plan, Foot), other: (&Plan, Foot)| {
        let seen = corners(other).map(|(x, y)| of.0.local(x, y));
        let span = |v: [f64; 4]| v.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |o: Range, v| (o.0.min(*v), o.1.max(*v)));
        let (x, y) = (span(seen.map(|p| p.0)), span(seen.map(|p| p.1)));
        let clear = |r: Range, s: Range| r.1.min(s.1) - r.0.max(s.0) <= TOL;
        clear(of.1.0, x) || clear(of.1.1, y)
    };
    !apart(a, b) && !apart(b, a)
}

/// A footprint: ranges along and across a [`Plan`].
pub type Foot = (Range, Range);

fn holds(r: Range, v: f64, grow: f64) -> bool {
    v >= r.0 - grow && v <= r.1 + grow
}

/// Does material stand at the heights `z`, deeper than a film?
fn stands(spans: &[(f64, f64)], z: Range) -> bool {
    deeper(spans, z, (TOL, 0.0))
}

fn deeper(spans: &[(f64, f64)], z: Range, least: (f64, f64)) -> bool {
    spans.iter().any(|(lo, hi)| hi.min(z.1) - lo.max(z.0) > least.0 && hi - lo.max(z.0) >= least.1)
}

impl Held {
    /// The box of all its material.
    ///
    /// # Errors
    /// No material is left, or the exact stock cannot be read.
    pub fn whole(&self) -> Result<Aabb, String> {
        let gone = || format!("'{}' leaves no material", self.from);
        let z = self.heights(&Plan::WORLD, (ALL, ALL)).ok_or_else(gone)?;
        self.section(z)?.map(|(x, y)| boxed(x, y, z)).ok_or_else(gone)
    }

    /// The X and the Y extent of the material at the heights `z`; `None`
    /// when nothing stands there.
    ///
    /// # Errors
    /// The exact stock cannot be read.
    pub fn section(&self, z: Range) -> Result<Option<(Range, Range)>, String> {
        let y = self.faces(&Plan::WORLD, z, ALL)?;
        let x = self.faces(&Plan::TURNED, z, ALL)?.map(|(lo, hi)| (-hi, -lo));
        Ok(x.zip(y))
    }

    /// The lowest and the highest Z of the material over a footprint. One
    /// narrower than the grid reads the columns next to it.
    #[must_use]
    pub fn heights(&self, plan: &Plan, foot: Foot) -> Option<Range> {
        if let Some(w) = &self.kept.whole {
            return uncut::heights(w, plan, foot);
        }
        let mut out: Option<[(f64, f64, Range); 2]> = None;
        self.over(plan, foot, |x, y, spans| {
            for &s in spans {
                let [low, high] = out.get_or_insert([(x, y, s); 2]);
                if s.0 < low.2.0 {
                    *low = (x, y, s);
                }
                if s.1 > high.2.1 {
                    *high = (x, y, s);
                }
            }
        });
        out.map(|[low, high]| (self.end(plan, foot, low, -1.0), self.end(plan, foot, high, 1.0)))
    }

    /// The lowest Z of each material column over a footprint in X and Y.
    #[must_use]
    pub fn lows(&self, foot: Foot) -> Vec<(f64, f64, f64)> {
        let mut out = Vec::new();
        self.over(&Plan::WORLD, foot, |x, y, spans| {
            if let Some(low) = spans.iter().map(|s| s.0).reduce(f64::min) {
                out.push((x, y, low));
            }
        });
        out
    }

    /// Is the piece only a line at the heights `seats`, as a bar that lies on a
    /// plate is: no wider than a round of its own width touches?
    #[must_use]
    pub fn on_a_line(&self, seats: &[f64]) -> bool {
        type Places = Vec<(f64, f64)>;
        let (mut all, mut touch) = (Places::new(), Places::new());
        self.over(&Plan::WORLD, (ALL, ALL), |x, y, spans| {
            all.push((x, y));
            if spans.iter().any(|s| seats.iter().any(|z| (s.0 - z).abs() <= TOL)) {
                touch.push((x, y));
            }
        });
        let wide = |v: &Places, (s, c): (f64, f64)| {
            let r = v.iter().map(|p| p.0 * c + p.1 * s).fold((f64::INFINITY, f64::NEG_INFINITY), |o, t| (o.0.min(t), o.1.max(t)));
            (r.1 - r.0).max(0.0)
        };
        // A round of width w meets a plane over 2 sqrt(w TOL).
        (0..16).any(|k| {
            let way = (f64::from(k) * std::f64::consts::PI / 16.0).sin_cos();
            wide(&touch, way) <= 2.5 * (wide(&all, way) * TOL).sqrt()
        })
    }

    /// The outermost faces across `plan` of the material at the heights
    /// `z`, on the lines within `along`; `None` when nothing stands there.
    ///
    /// # Errors
    /// The exact stock cannot be read.
    pub fn faces(&self, plan: &Plan, z: Range, along: Range) -> Result<Option<Range>, String> {
        self.faces_over(plan, z, along, (TOL, 0.0))
    }

    /// [`Self::faces`] of the material that is higher than `least.0` there, and
    /// `least.1` in one piece from there up, over `z` too.
    ///
    /// # Errors
    /// The exact stock cannot be read.
    pub(crate) fn faces_over(&self, plan: &Plan, z: Range, along: Range, least: (f64, f64)) -> Result<Option<Range>, String> {
        if let Some(w) = &self.kept.whole {
            return Ok(uncut::faces(w, plan, z, along));
        }
        let mut centres: Vec<(f64, f64, f64)> = Vec::new();
        self.over(plan, (along, ALL), |x, y, spans| {
            if deeper(spans, z, least) {
                centres.push((x, y, plan.local(x, y).1));
            }
        });
        if centres.is_empty() {
            return Ok(None);
        }
        let reach = REACH * self.kept.body.dex.cell;
        let face = |side: f64| -> Result<f64, String> {
            // No column that ends inside the outermost centre can be the face.
            let far = centres.iter().map(|c| c.2 * side).fold(f64::NEG_INFINITY, f64::max);
            let mut centres: Vec<_> = centres.iter().filter(|c| c.2 * side + reach > far).copied().collect();
            centres.sort_by(|a, b| (b.2 * side).total_cmp(&(a.2 * side)));
            let ray = Ray { body: &self.kept.body, plan, side, z, least };
            let mut best = f64::NEG_INFINITY;
            for &(x, y, across) in &centres {
                if across * side + reach <= best {
                    break;
                }
                best = best.max(ray.face(x, y, across * side, best)?);
            }
            Ok(best * side)
        };
        let (lo, hi) = (face(-1.0)?, face(1.0)?);
        Ok(Some((lo, hi)))
    }

    /// The face furthest across `plan` at the heights `z`, line by line: the
    /// place along the frame, and the face there.
    ///
    /// # Errors
    /// The exact stock cannot be read.
    pub fn outline(&self, plan: &Plan, z: Range, along: Range) -> Result<Vec<(f64, f64)>, String> {
        let mut rows = std::collections::BTreeMap::<i64, (f64, f64, f64)>::new();
        self.over(plan, (along, ALL), |x, y, spans| {
            let (a, c) = plan.local(x, y);
            if stands(spans, z) {
                let row = rows.entry((a / self.kept.body.dex.cell).floor() as i64).or_insert((x, y, c));
                if c > row.2 {
                    *row = (x, y, c);
                }
            }
        });
        let ray = Ray { body: &self.kept.body, plan, side: 1.0, z, least: (TOL, 0.0) };
        rows.values().map(|&(x, y, c)| Ok((plan.local(x, y).0, ray.face(x, y, c, f64::NEG_INFINITY)?))).collect()
    }

    /// Does the part lie flat at the height `seat` on the footprints
    /// `feet`: is its centre of mass over what touches there?
    #[must_use]
    pub fn steady(&self, seat: f64, feet: &[(Plan, Foot)]) -> bool {
        let grow = self.kept.body.dex.cell;
        let (mut mass, mut mx, mut my) = (0.0_f64, 0.0_f64, 0.0_f64);
        let mut touch: Vec<(f64, f64)> = Vec::new();
        self.over(&Plan::WORLD, (ALL, ALL), |x, y, spans| {
            let m: f64 = spans.iter().map(|(lo, hi)| hi - lo).sum();
            mass += m;
            mx += m * x;
            my += m * y;
            let on = |(plan, f): &(Plan, Foot)| {
                let (a, c) = plan.local(x, y);
                holds(f.0, a, grow) && holds(f.1, c, grow)
            };
            if spans.iter().any(|s| (s.0 - seat).abs() <= TOL) && feet.iter().any(on) {
                touch.push((x, y));
            }
        });
        if mass <= 0.0 || touch.is_empty() {
            return false;
        }
        let (cx, cy) = (mx / mass, my / mass);
        // The centre is over the feet when no direction has all feet behind it.
        (0..32).all(|k| {
            let (s, c) = (f64::from(k) * std::f64::consts::PI / 16.0).sin_cos();
            touch.iter().map(|&(x, y)| (x - cx) * c + (y - cy) * s).fold(f64::NEG_INFINITY, f64::max) >= -grow
        })
    }

    /// Visit the material columns whose centre is over a footprint.
    pub(super) fn over(&self, plan: &Plan, foot: Foot, mut visit: impl FnMut(f64, f64, &[(f64, f64)])) {
        let (d, foot) = (&self.kept.body.dex, self.reach(foot));
        for (k, spans) in self.kept.columns.iter().enumerate().filter(|(_, s)| !s.is_empty()) {
            let p = d.center(k % d.nx, k / d.nx);
            let (a, c) = plan.local(p.x, p.y);
            if holds(foot.0, a, 0.0) && holds(foot.1, c, 0.0) {
                visit(p.x, p.y, spans);
            }
        }
    }

    /// `foot`, with the columns next to it when it is narrower than the grid.
    fn reach(&self, foot: Foot) -> Foot {
        let cell = self.kept.body.dex.cell;
        let grow = |r: Range| if r.1 - r.0 < 2.0 * cell { (r.0 - cell, r.1 + cell) } else { r };
        (grow(foot.0), grow(foot.1))
    }

    /// The end of the material at `from` (x, y, lower and upper Z) on `side`
    /// (-1 below, +1 above), looked for between the column centres: the lowest
    /// line of a bar that lies is seldom under one.
    fn end(&self, plan: &Plan, foot: Foot, from: (f64, f64, Range), side: f64) -> f64 {
        let of = |s: Range| if side < 0.0 { s.0 } else { s.1 };
        let ((mut x, mut y, span), foot) = (from, self.reach(foot));
        let (mut best, mut step) = (of(span), 0.5 * self.kept.body.dex.cell);
        for _ in 0..8 {
            for (dx, dy) in [(step, 0.0), (-step, 0.0), (0.0, step), (0.0, -step)] {
                let (px, py) = (x + dx, y + dy);
                let (a, c) = plan.local(px, py);
                if !(holds(foot.0, a, 0.0) && holds(foot.1, c, 0.0)) {
                    continue;
                }
                let Ok(spans) = self.kept.body.continuous_spans_at(px, py) else { continue };
                let same = spans.iter().filter(|s| s.1 - s.0 > TOL && s.1.min(span.1) - s.0.max(span.0) > TOL);
                let Some(z) = same.map(|s| of(*s)).max_by(|a, b| (a * side).total_cmp(&(b * side))) else { continue };
                if z * side > best * side {
                    (x, y, best) = (px, py, z);
                }
            }
            step *= 0.5;
        }
        best
    }
}

/// How far past a column's centre its side face can be, in cells.
const REACH: f64 = 1.5;

/// The way out of the stock from a column's centre, across a frame.
struct Ray<'a> {
    body: &'a Body,
    plan: &'a Plan,
    /// +1 toward the frame's +y, else -1.
    side: f64,
    z: Range,
    /// The least height of material that is a face, in `z` and in all.
    least: (f64, f64),
}

impl Ray<'_> {
    /// The face past the centre `(x, y)`, whose distance along the ray is
    /// `from`; `best` when it is not further out than that.
    fn face(&self, x: f64, y: f64, from: f64, best: f64) -> Result<f64, String> {
        let cell = self.body.dex.cell;
        if !self.body.has_continuous_history() {
            return Ok(best.max(from + 0.5 * cell));
        }
        let (u, v) = self.plan.along;
        let solid = |t: f64| {
            let s = (t - from) * self.side;
            self.body.continuous_spans_at(x - s * v, y + s * u).map(|s| deeper(&s, self.z, self.least))
        };
        let mut yes = from;
        if best > from {
            if !solid(best + 1e-6)? {
                return Ok(best);
            }
            yes = best;
        }
        let end = from + REACH * cell;
        let mut no = end;
        while yes < end {
            no = (yes + 0.5 * cell).min(end);
            if !solid(no)? {
                break;
            }
            yes = no;
        }
        for _ in 0..40 {
            if (no - yes).abs() <= 1e-9 {
                break;
            }
            let mid = 0.5 * (yes + no);
            if solid(mid)? {
                yes = mid;
            } else {
                no = mid;
            }
        }
        Ok(best.max(yes))
    }
}
