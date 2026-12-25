//! #7470: Rotary Flow's radial stepdown at the kernel, on a part that
//! is not round: an oval tube (semi-axes 10 and 6 about world Z) in a
//! round blank of radius 10.5. Over the major axis the blank holds half
//! a millimetre; over the minor axis it holds four and a half. So the
//! upper levels meet stock only near the minor axis, and their passes
//! must break into spans there. The pins:
//! - every level keeps the stock to leave off the part (swept between
//!   moves) and holds the ball's lowest point outside its own floor,
//!   one stepdown inside the level above: no level cuts deeper;
//! - no cut move lies wholly in air: each feed chord meets the blank.
//!   The links of a span (the plunge onto its first station, the
//!   radial feed retract off its last) are not cuts: they may stand in
//!   air for up to one station, as every Lift link does today;
//! - no air skip drops a move with stock on it: each feed move of the
//!   level planned without the skip that the ladder left out keeps its
//!   whole swept ball outside the blank, by the exact mesh distance, or
//!   is a move an earlier level cut, centre for centre;
//! - with no lead and no lag no level feeds again along a chord an
//!   earlier level cut;
//! - both hold with a lag and with a lateral shift (#7362), and a lead
//!   plans every level as it plans the finishing pass;
//! - the links ride clear of the blank where the stock, not the part,
//!   sets their height;
//! - the refusals (no stock, a cap below the levels
//!   needed) name themselves.
//!
//! The groove (`stepdown_groove`) pins the depth bound where the upper
//! levels cannot reach the floor.
//!
//! Gate map (#7470): covers camcraft_motion::multiaxis (rotary_flow_ladder,
//! rotary_ladder, rotary_flow_family) on this crate's own fixtures.
//!
//! Provenance: our own fixtures and the sim's own exact distance law;
//! nothing from vendor binaries.

use std::collections::HashSet;

use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::geometry::{Point3, Triangle};
use camcraft_motion::multiaxis::{
    rotary_flow_held_level, rotary_flow_ladder, rotary_flow_levels, AxisControl, Ladder, RotaryFlowParams,
};

use crate::fixture::*;

/// The oval's semi-axes, the blank's radius, the ball's radius.
const A: f64 = 10.0;
const B: f64 = 6.0;
pub(crate) const BLANK_R: f64 = 10.5;
pub(crate) const BALL_R: f64 = 2.0;
pub(crate) const LEAVE: f64 = 0.3;
pub(crate) const STEP: f64 = 1.0;

fn oval_r(th: f64) -> f64 {
    A * B / ((B * th.cos()).powi(2) + (A * th.sin()).powi(2)).sqrt()
}

/// The oval tube from v -5 to 5, open at both ends.
pub(crate) fn oval_tube() -> Vec<Triangle> {
    let (nth, nv) = (96usize, 10usize);
    let mut f = Vec::new();
    for i in 0..nth {
        let (th, thn) = (TAU * i as f64 / nth as f64, TAU * (i + 1) as f64 / nth as f64);
        for k in 0..nv {
            let (v0, v1) = (-5.0 + k as f64, -4.0 + k as f64);
            let (a, b, c, d) = (gp(oval_r(th), th, v0), gp(oval_r(thn), thn, v0), gp(oval_r(thn), thn, v1), gp(oval_r(th), th, v1));
            f.push(Triangle::new(a, b, c));
            f.push(Triangle::new(a, c, d));
        }
    }
    f
}

/// The band's two closed guide rings on the oval, at v -2 and 2.
pub(crate) fn oval_pair() -> Vec<Vec<Point3>> {
    let nth = 96usize;
    let ring = |v: f64| (0..=nth).map(|i| {
        let th = TAU * (i % nth) as f64 / nth as f64;
        gp(oval_r(th), th, v)
    }).collect::<Vec<_>>();
    vec![ring(-2.0), ring(2.0)]
}

/// The round blank: a 96-gon prism of vertex radius 10.5, past the
/// tube's ends.
pub(crate) fn blank() -> Vec<Triangle> {
    prism(96, BLANK_R, -7.0, 7.0)
}

pub(crate) fn ladder() -> Ladder {
    Ladder { stepdown: STEP, max_passes: None }
}

pub(crate) fn tool() -> camcraft_motion::tools::Tool {
    ball(2.0 * BALL_R)
}

pub(crate) fn quiet() -> AxisControl {
    AxisControl { lead_deg: 0.0, lag_deg: 0.0, max_tilt_deg: Some(60.0) }
}

/// The ball centre of every move, swept from the one before.
pub(crate) fn cuts(path: &Toolpath) -> Vec<(MoveKind, Point3, Point3)> {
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
pub(crate) type Chord = [i64; 6];

pub(crate) fn chord(a: Point3, b: Point3) -> Chord {
    let q = |x: f64| (x * 1e6).round() as i64;
    [q(a.x), q(a.y), q(a.z), q(b.x), q(b.y), q(b.z)]
}

/// The feed chords a level cut, centre to centre, links left out.
pub(crate) fn feed_chords(path: &Toolpath) -> HashSet<Chord> {
    cuts(path)
        .into_iter()
        .filter(|(k, a, b)| *k == MoveKind::Feed && !radial(*a, *b))
        .map(|(_, a, b)| chord(a, b))
        .collect()
}

/// A move straight out along the radial: the feed retract and exit.
pub(crate) fn radial(a: Point3, b: Point3) -> bool {
    (b.z - a.z).abs() < 1e-9 && (a.x * b.y - a.y * b.x).abs() < 1e-6 * rho(a).max(1.0) && rho(b) > rho(a)
}

pub(crate) fn rho(q: Point3) -> f64 {
    q.x.hypot(q.y)
}

/// Whether the ball swept between the centres `a` and `b` meets the
/// blank: a centre inside its radius, or the swept segment within a
/// ball radius of its skin (the exact mesh distance).
pub(crate) fn meets_blank(a: Point3, b: Point3, skin: &[Triangle], slack: f64) -> bool {
    rho(a) < BLANK_R || rho(b) < BLANK_R || seg_dist(a, b, skin) <= BALL_R + slack
}

/// The lean and shift cases every soundness pin runs: quiet, a lag, a
/// lateral shift, the two together, a lead.
pub(crate) fn cases() -> Vec<(String, AxisControl, f64)> {
    let lean = |lead: f64, lag: f64| AxisControl { lead_deg: lead, lag_deg: lag, max_tilt_deg: Some(60.0) };
    vec![
        ("quiet".into(), quiet(), 0.0),
        ("lag 3".into(), lean(0.0, 3.0), 0.0),
        ("shift 0.4".into(), quiet(), 0.4),
        ("lag 3, shift 0.4".into(), lean(0.0, 3.0), 0.4),
        ("lead 2".into(), lean(2.0, 0.0), 0.0),
    ]
}

pub(crate) fn shifted(t: &camcraft_motion::tools::Tool, shift: f64) -> RotaryFlowParams<'_> {
    let mut q = params(t, Some(1.0));
    q.lateral_shift = shift;
    q
}

#[test]
fn every_level_holds_one_stepdown_inside_the_one_above() {
    let (facets, t) = (oval_tube(), tool());
    let q = params(&t, Some(1.0));
    let lv = rotary_flow_levels(&oval_pair(), &facets, Some(&blank()), &stated_axis(), &q, &quiet(), LEAVE, &ladder())
        .expect("the oval ladder plans");
    // 4.5 mm over the minor axis less the 0.3 left: 5 levels, held
    // outside 9.5, 8.5, 7.5, 6.5, the last one the part.
    let want = [Some(9.5), Some(8.5), Some(7.5), Some(6.5), None];
    let got: Vec<Option<f64>> = lv.cut.iter().map(|(f, _)| *f).collect();
    assert_eq!(got.len(), want.len(), "{got:?} / {:?}", lv.notes);
    for (w, (g, p)) in want.iter().zip(&lv.cut) {
        assert_eq!(w.is_some(), g.is_some(), "{got:?}");
        assert!(w.zip(*g).is_none_or(|(w, g)| (w - g).abs() < 1e-9), "{got:?}");
        let feeds: Vec<(Point3, Point3)> =
            cuts(p).into_iter().filter(|(k, _, _)| *k == MoveKind::Feed).map(|(_, x, y)| (x, y)).collect();
        // The stock to leave stays on the part, swept between moves.
        let gaps: Vec<f64> = feeds.iter().map(|(x, y)| seg_dist(*x, *y, &facets)).collect();
        let low = gaps.iter().copied().fold(f64::INFINITY, f64::min);
        assert!(low >= BALL_R + LEAVE - 1e-6, "level {g:?}: the swept ball comes {:.6} off the part", low - BALL_R);
        if let Some(f) = g {
            // The ball's lowest point never inside the level's floor; the
            // chord between two held stations sags at most the budget.
            let bottom = feeds.iter().map(|(_, y)| rho(*y) - BALL_R).fold(f64::INFINITY, f64::min);
            assert!(bottom >= f - 1e-9, "level {f}: the ball reaches {bottom:.6}");
            // The level cuts: some feeds ride the floor.
            let on = feeds.iter().filter(|(_, y)| rho(*y) - BALL_R <= f + 1e-6).count();
            assert!(on > 10, "level {f}: {on} feeds ride the floor");
        }
    }
    assert!(lv.notes[0].contains("radial stepdown 1.000 mm") && lv.notes[0].contains("5 levels"), "{:?}", lv.notes);
}

#[test]
fn no_cut_move_lies_wholly_in_air() {
    let (facets, t, skin) = (oval_tube(), tool(), blank());
    for (tag, c, shift) in cases() {
        let q = shifted(&t, shift);
        let path = rotary_flow_ladder(&oval_pair(), &facets, Some(&skin), &stated_axis(), &q, &c, LEAVE, &ladder())
            .unwrap_or_else(|e| panic!("{tag}: the oval ladder plans: {e}"));
        assert!(path.is_chained() && path.all_finite());
        let mut feeds = 0;
        for (i, (kind, a, b)) in cuts(&path).into_iter().enumerate() {
            if kind == MoveKind::Rapid {
                // A rapid never meets the blank.
                assert!(!meets_blank(a, b, &skin, -1e-6), "{tag}: move {i}: a rapid crosses the blank");
                continue;
            }
            if kind == MoveKind::Plunge || radial(a, b) {
                continue; // a span's link: the plunge on, the retract or exit off
            }
            feeds += 1;
            assert!(meets_blank(a, b, &skin, 0.01), "{tag}: move {i} ({kind:?}) lies wholly in air: {a:?} -> {b:?}");
        }
        assert!(feeds > 100, "{tag}: {feeds} feed moves");
        // Every level plans the same band: its note is said once.
        let band = path.notes.iter().filter(|n| n.contains("band 1 spans")).count();
        assert_eq!(band, 1, "{tag}: the band note once: {:?}", path.notes);
        // Still, the levels broke into spans: some air was skipped. With
        // a lean only the stock decides, and this blank is round.
        let still = c.lead_deg == 0.0 && c.lag_deg == 0.0;
        assert!(!still || path.notes.iter().any(|n| n.contains("level 2 of 5") && !n.contains("skipped 0 air")), "{tag}: {:?}", path.notes);
    }
    // Still (no lead, no lag): no level feeds along a chord an earlier
    // level already cut.
    let q = params(&t, Some(1.0));
    let lv = rotary_flow_levels(&oval_pair(), &facets, Some(&skin), &stated_axis(), &q, &quiet(), LEAVE, &ladder())
        .expect("the oval ladder plans");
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
    let (facets, t, skin) = (oval_tube(), tool(), blank());
    for (tag, c, shift) in cases() {
        let q = shifted(&t, shift);
        let lv = rotary_flow_levels(&oval_pair(), &facets, Some(&skin), &stated_axis(), &q, &c, LEAVE, &ladder())
            .unwrap_or_else(|e| panic!("{tag}: the oval ladder plans: {e}"));
        let mut dropped = 0;
        let mut swept: HashSet<Chord> = HashSet::new();
        for (floor, kept) in &lv.cut {
            // The same level, every pass whole: the kernel the ladder
            // runs, held at the same floor, on the same link cylinders.
            let whole = rotary_flow_held_level(&oval_pair(), &facets, &skin, &stated_axis(), &q, &c, LEAVE, lv.hop, *floor)
                .expect("the whole level plans");
            // Kept by its two ball centres (#7574: a chord after a skipped
            // one opens a span, so its start pose - and its start tip -
            // is the plunge's, not the whole level's).
            let kept_set: HashSet<Chord> =
                cuts(kept).into_iter().filter(|(k, _, _)| *k == MoveKind::Feed).map(|(_, a, b)| chord(a, b)).collect();
            let mut prev: Option<Point3> = None;
            for m in &whole.moves {
                let cc = center_of(m, BALL_R);
                if let (Some(x), Some(y)) = (prev, cc)
                    && m.kind == MoveKind::Feed
                    && !kept_set.contains(&chord(x, y))
                    && !radial(x, y)
                {
                    // A cut chord the ladder left out (not a link move):
                    // its whole swept ball stands outside the blank, or
                    // an earlier level cut that very move (centre for
                    // centre here; under a lean, motion for motion in
                    // `stepdown_station::read_drops`).
                    dropped += 1;
                    assert!(
                        !meets_blank(x, y, &skin, 0.0) || swept.contains(&chord(x, y)),
                        "{tag}: level {floor:?}: a dropped move meets the blank and no level above cut it: {x:?} -> {y:?}"
                    );
                }
                prev = cc.or(prev);
            }
            swept.extend(feed_chords(kept));
        }
        let still = c.lead_deg == 0.0 && c.lag_deg == 0.0;
        assert!(!still || dropped > 20, "{tag}: the ladder skipped {dropped} cut moves - the fixture must exercise the skip");
    }
}

#[test]
fn a_lead_plans_every_level_as_the_finishing_pass_does() {
    // #7362's lead on the ladder: every level plans the finishing ball
    // (r + 0.3), never a ball grown by the level's depth, so a lead the
    // finishing pass takes, every level takes. The skip is the stock's
    // alone there, and as sound.
    let (facets, t, skin) = (oval_tube(), tool(), blank());
    let q = params(&t, Some(1.0));
    for lead in [2.0, 5.0] {
        let c = AxisControl { lead_deg: lead, lag_deg: 0.0, max_tilt_deg: Some(60.0) };
        let path = rotary_flow_ladder(&oval_pair(), &facets, Some(&skin), &stated_axis(), &q, &c, LEAVE, &ladder())
            .unwrap_or_else(|e| panic!("lead {lead}: the ladder plans: {e}"));
        assert!(path.notes.iter().any(|n| n.contains("5 levels")), "lead {lead}: {:?}", path.notes);
        // Under a lead a pose reads the travel, so the centres alone do
        // not say a level retraces the one above; #7574: the moves do -
        // each level below the top skips the moves a level above cut,
        // tips and poses bit for bit. The blank is round, so nothing is
        // outside it: the top level skips nothing.
        let skips: Vec<&String> = path.notes.iter().filter(|n| n.contains("air moves")).collect();
        assert_eq!(skips.len(), 5, "lead {lead}: {:?}", path.notes);
        assert!(skips[0].contains("level 1 of 5") && skips[0].contains("skipped 0 air"), "lead {lead}: {skips:?}");
        assert!(skips[1..].iter().all(|n| !n.contains("skipped 0 air")), "lead {lead}: a level re-cut the one above: {skips:?}");
        for (i, (kind, a, b)) in cuts(&path).into_iter().enumerate() {
            if kind == MoveKind::Rapid {
                assert!(!meets_blank(a, b, &skin, -1e-6), "lead {lead}: move {i}: a rapid crosses the blank");
            } else if kind == MoveKind::Feed && !radial(a, b) {
                assert!(meets_blank(a, b, &skin, 0.01), "lead {lead}: move {i} lies wholly in air");
            }
        }
    }
}

#[test]
fn the_links_clear_the_stock_where_it_sets_their_height() {
    // The blank (10.5 + ball 2 = 12.5) stands above the part's reach
    // (10 + 2 + 0.3 = 12.3) and the user's own 12 mm cylinders: only the
    // stock's term keeps the links out of it.
    let (facets, t, skin) = (oval_tube(), tool(), blank());
    let mut q = params(&t, Some(1.0));
    q.clearance = 12.0;
    q.retract = None;
    let lv = rotary_flow_levels(&oval_pair(), &facets, Some(&skin), &stated_axis(), &q, &quiet(), LEAVE, &ladder())
        .expect("the oval ladder plans");
    assert!(lv.hop >= BLANK_R + BALL_R, "the links ride {:.4}, inside the blank's reach", lv.hop);
    let path = rotary_flow_ladder(&oval_pair(), &facets, Some(&skin), &stated_axis(), &q, &quiet(), LEAVE, &ladder())
        .expect("the oval ladder plans");
    let mut rapids = 0;
    for (i, (kind, a, b)) in cuts(&path).into_iter().enumerate() {
        if kind == MoveKind::Rapid {
            rapids += 1;
            assert!(!meets_blank(a, b, &skin, -1e-6), "move {i}: a rapid crosses the blank: {a:?} -> {b:?}");
        }
    }
    assert!(rapids > 10, "{rapids} rapids");
}

#[test]
fn the_ladder_refuses_by_name() {
    let (facets, t, skin) = (oval_tube(), tool(), blank());
    let run = |q: &camcraft_motion::multiaxis::RotaryFlowParams<'_>, stock: Option<&[Triangle]>, l: Ladder| {
        rotary_flow_ladder(&oval_pair(), &facets, stock, &stated_axis(), q, &quiet(), LEAVE, &l).expect_err("refused").to_string()
    };
    let q = params(&t, Some(1.0));
    assert!(run(&q, None, ladder()).contains("a stepdown needs the setup's stock"));
    assert!(run(&q, Some(&skin), Ladder { stepdown: 1.0, max_passes: Some(4) }).contains("needs 5 levels, but max passes is 4"));
    assert!(run(&q, Some(&skin), Ladder { stepdown: -1.0, max_passes: None }).contains("stepdown must be a radial depth above 0"));
    assert!(run(&q, Some(&skin), Ladder { stepdown: 1.0, max_passes: Some(0) }).contains("max passes must be 1 or more"));
}
