//! #7479 slice B: the world proof of the level entries and lead-outs.

use super::super::rotary_offset_column::{ruled_gap, ToolColumn};
use super::{guarded, prove, sag};
use crate::approach::Approach;
use crate::cl::{Move, MoveKind, Toolpath};
use crate::geometry::{Point3, Triangle};
use crate::links::Links;
use crate::machining2d::{GenError, PocketStrategy};
use crate::machining3d::{Entry3D, Pocket3DParams};
use crate::multiaxis::axis::Axis;

const R: f64 = 1.0;

fn p3(x: f64, y: f64, z: f64) -> Point3 {
    Point3::new(x, y, z)
}

/// The standing Z axis; poses radial along +X (tip at x, centre x + R).
fn ax() -> Axis {
    Axis { origin: p3(0.0, 0.0, 0.0), dir: p3(0.0, 0.0, 1.0) }
}

fn mv(kind: MoveKind, from: Point3, to: Point3) -> Move {
    Move::new(kind, from, to, (kind != MoveKind::Rapid).then_some(100.0)).with_axis([1.0, 0.0, 0.0])
}

fn path(moves: Vec<Move>) -> Toolpath {
    Toolpath { moves, ..Toolpath::default() }
}

/// A rapid out at the clearance tip radius 10, then a descent from 10 to
/// 4 (tips) that also moves along the axis by `dz`.
fn descent(dz: f64) -> Toolpath {
    path(vec![
        mv(MoveKind::Rapid, p3(10.0, 0.0, 0.0), p3(10.0, 0.0, 0.0)),
        mv(MoveKind::Feed, p3(10.0, 0.0, 0.0), p3(4.0, 0.0, dz)),
    ])
}

/// A facet plane across the axis at station z, spanning x 0..20.
fn wall(z: f64) -> Vec<Triangle> {
    vec![
        Triangle::new(p3(0.0, -5.0, z), p3(20.0, -5.0, z), p3(20.0, 5.0, z)),
        Triangle::new(p3(0.0, -5.0, z), p3(20.0, 5.0, z), p3(0.0, 5.0, z)),
    ]
}

#[test]
fn a_descent_clear_of_the_part_is_proved() {
    assert_eq!(prove(&descent(0.0), &ax(), &wall(3.0), R, &ToolColumn::ball(R)), Ok(()));
}

#[test]
fn a_descent_that_brushes_the_part_is_refused_by_its_level() {
    // The ball sweeps within 0.5 mm of the wall at station 1.5.
    let why = prove(&descent(1.0), &ax(), &wall(1.5), R, &ToolColumn::ball(R)).expect_err("inside the ball");
    assert!(why.contains("level radius 4.000 mm") && why.contains("move 2") && why.contains("inside its"), "{why}");
}

#[test]
fn a_rise_past_the_clearance_radius_is_refused() {
    let p = path(vec![
        mv(MoveKind::Rapid, p3(10.0, 0.0, 0.0), p3(10.0, 0.0, 0.0)),
        mv(MoveKind::Feed, p3(10.0, 0.0, 0.0), p3(12.0, 0.0, 0.0)),
    ]);
    let why = prove(&p, &ax(), &[], R, &ToolColumn::ball(R)).expect_err("over the rapids cylinder");
    assert!(why.contains("clearance radius"), "{why}");
}

#[test]
fn a_cut_on_its_level_is_not_read() {
    // A move that keeps its radius is the ladder's cut, never this proof's.
    let p = path(vec![
        mv(MoveKind::Rapid, p3(10.0, 0.0, 0.0), p3(10.0, 0.0, 0.0)),
        mv(MoveKind::Feed, p3(4.0, 0.0, 0.0), p3(4.0, 0.0, 5.0)),
    ]);
    assert_eq!(prove(&p, &ax(), &wall(2.0), R, &ToolColumn::ball(R)), Ok(()));
}

#[test]
fn a_cut_drifting_off_its_level_in_steps_too_small_to_see_is_read() {
    // A flat tail leg: 1000 pieces along the axis from station 0 to 5,
    // each falling 5e-7 mm in radius (0.5 um in all), ending 0.5 mm from
    // the wall at station 5.5. Each piece alone is under a micron: the
    // run is read all the same.
    let mut moves = vec![mv(MoveKind::Rapid, p3(10.0, 0.0, 0.0), p3(10.0, 0.0, 0.0))];
    let at = |k: usize| p3(4.0005 - 5e-7 * k as f64, 0.0, 5.0 * k as f64 / 1000.0);
    moves.extend((0..1000).map(|k| mv(MoveKind::Feed, at(k), at(k + 1))));
    let why = prove(&path(moves), &ax(), &wall(5.5), R, &ToolColumn::ball(R)).expect_err("the leg ends inside the ball radius");
    assert!(why.contains("inside its"), "{why}");
}

#[test]
fn a_run_of_sub_nanometre_steps_is_read_once_it_leaves_its_radius() {
    // 4000 pieces from station 0 to 5, each falling 5e-10 mm (2 um in
    // all): no piece alone leaves its level, but the run does by about
    // its halfway point, at station 2.5, 0.5 mm from the wall at 3.
    let mut moves = vec![mv(MoveKind::Rapid, p3(10.0, 0.0, 0.0), p3(10.0, 0.0, 0.0))];
    let at = |k: usize| p3(4.000002 - 5e-10 * k as f64, 0.0, 5.0 * k as f64 / 4000.0);
    moves.extend((0..4000).map(|k| mv(MoveKind::Feed, at(k), at(k + 1))));
    let why = prove(&path(moves), &ax(), &wall(3.0), R, &ToolColumn::ball(R)).expect_err("the run leaves its radius by the wall");
    assert!(why.contains("inside its"), "{why}");
}

#[test]
fn a_turning_descent_is_read_to_its_far_end() {
    // The pose turns 30 degrees about the axis along the move: the read
    // takes ~1800 sub-chords. Only the last ones come near the wall at
    // station 2.5, 0.5 mm off the end centre; the first is 2.5 mm off.
    let (c, s) = (30f64.to_radians().cos(), 30f64.to_radians().sin());
    let p = path(vec![
        mv(MoveKind::Rapid, p3(10.0, 0.0, 0.0), p3(10.0, 0.0, 0.0)),
        Move::new(MoveKind::Feed, p3(10.0, 0.0, 0.0), p3(4.0 * c, 4.0 * s, 2.0), Some(100.0)).with_axis([c, s, 0.0]),
    ]);
    let why = prove(&p, &ax(), &wall(2.5), R, &ToolColumn::ball(R)).expect_err("the far end brushes the wall");
    assert!(why.contains("move 2") && why.contains("sweeps the ball"), "{why}");
    // The same move, clear of a wall past its reach, is proved.
    assert_eq!(prove(&p, &ax(), &wall(3.5), R, &ToolColumn::ball(R)), Ok(()));
}

#[test]
fn a_face_over_the_ball_that_the_tool_above_it_meets_is_refused() {
    // A descent along the axis, tip (10, 0, 0) -> (4, 0, 2): the ball
    // passes 2 mm under a small face at (9, 0, 2.8), but the shank above
    // the end centre (5, 0, 2), out to the clearance radius 11, passes
    // 0.8 mm under it.
    let face = vec![Triangle::new(p3(8.9, -0.1, 2.8), p3(9.1, -0.1, 2.8), p3(9.0, 0.1, 2.8))];
    let why = prove(&descent(2.0), &ax(), &face, R, &ToolColumn::ball(R)).expect_err("the shank meets the face");
    assert!(why.contains("sweeps the tool above the ball") && why.contains("move 2"), "{why}");
    // Lifted to 3.2, it clears both.
    let high = vec![Triangle::new(p3(8.9, -0.1, 3.2), p3(9.1, -0.1, 3.2), p3(9.0, 0.1, 3.2))];
    assert_eq!(prove(&descent(2.0), &ax(), &high, R, &ToolColumn::ball(R)), Ok(()));
}

fn params(entry: Entry3D) -> Pocket3DParams {
    Pocket3DParams {
        pass_start: Default::default(),
        tool_diameter: 2.0 * R,
        stepover: 0.8,
        stock_to_leave: 0.0,
        clearance_z: 20.0,
        top_z: 10.0,
        bottom_z: 0.0,
        stepdown: 1.0,
        feed: 400.0,
        plunge_feed: 100.0,
        climb: true,
        strategy: PocketStrategy::Zigzag,
        retract_z: None,
        entry,
        helix_radius: 1.0,
        optimal_load: 0.15,
        links: Links { approach: Approach::DEFAULT, ..Links::ROUGH3D },
    }
}

/// A ladder stand-in: the asked program brushes the wall at 1.5 (the
/// descent's `dz` 1); the plain one is `plain_dz`'s.
fn ladder(plain_dz: f64) -> impl Fn(&Pocket3DParams) -> Result<(Toolpath, Axis), GenError> {
    move |q| Ok((descent(if q.entry == Entry3D::Plunge { plain_dz } else { 1.0 }), ax()))
}

#[test]
fn a_refused_entry_posts_the_proved_plunge_with_a_note() {
    let got = guarded(&wall(1.5), &params(Entry3D::Ramp), &ToolColumn::ball(R), ladder(0.0)).expect("the plunge is proved");
    assert_eq!(got.moves, descent(0.0).moves, "the plain program, not the refused one");
    let note = got.notes.iter().find(|n| n.contains("every level plunges")).expect("named");
    assert!(note.contains("level radius 4.000 mm") && note.contains("inside its"), "{note}");
}

#[test]
fn a_plunge_that_fails_too_refuses_the_op_naming_both() {
    let err = guarded(&wall(1.5), &params(Entry3D::Ramp), &ToolColumn::ball(R), ladder(1.0)).expect_err("nothing proved to post");
    let msg = err.to_string();
    assert!(msg.contains("the entries were refused") && msg.contains("plunge and straight lift too"), "{msg}");
}

#[test]
fn with_only_the_plunge_asked_nothing_is_read() {
    // The brushing program is today's own: not this proof's to refuse.
    let got = guarded(&wall(1.5), &params(Entry3D::Plunge), &ToolColumn::ball(R), ladder(1.0)).expect("not read");
    assert_eq!(got.moves, descent(1.0).moves);
    assert!(got.notes.is_empty());
}

#[test]
fn a_move_is_allowed_its_own_chord_sagitta_and_never_past_the_exit_law() {
    // A move that keeps its azimuth carries no chord allowance.
    assert_eq!(sag(p3(11.0, 0.0, 0.0), p3(5.0, 0.0, 2.0), &ax()), 0.0);
    // A small turn: rc (1 - cos(dtheta / 2)) at the outer radius.
    let t = 0.05f64;
    let got = sag(p3(5.0, 0.0, 0.0), p3(4.0 * t.cos(), 4.0 * t.sin(), 1.0), &ax());
    assert!((got - 5.0 * (1.0 - (0.5 * t).cos())).abs() < 1e-15, "{got}");
    // A quarter turn would be 1.46 mm: capped at the exit's ARC_FIT_TOL.
    let got = sag(p3(5.0, 0.0, 0.0), p3(0.0, 5.0, 0.0), &ax());
    assert_eq!(got, crate::machining2d::ARC_FIT_TOL);
}

#[test]
fn a_twisted_shank_quad_stands_within_its_bound_of_its_triangles() {
    // A ruled quad twisted by half a unit at one corner: every point of it
    // is within the bound of the two triangles the read measures, and the
    // twist is not nothing.
    let q = [p3(0.0, 0.0, 0.0), p3(1.0, 0.0, 0.0), p3(1.0, 1.0, 0.5), p3(0.0, 1.0, 0.0)];
    let halves = [Triangle::new(q[0], q[1], q[2]), Triangle::new(q[0], q[2], q[3])];
    let gap = ruled_gap(q);
    let mut worst: f64 = 0.0;
    for i in 0..=40 {
        for j in 0..=40 {
            let (u, v) = (i as f64 / 40.0, j as f64 / 40.0);
            let w = [(1.0 - u) * (1.0 - v), u * (1.0 - v), u * v, (1.0 - u) * v];
            let pt = p3(
                w.iter().zip(&q).map(|(w, c)| w * c.x).sum(),
                w.iter().zip(&q).map(|(w, c)| w * c.y).sum(),
                w.iter().zip(&q).map(|(w, c)| w * c.z).sum(),
            );
            let d = halves.iter().map(|t| crate::finishing3d::seg_tri(pt, pt, t)).fold(f64::INFINITY, f64::min);
            worst = worst.max(d);
        }
    }
    assert!(worst > 0.01 && worst <= gap + 1e-12, "the ruled quad stands {worst} off its triangles, bound {gap}");
}

/// The catalog's BN-0300: a 3 mm ball on 9 mm of flute and a 4 mm shank.
fn bn0300() -> crate::tools::Tool {
    let t = crate::tools::catalog().into_iter().find(|(n, _)| *n == "BN-0300").expect("BN-0300").1;
    assert_eq!((t.diameter, t.flute_len, t.shank_d), (3.0, 9.0, 4.0), "the fixture's tool changed");
    t
}

/// A 1.5 mm ball's descent along the axis, tip (20, 0, 0) -> (14, 0, 2),
/// under a 30 mm (tip) clearance radius.
fn small_descent() -> Toolpath {
    path(vec![
        mv(MoveKind::Rapid, p3(30.0, 0.0, 0.0), p3(30.0, 0.0, 0.0)),
        mv(MoveKind::Feed, p3(20.0, 0.0, 0.0), p3(14.0, 0.0, 2.0)),
    ])
}

/// A small face at station `z` around x = `x`, square to the axis.
fn face(x: f64, z: f64) -> Vec<Triangle> {
    vec![Triangle::new(p3(x - 0.1, -0.1, z), p3(x + 0.1, -0.1, z), p3(x, 0.1, z))]
}

#[test]
fn an_overhang_between_the_ball_and_the_shank_radius_meets_the_shank() {
    // 1.75 mm off the tool's axis, at 11 mm above the tip at the move's
    // end - past the flutes: outside the 1.5 mm ball radius, inside the
    // 2 mm shank's.
    let (r, over) = (1.5, face(25.0, 3.75));
    assert_eq!(prove(&small_descent(), &ax(), &over, r, &ToolColumn::ball(r)), Ok(()), "a ball-wide column passes it");
    let why = prove(&small_descent(), &ax(), &over, r, &ToolColumn::of(&bn0300())).expect_err("the shank meets it");
    assert!(why.contains("sweeps the shank") && why.contains("move 2"), "{why}");
    // Beside the flutes (5 mm above the tip at the end) the same offset
    // is clear: the flutes are the ball's width.
    assert_eq!(prove(&small_descent(), &ax(), &face(19.0, 3.75), r, &ToolColumn::of(&bn0300())), Ok(()));
}

#[test]
fn a_stated_holder_is_read_where_it_reaches() {
    // A 10 mm holder from 13 mm above the tip (9 of flute, 4 of shank): a
    // face 4 mm off the axis at 15 mm above the tip meets it, not the shank.
    let tool = crate::tools::Tool { shank_len: 4.0, holder_d: 10.0, holder_len: 30.0, ..bn0300() };
    let why = prove(&small_descent(), &ax(), &face(29.0, 6.0), 1.5, &ToolColumn::of(&tool)).expect_err("the holder");
    assert!(why.contains("sweeps the holder"), "{why}");
    // No holder stated: the shank runs on, 2 mm, and passes the face.
    let bare = crate::tools::Tool { shank_len: 4.0, holder_d: 0.0, ..bn0300() };
    assert_eq!(prove(&small_descent(), &ax(), &face(29.0, 6.0), 1.5, &ToolColumn::of(&bare)), Ok(()));
}

#[test]
fn the_holder_starts_where_the_flutes_and_the_shank_end() {
    // A 10 mm holder from 13 mm above the tip (9 of flute, 4 of shank).
    // A face 4 mm off the axis half a millimetre above that start meets
    // it; one 3.1 mm below it clears the holder (by more than its radius
    // around the band's end) and the 2 mm shank beside it.
    let tool = crate::tools::Tool { shank_len: 4.0, holder_d: 10.0, holder_len: 30.0, ..bn0300() };
    let col = ToolColumn::of(&tool);
    // The end centre stands at (15.5, 0, 2): tip height h is x = 14 + h.
    let why = prove(&small_descent(), &ax(), &face(27.5, 6.0), 1.5, &col).expect_err("just above the holder's start");
    assert!(why.contains("sweeps the holder"), "{why}");
    assert_eq!(prove(&small_descent(), &ax(), &face(23.9, 6.0), 1.5, &col), Ok(()));
}

#[test]
fn a_column_tilted_off_the_radial_is_read_until_it_cannot_reach_the_part() {
    // The pose leans 45 degrees along the axis. A speck on the tool's own
    // line 20 mm above the end centre stands at radius 28.9, inside the
    // 30.7 mm clearance radius - past where the column, read only to the
    // clearance radius's distance (16 mm), would stop.
    let (c, s) = (std::f64::consts::FRAC_1_SQRT_2, std::f64::consts::FRAC_1_SQRT_2);
    let pose = [c, 0.0, s];
    let p = path(vec![
        Move::new(MoveKind::Rapid, p3(30.0, 0.0, 0.0), p3(30.0, 0.0, 0.0), None).with_axis(pose),
        Move::new(MoveKind::Feed, p3(20.0, 0.0, 0.0), p3(14.0, 0.0, 1.0), Some(100.0)).with_axis(pose),
    ]);
    let at = p3(14.0 + c * (R + 20.0), 0.0, 1.0 + s * (R + 20.0));
    let speck = vec![Triangle::new(p3(at.x - 0.05, -0.05, at.z), p3(at.x + 0.05, -0.05, at.z), p3(at.x, 0.05, at.z))];
    let why = prove(&p, &ax(), &speck, R, &ToolColumn::ball(R)).expect_err("the speck is on the tool");
    assert!(why.contains("sweeps the tool above the ball"), "{why}");
}

#[test]
fn a_piece_read_in_halves_is_read_in_both() {
    // The pose turns 2e-4 rad along the move (one piece): the column's
    // twist allowance (~6e-4 mm) is more than the face's 2e-4 mm reach
    // inside the 1.5 mm radius, so the read halves the piece. Only the
    // far, high part of the column meets the face.
    let (c, s) = (2e-4f64.cos(), 2e-4f64.sin());
    let p = path(vec![
        mv(MoveKind::Rapid, p3(30.0, 0.0, 0.0), p3(30.0, 0.0, 0.0)),
        Move::new(MoveKind::Feed, p3(20.0, 0.0, 0.0), p3(14.0, 0.0, 2.0), Some(100.0)).with_axis([c, s, 0.0]),
    ]);
    let why = prove(&p, &ax(), &face(25.0, 2.0 + 1.5 - 2e-4), 1.5, &ToolColumn::ball(1.5)).expect_err("its far end is inside");
    assert!(why.contains("sweeps the tool above the ball") && why.contains("move 2"), "{why}");
    // A hair farther off, the halves clear it.
    assert_eq!(prove(&p, &ax(), &face(25.0, 2.0 + 1.5 + 2e-4), 1.5, &ToolColumn::ball(1.5)), Ok(()));
}

#[test]
fn a_tool_with_no_flute_length_reads_no_band_narrower_than_its_ball() {
    // No flute length: the stated 2 mm shank would start at the ball
    // centre, narrower than the 3 mm ball. A face 1.45 mm off the axis
    // 5 mm above the tip is inside the ball's radius, so it is met.
    let tool = crate::tools::Tool { flute_len: 0.0, shank_d: 2.0, ..bn0300() };
    let why = prove(&small_descent(), &ax(), &face(19.0, 3.45), 1.5, &ToolColumn::of(&tool)).expect_err("the ball-wide shank meets it");
    assert!(why.contains("sweeps the shank"), "{why}");
}
