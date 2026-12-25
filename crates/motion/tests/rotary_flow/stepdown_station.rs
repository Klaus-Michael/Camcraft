//! #7574: Rotary Flow's stepdown reads the setup's stock station by
//! station, with the whole swept tool, and under a lead or a lag skips
//! the moves a level above cut, move for move. On the stepdown suite's
//! oval tube (`stepdown`), the pins:
//! - with no lead and no lag a round blank plans byte for byte as the
//!   enclosing cylinder read (#7470) - the station read off and on, the
//!   same run;
//! - a stepped blank, and a bar an earlier rough left a slot in, skip
//!   more air than the cylinder read, and every move a level drops
//!   keeps the whole tool - ball, flute, shank and holder, sampled along
//!   the move's own motion in the level planned without the skip -
//!   clear of the stock by an exact read of the mesh (the sim's
//!   segment-to-triangle distance, and a ray-parity inside test), or is
//!   a move a level above cut;
//! - under a lead and under a lag, the round blank's deeper levels skip
//!   the level above's own moves, each the exact motion (tips and poses,
//!   bit for bit) of a move a level above emitted;
//! - under a lead and a lag over the step and the slot, the station
//!   point would call moves air whose leaned tool meets the stock, and
//!   the ladder drops none of them.
//!
//! Gate map (#7574): covers camcraft_motion::multiaxis (rotary_ladder,
//! rotary_ladder_field, rotary_ladder_trace, rotary_ladder_run,
//! rotary_flow_ladder) on this crate's own fixtures.
//!
//! Provenance: our own fixtures and the sim's exact distance law;
//! nothing from vendor binaries.

use std::collections::{HashMap, HashSet};

use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::geometry::{Point3, Triangle};
use camcraft_motion::multiaxis::{rotary_flow_held_level, rotary_flow_ladder_by, rotary_flow_levels_by, AirRead, AxisControl, Levels};

use crate::fixture::*;
use crate::stepdown::{blank, ladder, oval_pair, oval_tube, tool, BALL_R, LEAVE};

/// A closed solid of revolution about Z, `n` sides, through the profile
/// `(v, r)` (a repeated `v` is a step), capped at both ends.
pub(crate) fn revolved(n: usize, profile: &[(f64, f64)]) -> Vec<Triangle> {
    let rings: Vec<Vec<Point3>> = profile.iter().map(|&(v, r)| (0..n).map(|k| gp(r, TAU * k as f64 / n as f64, v)).collect()).collect();
    let mut f = Vec::new();
    for w in rings.windows(2) {
        for k in 0..n {
            let j = (k + 1) % n;
            f.push(Triangle::new(w[0][k], w[0][j], w[1][j]));
            f.push(Triangle::new(w[0][k], w[1][j], w[1][k]));
        }
    }
    let (first, last) = (&rings[0], &rings[rings.len() - 1]);
    let (c0, c1) = (p3(0.0, 0.0, profile[0].0), p3(0.0, 0.0, profile[profile.len() - 1].0));
    for k in 0..n {
        let j = (k + 1) % n;
        f.push(Triangle::new(c0, first[j], first[k]));
        f.push(Triangle::new(c1, last[k], last[j]));
    }
    f
}

pub(crate) fn round() -> Vec<Triangle> {
    revolved(96, &[(-7.0, 10.5), (7.0, 10.5)])
}

/// 10.5 over `v < -1.5`, 9 over `v >= -1.5` (the band spans -2..2).
fn stepped() -> Vec<Triangle> {
    revolved(96, &[(-7.0, 10.5), (-1.5, 10.5), (-1.5, 9.0), (7.0, 9.0)])
}

/// The round blank with the sector 60..120 deg (over the oval's minor
/// axis) roughed down to radius 8 by an earlier operation.
fn slotted() -> Vec<Triangle> {
    let poly: Vec<(f64, f64)> = (0..96)
        .map(|k| {
            let d = 3.75 * k as f64;
            (if (60.0..=120.0).contains(&d) { 8.0 } else { 10.5 }, d.to_radians())
        })
        .collect();
    let (lo, hi): (Vec<Point3>, Vec<Point3>) = poly.iter().map(|&(r, th)| (gp(r, th, -7.0), gp(r, th, 7.0))).unzip();
    let (c0, c1) = (p3(0.0, 0.0, -7.0), p3(0.0, 0.0, 7.0));
    let mut f = Vec::new();
    for i in 0..poly.len() {
        let j = (i + 1) % poly.len();
        f.push(Triangle::new(lo[i], lo[j], hi[j]));
        f.push(Triangle::new(lo[i], hi[j], hi[i]));
        f.push(Triangle::new(c0, lo[j], lo[i]));
        f.push(Triangle::new(c1, hi[i], hi[j]));
    }
    f
}

pub(crate) fn add(a: Point3, b: Point3, k: f64) -> Point3 {
    p3(a.x + b.x * k, a.y + b.y * k, a.z + b.z * k)
}

/// A shaped stock, and its radius at a point as the fixture defines it.
type Shaped = (&'static str, Vec<Triangle>, fn(Point3) -> f64);

/// The stepped bar and the slotted bar.
fn shaped() -> [Shaped; 2] {
    fn step_r(p: Point3) -> f64 {
        if p.z < -1.5 { 10.5 } else { 9.0 }
    }
    fn slot_r(p: Point3) -> f64 {
        if (60.0..=120.0).contains(&p.y.atan2(p.x).to_degrees().rem_euclid(360.0)) { 8.0 } else { 10.5 }
    }
    [("stepped", stepped(), step_r), ("slotted", slotted(), slot_r)]
}

fn lean(lead: f64, lag: f64) -> AxisControl {
    AxisControl { lead_deg: lead, lag_deg: lag, max_tilt_deg: Some(60.0) }
}

/// Whether `p` lies inside the closed mesh (ray parity, a skew ray).
fn inside(p: Point3, mesh: &[Triangle]) -> bool {
    let d = p3(0.577_31, 0.577_43, 0.577_29);
    let mut n = 0;
    for t in mesh {
        let (e1, e2) = (t.b - t.a, t.c - t.a);
        let h = p3(d.y * e2.z - d.z * e2.y, d.z * e2.x - d.x * e2.z, d.x * e2.y - d.y * e2.x);
        let a = e1.dot(h);
        if a.abs() < 1e-14 {
            continue;
        }
        let s = p - t.a;
        let u = s.dot(h) / a;
        let q = p3(s.y * e1.z - s.z * e1.y, s.z * e1.x - s.x * e1.z, s.x * e1.y - s.y * e1.x);
        let v = d.dot(q) / a;
        if (0.0..=1.0).contains(&u) && v >= 0.0 && u + v <= 1.0 && e2.dot(q) / a > 0.0 {
            n += 1;
        }
    }
    n % 2 == 1
}

/// Whether the whole tool, sampled along the motion `from -> to` under
/// the poses `p0 -> p1` (the controller's blend), meets the stock: a
/// part's axis within its radius of the mesh (exact distance, over the
/// triangles whose boxes come that near), or inside it.
fn tool_meets(from: Point3, p0: [f64; 3], to: Point3, p1: [f64; 3], stock: &[Triangle]) -> bool {
    let t = tool();
    let parts = [(t.flute_len - BALL_R, BALL_R), (t.shank_len, 0.5 * t.shank_d), (t.holder_len, 0.5 * t.holder_d)];
    (0..=8).any(|k| {
        let s = k as f64 / 8.0;
        let l = [0, 1, 2].map(|i| p0[i] + (p1[i] - p0[i]) * s);
        let n = (l[0] * l[0] + l[1] * l[1] + l[2] * l[2]).sqrt();
        let pose = p3(l[0] / n, l[1] / n, l[2] / n);
        let tip = add(from, to - from, s);
        let mut at = add(tip, pose, BALL_R);
        parts.iter().any(|&(len, rad)| {
            let end = add(at, pose, len);
            let (lo, hi) = (p3(at.x.min(end.x) - rad, at.y.min(end.y) - rad, at.z.min(end.z) - rad), p3(at.x.max(end.x) + rad, at.y.max(end.y) + rad, at.z.max(end.z) + rad));
            let near: Vec<Triangle> = stock
                .iter()
                .filter(|f| {
                    let (a, b, c) = (f.a, f.b, f.c);
                    a.x.max(b.x).max(c.x) >= lo.x && a.x.min(b.x).min(c.x) <= hi.x
                        && a.y.max(b.y).max(c.y) >= lo.y && a.y.min(b.y).min(c.y) <= hi.y
                        && a.z.max(b.z).max(c.z) >= lo.z && a.z.min(b.z).min(c.z) <= hi.z
                })
                .copied()
                .collect();
            let hit = (!near.is_empty() && seg_dist(at, end, &near) <= rad) || inside(at, stock);
            at = end;
            hit
        })
    })
}

/// The ball centres of one move, keyed to the nanometre.
pub(crate) type Chord = [i64; 6];

fn chord(a: Point3, b: Point3) -> Chord {
    let q = |x: f64| (x * 1e6).round() as i64;
    [q(a.x), q(a.y), q(a.z), q(b.x), q(b.y), q(b.z)]
}

/// Each feed move: its motion (from tip, start pose, to tip, end pose)
/// and its ball centres.
pub(crate) struct Feed {
    pub(crate) from: Point3,
    pub(crate) p0: [f64; 3],
    pub(crate) to: Point3,
    pub(crate) p1: [f64; 3],
    pub(crate) chord: Chord,
}

pub(crate) fn feeds(path: &Toolpath) -> Vec<Feed> {
    let mut out = Vec::new();
    let mut held: Option<[f64; 3]> = None;
    for m in &path.moves {
        let p1 = m.axis.or(held).expect("a posed move");
        if let (MoveKind::Feed, Some(p0)) = (m.kind, held) {
            let c = |tip: Point3, p: [f64; 3]| add(tip, p3(p[0], p[1], p[2]), BALL_R);
            out.push(Feed { from: m.from, p0, to: m.to, p1, chord: chord(c(m.from, p0), c(m.to, p1)) });
        }
        held = Some(p1);
    }
    out
}

fn bits(f: &Feed) -> [u64; 12] {
    let b = |p: Point3| [p.x.to_bits(), p.y.to_bits(), p.z.to_bits()];
    let (a, c) = (b(f.from), b(f.to));
    let (u, v) = (f.p0.map(f64::to_bits), f.p1.map(f64::to_bits));
    [a[0], a[1], a[2], u[0], u[1], u[2], c[0], c[1], c[2], v[0], v[1], v[2]]
}

/// The air moves each level of `lv` skipped, by its note.
pub(crate) fn skipped(lv: &Levels) -> Vec<usize> {
    lv.notes
        .iter()
        .filter_map(|n| n.split(" skipped ").nth(1)?.split(' ').next()?.parse().ok())
        .collect()
}

/// What the dropped moves of a ladder showed.
#[derive(Default, Debug)]
struct Dropped {
    /// Dropped moves whose whole tool clears the stock, exactly read.
    clear: usize,
    /// Dropped moves that meet the stock: each one a level above cut,
    /// centre for centre ...
    retraced: usize,
    /// ... and of those, the ones a level above emitted with the very
    /// motion the level planned whole gives them.
    exact: usize,
    /// Moves the station point calls air whose tool meets the stock.
    station_wrong: usize,
}

/// Every move the ladder `lv` dropped, read against the level planned
/// whole: clear of `stock` by the whole tool, or a move a level above
/// cut (no lean: centre for centre; `exact`: motion for motion).
fn read_drops(tag: &str, lv: &Levels, stock: &[Triangle], (c, shift): (&AxisControl, f64), radius_at: &dyn Fn(Point3) -> f64) -> Dropped {
    let (facets, t) = (oval_tube(), tool());
    let mut q = params(&t, Some(1.0));
    q.lateral_shift = shift;
    let mut out = Dropped::default();
    let mut chords: HashSet<Chord> = HashSet::new();
    let mut motions: HashMap<Chord, Vec<[u64; 12]>> = HashMap::new();
    for (floor, kept) in &lv.cut {
        let whole = rotary_flow_held_level(&oval_pair(), &facets, stock, &stated_axis(), &q, c, LEAVE, lv.hop, *floor)
            .unwrap_or_else(|e| panic!("{tag}: the whole level plans: {e}"));
        let mine = feeds(kept);
        let kept_set: HashSet<Chord> = mine.iter().map(|f| f.chord).collect();
        for f in feeds(&whole) {
            let centre = |tip: Point3, p: [f64; 3]| add(tip, p3(p[0], p[1], p[2]), BALL_R);
            let (a, b) = (centre(f.from, f.p0), centre(f.to, f.p1));
            let dropped = !kept_set.contains(&f.chord);
            let station_air = [a, b].iter().all(|&x| x.x.hypot(x.y) - BALL_R > radius_at(x)) && !chords.contains(&f.chord);
            if !(dropped || station_air) {
                continue;
            }
            let meets = tool_meets(f.from, f.p0, f.to, f.p1, stock);
            if station_air && meets {
                out.station_wrong += 1;
            }
            if !dropped {
                continue;
            }
            if !meets {
                out.clear += 1;
                continue;
            }
            assert!(chords.contains(&f.chord), "{tag}: level {floor:?}: a dropped move meets the stock and no level above cut it: {a:?} -> {b:?}");
            out.retraced += 1;
            if motions.get(&f.chord).is_some_and(|ms| ms.contains(&bits(&f))) {
                out.exact += 1;
            }
        }
        for f in mine {
            chords.insert(f.chord);
            motions.entry(f.chord).or_default().push(bits(&f));
        }
    }
    out
}

fn levels(stock: &[Triangle], c: &AxisControl, shift: f64, read: AirRead) -> Levels {
    let (facets, t) = (oval_tube(), tool());
    let mut q = params(&t, Some(1.0));
    q.lateral_shift = shift;
    rotary_flow_levels_by(&oval_pair(), &facets, Some(stock), &stated_axis(), &q, c, LEAVE, &ladder(), read).expect("the oval ladder plans")
}

#[test]
fn with_no_lean_a_round_blank_plans_byte_for_byte_as_the_cylinder_read() {
    let (facets, t) = (oval_tube(), tool());
    for shift in [0.0, 0.4] {
        let mut q = params(&t, Some(1.0));
        q.lateral_shift = shift;
        let run = |stock: &[Triangle], read: AirRead| {
            rotary_flow_ladder_by(&oval_pair(), &facets, Some(stock), &stated_axis(), &q, &lean(0.0, 0.0), LEAVE, &ladder(), read)
                .expect("the oval ladder plans")
        };
        // The closed round blank: the same program, bit for bit.
        let (on, off) = (run(&round(), AirRead::Stations), run(&round(), AirRead::Cylinder));
        assert_eq!(format!("{on:?}"), format!("{off:?}"), "shift {shift}: the round blank's program changed");
        assert!(on == off);
        // The suite's open blank: the same moves; one note says the mesh
        // is not closed, so the cylinder is read.
        let (on, off) = (run(&blank(), AirRead::Stations), run(&blank(), AirRead::Cylinder));
        assert_eq!(format!("{:?}", on.moves), format!("{:?}", off.moves), "shift {shift}");
        let extra: Vec<&String> = on.notes.iter().filter(|n| !off.notes.contains(n)).collect();
        assert_eq!(extra.len(), 1, "{extra:?}");
        assert!(extra[0].contains("not a closed mesh") && extra[0].contains("enclosing cylinder"), "{extra:?}");
        assert_eq!(on.notes.len(), off.notes.len() + 1);
    }
}

#[test]
fn a_stepped_blank_and_a_prior_rough_skip_the_air_the_cylinder_kept() {
    let cases = shaped();
    for (tag, stock, radius_at) in cases {
        for shift in [0.0, 0.4] {
            let tag = format!("{tag}, shift {shift}");
            let quiet = lean(0.0, 0.0);
            let (on, off) = (levels(&stock, &quiet, shift, AirRead::Stations), levels(&stock, &quiet, shift, AirRead::Cylinder));
            let (a, b): (usize, usize) = (skipped(&on).iter().sum(), skipped(&off).iter().sum());
            assert!(a > b + 50, "{tag}: the stations skipped {a} moves, the cylinder {b}");
            let d = read_drops(&tag, &on, &stock, (&quiet, shift), &radius_at);
            assert!(d.clear > 50, "{tag}: {d:?}");
        }
        // Joined, proved against the part, chained.
        let (facets, t) = (oval_tube(), tool());
        let q = params(&t, Some(1.0));
        let path = rotary_flow_ladder_by(&oval_pair(), &facets, Some(&stock), &stated_axis(), &q, &lean(0.0, 0.0), LEAVE, &ladder(), AirRead::Stations)
            .unwrap_or_else(|e| panic!("{tag}: the joined ladder: {e}"));
        assert!(path.is_chained() && path.all_finite());
    }
}

#[test]
fn under_a_lead_and_a_lag_each_level_skips_the_level_above_move_for_move() {
    for (tag, c) in [("lead 5", lean(5.0, 0.0)), ("lag 5", lean(0.0, 5.0))] {
        let off = levels(&round(), &c, 0.0, AirRead::Cylinder);
        assert!(skipped(&off).iter().all(|&n| n == 0), "{tag}: the cylinder read skips nothing here: {:?}", off.notes);
        let on = levels(&round(), &c, 0.0, AirRead::Stations);
        let s = skipped(&on);
        assert_eq!(s.len(), 5, "{tag}: {:?}", on.notes);
        assert!(s[0] == 0 && s[1..].iter().all(|&n| n > 100), "{tag}: {s:?}");
        // The round blank holds nothing outside: every drop is a move a
        // level above emitted, its exact motion in the level planned whole.
        let d = read_drops(tag, &on, &round(), (&c, 0.0), &|_| 10.5);
        assert!(d.retraced > 300 && d.exact == d.retraced && d.clear == 0, "{tag}: {d:?}");
    }
}

#[test]
fn the_station_read_and_the_leaned_match_stay_outside_the_pattern_memo() {
    // #7573's memo keys the flow pattern on what the plan reads; the
    // station read, the trace and the matched chords act only on the
    // held spans, after it. So a leaned ladder - each level planned
    // twice - still plans its one pattern once, as the cylinder read does.
    for (lt, c) in [("quiet", lean(0.0, 0.0)), ("lead 2", lean(2.0, 0.0)), ("lag 3", lean(0.0, 3.0))] {
        for read in [AirRead::Stations, AirRead::Cylinder] {
            let lv = levels(&round(), &c, 0.0, read);
            assert!(lv.cut.len() > 2, "{lt}: {:?}", lv.notes);
            assert_eq!(lv.plans, 1, "{lt}, {read:?}: the pattern was planned {} times", lv.plans);
        }
    }
}

#[test]
fn a_leaned_tool_over_the_step_or_the_slot_is_never_called_air() {
    let cases = shaped();
    let mut wrong = 0;
    for (tag, stock, radius_at) in cases {
        for (lt, c) in [("lead 20", lean(20.0, 0.0)), ("lag 20", lean(0.0, 20.0))] {
            let tag = format!("{tag}, {lt}");
            let on = levels(&stock, &c, 0.0, AirRead::Stations);
            let off = levels(&stock, &c, 0.0, AirRead::Cylinder);
            let (a, b): (usize, usize) = (skipped(&on).iter().sum(), skipped(&off).iter().sum());
            assert!(a > b, "{tag}: the stations skipped {a} moves, the cylinder {b}");
            // Each drop clears the stock with the whole leaned tool, or is
            // a level above's own move; none is one the station point
            // would wrongly call air (read_drops asserts it).
            let d = read_drops(&tag, &on, &stock, (&c, 0.0), &radius_at);
            assert!(d.clear > 0, "{tag}: {d:?}");
            // Under a lean a dropped move that meets the stock is a move
            // a level above emitted, motion for motion (tips and poses,
            // in the level planned whole): centres alone admit none.
            assert!(d.retraced > 0 && d.exact == d.retraced, "{tag}: {d:?}");
            wrong += d.station_wrong;
        }
    }
    // The station point would have called moves air whose leaned tool
    // meets the stock: the read by the swept tool is what keeps them.
    assert!(wrong > 0, "the fixtures must hold a move the station point gets wrong");
}
