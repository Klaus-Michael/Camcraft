//! The cut twin on tilted poses (#2628 S4): every tool of the twin, on
//! a 4/5-axis program of straight moves whose tool axis leans off +Z,
//! never removes more than the f64 field cut and lags it by at most
//! twice the chord margin; an upright stamp cuts bit for bit as no
//! stamp.
//! Provenance: this codebase's own f64 field cut as the reference.
//! Gate map: covers camcraft_sim::stock_sim::cut_twin.
use super::*;

/// `m` with the tool axis `a` (not unit: the engines normalize it).
fn posed(m: Move, a: [f64; 3]) -> Move {
    Move { axis: Some(a), ..m }
}

/// The program of `program()` on four poses: a 30 degree lean in Y, a
/// compound A/B lean, a lean of 60 degrees toward -X, and one that is
/// a hair off +Z (the near-upright projection) - plus a rapid.
pub(super) fn tilted_program() -> Vec<Move> {
    let leans = [[0.0, 0.5, 0.866], [0.35, -0.3, 0.89], [-0.866, 0.0, 0.5], [1e-4, -2e-4, 1.0]];
    let mut out = Vec::new();
    for (n, m) in program().into_iter().enumerate() {
        out.push(if m.kind == MoveKind::Rapid { m } else { posed(m, leans[n % leans.len()]) });
    }
    // a lean along the move and one across it, on the same level feed
    out.push(posed(feed(p(3.0, 9.0, 6.0), p(13.0, 9.0, 6.0)), [0.6, 0.0, 0.8]));
    out.push(posed(feed(p(3.0, 6.0, 6.5), p(13.0, 6.0, 6.5)), [0.0, -0.6, 0.8]));
    out
}

/// The extra lag `parity_on` allows a tilted program, from the moves'
/// own reach: the twin's margin is TWIN_ULPS (32) plus TWIN_TILT_ULPS
/// (16) epsilons of the tile scale (reach + r + flank + 8 cells, the
/// tool sizes here under 17 mm); the lag is at most twice it, and
/// `parity_on` already allows 96 epsilons of 64 mm.
fn tilt_slack(moves: &[Move]) -> f32 {
    let reach = moves
        .iter()
        .flat_map(|m| [m.from, m.to])
        .fold(0.0f64, |r, p| r.max(p.x.abs()).max(p.y.abs()).max(p.z.abs()));
    let scale = (reach + 17.0 + 8.0 * 0.7) as f32;
    (96.0 * scale.max(64.0) - 96.0 * 64.0 + 48.0 * scale) * f32::EPSILON
}

#[test]
fn every_twin_never_removes_more_than_the_f64_cut_of_a_tilted_program() {
    let moves = tilted_program();
    for tool in [BALL, FLAT, TAPER, DRILL, BULL, SHANKED] {
        parity_on(tool, &moves, tilt_slack(&moves));
    }
}

#[test]
fn a_steep_lean_on_a_plunge_and_a_ramp_keeps_the_law() {
    // the axis nearly level: the flank sweeps sideways through the block
    let moves = [
        posed(feed(p(8.0, 8.0, 9.0), p(8.0, 8.0, 4.0)), [0.97, 0.0, 0.243]),
        posed(feed(p(2.0, 3.0, 7.0), p(14.0, 12.0, 3.0)), [0.0, 0.9, 0.436]),
        posed(feed(p(4.0, 13.0, 6.0), p(12.0, 3.0, 6.0)), [-0.7, -0.7, 0.14]),
    ];
    for tool in [BALL, FLAT, TAPER, DRILL, BULL, SHANKED] {
        parity_on(tool, &moves, tilt_slack(&moves));
    }
}

#[test]
fn an_upright_stamp_cuts_bit_for_bit_as_no_stamp() {
    let (_, meta) = block();
    let plain = program();
    let stamped: Vec<Move> = plain.iter().map(|m| posed(*m, [0.0, 0.0, 2.0])).collect();
    for tool in [BALL, FLAT, TAPER, DRILL, BULL, SHANKED] {
        let a = twin_cut(&plain, &tool, &meta).expect("the plain cut");
        let b = twin_cut(&stamped, &tool, &meta).expect("the stamped cut");
        let same = a.iter().zip(&b).all(|(x, y)| x.to_bits() == y.to_bits());
        assert!(same, "{tool:?}: an upright stamp changed the cut");
    }
}

#[test]
fn a_level_axis_and_an_axis_along_a_grid_axis_keep_the_law() {
    // the tool lies flat (90 degrees off +Z) along X and Y, both ways,
    // with the tip 1 mm inside each side, cutting inward
    let moves = [
        posed(feed(p(1.0, 4.0, 4.0), p(1.0, 12.0, 4.0)), [1.0, 0.0, 0.0]),
        posed(feed(p(15.0, 3.0, 5.0), p(15.0, 13.0, 3.0)), [-1.0, 0.0, 0.0]),
        posed(feed(p(4.0, 1.0, 6.0), p(12.0, 1.0, 6.0)), [0.0, 1.0, 0.0]),
        posed(feed(p(3.0, 15.0, 4.5), p(13.0, 15.0, 4.5)), [0.0, -1.0, 0.0]),
    ];
    // the wide V-bit is 3 mm long along its axis, so a level pass leaves
    // few cells 1 mm deep; the upright program in the same batch keeps
    // `parity_on`'s fixture floor, and every texel is still compared
    let moves: Vec<Move> = moves.into_iter().chain(program()).collect();
    for tool in [BALL, FLAT, TAPER, DRILL, BULL, SHANKED] {
        parity_on(tool, &moves, tilt_slack(&moves));
    }
}

#[test]
fn a_move_along_its_own_tilted_axis_keeps_the_law() {
    // a tilted plunge and retract: the shanked ball's parallelogram is
    // degenerate (the chord lies along the shank), its edge branch answers
    let u = [0.0, 0.6, 0.8];
    let moves = [
        posed(feed(p(8.0, 2.0 + 0.6 * 6.0, 2.0 + 0.8 * 6.0), p(8.0, 2.0, 2.0)), u),
        posed(feed(p(4.0, 9.0, 3.0), p(4.0 + 0.48 * 5.0, 9.0 - 0.36 * 5.0, 3.0 + 0.8 * 5.0)), [0.48, -0.36, 0.8]),
    ];
    for tool in [BALL, FLAT, TAPER, DRILL, BULL, SHANKED] {
        parity_on(tool, &moves, tilt_slack(&moves));
    }
}

#[test]
fn a_long_tilted_move_far_past_the_tile_keeps_the_law() {
    // a 320 mm pass across the 16 mm block: the tile-relative reach is
    // large, so the margin grows with it and the lag bound follows
    let moves = [
        posed(feed(p(-150.0, 8.0, 5.0), p(170.0, 8.5, 5.0)), [0.6, 0.0, 0.8]),
        posed(feed(p(6.0, -140.0, 6.0), p(7.0, 160.0, 3.0)), [0.0, -0.5, 0.866]),
    ];
    for tool in [BALL, FLAT, TAPER, DRILL, BULL, SHANKED] {
        parity_on(tool, &moves, tilt_slack(&moves));
    }
}
