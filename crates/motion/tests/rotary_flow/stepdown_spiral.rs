//! #8033: Rotary Flow's radial stepdown under the spiral link styles.
//! Each level is the whole finishing curve held outside the level's own
//! floor, with no lift inside it. The pins, on an oval tube, a round bar,
//! a hex bar picked by its corners alone (one chord a flat), a grooved bar
//! and an open pair:
//! - a level is one curve: one plunge, no rapid but the one that opens it
//!   and the one that leaves it, and on a full band it turns one way;
//! - no chord of a level passes under its floor by more than the chord
//!   budget, and the last level stands within one stepdown of the floor
//!   above it: no level cuts deeper than the stepdown;
//! - each level keeps a ring on each edge of the band;
//! - the last level is the finishing spiral itself, chord for chord;
//! - what a level leaves off, before its first cut or after its last, has
//!   no stock on it; a level that meets none is dropped;
//! - no rapid of the joined program meets the blank, and the real ball
//!   never cuts the part;
//! - climb and conventional keep their sense at every level.
//!
//! Gate map (#8033): covers camcraft_motion::multiaxis (rotary_flow_wind,
//! rotary_ladder_wind, rotary_flow_ladder) on this crate's own fixtures.
//!
//! Provenance: our own fixtures; nothing from vendor binaries.

use std::collections::HashSet;

use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::geometry::{Point3, Triangle};
use camcraft_motion::multiaxis::{
    rotary_flow_held_level, rotary_flow_ladder, rotary_flow_leave, rotary_flow_levels, Levels, RotaryFlowParams,
    RotaryLinkStyle,
};

use crate::fixture::*;
use crate::stepdown::{
    blank, cases, chord, cuts, ladder, meets_blank, oval_pair, oval_tube, quiet, radial, rho, shifted, tool, Chord,
    BALL_R, BLANK_R, LEAVE, STEP,
};
use crate::stepdown_groove::{grooved, BLANK_R as GROOVE_BLANK_R, R as GROOVE_R};
use crate::stepdown_once::{hex_loop, HEX_R};
use crate::stepdown_station::revolved;

/// The chord budget: what a held chord may pass under its floor.
const TOL: f64 = 0.01;

struct Case {
    name: &'static str,
    chains: Vec<Vec<Point3>>,
    part: Vec<Triangle>,
    blank: Vec<Triangle>,
    blank_r: f64,
    ball_r: f64,
    stepover: f64,
    leave: f64,
    levels: usize,
    /// Both guides close: the Spiral style winds one continuous spiral.
    full: bool,
}

fn fixtures() -> Vec<Case> {
    let half = |v: f64| ring(96, 7.0, v)[..=60].to_vec();
    vec![
        Case { name: "oval", chains: oval_pair(), part: oval_tube(), blank: blank(), blank_r: BLANK_R, ball_r: BALL_R, stepover: 1.0, leave: LEAVE, levels: 5, full: true },
        Case { name: "round", chains: vec![ring(96, 7.0, -3.0), ring(96, 7.0, 3.0)], part: prism(96, 7.0, -6.0, 6.0), blank: blank(), blank_r: BLANK_R, ball_r: BALL_R, stepover: 1.0, leave: LEAVE, levels: 4, full: true },
        Case { name: "hex corners", chains: vec![hex_loop(-3.0, 1), hex_loop(3.0, 1)], part: prism(6, HEX_R, -7.0, 7.0), blank: prism(96, 11.0, -8.0, 8.0), blank_r: 11.0, ball_r: BALL_R, stepover: 1.0, leave: 0.2, levels: 3, full: true },
        Case { name: "groove", chains: vec![ring(96, 10.0, -4.0), ring(96, 10.0, 4.0)], part: grooved(), blank: prism(96, GROOVE_BLANK_R, -8.0, 8.0), blank_r: GROOVE_BLANK_R, ball_r: GROOVE_R, stepover: 0.25, leave: 0.0, levels: 5, full: true },
        Case { name: "open", chains: vec![half(-3.0), half(3.0)], part: prism(96, 7.0, -6.0, 6.0), blank: blank(), blank_r: BLANK_R, ball_r: BALL_R, stepover: 1.0, leave: LEAVE, levels: 4, full: false },
    ]
}

fn styled<'a>(c: &Case, t: &'a camcraft_motion::tools::Tool, style: RotaryLinkStyle) -> RotaryFlowParams<'a> {
    let mut q = params(t, Some(c.stepover));
    q.link_style = style;
    q
}

fn levels(c: &Case, q: &RotaryFlowParams<'_>) -> Levels {
    rotary_flow_levels(&c.chains, &c.part, Some(&c.blank), &stated_axis(), q, &quiet(), c.leave, &ladder())
        .unwrap_or_else(|e| panic!("{} {:?}: the levels plan: {e}", c.name, q.link_style))
}

/// The cut chords of a level as ball centres, its links left out.
fn curve(p: &Toolpath, r: f64) -> Vec<(Point3, Point3)> {
    let mut prev = None;
    let mut out = Vec::new();
    for m in &p.moves {
        assert!(m.arc.is_none(), "a radial pose turns on every move, so no arc is written: {m:?}");
        let c = center_of(m, r);
        if let (Some(a), Some(b)) = (prev, c)
            && m.kind == MoveKind::Feed
            && !radial(a, b)
        {
            out.push((a, b));
        }
        prev = c.or(prev);
    }
    out
}

/// The least distance of the chord `a..b` from the axis (world Z).
fn low(a: Point3, b: Point3) -> f64 {
    let d = (b.x - a.x, b.y - a.y);
    let dd = d.0 * d.0 + d.1 * d.1;
    let t = if dd > 0.0 { (-(a.x * d.0 + a.y * d.1) / dd).clamp(0.0, 1.0) } else { 0.0 };
    (a.x + d.0 * t).hypot(a.y + d.1 * t)
}

/// The turn from `a` to `b` about the axis, the short way.
fn turn(a: Point3, b: Point3) -> f64 {
    (a.x * b.y - a.y * b.x).atan2(a.x * b.x + a.y * b.y)
}

#[test]
fn every_level_is_one_held_curve() {
    for c in fixtures() {
        let t = ball(2.0 * c.ball_r);
        for style in [RotaryLinkStyle::Spiral, RotaryLinkStyle::SpiralLap] {
            let tag = format!("{} {style:?}", c.name);
            let lv = levels(&c, &styled(&c, &t, style));
            assert_eq!(lv.cut.len(), c.levels, "{tag}: {:?}", lv.notes);
            assert_eq!(lv.plans, 1, "{tag}: the finishing curve is planned once for every level");
            let mut above = c.blank_r;
            for (floor, p) in &lv.cut {
                assert!(!p.notes.iter().any(|n| n.contains("takes the retract hop")), "{tag}: {:?}", p.notes);
                let count = |k: MoveKind| p.moves.iter().filter(|m| m.kind == k).count();
                // One rapid opens the level; one may end it, past the stock.
                assert_eq!(count(MoveKind::Plunge), 1, "{tag} {floor:?}: the level re-enters");
                assert!((1..=2).contains(&count(MoveKind::Rapid)), "{tag} {floor:?}: the level lifts");
                let cut = curve(p, c.ball_r);
                assert!(cut.len() > 50, "{tag} {floor:?}: {} chords", cut.len());
                let bottom = cut.iter().map(|&(a, b)| low(a, b) - c.ball_r).fold(f64::INFINITY, f64::min);
                let least = floor.unwrap_or(above - STEP - c.leave.min(0.0));
                assert!(bottom >= least - TOL - 1e-9, "{tag} {floor:?}: the ball reaches {bottom:.4}, under {least:.4}");
                if style == RotaryLinkStyle::Spiral && c.full {
                    let sense = turn(cut[0].0, cut[0].1).signum();
                    let back = cut.iter().filter(|&&(a, b)| turn(a, b) * sense < -1e-9).count();
                    assert_eq!(back, 0, "{tag} {floor:?}: the part turns back inside a level");
                }
                above = floor.unwrap_or(above);
            }
        }
    }
}

#[test]
fn every_level_rings_both_edges() {
    // Read on the level planned whole: a ring's air may be left off.
    let c = &fixtures()[0];
    let t = tool();
    let q = styled(c, &t, RotaryLinkStyle::Spiral);
    for floor in [Some(9.5), Some(8.5), Some(7.5), Some(6.5), None] {
        let p = rotary_flow_held_level(&c.chains, &c.part, &c.blank, &stated_axis(), &q, &quiet(), LEAVE, 14.0, floor)
            .expect("the whole level plans");
        let cut = curve(&p, BALL_R);
        for z in [-2.0, 2.0] {
            let on = cut.iter().filter(|(a, b)| (a.z - z).abs() < 1e-6 && (b.z - z).abs() < 1e-6);
            let turned: f64 = on.map(|&(a, b)| turn(a, b)).sum();
            assert!((turned.abs() - TAU).abs() < 1e-6, "level {floor:?}: the edge at {z} is ringed {turned:.4} rad");
        }
    }
}

#[test]
fn the_last_level_is_the_finishing_spiral() {
    for c in fixtures() {
        let t = ball(2.0 * c.ball_r);
        for style in [RotaryLinkStyle::Spiral, RotaryLinkStyle::SpiralLap] {
            let q = styled(&c, &t, style);
            let bits = |cut: Vec<(Point3, Point3)>| cut.into_iter().map(|(a, b)| chord(a, b)).collect::<Vec<Chord>>();
            let finish = rotary_flow_leave(&c.chains, &c.part, &stated_axis(), &q, &quiet(), c.leave).expect("the finishing pass plans");
            let whole = bits(curve(&finish, c.ball_r));
            let lv = levels(&c, &q);
            let (floor, p) = lv.cut.last().expect("a last level");
            assert!(floor.is_none(), "{} {style:?}", c.name);
            let last = bits(curve(p, c.ball_r));
            assert!(
                whole.windows(last.len()).any(|w| w == last.as_slice()),
                "{} {style:?}: the last level ({} chords) is no run of the finishing curve ({})", c.name, last.len(), whole.len()
            );
        }
    }
}

/// Reads every chord the levels of `lv` left off the whole curve: no
/// stock on it, or cut by a level above. Answers how many.
fn read_trims(tag: &str, c: &Case, q: &RotaryFlowParams<'_>, ctl: &camcraft_motion::multiaxis::AxisControl, stock_r: &dyn Fn(Point3) -> f64) -> usize {
    let lv = rotary_flow_levels(&c.chains, &c.part, Some(&c.blank), &stated_axis(), q, ctl, c.leave, &ladder())
        .unwrap_or_else(|e| panic!("{tag}: the levels plan: {e}"));
    let mut dropped = 0;
    let mut swept: HashSet<Chord> = HashSet::new();
    for (floor, kept) in &lv.cut {
        let whole = rotary_flow_held_level(&c.chains, &c.part, &c.blank, &stated_axis(), q, ctl, c.leave, lv.hop, *floor)
            .expect("the whole level plans");
        let (kept, whole) = (curve(kept, c.ball_r), curve(&whole, c.ball_r));
        let set: HashSet<Chord> = kept.iter().map(|&(a, b)| chord(a, b)).collect();
        for &(a, b) in whole.iter().filter(|&&(a, b)| !set.contains(&chord(a, b))) {
            dropped += 1;
            let clear = (0..=8).all(|i| {
                let f = i as f64 / 8.0;
                let at = p3(a.x + (b.x - a.x) * f, a.y + (b.y - a.y) * f, a.z + (b.z - a.z) * f);
                rho(at) - c.ball_r > stock_r(at)
            });
            assert!(clear || swept.contains(&chord(a, b)), "{tag} {floor:?}: a chord left off has stock on it: {a:?} -> {b:?}");
        }
        swept.extend(set);
    }
    dropped
}

#[test]
fn what_a_level_leaves_off_has_no_stock_on_it() {
    let t = tool();
    let mut c = fixtures().remove(0);
    for (tag, ctl, shift) in cases().into_iter().take(2) {
        let mut q = shifted(&t, shift);
        q.link_style = RotaryLinkStyle::Spiral;
        read_trims(&tag, &c, &q, &ctl, &|_| BLANK_R);
    }
    // Stock over one end of the band only: the levels start or stop there.
    c.blank = revolved(96, &[(-7.0, 10.5), (-0.5, 10.5), (-0.5, 6.0), (7.0, 6.0)]);
    let stock_r = |p: Point3| if p.z < -0.5 + BALL_R { 10.5 } else { 6.0 };
    for style in [RotaryLinkStyle::Spiral, RotaryLinkStyle::SpiralLap] {
        // Every lean and shift on the spiral; the lap spiral reads the same air.
        let every = style == RotaryLinkStyle::Spiral;
        for (tag, ctl, shift) in cases().into_iter().take(if every { 5 } else { 2 }) {
            let mut q = shifted(&t, shift);
            q.link_style = style;
            let n = read_trims(&format!("stepped {style:?} {tag}"), &c, &q, &ctl, &stock_r);
            assert!(n > 50, "stepped {style:?} {tag}: only {n} chords left off");
        }
    }
}

#[test]
fn a_level_that_meets_no_stock_is_dropped() {
    let t = tool();
    let mut c = fixtures().remove(1);
    c.blank = revolved(96, &[(-20.0, 10.5), (-8.0, 10.5), (-8.0, 8.4), (8.0, 8.4)]);
    for style in [RotaryLinkStyle::Spiral, RotaryLinkStyle::SpiralLap] {
        let lv = levels(&c, &styled(&c, &t, style));
        assert_eq!(lv.cut.len(), 2, "{style:?}: {:?}", lv.notes);
        assert_eq!(lv.notes.iter().filter(|n| n.contains("meets no stock - dropped")).count(), 2, "{:?}", lv.notes);
    }
}

#[test]
fn the_joined_program_is_clear_of_the_blank_and_the_part() {
    for c in fixtures().into_iter().filter(|c| c.ball_r == BALL_R && c.blank_r == BLANK_R) {
        let t = tool();
        for style in [RotaryLinkStyle::Spiral, RotaryLinkStyle::SpiralLap] {
            // Every lean and shift on the oval's spiral, the bar's own
            // radial pose elsewhere.
            let every = c.name == "oval" && style == RotaryLinkStyle::Spiral;
            for (tag, ctl, shift) in cases().into_iter().take(if every { 5 } else { 1 }) {
                let mut q = shifted(&t, shift);
                q.link_style = style;
                let tag = format!("{} {style:?} {tag}", c.name);
                let path = rotary_flow_ladder(&c.chains, &c.part, Some(&c.blank), &stated_axis(), &q, &ctl, c.leave, &ladder())
                    .unwrap_or_else(|e| panic!("{tag}: the ladder plans: {e}"));
                assert!(path.is_chained() && path.all_finite());
                no_swept_gouge(&path, &c.part, BALL_R);
                let mut plunges = 0;
                for (i, (kind, a, b)) in cuts(&path).into_iter().enumerate() {
                    plunges += usize::from(kind == MoveKind::Plunge);
                    if kind == MoveKind::Rapid {
                        assert!(!meets_blank(a, b, &c.blank, -1e-6), "{tag}: move {i}: a rapid meets the blank: {a:?} -> {b:?}");
                    }
                }
                assert_eq!(plunges, c.levels, "{tag}: one plunge a level: {:?}", path.notes);
            }
        }
    }
}

#[test]
fn every_level_keeps_the_cut_sense() {
    let c = &fixtures()[1];
    let t = tool();
    let mut senses = Vec::new();
    for climb in [true, false] {
        let mut q = styled(c, &t, RotaryLinkStyle::Spiral);
        q.climb = climb;
        let lv = levels(c, &q);
        let turns: Vec<f64> = lv.cut.iter().map(|(_, p)| curve(p, BALL_R).iter().map(|&(a, b)| turn(a, b)).sum()).collect();
        // Six revolutions and the two edge rings, on every level.
        assert!(turns.iter().all(|x| (x.abs() - 8.0 * TAU).abs() < 1e-6 && x.signum() == turns[0].signum()), "climb {climb}: {turns:?}");
        senses.push(turns[0].signum());
    }
    assert_eq!(senses[0], -senses[1], "conventional turns the other way");
}

#[test]
#[ignore = "a measurement, not a pin"]
fn measure() {
    for c in fixtures() {
        let t = ball(2.0 * c.ball_r);
        for style in [RotaryLinkStyle::Lift, RotaryLinkStyle::Spiral, RotaryLinkStyle::SpiralLap] {
            let q = styled(&c, &t, style);
            let t0 = std::time::Instant::now();
            let path = rotary_flow_ladder(&c.chains, &c.part, Some(&c.blank), &stated_axis(), &q, &quiet(), c.leave, &ladder()).unwrap();
            let plan = t0.elapsed();
            let (mut min, mut plunges, mut rapid, mut turned) = (0.0, 0, 0.0, 0.0);
            let mut prev: Option<Point3> = None;
            for m in &path.moves {
                let d = m.to - m.from;
                let l = d.dot(d).sqrt();
                plunges += usize::from(m.kind == MoveKind::Plunge);
                match m.feed.filter(|_| m.kind != MoveKind::Rapid) { Some(f) => min += l / f, None => rapid += l }
                let at = center_of(m, c.ball_r);
                if let (Some(a), Some(b)) = (prev, at) { turned += turn(a, b) / TAU; }
                prev = at.or(prev);
            }
            println!("{} {style:?}: {} moves, {plunges} plunges, {min:.2} min feed, {rapid:.0} mm rapid, net {turned:.2} turns, plan {plan:?}", c.name, path.moves.len());
            for n in &path.notes { println!("    {n}"); }
        }
    }
}
