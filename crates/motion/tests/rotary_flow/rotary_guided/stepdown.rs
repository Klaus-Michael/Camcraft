//! #7471: Rotary Guided's radial stepdown at the kernel, on a part that
//! is not round: an oval body (semi-axes 10 and 6 about world Z, 6 mm
//! long) in a round bar of radius 10.5. Over the major axis the bar
//! holds half a millimetre, over the minor axis four and a half, so the
//! upper levels meet stock only near the minor axis and their passes
//! break into spans there. The pins:
//! - every level keeps the stock to leave off the part (swept between
//!   moves) and holds the ball's lowest point outside its own floor,
//!   one stepdown inside the level above, at each centre and along each
//!   chord within the chord budget;
//! - no cut move lies wholly in air, and no rapid meets the bar;
//! - no air skip drops a move with stock on it: each feed move of the
//!   level planned without the skip that the ladder left out keeps its
//!   whole swept ball outside the bar, or is a move an earlier level
//!   cut, centre for centre;
//! - no level feeds again along a chord an earlier level cut;
//! - all of it one way and under a lateral shift (#6037), and the
//!   soundness of the joined program both ways too.
//!
//! The refusals and the one-level reading are `stepdown_refusals`; the
//! shank against the stock each level leaves is `stepdown_shank`.
//!
//! Gate map (#7471): covers camcraft_motion::multiaxis
//! (rotary_guided_ladder, rotary_ladder_run, rotary_guided_link) on this
//! crate's own fixtures.
//!
//! Provenance: our own fixtures and the sim's own exact distance law;
//! nothing from vendor binaries.

use std::collections::HashSet;

use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::geometry::{Point3, Triangle};
use camcraft_motion::multiaxis::{
    rotary_guided_held_level, rotary_guided_ladder, rotary_guided_levels, AxisControl, Ladder, Levels, RotaryGuidedLinks,
    RotaryGuidedParams,
};
use camcraft_motion::tools::Tool;

use super::parts::*;
use crate::fixture::prism;

/// The oval's semi-axes, the bar's radius, the ball's radius.
pub const A: f64 = 10.0;
pub const B: f64 = 6.0;
pub const BAR_R: f64 = 10.5;
pub const BALL_R: f64 = 2.0;

pub fn oval_r(th: f64) -> f64 {
    A * B / ((B * th.cos()).powi(2) + (A * th.sin()).powi(2)).sqrt()
}

/// The oval body from station 0 to 6, its ends capped.
pub fn oval() -> Vec<Triangle> {
    body(|_, th| oval_r(th), 0.0, 6.0, 6, 64)
}

/// The round bar: a 64-gon prism of vertex radius 10.5, a millimetre
/// past each end of the part.
pub fn blank() -> Vec<Triangle> {
    prism(64, BAR_R, -1.0, 7.0)
}

/// One guide: a helix of 80 mm lead on the oval's major radius.
pub fn guide() -> Vec<Point3> {
    helix(A, 80.0, 0.0, 6.0)
}

pub const LEAVE: f64 = 0.3;
pub const STEP: f64 = 1.0;
/// How far a chord may take the ball under its level's floor: the
/// ladder splits each chord that ends on the floor by its turn so its
/// sagitta stays within the walk's chord budget, `min(tolerance, 0.01)`.
pub const SAG: f64 = 0.01 + 1e-6;

pub fn ladder() -> Ladder {
    Ladder { stepdown: STEP, max_passes: None }
}

pub fn tool() -> Tool {
    ball(2.0 * BALL_R)
}

/// The suite's numbers over the bar, a 1.5 mm stepover, shifted `shift`.
pub fn over<'a>(t: &'a Tool, bar: &'a [Triangle], shift: f64) -> RotaryGuidedParams<'a> {
    let mut p = params(t, Some(1.5));
    p.stock = Some(bar);
    p.lateral_shift = shift;
    p
}

pub fn levels(p: &RotaryGuidedParams<'_>) -> Levels {
    rotary_guided_levels(&[guide()], &oval(), &stated_axis(), p, &AxisControl::default(), LEAVE, &ladder())
        .expect("the oval ladder plans")
}

pub fn joined(p: &RotaryGuidedParams<'_>) -> Toolpath {
    rotary_guided_ladder(&[guide()], &oval(), &stated_axis(), p, &AxisControl::default(), LEAVE, &ladder())
        .expect("the oval ladder plans")
}

/// The ball centre of every move, swept from the one before.
pub fn cuts(path: &Toolpath) -> Vec<(MoveKind, Point3, Point3)> {
    let mut prev = None;
    let mut out = Vec::new();
    for m in &path.moves {
        let c = center_of(m, BALL_R);
        if let (Some(a), Some(b)) = (prev, c) {
            out.push((m.kind, a, b));
        }
        prev = c.or(prev);
    }
    out
}

/// A chord's two ball centres, to the nanometre: the same move in two
/// levels.
type Chord = [i64; 6];

fn chord(a: Point3, b: Point3) -> Chord {
    let q = |x: f64| (x * 1e6).round() as i64;
    [q(a.x), q(a.y), q(a.z), q(b.x), q(b.y), q(b.z)]
}

/// The feed chords a level cut, centre to centre, links left out.
fn feed_chords(path: &Toolpath) -> HashSet<Chord> {
    cuts(path).into_iter().filter(|(k, a, b)| *k == MoveKind::Feed && !radial(*a, *b)).map(|(_, a, b)| chord(a, b)).collect()
}

/// A move straight out along the radial: the feed retract and exit.
pub fn radial(a: Point3, b: Point3) -> bool {
    (b.z - a.z).abs() < 1e-9 && (a.x * b.y - a.y * b.x).abs() < 1e-6 * rho(a).max(1.0) && rho(b) > rho(a)
}

pub fn rho(q: Point3) -> f64 {
    q.x.hypot(q.y)
}

/// Whether the ball swept between the centres `a` and `b` meets the
/// bar: a centre inside its radius, or the swept segment within a ball
/// radius of its skin (the exact mesh distance).
pub fn meets_bar(a: Point3, b: Point3, skin: &[Triangle], slack: f64) -> bool {
    rho(a) < BAR_R || rho(b) < BAR_R || seg_dist(a, b, skin) <= BALL_R + slack
}

/// The least radius about the axis of the chord `a..b`, at 33 points.
pub fn chord_low(a: Point3, b: Point3) -> f64 {
    (0..=32)
        .map(|i| {
            let t = i as f64 / 32.0;
            rho(p3(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t, a.z + (b.z - a.z) * t))
        })
        .fold(f64::INFINITY, f64::min)
}

#[test]
fn every_level_holds_one_stepdown_inside_the_one_above() {
    let (t, bar) = (tool(), blank());
    let lv = levels(&over(&t, &bar, 0.0));
    // 4.5 mm of bar over the minor axis less the 0.3 left: 5 levels,
    // held outside 9.5, 8.5, 7.5, 6.5, the last one the part.
    let want = [Some(9.5), Some(8.5), Some(7.5), Some(6.5), None];
    let got: Vec<Option<f64>> = lv.cut.iter().map(|(f, _)| *f).collect();
    assert_eq!(got.len(), want.len(), "{got:?} / {:?}", lv.notes);
    let facets = oval();
    for (w, (g, p)) in want.iter().zip(&lv.cut) {
        assert_eq!(w.is_some(), g.is_some(), "{got:?}");
        assert!(w.zip(*g).is_none_or(|(w, g)| (w - g).abs() < 1e-9), "{got:?}");
        let feeds: Vec<(Point3, Point3)> =
            cuts(p).into_iter().filter(|(k, _, _)| *k == MoveKind::Feed).map(|(_, x, y)| (x, y)).collect();
        // The stock to leave stays on the part, swept between moves.
        let low = feeds.iter().map(|(x, y)| seg_dist(*x, *y, &facets)).fold(f64::INFINITY, f64::min);
        assert!(low >= BALL_R + LEAVE - 1e-6, "level {g:?}: the swept ball comes {:.6} off the part", low - BALL_R);
        if let Some(f) = g {
            // The ball's lowest point never inside the level's floor, at
            // each centre and along each chord within the sag budget.
            let bottom = feeds.iter().map(|(_, y)| rho(*y) - BALL_R).fold(f64::INFINITY, f64::min);
            assert!(bottom >= f - 1e-9, "level {f}: the ball reaches {bottom:.6}");
            let along = feeds.iter().map(|(x, y)| chord_low(*x, *y) - BALL_R).fold(f64::INFINITY, f64::min);
            assert!(along >= f - SAG, "level {f}: a chord takes the ball to {along:.6}");
            // The level cuts: some feeds ride the floor.
            let on = feeds.iter().filter(|(_, y)| rho(*y) - BALL_R <= f + 1e-6).count();
            assert!(on > 10, "level {f}: {on} feeds ride the floor");
        }
    }
    assert!(lv.notes[0].contains("radial stepdown 1.000 mm") && lv.notes[0].contains("5 levels"), "{:?}", lv.notes);
    let last = &lv.cut.last().expect("the finishing level").1;
    assert!(last.notes.iter().any(|n| n.contains("0.300 mm stock to leave")), "{:?}", last.notes);
}

/// The cases every soundness pin runs: one way, a lateral shift, both
/// ways (Guided poses the tool on the radial only: no lead, no lag).
fn cases() -> Vec<(&'static str, f64, RotaryGuidedLinks)> {
    vec![("one way", 0.0, RotaryGuidedLinks::OneWay), ("shift 0.4", 0.4, RotaryGuidedLinks::OneWay), ("both ways", 0.0, RotaryGuidedLinks::BothWays)]
}

#[test]
fn no_cut_move_lies_wholly_in_air_and_no_rapid_meets_the_bar() {
    let (t, bar) = (tool(), blank());
    for (tag, shift, links) in cases() {
        let mut p = over(&t, &bar, shift);
        p.links = links;
        // The user's cylinder between the part's reach (10 + the ball
        // grown by 0.3) and the bar's (10.5 + the ball): only the
        // stock's term keeps the links out of the bar.
        p.clearance = 12.4;
        let path = joined(&p);
        assert!(path.is_chained() && path.all_finite(), "{tag}");
        let mut feeds = 0;
        for (i, (kind, a, b)) in cuts(&path).into_iter().enumerate() {
            if kind == MoveKind::Rapid {
                assert!(!meets_bar(a, b, &bar, -1e-6), "{tag}: move {i}: a rapid crosses the bar: {a:?} -> {b:?}");
                continue;
            }
            if kind == MoveKind::Plunge || radial(a, b) {
                continue; // a span's link: the plunge on, the retract or exit off
            }
            feeds += 1;
            assert!(meets_bar(a, b, &bar, 0.01), "{tag}: move {i} ({kind:?}) lies wholly in air: {a:?} -> {b:?}");
        }
        assert!(feeds > 100, "{tag}: {feeds} feed moves");
        assert!(path.notes.iter().any(|n| n.contains("the stepdown links ride the 12.520 mm cylinder")), "{tag}: {:?}", path.notes);
        // The levels broke into spans: air was skipped on level 2.
        assert!(path.notes.iter().any(|n| n.contains("level 2 of 5") && !n.contains("skipped 0 air")), "{tag}: {:?}", path.notes);
        // Every level plans the same passes: the kernel's summary is said once.
        let said = path.notes.iter().filter(|n| n.contains("steer") && n.contains("passes end to end")).count();
        assert_eq!(said, 1, "{tag}: {:?}", path.notes);
    }
}

#[test]
fn no_level_feeds_again_along_a_chord_an_earlier_level_cut() {
    let (t, bar) = (tool(), blank());
    let lv = levels(&over(&t, &bar, 0.0));
    let mut swept: HashSet<Chord> = HashSet::new();
    for (floor, p) in &lv.cut {
        let mine = feed_chords(p);
        let again = mine.intersection(&swept).count();
        assert_eq!(again, 0, "level {floor:?} feeds again along {again} chords an earlier level cut");
        swept.extend(mine);
    }
}

#[test]
fn no_air_skip_drops_a_move_with_stock_on_it() {
    let (t, bar) = (tool(), blank());
    // Both ways changes only the passes' sense, not the hold or the skip.
    for (tag, shift, links) in cases().into_iter().filter(|c| c.2 == RotaryGuidedLinks::OneWay) {
        let mut p = over(&t, &bar, shift);
        p.links = links;
        let lv = levels(&p);
        let (mut dropped, mut swept) = (0, HashSet::<Chord>::new());
        for (floor, kept) in &lv.cut {
            // The same level, every stretch whole: the kernel the ladder
            // runs, held at the same floor, on the same link cylinders.
            let whole = rotary_guided_held_level(&[guide()], &oval(), &stated_axis(), &p, &AxisControl::default(), LEAVE, lv.hop, *floor)
                .expect("the whole level plans");
            let kept_set = feed_chords(kept);
            for (_, x, y) in cuts(&whole).into_iter().filter(|(k, x, y)| *k == MoveKind::Feed && !radial(*x, *y)) {
                if kept_set.contains(&chord(x, y)) {
                    continue;
                }
                // A cut chord the ladder left out: its whole swept ball
                // stands outside the bar, or an earlier level cut it.
                dropped += 1;
                assert!(
                    !meets_bar(x, y, &bar, 0.0) || swept.contains(&chord(x, y)),
                    "{tag}: level {floor:?}: a dropped move meets the bar and no level above cut it: {x:?} -> {y:?}"
                );
            }
            swept.extend(kept_set);
        }
        assert!(dropped > 20, "{tag}: the ladder skipped {dropped} cut moves - the fixture must exercise the skip");
    }
}
