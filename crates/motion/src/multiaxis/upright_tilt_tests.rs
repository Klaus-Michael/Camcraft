//! The holder tilt's laws on a made-up wall: an upright path the holder
//! never meets comes back as it went in; beside a wall the tool leans
//! the least that clears, about the ball's centre; a lean turns off a
//! wall the ball is touching; the lean eases at the rate; and a wall
//! no lean inside the cap clears refuses by name. The #5633 review's
//! three classes are pinned at the end: the turn out of air, the run's
//! start point, and the rate of the whole axis.

use crate::cl::{Move, MoveKind, Toolpath};
use crate::geometry::{Point3, Triangle};

use super::super::avoid::{flute_hits_at, shank_hits_at, Shank};
use super::super::stamp::Station;
use super::super::stamp_emit::{emit, Swing};
use super::search::Refusal;
use super::{judged, pose_of, pose_run, stations, upright_tilt, upright_touch, LEAN_RATE, RATE};

const R: f64 = 5.98;
const INSET: f64 = 0.02;
const TOOL: Shank = Shank { flute_len: 9.0, shank_r: 6.0, shank_len: 36.0, holder_r: 22.0, holder_len: 35.0 };

fn p(x: f64, y: f64, z: f64) -> Point3 {
    Point3::new(x, y, z)
}

fn rect(a: Point3, b: Point3, c: Point3, d: Point3) -> [Triangle; 2] {
    [Triangle::new(a, b, c), Triangle::new(a, c, d)]
}

/// The floor the ball rests on (z = 0) and a wall standing at `wall_y`,
/// facing the cut, tall enough to meet the holder.
fn floor_and_wall(wall_y: f64) -> Vec<Triangle> {
    let mut f = rect(p(-100.0, -60.0, 0.0), p(100.0, -60.0, 0.0), p(100.0, wall_y, 0.0), p(-100.0, wall_y, 0.0)).to_vec();
    f.extend(rect(p(-100.0, wall_y, 0.0), p(100.0, wall_y, 0.0), p(100.0, wall_y, 150.0), p(-100.0, wall_y, 150.0)));
    f
}

/// A path of tips: a rapid in, the moves through `pts`, a rapid out.
fn path(pts: &[Point3]) -> Toolpath {
    let above = |q: Point3| p(q.x, q.y, 30.0);
    let mut m = vec![Move::new(MoveKind::Rapid, above(pts[0]), pts[0], None)];
    m.extend(pts.windows(2).map(|w| Move::new(MoveKind::Feed, w[0], w[1], Some(1000.0))));
    m.push(Move::new(MoveKind::Rapid, pts[pts.len() - 1], above(pts[pts.len() - 1]), None));
    Toolpath::new(m)
}

fn clear(c: Point3, a: [f64; 3], facets: &[Triangle]) -> bool {
    let boxes: Vec<[f64; 6]> = facets
        .iter()
        .map(|f| {
            [
                f.a.x.min(f.b.x.min(f.c.x)),
                f.a.y.min(f.b.y.min(f.c.y)),
                f.a.z.min(f.b.z.min(f.c.z)),
                f.a.x.max(f.b.x.max(f.c.x)),
                f.a.y.max(f.b.y.max(f.c.y)),
                f.a.z.max(f.b.z.max(f.c.z)),
            ]
        })
        .collect();
    let fat = judged(&TOOL, R, INSET);
    !shank_hits_at(c, a, R, &fat, facets, &boxes) && !flute_hits_at(c, a, R, TOOL.flute_len, INSET, facets, &boxes)
}

/// The ball centre a posed move ends on: its tip plus `r` along its pose.
fn centre(m: &Move) -> Point3 {
    let a = m.axis.unwrap_or([0.0, 0.0, 1.0]);
    p(m.to.x + R * a[0], m.to.y + R * a[1], m.to.z + R * a[2])
}

fn lean_deg(a: [f64; 3]) -> f64 {
    a[2].clamp(-1.0, 1.0).acos().to_degrees()
}

#[test]
fn an_upright_path_the_holder_never_meets_comes_back_as_it_went_in() {
    let base = path(&[p(-20.0, -20.0, 0.0), p(20.0, -20.0, 0.0)]);
    let out = upright_tilt(&base, &floor_and_wall(30.0), R, &TOOL, 30.0, INSET).unwrap();
    assert_eq!(out, base);
}

#[test]
fn beside_a_wall_the_tool_leans_the_least_that_clears_about_the_ball_centre() {
    let facets = floor_and_wall(30.0);
    // In from the open side, where the tool stands upright, then along the wall.
    let tips = [p(-20.0, -20.0, 0.0), p(-20.0, 15.0, 0.0), p(20.0, 15.0, 0.0)];
    let out = upright_tilt(&path(&tips), &facets, R, &TOOL, 30.0, INSET).unwrap();
    let along_wall = |m: &&Move| m.kind != MoveKind::Rapid && m.to.z < 1.0 && (centre(m).y - 15.0).abs() < 1e-6;
    let cuts: Vec<&Move> = out.moves.iter().filter(along_wall).collect();
    assert!(cuts.len() >= 40, "the cut is posed station by station: {}", cuts.len());
    for m in cuts {
        let a = m.axis.expect("a leaned path states every pose");
        let c = centre(m);
        assert!((c.y - 15.0).abs() < 1e-9 && (c.z - R).abs() < 1e-9, "the ball keeps the plan's centre: {c:?}");
        assert!(a[0].abs() < 1e-9 && a[1] < 0.0, "it leans straight away from the wall: {a:?}");
        let t = lean_deg(a);
        assert!(clear(c, a, &facets), "the pose clears at {t:.2} deg");
        assert!(!clear(c, pose_of(t - 0.5, -90f64.to_radians()), &facets), "{t:.2} deg is within half a degree of the least");
    }
}

#[test]
fn a_lean_turns_off_a_wall_the_ball_is_touching() {
    // A wall the ball rides, facing away from the holder's wall: a lean
    // straight away from the holder's wall would swing the flute into it.
    let n = {
        let (x, y) = (-0.87f64, 0.49f64);
        let l = x.hypot(y);
        p(x / l, y / l, 0.0)
    };
    let w = p(n.y, -n.x, 0.0);
    let c0 = p(0.0, 15.0, R);
    let at = |s: f64, z: f64| p(c0.x - R * n.x + s * w.x, c0.y - R * n.y + s * w.y, z);
    let mut facets = floor_and_wall(30.0);
    // As tall as the flute and the shank's foot, under the holder's column
    // (the verifier's law (c) stands the holder in a vertical column).
    facets.extend(rect(at(-40.0, -5.0), at(40.0, -5.0), at(40.0, 15.0), at(-40.0, 15.0)));
    // In along the wall the ball rides, from where the tool stands upright.
    let tips = [-22.0, -2.0, 2.0].map(|s| p(c0.x + s * w.x, c0.y + s * w.y, 0.0));
    let out = upright_tilt(&path(&tips), &facets, R, &TOOL, 30.0, INSET).unwrap();
    let cuts: Vec<&Move> = out.moves.iter().filter(|m| m.kind != MoveKind::Rapid && m.to.z < 1.0).collect();
    assert!(cuts.iter().any(|m| m.axis.is_some_and(|a| lean_deg(a) > 1.0)), "the holder's wall made it lean");
    for m in cuts {
        let a = m.axis.unwrap_or([0.0, 0.0, 1.0]);
        if lean_deg(a) > 1e-6 {
            assert!(a[1] < 0.0, "away from the holder's wall: {a:?}");
        }
        assert!(a[0] * n.x + a[1] * n.y >= -1e-9, "never toward the wall the ball rides: {a:?}");
        assert!(clear(centre(m), a, &facets));
    }
}

#[test]
fn the_lean_eases_at_the_rate_along_the_cut() {
    let facets = floor_and_wall(30.0);
    let tips = [p(-20.0, -20.0, 0.0), p(-20.0, 15.0, 0.0), p(20.0, 15.0, 0.0)];
    let out = upright_tilt(&path(&tips), &facets, R, &TOOL, 30.0, INSET).unwrap();
    let mut prev: Option<(Point3, [f64; 3])> = None;
    let mut widest = 0.0f64;
    for m in out.moves.iter().filter(|m| m.kind != MoveKind::Rapid && m.to.z < 1.0) {
        let (c, a) = (centre(m), m.axis.expect("posed"));
        assert!(clear(c, a, &facets));
        widest = widest.max(lean_deg(a));
        if let Some((pc, pa)) = prev {
            let d = c - pc;
            let turn = (pa[0] * a[0] + pa[1] * a[1] + pa[2] * a[2]).clamp(-1.0, 1.0).acos().to_degrees();
            assert!(turn <= RATE * d.dot(d).sqrt() + 1e-6, "turned {turn:.3} deg over {:.3} mm", d.dot(d).sqrt());
        }
        prev = Some((c, a));
    }
    assert!(widest > 5.0, "the wall made it lean: {widest:.2}");
}

#[test]
fn a_wall_no_lean_inside_the_cap_clears_refuses_by_name() {
    let err = upright_tilt(&path(&[p(-20.0, 15.0, 0.0), p(20.0, 15.0, 0.0)]), &floor_and_wall(20.0), R, &TOOL, 10.0, INSET)
        .unwrap_err()
        .to_string();
    assert!(err.contains("holder touches the part at move 1") && err.contains("10 deg"), "{err}");
}

#[test]
fn the_reach_judge_names_the_first_move_whose_holder_meets_a_wall_and_passes_one_it_clears() {
    // Upright beside the 150 tall wall at y 30: the holder (judged 23 wide of the axis) reaches it from the ball
    // 15 away, not from one 2 away from the middle (28 off the wall); the shank (judged 5.96) reaches neither.
    let near = path(&[p(-20.0, -2.0, 0.0), p(20.0, -2.0, 0.0), p(20.0, 15.0, 0.0)]);
    assert_eq!(upright_touch(&near, &floor_and_wall(30.0), R, &TOOL, INSET), Ok(Some((2, "holder"))));
    let far = path(&[p(-20.0, -2.0, 0.0), p(20.0, -2.0, 0.0)]);
    assert_eq!(upright_touch(&far, &floor_and_wall(30.0), R, &TOOL, INSET), Ok(None));
    // A shank wider than the ball meets the wall first, and is named.
    let wide = Shank { shank_r: 9.0, ..TOOL };
    assert_eq!(upright_touch(&path(&[p(0.0, 22.0, 0.0), p(5.0, 22.0, 0.0)]), &floor_and_wall(30.0), R, &wide, INSET), Ok(Some((1, "shank"))));
}

/// A run whose climbs chain station to station: each climb, eased on,
/// lifts the next station into a lean that touches, so the poses settle
/// only after as many rounds as the chain is long - more than the eight
/// a fixed count of rounds allowed, which refused the run at its first
/// station. Station 0 needs 20.5 deg; station k touches in a band just
/// above where its neighbour's climb eases it.
#[test]
fn a_long_chain_of_climbs_settles_and_a_refusal_names_its_own_station() {
    let lean = |a: [f64; 3]| a[2].clamp(-1.0, 1.0).acos().to_degrees();
    let band = |k: usize| {
        let e = 20.5 - LEAN_RATE * k as f64;
        (e + 0.25 * (k as f64 - 1.0) - 0.1, e + 0.25 * (k as f64 - 1.0) + 0.2)
    };
    let clear = |c: Point3, a: [f64; 3]| {
        let (k, t) = (c.x.round() as usize, lean(a));
        match k {
            0 => t >= 20.4,
            1..=11 => !(band(k).0 < t && t < band(k).1),
            _ => true,
        }
    };
    let st: Vec<Station> = (0..14)
        .map(|k| {
            let q = p(k as f64, 0.0, R);
            Station { kind: MoveKind::Feed, feed: Some(1000.0), from: q, to: q, mv: k }
        })
        .collect();
    let (mut theta, mut bearing) = (vec![0.0; st.len()], vec![f64::NAN; st.len()]);
    pose_run(&st, &clear, 30.0, &mut theta, &mut bearing).unwrap_or_else(|k| panic!("refused at station {k:?}: {theta:?}"));
    for (k, s) in st.iter().enumerate() {
        assert!(theta[k] <= 0.0 || clear(s.to, pose_of(theta[k], bearing[k])), "station {k} leans {} into a touch", theta[k]);
    }
    // The chain reached its far end: station 11 climbed out of its band.
    assert!(theta[11] >= band(11).1, "station 11 settled at {}: {theta:?}", theta[11]);

    // A station whose touch reaches the cap refuses as itself, not as the run's first.
    let capped = |c: Point3, a: [f64; 3]| if c.x.round() as usize == 5 { lean(a) <= band(5).0 } else { clear(c, a) };
    let (mut theta, mut bearing) = (vec![0.0; st.len()], vec![f64::NAN; st.len()]);
    assert_eq!(pose_run(&st, &capped, 30.0, &mut theta, &mut bearing), Err(Refusal::Touch(5)));
}

/// #5633 review, reorientation clearance: a lean that arrives from air
/// turns about the ball's centre, so the ball never dips (about the tip,
/// a 12 deg swing put it 0.131 under the floor); every pose of the turn
/// is judged, and one that touches refuses.
#[test]
fn a_lean_from_air_turns_about_the_ball_centre_and_a_turn_that_touches_refuses() {
    let base = path(&[p(-20.0, 15.0, 0.0), p(20.0, 15.0, 0.0)]);
    let st = stations(&base, R);
    let lean = pose_of(12.0, -90f64.to_radians());
    let poses: Vec<Option<[f64; 3]>> = st.iter().enumerate().map(|(k, _)| (k > 0).then_some(lean)).collect();
    let kinds: Vec<MoveKind> = st.iter().map(|s| s.kind).collect();
    let vias = vec![None; st.len()];
    let free = |_: Point3, _: [f64; 3]| true;
    let out = emit(&base, &st, &poses, &kinds, &vias, R, &Swing::AboutBall(&free)).unwrap();
    let swing: Vec<&Move> = out.moves.iter().take_while(|m| m.kind == MoveKind::Rapid).skip(1).collect();
    assert!(swing.len() >= 2, "the turn is posted in steps: {swing:?}");
    for m in &swing {
        let c = centre(m);
        assert!((c - p(-20.0, 15.0, R)).dot(c - p(-20.0, 15.0, R)).sqrt() < 1e-9, "the ball centre holds: {c:?}");
    }
    let last = swing.last().and_then(|m| m.axis).unwrap_or([0.0, 0.0, 1.0]);
    assert!((last[0] * lean[0] + last[1] * lean[1] + last[2] * lean[2] - 1.0).abs() < 1e-12, "it ends in the lean");
    for m in &out.moves {
        assert!(centre(m).z - R >= -1e-9, "the ball never dips under the floor: {:?}", centre(m));
    }
    // A pose half way through the turn touches: the turn refuses by name.
    let mid = |_: Point3, a: [f64; 3]| !(4.0..8.0).contains(&lean_deg(a));
    let err = emit(&base, &st, &poses, &kinds, &vias, R, &Swing::AboutBall(&mid)).unwrap_err().to_string();
    assert!(err.contains("cannot turn the tool into its lean before move 1"), "{err}");
    // On the part, the upright holder stands in the wall where the cut
    // starts, so no turn into the lean is clear: the tilt refuses.
    let err = upright_tilt(&base, &floor_and_wall(30.0), R, &TOOL, 30.0, INSET).unwrap_err().to_string();
    assert!(err.contains("approach from clear air"), "{err}");
}

/// #5633 review, omitted run boundary: a run's first station is judged
/// at the run's start too, in the pose it starts in.
#[test]
fn a_run_is_judged_at_its_start_point() {
    let facets = floor_and_wall(30.0);
    let boxes: Vec<[f64; 6]> = super::boxes_of(&facets);
    let judge = |tool: Shank| {
        let fat = judged(&tool, R, INSET);
        let (facets, boxes) = (&facets, &boxes);
        move |c: Point3, a: [f64; 3]| {
            !shank_hits_at(c, a, R, &fat, facets, boxes) && !flute_hits_at(c, a, R, tool.flute_len, INSET, facets, boxes)
        }
    };
    let one = |from: Point3, to: Point3| [Station { kind: MoveKind::Feed, feed: Some(1000.0), from, to, mv: 1 }];
    // The holder (judged 23 wide of the axis) stands 0.5 inside the wall
    // at the start and 0.5 clear of it at the end: the start alone asks
    // for the lean, and the lean clears the start.
    let ok = judge(TOOL);
    let (from, to) = (p(0.0, 7.5, R), p(0.0, 6.5, R));
    assert!(!ok(from, [0.0, 0.0, 1.0]) && ok(to, [0.0, 0.0, 1.0]), "the case: only the start touches upright");
    let (mut theta, mut bearing) = ([0.0], [f64::NAN]);
    pose_run(&one(from, to), &ok, 30.0, &mut theta, &mut bearing).unwrap();
    assert!(theta[0] > 0.0, "the start asks for a lean: {theta:?}");
    assert!(ok(from, pose_of(theta[0], bearing[0])) && ok(to, pose_of(theta[0], bearing[0])), "the lean clears both");
    // The review's case: a shank wider than the ball 0.5 inside the wall
    // at the start, clear at the end. Over the floor no lean clears that
    // shank, so the run refuses at its first station - it used to pass
    // upright, unjudged, and the path came back unchanged.
    let wide = judge(Shank { flute_len: 9.0, shank_r: 9.0, shank_len: 36.0, holder_r: 0.0, holder_len: 0.0 });
    let (from, to) = (p(0.0, 21.5, R), p(0.0, 20.5, R));
    assert!(!wide(from, [0.0, 0.0, 1.0]) && wide(to, [0.0, 0.0, 1.0]), "the case: only the start touches upright");
    let (mut theta, mut bearing) = ([0.0], [f64::NAN]);
    assert_eq!(pose_run(&one(from, to), &wide, 30.0, &mut theta, &mut bearing), Err(Refusal::Touch(0)));
    let tool = Shank { flute_len: 9.0, shank_r: 9.0, shank_len: 36.0, holder_r: 0.0, holder_len: 0.0 };
    let base = path(&[p(0.0, 21.5, 0.0), p(0.0, 20.5, 0.0)]);
    assert!(upright_tilt(&base, &facets, R, &tool, 30.0, INSET).is_err(), "never back unchanged");
}

/// #5633 review, orientation rate: two stations 1 mm apart, the first
/// clear only leaning 20 deg toward +X, the second only 20 deg toward
/// -X. Their leans are equal, but the axis turns 40 deg in 1 mm: refused.
#[test]
fn the_rate_bounds_the_whole_axis_turn_not_only_the_lean() {
    let side = 20f64.to_radians().sin();
    let ok = |c: Point3, a: [f64; 3]| if c.x < 0.5 { a[0] >= side } else { a[0] <= -side };
    let st: Vec<Station> = (0..2)
        .map(|k| {
            let q = p(k as f64, 0.0, R);
            Station { kind: MoveKind::Feed, feed: Some(1000.0), from: q, to: q, mv: 1 }
        })
        .collect();
    let (mut theta, mut bearing) = (vec![0.0; 2], vec![f64::NAN; 2]);
    assert_eq!(pose_run(&st, &ok, 30.0, &mut theta, &mut bearing), Err(Refusal::Rate(1)));
}

/// #5634 review, sample coverage: a thin plate stands across the middle
/// of a 1 mm feed, in the shank's band and 0.5 from both ends of the
/// feed. The stations are close enough that the shank meets it.
#[test]
fn the_reach_judge_finds_a_thin_plate_between_the_ends_of_a_move() {
    let tool = Shank { flute_len: 1.0, shank_r: 0.15, shank_len: 1.0, holder_r: 0.0, holder_len: 0.0 };
    let plate = rect(p(0.5, -0.02, 1.2), p(0.5, 0.02, 1.2), p(0.5, 0.02, 1.8), p(0.5, -0.02, 1.8)).to_vec();
    let feed = path(&[p(0.0, 0.0, 0.0), p(1.0, 0.0, 0.0)]);
    assert_eq!(upright_touch(&feed, &plate, 0.1, &tool, INSET), Ok(Some((1, "shank"))));
    // Moved 0.2 off the feed's line (0.05 past the shank), the plate is clear.
    let off = |q: Point3| p(q.x, q.y + 0.2, q.z);
    let aside: Vec<Triangle> = plate.iter().map(|t| Triangle::new(off(t.a), off(t.b), off(t.c))).collect();
    assert_eq!(upright_touch(&feed, &aside, 0.1, &tool, INSET), Ok(None));
}

/// #5634 review, tool-stack shrinkage: a tolerance wider than a small
/// cutter's radius never erases its shank. A wall 0.003 off the axis
/// meets the shank (radius 0.01) of a cutter of radius 0.01.
#[test]
fn a_tolerance_wider_than_a_small_tool_keeps_its_shank() {
    let tool = Shank { flute_len: 1.0, shank_r: 0.01, shank_len: 1.0, holder_r: 0.0, holder_len: 0.0 };
    assert!(judged(&tool, 0.01, INSET).shank_r > 0.0, "the judged band never vanishes");
    let wall = rect(p(-1.0, 0.003, 1.2), p(1.0, 0.003, 1.2), p(1.0, 0.003, 1.8), p(-1.0, 0.003, 1.8)).to_vec();
    let feed = path(&[p(0.0, 0.0, 0.0), p(0.1, 0.0, 0.0)]);
    assert_eq!(upright_touch(&feed, &wall, 0.01, &tool, INSET), Ok(Some((1, "shank"))));
}

/// #7207: the holder tilt rebuilds its path through the stamp emit.
/// The base notes ride with their kinds, as every multi-axis pass
/// does: a lost note of the base stays lost coverage on the output.
#[test]
fn the_holder_tilt_keeps_the_lost_mark_of_its_base() {
    const BASE_NOTE: &str = "base: a fallback the status line must say";
    let tips = [p(-20.0, -20.0, 0.0), p(-20.0, 15.0, 0.0), p(20.0, 15.0, 0.0)];
    let mut base = path(&tips);
    base.notes = vec![BASE_NOTE.into(), "base: a second note".into()];
    base.lost = vec![BASE_NOTE.into()];
    let out = upright_tilt(&base, &floor_and_wall(30.0), R, &TOOL, 30.0, INSET)
        .expect("the wall forces a lean, so the rebuild runs");
    assert!(
        out.notes.iter().any(|n| n.starts_with("the holder tilt leans")),
        "the path leaned, so the rebuild ran: {:?}",
        out.notes
    );
    assert_eq!(
        out.notes.get(..2),
        Some(&base.notes[..]),
        "the base notes lead the output's notes: {:?}",
        out.notes
    );
    assert_eq!(out.lost, vec![BASE_NOTE.to_owned()], "the lost mark rides the holder tilt (#7207)");
}
