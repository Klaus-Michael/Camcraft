//! The dovetail head on the cut twin and the undercut op on the layer
//! playback (#2628): the one-sided law for a rounded, a sharp and a
//! large-corner head on lines and XY arcs; the head and the lifted
//! neck on the layer against the f64 `simulate_undercut`; a playback that
//! hands an undercut op to the layer, the move in flight included.
//! Provenance: this codebase's own f64 field cut as the reference.
//! Gate map: covers camcraft_sim::stock_sim::cut_twin,
//! camcraft_sim::stock_sim::layer_play and
//! camcraft_sim::stock_sim::field_undercut.
use super::tools::arc_slack;
use super::*;
use camcraft_sim::play::{FieldPlay, PlayInputs, PlayOpPlan};
use camcraft_sim::stock_sim::undercut_layer_pieces;
use camcraft_tools::undercut::{Head, Undercut};

/// A rounded head (corner 0.5) whose flank narrows to a top of 2.3.
pub(super) const DOVE: SdfTool = SdfTool::Dovetail { r: 4.0, cot: 0.5, corner: 0.5, flank: 4.0 };
/// A sharp head: the flank starts at the tip.
pub(super) const DOVE_SHARP: SdfTool = SdfTool::Dovetail { r: 4.0, cot: 0.5, corner: 0.0, flank: 4.0 };
/// A large corner: the arc runs 2.9 of the head's 3.4 mm.
const DOVE_ROUND: SdfTool = SdfTool::Dovetail { r: 5.0, cot: 0.5, corner: 2.0, flank: 3.4 };

#[test]
fn the_dovetail_twin_never_removes_more_than_the_f64_cut() {
    for tool in [DOVE, DOVE_SHARP, DOVE_ROUND] {
        parity(tool);
    }
}

#[test]
fn the_dovetail_twin_never_removes_more_than_the_f64_cut_of_an_arc() {
    let moves = arc_program();
    for tool in [DOVE, DOVE_SHARP, DOVE_ROUND] {
        parity_on(tool, &moves, arc_slack(&tool, &moves));
    }
}

/// A dovetail cutter on a neck of 2 mm radius, 6 mm long.
fn cutter() -> (Undercut, f64) {
    (Undercut { r: 4.0, height: 4.0, neck_r: 2.0, head: Head::Dove { cot: 0.5, corner_r: 0.5 } }, 6.0)
}

fn lifted(moves: &[Move], lift: f64) -> Vec<Move> {
    moves
        .iter()
        .map(|m| Move { from: p(m.from.x, m.from.y, m.from.z + lift), to: p(m.to.x, m.to.y, m.to.z + lift), ..*m })
        .collect()
}

/// The head and the neck lifted by the head height, as the layer cuts
/// them: never more removal than the f64 undercut cut, and within the
/// f32 tolerance of it.
#[test]
fn the_undercut_on_the_layer_never_removes_more_than_the_f64_undercut() {
    let (f, meta) = block();
    let (u, neck) = cutter();
    let moves = program();
    let stock = Stock::Field(f.clone());
    let pieces = undercut_layer_pieces(&moves, &u, neck, &stock).expect("the layer takes the undercut");
    let [(head_lift, head), (neck_lift, neck_tool)] = &pieces;
    assert!(*head_lift == 0.0 && matches!(head, SdfTool::Dovetail { r: 4.0, cot: 0.5, corner: 0.5, flank: 4.0 }), "the head: {pieces:?}");
    assert!(*neck_lift == 4.0 && matches!(neck_tool, SdfTool::Flat { r: 2.0, flank: 6.0 }), "the neck, one head height up: {pieces:?}");
    let n: usize = meta.dims.iter().map(|d| *d as usize).product();
    let mut got = vec![(-4.0 * meta.cap) as f32; n];
    for (lift, tool) in &pieces {
        merge_max(&mut got, &twin_cut(&lifted(&moves, *lift), tool, &meta).expect("the twin")).expect("same lattice");
    }
    let mut want = Stock::Field(f);
    want.simulate_undercut(&moves, &u, neck).expect("the f64 undercut");
    let want = pack_cut(want.field().expect("a field"), &meta);
    let cap = meta.cap as f32;
    let tol = 96.0 * f32::EPSILON * 64.0 + 1e-4;
    let mut deep = 0;
    for (n, (g, w)) in got.iter().zip(want.iter()).enumerate() {
        let (g, w) = (g.max(-cap), w.max(-cap));
        assert!(g <= w, "texel {n}: the layer removes more than the f64 undercut: {g} > {w}");
        assert!(g >= w - tol, "texel {n}: the layer lags the f64 undercut by more than {tol}: {g} < {w}");
        deep += usize::from(w >= 1.0);
    }
    assert!(deep > 200, "the fixture cuts deep: {deep}");
}

#[test]
fn a_posed_or_malformed_undercut_stays_on_the_field_by_name() {
    let (f, _) = block();
    let stock = Stock::Field(f);
    let (u, neck) = cutter();
    let mut moves = program();
    moves[0].axis = Some([0.0, 0.6, 0.8]);
    let err = undercut_layer_pieces(&moves, &u, neck, &stock).expect_err("a posed move").to_string();
    assert!(err.contains("posed moves are not modelled"), "{err}");
    let wide_neck = Undercut { neck_r: 4.0, ..u };
    let err = undercut_layer_pieces(&program(), &wide_neck, neck, &stock).expect_err("a neck as wide as the head").to_string();
    assert!(err.contains("a neck under its head"), "{err}");
}

/// A playback whose one op is the undercut of `program()` on the block.
fn undercut_play() -> FieldPlay {
    let (u, neck) = cutter();
    let op = PlayOpPlan {
        name: "Dovetail".into(),
        moves: program(),
        radius: u.r,
        ball: false,
        cone: None,
        corner: None,
        drill: false,
        rotary: None,
        lathe: None,
        undercut: Some((u, neck)),
    };
    let inputs = PlayInputs {
        stock_facets: cube(p(0.0, 0.0, 0.0), p(16.0, 16.0, 8.0)).facets.to_vec(),
        ops: vec![op],
        cell: 0.7,
        part: None,
        tol: Ok(0.01),
        rest: Vec::new(),
        clock: || std::time::Duration::ZERO,
    };
    FieldPlay::from_seed(inputs).expect("the playback builds")
}

/// The layer playback takes the undercut op (head and lifted neck) and
/// shows, at each seek and for the move in flight, the twin of both.
#[test]
fn a_playback_hands_the_undercut_op_to_the_layer() {
    let mut play = undercut_play();
    let meta = camcraft_sim::stock_sim::preview::pack_field(play.view().stock.field().expect("a field")).expect("packs").meta;
    let kept = play.set_layer(meta.clone(), cpu_layer_cutter()).expect("the layer mode");
    assert!(kept.is_empty(), "the undercut op is the layer's: {kept:?}");
    let moves = program();
    let neck = lifted(&moves, 4.0);
    let head_tool = SdfTool::Dovetail { r: 4.0, cot: 0.5, corner: 0.5, flank: 4.0 };
    let neck_tool = SdfTool::Flat { r: 2.0, flank: 6.0 };
    let both = |k: usize, sub: Option<(Move, Move)>| {
        let n: usize = meta.dims.iter().map(|d| *d as usize).product();
        let mut out = vec![(-4.0 * meta.cap) as f32; n];
        for (ms, tool, extra) in [(&moves, &head_tool, sub.map(|s| s.0)), (&neck, &neck_tool, sub.map(|s| s.1))] {
            let mut cut: Vec<Move> = ms[..k].to_vec();
            cut.extend(extra);
            if !cut.is_empty() {
                merge_max(&mut out, &twin_cut(&cut, tool, &meta).expect("the twin")).expect("same lattice");
            }
        }
        out.iter().map(|x| x.to_bits()).collect::<Vec<_>>()
    };
    for k in [1, 3, moves.len()] {
        play.seek_to(k, 0.0).expect("the seek");
        let got = play.layer_frame().expect("a frame").expect("the layer is on");
        assert_eq!(got.iter().map(|x| x.to_bits()).collect::<Vec<_>>(), both(k, None), "the layer at {k}");
    }
    let k = 3; // the long ramp, half travelled: head and neck both cut it
    play.seek_to(k, 0.5).expect("the seek");
    let got = play.layer_frame().expect("a frame").expect("the layer is on");
    let sub = (partial_move(&moves[k], 0.5).expect("a part"), partial_move(&neck[k], 0.5).expect("a part"));
    assert_eq!(got.iter().map(|x| x.to_bits()).collect::<Vec<_>>(), both(k, Some(sub)), "the move in flight");
}
