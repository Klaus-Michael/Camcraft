//! #4885: the independent measure of a Face toolpath. It reads the stock
//! rectangle, the resolved planes and the tool, and the EMITTED MOVES only:
//! it calls no recipe, no planner and no coverage function of the kernel.
//! Provenance: our own tests; the swept area of a flat cutter as the
//! plain geometry of a capsule (a segment grown by the tool radius); the
//! engagement angle of a radial width as in any milling handbook,
//! `acos(1 - 2 s / D)`.

#![allow(dead_code)] // the helper serves two test roots; each reads a part of it

use camcraft_cl::cl::{Move, MoveKind};

type P3 = [f64; 3];
#[path = "face_measure_replay.rs"]
mod replay;

/// One straight piece of a move (an arc is cut into chords of 5 um sag).
#[derive(Clone, Copy, Debug)]
pub struct Seg {
    pub a: P3,
    pub b: P3,
    pub rapid: bool,
    pub feed: f64,
}

impl Seg {
    fn xy_len(&self) -> f64 {
        (self.b[0] - self.a[0]).hypot(self.b[1] - self.a[1])
    }
    fn horizontal(&self) -> bool {
        (self.b[2] - self.a[2]).abs() < 1e-9 && self.xy_len() > 1e-9
    }
}

pub fn segs(moves: &[Move]) -> Vec<Seg> {
    let one = |m: &Move| -> Vec<Seg> {
        m.segments3(0.005).into_iter().map(|(a, b)| Seg { a: [a.x, a.y, a.z], b: [b.x, b.y, b.z], rapid: m.kind == MoveKind::Rapid, feed: m.feed.unwrap_or(0.0) }).collect()
    };
    moves.iter().flat_map(one).collect()
}

/// What the measure knows of the job: the stock rectangle `[x0, y0, x1, y1]`,
/// its top, the resolved final plane, the flat radius at the tip and the
/// full swept radius, the largest step, and the steel (jaw boxes
/// `[x0, y0, z0, x1, y1, z1]`, the bands of the assembly).
#[derive(Clone, Debug, Default)]
pub struct Job {
    pub stock: [f64; 4],
    pub top: f64,
    pub floor: f64,
    pub flat_r: f64,
    pub cut_r: f64,
    pub step: Option<f64>,
    /// The stepover: no row takes a fresh strip above it (plus 0.1 %).
    pub stepover: Option<f64>,
    pub jaws: Vec<[f64; 6]>,
    /// The tool assembly from the tip up: `(lo, hi, radius)` of the flute first, then the shank and the holder.
    pub bands: Vec<(f64, f64, f64)>,
    /// The stock bottom, the rates (mm/min) of the rows and of the plunges, and the clearance plane, when the job states them.
    pub bottom: Option<f64>,
    pub feed: Option<f64>,
    pub plunge_feed: Option<f64>,
    pub clearance: Option<f64>,
}

/// The bands of a tool from its facts: the flute of `cut_r` (full swept radius), then the shank and the holder above it.
pub fn assembly(cut_r: f64, flute: f64, shank_r: f64, shank_len: f64, holder_r: f64, holder_len: f64) -> Vec<(f64, f64, f64)> {
    vec![(0.0, flute, cut_r), (flute, flute + shank_len, shank_r), (flute + shank_len, flute + shank_len + holder_len, holder_r)]
}

#[derive(Clone, Debug, Default)]
pub struct Report {
    /// The distinct heights of the horizontal feeds, highest first.
    pub levels: Vec<f64>,
    /// The deepest bite from the stock top or the level above, and the lowest tip.
    pub max_bite: f64,
    pub min_tip: f64,
    /// For each level: the stock area (mm2) that the flat did not sweep, and the widest gap (mm) on one column.
    pub left_area: Vec<f64>,
    pub worst_gap: f64,
    /// The fresh width (mm) that each row of the last level takes at the tip, in cut order.
    pub strips: Vec<f64>,
    /// The rapids whose cutter meets standing stock (count, first place), the jaw strikes by the cutter and by the holder.
    pub rapid_in_stock: usize,
    pub rapid_at: Option<P3>,
    pub jaw_cutter: usize,
    pub jaw_holder: usize,
    /// The first sample where the cutter meets a jaw: tip place, jaw index, overlap in Z (mm) and the XY gap to the box (mm, negative = inside).
    /// The levels in the order cut, in strictly falling order or not; the strips of each level.
    pub order_ok: bool,
    pub level_strips: Vec<Vec<f64>>,
    /// A plunge whose assembly meets standing stock, a shank or holder in standing stock on a feed, a flute shorter than the bite.
    pub plunge_in_stock: usize,
    pub band_in_stock: usize,
    pub flute_short: usize,
    pub feed_bad: usize,
    pub broken_chain: usize,
    pub ends_clear: bool,
    pub jaw_first: Option<(P3, usize, f64, f64)>,
    /// The vertical rapid retracts, the rapid distance, the feed distance while the disc touches the stock,
    /// the feed in the air, the vertical feed, and the feed time (s).
    pub retracts: usize,
    pub rapid_mm: f64,
    pub feed_reach_mm: f64,
    pub feed_air_mm: f64,
    pub feed_down_mm: f64,
    pub time_s: f64,
}

/// The engagement angle (degrees) of a radial width `s` of a cutter of diameter `d`.
pub fn engagement_deg(s: f64, d: f64) -> f64 {
    if s >= d { 180.0 } else { (1.0 - 2.0 * s / d).clamp(-1.0, 1.0).acos().to_degrees() }
}

/// The interval of the vertical line at `x` inside the capsule of `s` of radius `f`.
fn capsule_at(s: &Seg, f: f64, x: f64) -> Option<(f64, f64)> {
    let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
    let mut take = |y: f64| {
        lo = lo.min(y);
        hi = hi.max(y);
    };
    for p in [s.a, s.b] {
        let dx = (x - p[0]).abs();
        if dx <= f {
            let h = (f * f - dx * dx).sqrt();
            take(p[1] - h);
            take(p[1] + h);
        }
    }
    let (dx, dy, l) = (s.b[0] - s.a[0], s.b[1] - s.a[1], s.xy_len());
    if l > 1e-12 {
        let n = (-dy / l * f, dx / l * f);
        let c = [(s.a[0] + n.0, s.a[1] + n.1), (s.b[0] + n.0, s.b[1] + n.1), (s.b[0] - n.0, s.b[1] - n.1), (s.a[0] - n.0, s.a[1] - n.1)];
        for i in 0..4 {
            let (p, q) = (c[i], c[(i + 1) % 4]);
            if (p.0 - x) * (q.0 - x) <= 0.0 {
                if (q.0 - p.0).abs() < 1e-12 {
                    take(p.1);
                    take(q.1);
                } else {
                    take(p.1 + (x - p.0) * (q.1 - p.1) / (q.0 - p.0));
                }
            }
        }
    }
    (lo <= hi).then_some((lo, hi))
}

/// The length (mm) of `[y0, y1]` on the line at `x` that no capsule covers.
fn gap_at(level: &[&Seg], f: f64, x: f64, y0: f64, y1: f64) -> f64 {
    let mut iv: Vec<(f64, f64)> = level.iter().filter_map(|s| capsule_at(s, f, x)).map(|(a, b)| (a.max(y0), b.min(y1))).filter(|(a, b)| b > a).collect();
    iv.sort_by(|a, b| a.0.total_cmp(&b.0));
    let (mut cov, mut end) = (0.0, f64::NEG_INFINITY);
    for (a, b) in iv {
        let start = a.max(end);
        if b > start {
            cov += b - start;
        }
        end = end.max(b);
    }
    (y1 - y0) - cov
}

/// The heights of the horizontal feeds in the order they are first cut.
fn levels_of(all: &[Seg]) -> Vec<f64> {
    let mut zs: Vec<f64> = Vec::new();
    for s in all.iter().filter(|s| !s.rapid && s.horizontal()) {
        if !zs.iter().any(|z| (z - s.a[2]).abs() < 1e-6) {
            zs.push(s.a[2]);
        }
    }
    zs
}

/// The rows (y, xmin, xmax) of the horizontal feeds at `z`, in cut order, collinear pieces joined.
fn rows_at(all: &[Seg], z: f64) -> Vec<(f64, f64, f64)> {
    let mut rows: Vec<(f64, f64, f64)> = Vec::new();
    let mut open: Option<(f64, f64, f64, f64)> = None; // y, lo, hi, end x
    for s in all.iter().filter(|s| !s.rapid && s.horizontal() && (s.a[2] - z).abs() < 1e-6) {
        let flat = (s.b[1] - s.a[1]).abs() < 1e-6;
        match open {
            Some((y, lo, hi, end)) if flat && (s.a[1] - y).abs() < 1e-6 && (s.a[0] - end).abs() < 1e-6 => {
                open = Some((y, lo.min(s.b[0]), hi.max(s.b[0]), s.b[0]));
            }
            _ => {
                if let Some((y, lo, hi, _)) = open.take() {
                    rows.push((y, lo, hi));
                }
                if flat {
                    open = Some((s.a[1], s.a[0].min(s.b[0]), s.a[0].max(s.b[0]), s.b[0]));
                }
            }
        }
    }
    if let Some((y, lo, hi, _)) = open {
        rows.push((y, lo, hi));
    }
    rows
}

fn rect_dist(j: &Job, x: f64, y: f64) -> f64 {
    let [x0, y0, x1, y1] = j.stock;
    (x0 - x).max(x - x1).max(0.0).hypot((y0 - y).max(y - y1).max(0.0))
}

/// The strips of the rows of one level: the width of stock that each row sweeps first.
fn strips(rows: &[(f64, f64, f64)], j: &Job) -> Vec<f64> {
    let (y0, y1) = (j.stock[1], j.stock[3]);
    let mut swept: Vec<(f64, f64)> = Vec::new(); // disjoint, sorted
    let mut out = Vec::new();
    for &(y, _, _) in rows {
        let (a, b) = ((y - j.flat_r).max(y0), (y + j.flat_r).min(y1));
        let old: f64 = swept.iter().map(|&(c, d)| (b.min(d) - a.max(c)).max(0.0)).sum();
        out.push(((b - a).max(0.0) - old).max(0.0));
        let (mut lo, mut hi) = (a, b);
        swept.retain(|&(c, d)| {
            let touches = c <= hi && d >= lo;
            if touches {
                lo = lo.min(c);
                hi = hi.max(d);
            }
            !touches
        });
        swept.push((lo, hi));
        swept.sort_by(|p, q| p.0.total_cmp(&q.0));
    }
    out
}

pub fn measure(moves: &[Move], j: &Job) -> Report {
    let all = segs(moves);
    let mut r = Report { levels: levels_of(&all), min_tip: all.iter().flat_map(|s| [s.a[2], s.b[2]]).fold(f64::INFINITY, f64::min), ..Report::default() };
    let mut above = j.top;
    r.order_ok = true;
    for (i, &z) in r.levels.iter().enumerate() {
        r.order_ok &= if i == 0 { z <= above + 1e-9 } else { z < above - 1e-9 };
        r.max_bite = r.max_bite.max((above - z).abs());
        above = z;
    }
    let [x0, y0, x1, y1] = j.stock;
    let n = (((x1 - x0) / 0.05).ceil() as usize).max(1);
    for &z in &r.levels {
        let at: Vec<&Seg> = all.iter().filter(|s| !s.rapid && s.horizontal() && (s.a[2] - z).abs() < 1e-6).collect();
        let w = (x1 - x0) / n as f64;
        let cols = (0..n).map(|i| x0 + (i as f64 + 0.5) * w).chain([x0 + 1e-6, x1 - 1e-6]);
        let (mut area, mut worst) = (0.0, 0.0f64);
        for (i, x) in cols.enumerate() {
            let g = gap_at(&at, j.flat_r, x, y0, y1);
            area += if i < n { g * w } else { 0.0 };
            worst = worst.max(g);
        }
        r.left_area.push(area);
        r.worst_gap = r.worst_gap.max(worst);
    }
    for &z in &r.levels {
        r.level_strips.push(strips(&rows_at(&all, z), j));
    }
    r.strips = r.level_strips.last().cloned().unwrap_or_default();
    for (i, s) in all.iter().enumerate() {
        if i > 0 && (0..3).any(|k| (all[i - 1].b[k] - s.a[k]).abs() > 1e-6) {
            r.broken_chain += 1;
        }
        if !s.rapid && s.feed > 0.0 {
            let want = if s.xy_len() < 1e-9 && s.b[2] < s.a[2] { j.plunge_feed } else { j.feed };
            r.feed_bad += usize::from(want.is_some_and(|w| (w - s.feed).abs() > 1e-6));
        } else if !s.rapid {
            r.feed_bad += 1;
        }
    }
    r.ends_clear = all.last().is_some_and(|s| s.rapid && s.xy_len() < 1e-9 && s.b[2] > s.a[2]) && j.clearance.is_none_or(|c| all.last().is_some_and(|s| (s.b[2] - c).abs() < 1e-6));
    replay::replay(&all, j, &mut r);
    replay::jaws(&all, j, &mut r);
    for s in &all {
        let (xy, dz) = (s.xy_len(), s.b[2] - s.a[2]);
        if s.rapid {
            r.rapid_mm += xy.hypot(dz);
            r.retracts += usize::from(xy < 1e-9 && dz > 1e-9);
        } else {
            let steps = (xy / 0.1).ceil().max(1.0) as usize;
            for i in 0..steps {
                let t = (i as f64 + 0.5) / steps as f64;
                let reach = rect_dist(j, s.a[0] + t * (s.b[0] - s.a[0]), s.a[1] + t * (s.b[1] - s.a[1])) < j.cut_r;
                *(if reach { &mut r.feed_reach_mm } else { &mut r.feed_air_mm }) += xy / steps as f64;
            }
            r.feed_down_mm += if xy < 1e-9 { dz.abs() } else { 0.0 };
            r.time_s += if s.feed > 0.0 { xy.hypot(dz) / s.feed * 60.0 } else { 0.0 };
        }
    }
    r
}

impl Report {
    /// The area (mm2) of stock left at the lowest level.
    pub fn left_at_floor(&self) -> f64 {
        self.left_area.last().copied().unwrap_or(f64::INFINITY)
    }
    /// The first, middle and last strip (mm).
    pub fn first_mid_last(&self) -> (f64, f64, f64) {
        let s = &self.strips;
        (s.first().copied().unwrap_or(0.0), s.get(s.len() / 2).copied().unwrap_or(0.0), s.last().copied().unwrap_or(0.0))
    }
    /// Nothing may stay above the face (every level swept), nothing may be cut below it, and no rapid or jaw strike.
    pub fn ok(&self, j: &Job) -> bool {
        self.levels.last().is_some_and(|z| (z - j.floor).abs() < 1e-6)
            && self.left_area.iter().all(|a| *a < 0.01)
            && self.worst_gap < 0.01
            && self.min_tip >= j.floor - 1e-6
            && j.bottom.is_none_or(|b| self.min_tip >= b - 1e-6)
            && self.order_ok
            && self.plunge_in_stock == 0
            && self.band_in_stock == 0
            && self.flute_short == 0
            && self.feed_bad == 0
            && self.broken_chain == 0
            && self.ends_clear
            && self.rapid_in_stock == 0
            && self.jaw_cutter == 0
            && self.jaw_holder == 0
            && j.step.is_none_or(|s| self.max_bite <= s * 1.02 + 1e-6)
            && j.stepover.is_none_or(|s| self.level_strips.iter().flatten().all(|w| *w <= s * 1.001 + 1e-6))
    }
    /// One line of numbers, for the log of a run.
    pub fn line(&self, j: &Job) -> String {
        let (a, m, b) = self.first_mid_last();
        let d = 2.0 * j.flat_r; // the engagement is read on the flat, as the strips are
        format!(
            "levels {} bite {:.3} tip {:.3} left {:.4} gap {:.4} | strips {a:.3}/{m:.3}/{b:.3} of {} (eng {:.1}/{:.1}/{:.1}) | rapid-in-stock {} plunge-in-stock {} bands-in-stock {} flute-short {} order {} chain {} feeds {} end {} jaw {}/{} | retracts {} rapid {:.0} feed reach {:.0} air {:.0} down {:.1} time {:.2}s",
            self.levels.len(), self.max_bite, self.min_tip, self.left_at_floor(), self.worst_gap, self.strips.len(),
            engagement_deg(a, d), engagement_deg(m, d), engagement_deg(b, d),
            self.rapid_in_stock, self.plunge_in_stock, self.band_in_stock, self.flute_short, self.order_ok, self.broken_chain, self.feed_bad, self.ends_clear, self.jaw_cutter, self.jaw_holder, self.retracts, self.rapid_mm, self.feed_reach_mm, self.feed_air_mm, self.feed_down_mm, self.time_s
        )
    }
}
