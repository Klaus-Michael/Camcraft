//! The cut twin's tools (#2628): the one-sided law for each tool of
//! revolution and the shanked ball, on lines and on XY arcs and
//! helices, with the lag under the f64 cut bounded by twice the chord
//! margin; a level arc keeps the sagitta budget.
//! Provenance: this codebase's own f64 field cut as the reference.
//! Gate map: covers camcraft_sim::stock_sim::cut_twin.
use super::*;

#[test]
fn the_ball_twin_never_removes_more_than_the_f64_cut() {
    parity(BALL);
}

#[test]
fn the_flat_twin_never_removes_more_than_the_f64_cut() {
    parity(FLAT);
}

#[test]
fn the_taper_twin_never_removes_more_than_the_f64_cut() {
    parity(TAPER);
}

#[test]
fn the_drill_twin_never_removes_more_than_the_f64_cut() {
    parity(DRILL);
}

#[test]
fn the_bull_twin_never_removes_more_than_the_f64_cut() {
    parity(BULL);
}

#[test]
fn the_shanked_twin_never_removes_more_than_the_f64_cut() {
    parity(SHANKED);
}

#[test]
fn the_shanked_twin_stays_accurate_on_a_near_vertical_plunge() {
    let moves = [
        feed(p(4.0, 5.0, 9.0), p(4.0001, 5.0001, 2.5)),
        feed(p(11.0, 6.0, 8.5), p(11.001, 6.0002, 3.0)),
        feed(p(7.5, 11.5, 9.0), p(7.5, 11.50002, 2.0)),
    ];
    parity_on(SHANKED, &moves, 0.0);
}

/// The largest arc margin (`TwinChord::extra`) of the twin's chords
/// for `moves`: the lag under the true arc is at most twice it.
pub(super) fn arc_slack(tool: &SdfTool, moves: &[Move]) -> f32 {
    let (_, meta) = block();
    let work = twin_work(moves, tool, &meta).expect("the work list");
    let extra = work.chords.iter().map(|c| c.extra).fold(0.0f64, f64::max);
    // the fixture's arcs are cut in pieces, each with a real margin
    assert!(work.chords.len() > moves.len() && extra > 0.0, "{} chords, extra {extra}", work.chords.len());
    // a level piece's margin is its sagitta, at most the budget
    assert!(work.chords.iter().all(|c| c.extra >= 0.0), "a negative margin");
    (2.0 * extra) as f32
}

#[test]
fn the_ball_twin_never_removes_more_than_the_f64_cut_of_an_arc() {
    let moves = arc_program();
    parity_on(BALL, &moves, arc_slack(&BALL, &moves));
}

#[test]
fn the_flat_twin_never_removes_more_than_the_f64_cut_of_an_arc() {
    let moves = arc_program();
    parity_on(FLAT, &moves, arc_slack(&FLAT, &moves));
}

/// #2628: the arc margin bounds a pose's offset in the plane, which
/// holds for every upright tool, so the other tools cut arcs too.
#[test]
fn the_other_twins_never_remove_more_than_the_f64_cut_of_an_arc() {
    let moves = arc_program();
    for tool in [TAPER, DRILL, BULL, SHANKED] {
        parity_on(tool, &moves, arc_slack(&tool, &moves));
    }
}

/// A level arc's pieces keep the sagitta budget: their margin is at
/// most `ARC_TWIN_SAG_CELLS` of a cell, and the chords end on the
/// circle at the move's own ends.
#[test]
fn a_level_arc_is_cut_as_chords_within_the_sagitta_budget() {
    let (_, meta) = block();
    let m = arc_program()[0];
    let work = twin_work(&[m], &FLAT, &meta).expect("the work list");
    let budget = ARC_TWIN_SAG_CELLS * meta.cell;
    assert!(work.chords.len() > 1, "a quarter turn of r 4 at a 0.07 mm sagitta is more than one chord");
    for c in &work.chords {
        assert!(c.extra > 0.0 && c.extra <= budget * (1.0 + 1e-9), "margin {} over the budget {budget}", c.extra);
        for q in [c.a, c.b] {
            let r = (q[0] - 8.0).hypot(q[1] - 8.0);
            assert!((r - 4.0).abs() < 1e-9 && q[2] == 5.0, "a chord end off the arc: {q:?}");
        }
    }
    let (first, last) = (work.chords[0].a, work.chords[work.chords.len() - 1].b);
    assert!((first[0] - 12.0).abs() < 1e-9 && (first[1] - 8.0).abs() < 1e-9, "starts at the move's start: {first:?}");
    assert!((last[0] - 8.0).abs() < 1e-9 && (last[1] - 12.0).abs() < 1e-9, "ends at the move's end: {last:?}");
}
