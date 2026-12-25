//! #4888: the independent measure of a Circular toolpath (a round pocket or
//! bore). It reads the job (the circle, the stock, the tool, the rates) and
//! the EMITTED MOVES only: it calls no recipe, no planner and no function of
//! the kernel. Provenance: our own tests; the swept area of a flat cutter as
//! the plain geometry of a capsule (a segment grown by the tool radius) read
//! on rays from the centre of the bore; the contact angle as the part of the
//! front half of the cutter rim that stands in material, as in any milling
//! handbook.

#![allow(dead_code)] // the helper serves two test roots; each reads a part of it

use camcraft_cl::cl::{Move, MoveKind};
use std::f64::consts::{PI, TAU};

#[path = "circular_measure_replay.rs"]
mod replay;
#[path = "circular_measure_wall.rs"]
mod wall;

pub type P3 = [f64; 3];

/// Two heights nearer than this are one level (mm).
pub const SAME_Z: f64 = 1e-6;

/// One straight piece of a move (an arc is cut into chords of 0.5 um sag), and the move it comes from.
#[derive(Clone, Copy, Debug)]
pub struct Seg {
    pub a: P3,
    pub b: P3,
    pub rapid: bool,
    pub mv: usize,
}

/// One move with its true direction at both ends, so that a corner between two arcs is read exactly.
#[derive(Clone, Copy, Debug)]
pub struct Piece {
    pub a: P3,
    pub b: P3,
    pub rapid: bool,
    pub feed: f64,
    /// The centre, the radius, the signed sweep (positive is counter-clockwise).
    pub arc: Option<([f64; 2], f64, f64)>,
}

impl Piece {
    pub fn xy_len(&self) -> f64 {
        self.arc.map_or_else(|| (self.b[0] - self.a[0]).hypot(self.b[1] - self.a[1]), |(_, r, s)| r * s.abs())
    }
    pub fn flat(&self) -> bool {
        (self.b[2] - self.a[2]).abs() < 1e-9 && self.xy_len() > 1e-9
    }
    /// An arc of the circle of the tool centre on the wall.
    fn on_wall(&self, j: &Job) -> bool {
        self.arc.is_some_and(|(c, rad, _)| c[0].hypot(c[1]) < 1e-3 && (rad - j.rc()).abs() < 0.01)
    }
    fn at(&self, t: f64) -> P3 {
        let z = self.a[2] + t * (self.b[2] - self.a[2]);
        match self.arc {
            Some((c, r, s)) => {
                let a = (self.a[1] - c[1]).atan2(self.a[0] - c[0]) + s * t;
                [c[0] + r * a.cos(), c[1] + r * a.sin(), z]
            }
            None => [self.a[0] + t * (self.b[0] - self.a[0]), self.a[1] + t * (self.b[1] - self.a[1]), z],
        }
    }
    /// The angle (rad) of the motion at the start (`t` 0) or the end (`t` 1).
    fn heading(&self, t: f64) -> f64 {
        match self.arc {
            Some((c, _, s)) => (self.a[1] - c[1]).atan2(self.a[0] - c[0]) + s * t + 0.5 * PI * s.signum(),
            None => (self.b[1] - self.a[1]).atan2(self.b[0] - self.a[0]),
        }
    }
}

/// The moves as pieces with the centre of the bore at the origin.
pub fn pieces(moves: &[Move], c: [f64; 2]) -> Vec<Piece> {
    let p = |q: camcraft_cl::geometry::Point3| [q.x - c[0], q.y - c[1], q.z];
    moves
        .iter()
        .map(|m| {
            let arc = m.arc.map(|k| {
                let (_, sweep) = k.radius_sweep(m.from, m.to);
                let r = (m.from.x - k.center.x).hypot(m.from.y - k.center.y);
                ([k.center.x - c[0], k.center.y - c[1]], r, if k.ccw { sweep } else { -sweep })
            });
            Piece { a: p(m.from), b: p(m.to), rapid: m.kind == MoveKind::Rapid, feed: m.feed.unwrap_or(0.0), arc }
        })
        .collect()
}

pub fn chords(all: &[Piece]) -> Vec<Seg> {
    let mut out = Vec::new();
    for (mv, p) in all.iter().enumerate() {
        let n = p.arc.map_or(1.0, |(_, r, s)| (s.abs() / (2.0 * (1.0 - (0.0005 / r).min(0.5)).acos())).ceil().max(4.0)) as usize;
        for i in 0..n {
            out.push(Seg { a: p.at(i as f64 / n as f64), b: p.at((i + 1) as f64 / n as f64), rapid: p.rapid, mv });
        }
    }
    out
}

/// A part of the stock whose top is not the top of the block: a disc `[x, y, r]` or a box `[x0, y0, x1, y1]`.
#[derive(Clone, Copy, Debug)]
pub enum Patch {
    Disc([f64; 3], f64),
    Box([f64; 4], f64),
}

/// What the measure knows of the job. All places are true places; the circle is at `c`.
#[derive(Clone, Debug)]
pub struct Job {
    pub c: [f64; 2],
    pub bore: f64,
    pub leave: f64,
    pub r: f64,
    /// The block `[x0, y0, x1, y1]`, its top and its bottom, and the parts of it with another top.
    pub stock: [f64; 4],
    pub top: f64,
    pub bottom: f64,
    pub patches: Vec<Patch>,
    pub floor: f64,
    pub stepdown: f64,
    pub feed: f64,
    pub plunge_feed: f64,
    pub clearance: f64,
    pub climb: bool,
    /// A plunge into the stock is stated within this radius of the centre; none is stated at 0.
    pub plunge_r: f64,
    /// The steepest helix (degrees).
    pub helix_deg: f64,
    /// The most path (mm) of one level with more than 170 deg of contact, and the largest contact after the first turn.
    pub slot_mm: f64,
    pub contact: f64,
    /// The most stock that the circle on the wall may take.
    pub wall_stock: f64,
    pub jaws: Vec<[f64; 6]>,
    /// The tool from the tip up: `(lo, hi, radius)` of the flute first, then the shank and the holder.
    pub bands: Vec<(f64, f64, f64)>,
}

impl Job {
    /// The height of the stock at a place relative to the centre of the bore; none beside the block.
    pub fn height(&self, x: f64, y: f64) -> Option<f64> {
        let (x, y) = (x + self.c[0], y + self.c[1]);
        let [x0, y0, x1, y1] = self.stock;
        if x < x0 || x > x1 || y < y0 || y > y1 {
            return None;
        }
        let mut h = self.top;
        for p in &self.patches {
            match *p {
                Patch::Disc([cx, cy, r], z) if (x - cx).hypot(y - cy) <= r => h = z,
                Patch::Box([a, b, c, d], z) if x >= a && x <= c && y >= b && y <= d => h = z,
                _ => {}
            }
        }
        Some(h)
    }
    pub fn wall(&self) -> f64 {
        self.bore - self.leave
    }
    pub fn rc(&self) -> f64 {
        self.wall() - self.r
    }
}

#[derive(Clone, Debug, Default)]
pub struct Report {
    /// The levels in cut order, and true when each is under the one before it.
    pub levels: Vec<f64>,
    pub order_ok: bool,
    pub max_bite: f64,
    pub min_tip: f64,
    /// For the worst level: how far the cutter goes over the wall and how far it stays short of it (mm, 3,600 rays).
    pub wall_over: f64,
    pub wall_short: f64,
    /// The most stock on the wall before its circle (mm), and the rapids across under the clearance plane.
    pub wall_stock: f64,
    pub low_across: usize,
    /// The longest part of a ray that no cut of the level sweeps (mm, 720 rays), and the farthest reach of any move below the top.
    pub floor_gap: f64,
    pub gouge: f64,
    /// Vertical moves and corners of more than 0.5 deg with the cutter at the wall.
    pub wall_verticals: usize,
    pub wall_breaks: usize,
    /// For the worst level: the path (mm) with over 170 deg of contact, the largest contact after the first turn and in it.
    pub slot_mm: f64,
    pub contact_after: f64,
    pub contact_first: f64,
    pub steepest: f64,
    pub plunge_in_stock: usize,
    pub rapid_in_stock: usize,
    pub flute_short: usize,
    pub band_in_stock: usize,
    pub band_first: Option<(P3, usize)>,
    pub jaw: usize,
    pub air_levels: usize,
    pub feeds_bad: usize,
    pub broken_chain: usize,
    pub starts_clear: bool,
    pub ends_clear: bool,
    pub hand_bad: usize,
    /// The rapids straight up.
    pub lifts: usize,
    pub blocks: usize,
    /// Straight feeds in the plane of a level.
    pub lines: usize,
    /// The feed path at depth, the fed descent and the rapids (mm), and the feed time (s).
    pub depth_mm: f64,
    pub down_mm: f64,
    pub rapid_mm: f64,
    pub time_s: f64,
}

pub fn seg_dist(q: [f64; 2], a: P3, b: P3) -> f64 {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let l2 = dx * dx + dy * dy;
    let t = if l2 > 0.0 { (((q[0] - a[0]) * dx + (q[1] - a[1]) * dy) / l2).clamp(0.0, 1.0) } else { 0.0 };
    (q[0] - a[0] - t * dx).hypot(q[1] - a[1] - t * dy)
}

pub fn measure(moves: &[Move], j: &Job) -> Report {
    let all = pieces(moves, j.c);
    let segs = chords(&all);
    let mut r = Report { blocks: all.len(), order_ok: true, min_tip: f64::INFINITY, wall_over: f64::MIN, wall_short: f64::MIN, ..Report::default() };
    for p in all.iter().filter(|p| !p.rapid && p.flat()) {
        if r.levels.last().is_none_or(|z| (z - p.a[2]).abs() > SAME_Z) {
            r.order_ok &= r.levels.last().is_none_or(|z| p.a[2] < *z);
            r.levels.push(p.a[2]);
        }
    }
    let near_wall = |q: P3| q[0].hypot(q[1]) >= j.rc() - (0.05f64).min(0.25 * j.rc());
    for (i, p) in all.iter().enumerate() {
        r.min_tip = r.min_tip.min(p.a[2]).min(p.b[2]);
        let (xy, dz) = (p.xy_len(), p.b[2] - p.a[2]);
        r.broken_chain += usize::from(i > 0 && (0..3).any(|k| (all[i - 1].b[k] - p.a[k]).abs() > 1e-6));
        let below = p.a[2].min(p.b[2]) < j.top - 1e-6;
        if below {
            let n = (xy / 0.05).ceil().max(1.0) as usize;
            let far = (0..=n).map(|k| p.at(k as f64 / n as f64)).map(|q| q[0].hypot(q[1])).fold(0.0, f64::max);
            r.gouge = r.gouge.max(far + j.r - j.wall());
        }
        r.wall_verticals += usize::from(xy < 1e-9 && dz.abs() > 1e-9 && below && near_wall(p.a));
        if let Some(n) = all.get(i + 1).filter(|n| !p.rapid && !n.rapid && p.flat() && n.xy_len() > 1e-9 && near_wall(p.b)) {
            let turn = (n.heading(0.0) - p.heading(1.0) + PI).rem_euclid(TAU) - PI;
            r.wall_breaks += usize::from(turn.abs().to_degrees() > 0.5);
        }
        if p.rapid {
            r.rapid_mm += xy.hypot(dz);
            r.lifts += usize::from(xy < 1e-9 && dz > 1e-9);
            r.low_across += usize::from(xy > 1e-9 && p.a[2].min(p.b[2]) < j.clearance - 1e-6);
            continue;
        }
        let want = if dz < -1e-9 { j.plunge_feed } else { j.feed };
        r.feeds_bad += usize::from((p.feed - want).abs() > 1e-6);
        r.time_s += if p.feed > 0.0 { xy.hypot(dz) / p.feed * 60.0 } else { 0.0 };
        if p.flat() {
            r.depth_mm += xy;
            r.lines += usize::from(p.arc.is_none());
            r.hand_bad += usize::from(p.arc.is_some_and(|(_, _, s)| (s > 0.0) != j.climb));
        } else if dz > 0.0 {
            // The way off a level: it cuts nothing new.
            r.depth_mm += xy.hypot(dz);
        } else {
            r.down_mm += xy.hypot(dz);
            if xy > 1e-9 {
                r.steepest = r.steepest.max(dz.abs().atan2(xy).to_degrees());
            }
        }
    }
    r.starts_clear = all.first().is_some_and(|p| (p.a[2] - j.clearance).abs() < 1e-6);
    r.ends_clear = all.last().is_some_and(|p| p.rapid && p.xy_len() < 1e-9 && p.b[2] > p.a[2] && (p.b[2] - j.clearance).abs() < 1e-6);
    for (i, &z) in r.levels.clone().iter().enumerate() {
        let at: Vec<&Piece> = all.iter().filter(|p| !p.rapid && p.flat() && (p.a[2] - z).abs() < SAME_Z).collect();
        let (over, short) = wall::wall_error(&at, j);
        let down: Vec<&Piece> = all.iter().filter(|p| !p.rapid && (p.b[2] - z).abs() < SAME_Z).collect();
        r.wall_stock = r.wall_stock.max(wall::wall_stock(&down, j).unwrap_or(f64::INFINITY));
        (r.wall_over, r.wall_short) = (r.wall_over.max(over), r.wall_short.max(short));
        // The end of a plunge is a disc of the floor too.
        let floor: Vec<Seg> = segs.iter().filter(|s| !s.rapid && (s.b[2] - z).abs() < SAME_Z).map(|s| if (s.a[2] - z).abs() < SAME_Z { *s } else { Seg { a: s.b, ..*s } }).collect();
        r.floor_gap = r.floor_gap.max(wall::floor_gap(&floor, j));
        // The contact is read on each level of a short ladder, else on the first and the last.
        if r.levels.len() <= 6 || i == 0 || i + 1 == r.levels.len() {
            replay::contact(&all, &segs, z, j, &mut r);
        }
    }
    replay::replay(&all, &segs, j, &mut r);
    r
}

impl Report {
    /// The name of each reading that is not as it must be: none for a good path.
    pub fn problems(&self, j: &Job) -> Vec<&'static str> {
        let bad = [
            ("no cut", self.levels.is_empty()),
            ("floor level", self.levels.last().is_some_and(|z| (z - j.floor).abs() > 1e-6)),
            ("below floor", self.min_tip < j.floor - 1e-6 || self.min_tip < j.bottom - 1e-6),
            ("order", !self.order_ok),
            ("bite", self.max_bite > j.stepdown + 1e-6),
            ("wall", self.wall_over > 0.002 || self.wall_short > 0.002),
            ("gouge", self.gouge > 0.002),
            ("floor left", self.floor_gap > 0.002),
            ("wall mark", self.wall_verticals > 0),
            ("wall corner", self.wall_breaks > 0),
            ("slot", self.slot_mm > j.slot_mm),
            ("contact", self.contact_after > j.contact),
            ("steep", self.steepest > j.helix_deg + 0.02),
            ("plunge", self.plunge_in_stock > 0),
            ("rapid", self.rapid_in_stock > 0),
            ("flute", self.flute_short > 0),
            ("band", self.band_in_stock > 0),
            ("jaw", self.jaw > 0),
            ("air level", self.air_levels > 0),
            ("feeds", self.feeds_bad > 0),
            ("chain", self.broken_chain > 0),
            ("start", !self.starts_clear),
            ("end", !self.ends_clear),
            ("low rapid", self.low_across > 0),
            ("wall stock", self.wall_stock > j.wall_stock + 0.002),
            ("hand", self.hand_bad > 0),
            ("lines", self.lines > 0),
        ];
        bad.into_iter().filter(|(_, b)| *b).map(|(n, _)| n).collect()
    }
    /// One line of numbers, for the log of a run.
    pub fn line(&self) -> String {
        format!(
            "levels {:?} bite {:.3} | wall +{:.4}/-{:.4} floor gap {:.4} gouge {:.4} stock before {:.3} | marks {} corners {} | slot {:.1} mm contact {:.1} then {:.1} | steep {:.2} plunge {} rapid {} flute {} band {} {:?} jaw {} air {} | feeds {} chain {} end {} hand {} | lifts {} blocks {} lines {} depth {:.1} down {:.1} rapid {:.0} mm, {:.1} s",
            self.levels, self.max_bite, self.wall_over, self.wall_short, self.floor_gap, self.gouge, self.wall_stock, self.wall_verticals, self.wall_breaks, self.slot_mm, self.contact_first,
            self.contact_after, self.steepest, self.plunge_in_stock, self.rapid_in_stock, self.flute_short, self.band_in_stock, self.band_first, self.jaw, self.air_levels, self.feeds_bad,
            self.broken_chain, self.ends_clear, self.hand_bad, self.lifts, self.blocks, self.lines, self.depth_mm, self.down_mm, self.rapid_mm, self.time_s
        )
    }
}
