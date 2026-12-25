//! #7380: the flat-face pose law (#7344) under the radial stepdown
//! (#7470), on the stadium bar of `flat_chord` in a round blank of
//! radius 56, stepdown 4 mm. The flats stand 19.3 and 18.7 mm off the
//! axis and their ends about 26 mm, so one chord across a flat passes
//! up to 7 mm nearer the axis than its two ends. The pins:
//! - a level held outside a floor never takes the ball under that floor
//!   by more than the chord budget, read along each move (the pose
//!   blended as the controller blends it), and every feed of it poses
//!   on the station radial: it plans without the flat law;
//! - the ladder has the 10 levels the part needs: the lowest radius is
//!   read along each move, not at its ends;
//! - the last level, the finishing plan, still crosses each flat in ONE
//!   chord under the flat's own normal on every pass, cut whole;
//! - the joined program never gouges.
//!
//! Every reading is this file's own (the move's tip backed off along
//! its own pose), never the planner's stations.
//!
//! Gate map (#7380): covers camcraft_motion::multiaxis (rotary_flow,
//! rotary_flow_ladder, rotary_ladder, rotary_flow_flat) on this crate's
//! own fixtures.

use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::geometry::Triangle;
use camcraft_motion::multiaxis::{rotary_flow_ladder, rotary_flow_levels, AxisControl, Ladder, Levels};

use crate::fixture::*;
use crate::flat_chord::{blended, flat_moves, flat_params, stadium, stadium_loop, C, D, N_ARC};

const BLANK_R: f64 = 56.0;
const STEP: f64 = 4.0;

fn ladder() -> Ladder {
    Ladder { stepdown: STEP, max_passes: None }
}

fn levels() -> (Levels, Vec<Triangle>) {
    let facets = stadium(0.0, 30.0, N_ARC);
    let stock = prism(180, BLANK_R, 0.0, 30.0);
    let t = ball(D);
    let chains = vec![stadium_loop(8.0, N_ARC), stadium_loop(22.0, N_ARC)];
    let lv = rotary_flow_levels(&chains, &facets, Some(&stock), &stated_axis(), &flat_params(&t), &AxisControl::default(), 0.0, &ladder())
        .expect("the stadium's levels plan");
    (lv, facets)
}

/// The lowest radius the ball reaches on the level's moves that are
/// not rapids, on 65 points of each.
fn lowest(path: &Toolpath, r: f64) -> f64 {
    let mut low = f64::INFINITY;
    let mut prev: Option<[f64; 3]> = None;
    for m in &path.moves {
        let a1 = m.axis.or(prev).unwrap_or([0.0, 0.0, 1.0]);
        let a0 = prev.unwrap_or(a1);
        prev = Some(a1);
        if m.kind == MoveKind::Rapid {
            continue;
        }
        for k in 0..=64 {
            let c = blended(m.from, m.to, a0, a1, f64::from(k) / 64.0, r);
            low = low.min(c.x.hypot(c.y) - r);
        }
    }
    low
}

#[test]
fn a_stepdown_level_over_a_flat_stays_outside_its_floor() {
    let (lv, _) = levels();
    let r = 0.5 * D;
    let tol = flat_params(&ball(D)).tolerance.min(0.01);
    // The part needs 10 levels: 9 floors from 52 to 20, then the part.
    assert_eq!(lv.cut.len(), 10, "{:?}", lv.cut.iter().map(|(f, _)| *f).collect::<Vec<_>>());
    for (k, (floor, _)) in lv.cut.iter().enumerate() {
        let want = (k < 9).then(|| BLANK_R - STEP * (k + 1) as f64);
        assert!(floor.is_some() == want.is_some() && (floor.unwrap_or(0.0) - want.unwrap_or(0.0)).abs() < 1e-9, "level {}: {floor:?}", k + 1);
    }
    for (floor, path) in &lv.cut {
        let low = lowest(path, r);
        println!("floor {floor:?} lowest ball radius {low:.3}");
        let Some(floor) = *floor else { continue };
        // The chord budget of a held level: two held stations stand a
        // pose-turn share apart (the ball's drift `r (1 - cos)` is half
        // the tolerance), so their chord sags `(floor + r) (1 - cos)`
        // under the floor; the blended pose adds its own half.
        let budget = (floor + r) * 0.5 * tol / r + 0.5 * tol;
        assert!(low >= floor - budget, "the level held outside {floor} takes the ball to {low:.3}, past its {budget:.3} mm chord budget");
        // It plans on the radial: no feed leans off its own station.
        for m in path.moves.iter().filter(|m| m.kind == MoveKind::Feed) {
            let c = center_of(m, r).expect("a 4-axis pose");
            let a = m.axis.expect("a 4-axis pose");
            let lean = (c.x * a[1] - c.y * a[0]).abs() / c.x.hypot(c.y);
            assert!(lean < 1e-9 && c.x * a[0] + c.y * a[1] > 0.0, "a feed of the level held outside {floor} leans {lean} off the radial");
        }
    }
}

#[test]
fn the_finishing_level_of_a_stepdown_crosses_each_flat_in_one_chord() {
    let (lv, _) = levels();
    let r = 0.5 * D;
    let (floor, path) = lv.cut.last().expect("levels");
    assert_eq!(*floor, None, "the last level is the finishing plan");
    let moves = flat_moves(path, r);
    let passes = path.moves.iter().filter(|m| m.kind == MoveKind::Plunge).count();
    assert!(passes >= 5, "the band holds {passes} passes");
    for flat in [1, -1] {
        let on: Vec<_> = moves.iter().filter(|m| m.0 == flat).collect();
        assert_eq!(on.len(), passes, "flat {flat}: {} chords over {passes} passes", on.len());
        for (_, i, a0, a1) in on {
            assert_eq!(a0, a1, "move {i} turns the pose over flat {flat}");
            assert!(a1[0].abs() < 1e-9 && a1[2].abs() < 1e-9 && (a1[1] - f64::from(flat)).abs() < 1e-9, "move {i} pose {a1:?}");
            let m = &path.moves[*i];
            let len = (m.to - m.from).dot(m.to - m.from).sqrt();
            assert!(len > 0.95 * 2.0 * C, "move {i} crosses {len:.3} mm of the {} mm flat", 2.0 * C);
        }
    }
}

#[test]
fn the_stepdown_program_over_the_flats_never_gouges() {
    let facets = stadium(0.0, 30.0, N_ARC);
    let stock = prism(180, BLANK_R, 0.0, 30.0);
    let t = ball(D);
    let chains = vec![stadium_loop(8.0, N_ARC), stadium_loop(22.0, N_ARC)];
    let path = rotary_flow_ladder(&chains, &facets, Some(&stock), &stated_axis(), &flat_params(&t), &AxisControl::default(), 0.0, &ladder())
        .expect("the joined program plans and the guard proves it");
    no_gouge(&path, &facets, 0.5 * D);
    no_swept_gouge(&path, &facets, 0.5 * D);
}
