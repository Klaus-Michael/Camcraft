//! Workholding on an AC table-table trunnion (#1973, milestone 2): the
//! fixed steel (the table, the trunnion bridge, the stanchions) stays
//! put while the A cradle and the C platter turn the work. Per move of
//! the track - cuts, rapid reorientations, a C unwind at the safe Z -
//! the tool is judged against the fixed steel in the machine frame, and
//! the turning steel (platter, clamps) is posed through the chain and
//! judged against the fixed steel too. The A line stands where the
//! machine file's C `offset` puts it, 40 mm over the platter centre;
//! read through the WCS origin instead, the same programs give other
//! answers (the pivot is used, never assumed at the origin).
//! Provenance: our own invented trunnion (round numbers, no machine's
//! data); rigid motion about fixed lines (Craig, "Introduction to
//! Robotics"; Rodrigues' formula); RS-274 / ISO 841 rotary addresses.
//!
//! Gate map (M4.4): covers camcraft_sim::verify (workholding, chain_steel, turning_chain).

use std::f64::consts::{FRAC_PI_2, PI, TAU};

use camcraft_sim::cl::{Move, MoveKind, Toolpath};
use camcraft_sim::fixture::FixtureBox;
use camcraft_sim::geometry::Point3;
use camcraft_sim::verify::{
    bands_vs_workholding, chain_work_hits, rapids_vs_workholding, ChainLink, ChainSpan, FixturePart, RotaryAxis,
    ToolGeom, TurningChain, Warning, Workholding,
};

fn tool() -> ToolGeom {
    ToolGeom {
        radius: 3.0,
        nose_radius: 0.0,
        flute_len: 15.0,
        shank_radius: 3.0,
        shank_len: 20.0,
        holder_radius: 10.0,
        holder_len: 30.0,
    }
}

fn b(lo: [f64; 3], hi: [f64; 3]) -> FixtureBox {
    FixtureBox { min: Point3::new(lo[0], lo[1], lo[2]), max: Point3::new(hi[0], hi[1], hi[2]) }
}

fn p(x: f64, y: f64, z: f64) -> Point3 {
    Point3::new(x, y, z)
}

/// The A cradle about +X, its line `a_z` over the platter centre (the
/// WCS origin), carrying the C platter about +Z through that centre.
/// `a_z` 40 is the machine file's C offset (0, 0, -40); 0 reads the A
/// line through the WCS origin (the pivot ignored).
fn ac(a_z: f64, track: Vec<ChainSpan>) -> TurningChain {
    TurningChain {
        links: vec![
            ChainLink { name: "A".into(), line: RotaryAxis { origin: p(0.0, 0.0, a_z), dir: [1.0, 0.0, 0.0] } },
            ChainLink { name: "C".into(), line: RotaryAxis { origin: p(0.0, 0.0, 0.0), dir: [0.0, 0.0, 1.0] } },
        ],
        track,
    }
}

/// One stretch of move `at`: the tip still, the pose turning from
/// `axis0` at joints `j0` to `axis1` at `j1`.
fn span(at: usize, tip: Point3, axis: [[f64; 3]; 2], j0: [f64; 2], j1: [f64; 2]) -> ChainSpan {
    ChainSpan { at, tip: [tip, tip], axis, joints: [j0.to_vec(), j1.to_vec()] }
}

const UP: [f64; 3] = [0.0, 0.0, 1.0];
/// The pose the A at +90 deg stands upright: the part's +Y.
const SIDE: [f64; 3] = [0.0, 1.0, 0.0];

/// The platter: 100 mm square, its top the WCS origin's plane.
fn platter() -> FixtureBox {
    b([-50.0, -50.0, -20.0], [50.0, 50.0, 0.0])
}

/// A cross member of the trunnion frame behind the cradle, standing
/// still: the platter, tilted to +A about the line 40 mm over it, swings
/// its edge into it.
fn bridge() -> FixtureBox {
    b([-10.0, 55.0, 0.0], [10.0, 75.0, 20.0])
}

/// A rapid reorientation at the tip (0, 30, 20) from upright to A `deg`.
fn reorient(deg: f64, a_z: f64) -> (Toolpath, TurningChain) {
    let tip = p(0.0, 30.0, 20.0);
    let (s, c) = deg.to_radians().sin_cos();
    // The part-frame pose the A turn stands upright: R_x(-a) * Z.
    let pose = [0.0, s, c];
    let path = Toolpath::new(vec![Move::new(MoveKind::Rapid, tip, tip, None).with_axis(pose)]);
    (path, ac(a_z, vec![span(0, tip, [UP, pose], [0.0, 0.0], [deg.to_radians(), 0.0])]))
}

#[test]
fn a_reorientation_that_swings_the_platter_into_the_bridge_is_found_by_name() {
    let names = ["bridge", "table"];
    let fixed = [bridge(), b([-200.0, -200.0, -400.0], [200.0, 200.0, -300.0])];
    let (_, chain) = reorient(90.0, 40.0);
    let hits = chain_work_hits(&[platter()], &fixed, &chain, 0.0);
    assert!(!hits.is_empty(), "the platter edge sweeps through the bridge on the way to A90");
    for h in &hits {
        assert_eq!((h.at, h.turning, names[h.fixed]), (0, 0, "bridge"), "{h:?}");
        assert_eq!(h.joints.len(), 2);
        assert!(h.joints[0] > 0.0 && h.joints[0] <= FRAC_PI_2 + 1e-9, "struck on the way: {h:?}");
    }
    // The same turn the other way (A -30) keeps the platter clear.
    let (_, away) = reorient(-30.0, 40.0);
    assert!(chain_work_hits(&[platter()], &fixed, &away, 0.0).is_empty());
    // Read about a line through the WCS origin (the pivot ignored), the
    // platter turns about its own top and never reaches the bridge.
    let (_, origin) = reorient(90.0, 0.0);
    assert!(chain_work_hits(&[platter()], &fixed, &origin, 0.0).is_empty(), "the pivot must change the answer");
}

#[test]
fn a_margin_grows_the_clearance_the_turning_steel_needs() {
    // Upright, the platter's edge stands 5 mm short of the bridge (y 50
    // against 55, the bridge seated at the platter's top plane); the A
    // turn to -30 deg only takes it away: clear at 3 mm, struck at 6.
    let (_, away) = reorient(-30.0, 40.0);
    assert!(chain_work_hits(&[platter()], &[bridge()], &away, 3.0).is_empty());
    let near = chain_work_hits(&[platter()], &[bridge()], &away, 6.0);
    assert!(!near.is_empty());
    assert!(near[0].joints[0].abs() < 0.05, "struck at the start of the turn: {near:?}");
}

#[test]
fn a_c_unwind_at_the_safe_z_sweeps_a_clamp_round_into_a_stand() {
    // A clamp on the platter's +X edge; a probe stand above the -X edge.
    // A full C turn back to zero (an unwind) starts and ends at the same
    // pose - only the turn between reaches the stand.
    let clamp = b([40.0, -5.0, 0.0], [50.0, 5.0, 15.0]);
    let stand = b([-48.0, -2.0, 10.0], [-42.0, 2.0, 30.0]);
    let tip = p(0.0, 0.0, 150.0);
    let unwind = ac(40.0, vec![span(0, tip, [UP, UP], [0.0, TAU], [0.0, 0.0])]);
    let hits = chain_work_hits(&[platter(), clamp], &[stand], &unwind, 0.0);
    assert!(!hits.is_empty(), "the clamp passes under the stand at C180");
    assert!(hits.iter().all(|h| h.turning == 1 && h.fixed == 0), "{hits:?}");
    let c = hits[0].joints[1];
    assert!((c - PI).abs() < 0.5, "struck near C180: {c}");
    // Without the C link the work never turns: nothing to find.
    let mut no_c = unwind.clone();
    no_c.links.truncate(1);
    for s in &mut no_c.track {
        for j in &mut s.joints {
            j.truncate(1);
        }
    }
    assert!(chain_work_hits(&[platter(), clamp], &[stand], &no_c, 0.0).is_empty());
}

/// A box over the cradle where the upright holder stands when the A at
/// +90 deg presents the part's +Y face (tip (0,30,20) on the part, (0,
/// 20, 70) on the machine, holder z 105..135).
fn overhead() -> FixtureBox {
    b([-5.0, 15.0, 110.0], [5.0, 25.0, 120.0])
}

/// A feed along the part's +Y face at the A90 pose.
fn side_cut(a_z: f64) -> (Toolpath, TurningChain) {
    let (t0, t1) = (p(-10.0, 30.0, 20.0), p(10.0, 30.0, 20.0));
    let path = Toolpath::new(vec![Move::new(MoveKind::Feed, t0, t1, Some(500.0)).with_axis(SIDE)]);
    let j = [FRAC_PI_2, 0.0];
    let s = ChainSpan { at: 0, tip: [t0, t1], axis: [SIDE, SIDE], joints: [j.to_vec(), j.to_vec()] };
    (path, ac(a_z, vec![s]))
}

#[test]
fn the_tool_meets_fixed_steel_where_the_trunnion_puts_it() {
    let fixed = [overhead()];
    let (path, chain) = side_cut(40.0);
    let wh = Workholding { a_turn_short: false, turning: &[], fixed: &fixed, axis: None, chain: Some(&chain) };
    let w = bands_vs_workholding(&path, &tool(), &wh, None, 0.01);
    assert_eq!(w, vec![Warning::FixtureHit { at: 0, fixture_part: FixturePart::Holder }]);
    // In the path frame the holder lies along +Y at z 20: far from it.
    let blind = Workholding { a_turn_short: false, turning: &[], fixed: &fixed, axis: None, chain: None };
    assert!(bands_vs_workholding(&path, &tool(), &blind, None, 0.01).is_empty());
    // The A line read through the origin puts the holder at y -20: clear.
    let (path0, chain0) = side_cut(0.0);
    let wh0 = Workholding { a_turn_short: false, turning: &[], fixed: &fixed, axis: None, chain: Some(&chain0) };
    assert!(bands_vs_workholding(&path0, &tool(), &wh0, None, 0.01).is_empty(), "the pivot must change the answer");
    // The same box riding the part is judged in the path frame: clear.
    let wh = Workholding { a_turn_short: false, turning: &fixed, fixed: &[], axis: None, chain: Some(&chain) };
    assert!(bands_vs_workholding(&path, &tool(), &wh, None, 0.01).is_empty());
}

#[test]
fn a_rapid_reorientation_carries_the_tool_through_fixed_steel() {
    // Upright at (0,30,20) the holder stands at x 0, y 30; at A90 it
    // stands at y 20, z 105..135 - the rapid between drives the tip on
    // the straight machine line from (0,30,20) to (0,20,70).
    let (path, chain) = reorient(90.0, 40.0);
    let fixed = [overhead()];
    let wh = Workholding { a_turn_short: false, turning: &[], fixed: &fixed, axis: None, chain: Some(&chain) };
    let r = rapids_vs_workholding(&path, &tool(), &wh, None);
    assert!(matches!(r[..], [Warning::FixtureHit { at: 0, .. }]), "{r:?}");
    // A move the track does not cover keeps its path-frame verdict.
    let bare = ac(40.0, Vec::new());
    let wh = Workholding { a_turn_short: false, turning: &[], fixed: &fixed, axis: None, chain: Some(&bare) };
    let blind = Workholding { a_turn_short: false, turning: &[], fixed: &fixed, axis: None, chain: None };
    assert_eq!(rapids_vs_workholding(&path, &tool(), &wh, None), rapids_vs_workholding(&path, &tool(), &blind, None));
}

#[test]
fn a_track_that_does_not_stand_the_tool_upright_is_not_read() {
    // Joints that leave the pose leaning on the machine are no reading
    // of a table-table trunnion: the path-frame verdict stands.
    let (path, mut chain) = side_cut(40.0);
    chain.track[0].joints = [vec![0.3, 0.0], vec![0.3, 0.0]];
    let fixed = [overhead()];
    let wh = Workholding { a_turn_short: false, turning: &[], fixed: &fixed, axis: None, chain: Some(&chain) };
    let blind = Workholding { a_turn_short: false, turning: &[], fixed: &fixed, axis: None, chain: None };
    assert_eq!(
        bands_vs_workholding(&path, &tool(), &wh, None, 0.01),
        bands_vs_workholding(&path, &tool(), &blind, None, 0.01)
    );
}

#[test]
fn a_probe_outside_the_step_middle_is_struck_only_with_the_growth() {
    // #7971 audit: the walk reads each step at its middle joints and grows
    // the reading by the travel the step encloses, so a box the middle
    // misses but the sweep reaches is still struck. A C turn of 0.008 rad
    // is one step (travel 0.402 mm, under the 0.5 mm step): the clamp's
    // +Y face is read at C 0.004, standing 0.100 mm short of the plate,
    // and the growth (0.201 mm) reaches it. The plate stands inside the
    // sweep - the turn's far end carries the face 0.400 mm round, past the
    // plate's face - so the growth catches what the middle misses; with the
    // growth zero the one reading is clear and nothing is struck. A plate a
    // further 0.2 mm out is never struck: the sweep stops short of it.
    let clamp = b([40.0, -5.0, 0.0], [50.0, 5.0, 15.0]);
    let tip = p(0.0, 0.0, 150.0);
    let chain = ac(40.0, vec![span(0, tip, [UP, UP], [0.0, 0.0], [0.0, 0.008])]);
    let near = b([40.0, 5.3, 0.0], [50.0, 6.3, 15.0]);
    let hits = chain_work_hits(&[clamp], &[near], &chain, 0.0);
    assert_eq!(hits.len(), 1, "{hits:?}");
    assert_eq!((hits[0].at, hits[0].turning, hits[0].fixed), (0, 0, 0), "{:?}", hits[0]);
    assert!((hits[0].joints[1] - 0.004).abs() < 1e-9, "struck at the step's middle: {:?}", hits[0].joints);
    let far = b([40.0, 5.5, 0.0], [50.0, 6.5, 15.0]);
    assert!(chain_work_hits(&[clamp], &[far], &chain, 0.0).is_empty(), "the sweep stops short of the far plate");
}
