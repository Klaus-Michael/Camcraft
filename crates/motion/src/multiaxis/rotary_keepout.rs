//! "Do not touch" for the radially posed rotary kinds (#7407, slice 1;
//! the #2055 items). A cut stretch whose radially posed tool would come
//! nearer than the clearance to a protected item is not cut. The pass
//! stops before the item and starts again after it, and the kind's own
//! link carries the tool over the gap: the Lift link of Rotary Guided,
//! the radial relink of Rotary Parallel. The trim reads the ball and the
//! fluted and shank cylinders along the radial through the ball centre.
//! The caller still proves every emitted move against the same items with
//! the full-tool swept check (`AvoidSpec::hits_named`), holder included.
//! Any move the trim does not keep clear is refused by name there, never
//! posted.
//!
//! Provenance: keep-out trimming of a finishing pass at protected faces
//! is common practice in public CAM manuals ("avoid" or "check" surfaces).
//! The segment-to-triangle distance is Ericson, "Real-Time Collision
//! Detection" 5.1 (`stock_sim::dist_seg_tri`), and the edge cut is a
//! bisection on a chord. Our own composition; no vendor material consulted.

use std::cell::Cell;

use crate::cl::{MoveKind, Toolpath};
use crate::geometry::{Point3, Triangle};
use crate::machining2d::GenError;
use crate::stock_sim::dist_seg_tri;
use crate::verify::{AVOID_PAD, AvoidSpec};

use super::axis::Axis;

/// The longest step between two samples on one centre chord, mm. The
/// trim reach carries one step on top of the clearance, so the ball and
/// the low flutes stay outside the clearance between two samples. Higher
/// up the tool the radial turns between samples and a point L up the tool
/// moves about L*STEP/rho, more than the step: the shank end between
/// samples is covered by the caller's full-tool proof (midpose intervals),
/// not by this trim.
const STEP: f64 = 0.2;
/// Bisection rounds on a crossing: 2^-40 of one step.
const BISECT: usize = 40;

/// One protected item, its edges as degenerate facets (a degenerate
/// facet's distance is the distance to its edges).
struct Item {
    label: String,
    tris: Vec<Triangle>,
    lo: Point3,
    hi: Point3,
    /// Stretches that stopped at this item, and the first stop's centre.
    stops: Cell<usize>,
    first: Cell<Option<Point3>>,
}

/// The protected items of one program, in the frame of the centres that
/// the kernel reads.
pub struct Keepout {
    items: Vec<Item>,
    /// The clearance of the spec, mm: with any stock to leave, or less
    /// it where the ball is grown by it (`rotary_leave::grown_keepout`).
    clearance: f64,
    /// The keep-out distance from the ball centre: the ball radius, the
    /// clearance and the pad. Each read adds its sampling slack: one step
    /// for the trim, half a step for a chain of link centres sampled a
    /// step apart.
    reach: f64,
    /// The fluted length above the ball centre, and the shank's radius
    /// and length above that.
    flute: f64,
    shank_r: f64,
    shank: f64,
}

fn bounds(tris: &[Triangle]) -> (Point3, Point3) {
    let inf = f64::INFINITY;
    tris.iter().flat_map(|t| [t.a, t.b, t.c]).fold(
        (Point3::new(inf, inf, inf), Point3::new(-inf, -inf, -inf)),
        |(l, h), p| (Point3::new(l.x.min(p.x), l.y.min(p.y), l.z.min(p.z)), Point3::new(h.x.max(p.x), h.y.max(p.y), h.z.max(p.z))),
    )
}

fn lerp(a: Point3, b: Point3, t: f64) -> Point3 {
    if t <= 0.0 {
        a
    } else if t >= 1.0 {
        b
    } else {
        Point3::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t, a.z + (b.z - a.z) * t)
    }
}

fn unit_v(v: Point3) -> Option<Point3> {
    let len = v.dot(v).sqrt();
    (len.is_finite() && len > 1e-9).then(|| Point3::new(v.x / len, v.y / len, v.z / len))
}

impl Keepout {
    /// The items of `spec`, read by a ball of radius `r` on the spec's
    /// cutter. `None` when the spec protects nothing. `map` carries the
    /// world facets into the kernel's frame (the identity for a world
    /// frame).
    #[must_use]
    pub fn of(spec: &AvoidSpec, r: f64, map: &dyn Fn(&[Triangle]) -> Vec<Triangle>) -> Option<Keepout> {
        let items: Vec<Item> = spec
            .items
            .iter()
            .filter_map(|it| {
                let mut world = it.tris.clone();
                for (a, b) in &it.edges {
                    let (a, b) = (Point3::new(a[0], a[1], a[2]), Point3::new(b[0], b[1], b[2]));
                    world.push(Triangle::new(a, b, b));
                }
                let tris: Vec<Triangle> =
                    map(&world).into_iter().filter(|t| t.a.is_finite() && t.b.is_finite() && t.c.is_finite()).collect();
                if tris.is_empty() {
                    return None;
                }
                let (lo, hi) = bounds(&tris);
                Some(Item { label: it.label.clone(), tris, lo, hi, stops: Cell::new(0), first: Cell::new(None) })
            })
            .collect();
        if items.is_empty() {
            return None;
        }
        let c = &spec.cutter;
        let clearance = spec.clearance.max(0.0);
        let flute = (c.flute_len - r).max(0.0);
        let shank_r = if c.shank_radius.is_finite() { c.shank_radius.max(0.0) } else { 0.0 };
        let shank = if c.shank_len.is_finite() { c.shank_len.max(0.0) } else { 0.0 };
        Some(Keepout { items, clearance, reach: r + clearance + AVOID_PAD, flute, shank_r, shank })
    }

    /// The distances the trim keeps: the ball reach, the flute top over
    /// the ball centre, the shank's gap and its length.
    #[cfg(test)]
    pub(super) fn law(&self) -> [f64; 4] {
        [self.reach, self.flute, self.shank_r + self.clearance, self.shank]
    }

    /// The first item the tool posed on `up` (or only the ball when `up`
    /// is `None`) comes within reach + `slack` of, or `None`.
    fn hit_up(&self, c: Point3, up: Option<Point3>, slack: f64) -> Option<usize> {
        let at = |k: f64| up.map_or(c, |u| Point3::new(c.x + u.x * k, c.y + u.y * k, c.z + u.z * k));
        // The ball and flutes as one capsule, the shank as a second.
        let shank_gap = self.shank_r + self.clearance + AVOID_PAD + slack;
        let parts = [(c, at(self.flute), self.reach + slack), (at(self.flute), at(self.flute + self.shank), shank_gap)];
        let span = parts.iter().map(|(_, _, g)| *g).fold(0.0, f64::max) + self.flute + self.shank;
        self.items.iter().position(|it| {
            if c.x < it.lo.x - span || c.x > it.hi.x + span || c.y < it.lo.y - span || c.y > it.hi.y + span
                || c.z < it.lo.z - span || c.z > it.hi.z + span
            {
                return false;
            }
            it.tris.iter().any(|t| {
                parts.iter().any(|&(a, b, g)| {
                    let (lo, hi) = bounds(std::slice::from_ref(t));
                    let (ql, qh) = (a.x.min(b.x), a.x.max(b.x));
                    let (yl, yh) = (a.y.min(b.y), a.y.max(b.y));
                    let (zl, zh) = (a.z.min(b.z), a.z.max(b.z));
                    if ql > hi.x + g || qh < lo.x - g || yl > hi.y + g || yh < lo.y - g || zl > hi.z + g || zh < lo.z - g {
                        return false;
                    }
                    // A NaN distance reads as a hit: never kept unproved.
                    matches!(dist_seg_tri(a, b, t).partial_cmp(&g), None | Some(std::cmp::Ordering::Less))
                })
            })
        })
    }

    /// The first item the tool posed on the radial through `c` (about
    /// `ax`) comes within the reach plus `slack` of, or `None` when it clears
    /// them all. A centre on the axis line has no radial: only its ball
    /// is read there.
    fn hit(&self, ax: &Axis, c: Point3, slack: f64) -> Option<usize> {
        let d = c - ax.origin;
        let s = d.dot(ax.dir);
        let up = unit_v(Point3::new(d.x - ax.dir.x * s, d.y - ax.dir.y * s, d.z - ax.dir.z * s));
        self.hit_up(c, up, slack)
    }

    /// The parts of the centre chord `a..b` that clear every item, as
    /// parameter spans in order; every span end is a clear point.
    /// `fresh` is false when the chord starts inside a gap whose stop is
    /// already counted. Each new stop is counted on the item that
    /// stopped it.
    pub(super) fn spans(&self, ax: &Axis, a: Point3, b: Point3, fresh: bool) -> Vec<(f64, f64)> {
        let d = b - a;
        let len = d.dot(d).sqrt();
        if !len.is_finite() {
            return Vec::new();
        }
        let n = ((len / STEP).ceil() as usize).clamp(1, 1 << 20);
        let held = |t: f64| self.hit(ax, lerp(a, b, t), STEP);
        let stop = |at: Point3, i: usize| {
            if let Some(it) = self.items.get(i) {
                it.stops.set(it.stops.get() + 1);
                if it.first.get().is_none() {
                    it.first.set(Some(at));
                }
            }
        };
        let cross = |mut inside: f64, mut outside: f64| {
            for _ in 0..BISECT {
                let mid = 0.5 * (inside + outside);
                if held(mid).is_none() {
                    inside = mid;
                } else {
                    outside = mid;
                }
            }
            inside
        };
        let mut out = Vec::new();
        let first = held(0.0);
        if let (Some(i), true) = (first, fresh) {
            stop(a, i);
        }
        let mut prev = (0.0, first.is_none());
        let mut open = prev.1.then_some(0.0);
        for k in 1..=n {
            let t = k as f64 / n as f64;
            let h = held(t);
            match (prev.1, h) {
                (false, None) => open = Some(cross(t, prev.0)),
                (true, Some(i)) => {
                    if let Some(s) = open.take() {
                        out.push((s, cross(prev.0, t)));
                    }
                    stop(lerp(a, b, t), i);
                }
                _ => {}
            }
            prev = (t, h.is_none());
        }
        if let Some(s) = open {
            out.push((s, 1.0));
        }
        out.retain(|(s, e)| e > s);
        out
    }

    /// One walked run of ball centres cut where it comes too near an
    /// item: the kept pieces in walk order. A run that clears every item
    /// comes back unchanged, point for point.
    pub(super) fn clip_run(&self, ax: &Axis, run: &[Point3]) -> Vec<Vec<Point3>> {
        let mut out = Vec::new();
        let mut cur: Vec<Point3> = Vec::new();
        // Whether the last chord ended inside a gap (its stop is counted).
        let mut gap = false;
        for w in run.windows(2) {
            let (a, b) = (w[0], w[1]);
            let ss = self.spans(ax, a, b, !gap);
            if matches!(ss.as_slice(), [(s, e)] if *s <= 0.0 && *e >= 1.0) {
                if cur.is_empty() {
                    cur.push(a);
                }
                cur.push(b);
                gap = false;
                continue;
            }
            for (s, e) in ss {
                if s > 0.0 && !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                }
                if cur.is_empty() {
                    cur.push(lerp(a, b, s));
                }
                cur.push(lerp(a, b, e));
            }
            gap = cur.last().is_none_or(|l| *l != b);
            if gap && !cur.is_empty() {
                out.push(std::mem::take(&mut cur));
            }
        }
        if cur.len() >= 2 {
            out.push(cur);
        }
        out.retain(|p| p.len() >= 2);
        out
    }

    /// The laid-frame raster `base` of Rotary Parallel (vertical-ball
    /// tips, the ball centre `r` up local z, the axis the local x line)
    /// cut where it comes too near an item, with the plunge markers of
    /// the #2848 pick clip between the kept pieces: the radial relink
    /// links them over the retract cylinder. Refused by name when no cut
    /// is left.
    pub(super) fn parallel(&self, base: &Toolpath, r: f64) -> Result<Toolpath, GenError> {
        let ax = Axis { origin: Point3::ZERO, dir: Point3::new(1.0, 0.0, 0.0) };
        let up = |p: Point3| Point3::new(p.x, p.y, p.z + r);
        let out = super::rotary_pick::clip_with(base, &mut |a, b, fresh| self.spans(&ax, up(a), up(b), fresh));
        if out.moves.iter().any(|m| m.kind == MoveKind::Feed) {
            return Ok(out);
        }
        Err(self.refuse_all("Rotary Parallel"))
    }

    /// The refusal of a program whose every cut comes within the
    /// clearance of an item.
    pub(super) fn refuse_all(&self, kind: &str) -> GenError {
        let names: Vec<&str> = self.items.iter().map(|it| it.label.as_str()).collect();
        GenError::Invalid(format!(
            "{kind}: every pass comes within the {:.3} mm clearance of 'Do not touch' {} - nothing \
             is left to cut; lower the clearance or clear the protected picks",
            self.clearance,
            names.join(", ")
        ))
    }

    /// The first item a chain of centres comes too near along its
    /// chords, and the centre where it does; it counts no stop. A chain is
    /// sampled a step apart, so every point of it is within half a step of
    /// a sample: half a step of slack covers the ball between samples, and
    /// a trimmed pass's end (kept a whole step out) reads clear.
    fn first_hit_with(&self, cs: &[Point3], hit_at: impl Fn(Point3) -> Option<usize>) -> Option<(usize, Point3)> {
        cs.windows(2).find_map(|w| {
            let len = (w[1] - w[0]).dot(w[1] - w[0]).sqrt();
            let n = ((len / STEP).ceil() as usize).clamp(1, 1 << 20);
            (0..=n).map(|k| lerp(w[0], w[1], k as f64 / n as f64)).find_map(|c| hit_at(c).map(|i| (i, c)))
        })
    }

    fn first_hit(&self, ax: &Axis, cs: &[Point3]) -> Option<(usize, Point3)> {
        self.first_hit_with(cs, |c| self.hit(ax, c, 0.5 * STEP))
    }

    /// Whether a chain of centres (a link that cuts) clears every item
    /// along its chords; it counts no stop.
    pub(super) fn holds(&self, ax: &Axis, cs: &[Point3]) -> bool {
        self.first_hit(ax, cs).is_none()
    }

    fn link_with(&self, ax: &Axis, kind: &str, cs: &[Point3], hit_at: impl Fn(Point3) -> Option<usize>) -> Result<(), GenError> {
        let Some((i, at)) = self.first_hit_with(cs, hit_at) else { return Ok(()) };
        let label = self.items.get(i).map_or("", |it| it.label.as_str());
        Err(GenError::invalid_at(
            format!(
                "{kind}: a link between passes comes within the {:.3} mm clearance of 'Do not touch' {label} at \
                 axial station {:.3} mm - raise the retract (and clearance) radius so the links pass over \
                 it, or lower the clearance",
                self.clearance,
                (at - ax.origin).dot(ax.dir)
            ),
            at,
        ))
    }

    /// A link in the air (a retract, an index on the hop cylinder, a
    /// plunge) read along its chain of centres: refused by name where it
    /// comes too near an item, with the remedy - the cylinder the links
    /// ride must stand clear of the protected item.
    pub(super) fn link(&self, ax: &Axis, kind: &str, cs: &[Point3]) -> Result<(), GenError> {
        self.link_with(ax, kind, cs, |c| self.hit(ax, c, 0.5 * STEP))
    }

    /// [`Self::link`] read under one held tool-axis vector `pose` (#6762).
    pub(super) fn link_posed(&self, ax: &Axis, kind: &str, cs: &[Point3], pose: [f64; 3]) -> Result<(), GenError> {
        let up = unit_v(Point3::new(pose[0], pose[1], pose[2]));
        self.link_with(ax, kind, cs, |c| self.hit_up(c, up, 0.5 * STEP))
    }

    /// The notes that name each item a pass stopped at; `place` carries
    /// a stop's centre to the world.
    #[must_use]
    pub fn notes(&self, kind: &str, place: &dyn Fn(Point3) -> Point3) -> Vec<String> {
        let mut out: Vec<String> = self
            .items
            .iter()
            .filter(|it| it.stops.get() > 0)
            .map(|it| {
                let at = it.first.get().map(place).unwrap_or(Point3::ZERO);
                format!(
                    "{kind}: {} pass stretch(es) stop before 'Do not touch' {} (clearance {:.3} mm) and \
                     go on after it - the first stop is at ball centre ({:.3}, {:.3}, {:.3}); that \
                     stretch is left uncut",
                    it.stops.get(),
                    it.label,
                    self.clearance,
                    at.x,
                    at.y,
                    at.z
                )
            })
            .collect();
        let clear: Vec<&str> = self.items.iter().filter(|it| it.stops.get() == 0).map(|it| it.label.as_str()).collect();
        if !clear.is_empty() {
            out.push(format!(
                "{kind}: no pass comes within the {:.3} mm clearance of 'Do not touch' {}",
                self.clearance,
                clear.join(", ")
            ));
        }
        out
    }

    /// Whether any pass stopped at an item.
    #[must_use]
    pub fn stopped(&self) -> bool {
        self.items.iter().any(|it| it.stops.get() > 0)
    }
}
