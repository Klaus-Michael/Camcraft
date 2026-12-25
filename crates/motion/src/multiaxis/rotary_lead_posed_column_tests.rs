//! The lead column's gap law (#7479 slice A, counted review of head
//! 015c1c653b, BLOCKER 2): the spans the column reads cover the tool from
//! the ball centre to the top of the holder with no stretch unread, for
//! any flute length, ball radius, stock to leave and link height; and a
//! tilted lead whose upper flute (above the link cylinder's height, below
//! the shank) meets a feature is not written.

use super::super::{rotary_lead_posed, Axis, MoveKind, RotaryLead, Toolpath};
use super::*;
use crate::cl::Move;
use crate::geometry::Triangle;

fn p3(x: f64, y: f64, z: f64) -> Point3 {
    Point3::new(x, y, z)
}

fn tool(radius: f64, flute_len: f64, shank_radius: f64) -> Cutter {
    Cutter { radius, corner_r: radius, tip_angle: 0.0, flute_len, shank_radius, shank_len: 30.0, holder_radius: 10.0, holder_len: 40.0, body: None, neck: None, undercut: None, pilot: None, outline: None }
}

#[test]
fn the_column_leaves_no_stretch_unread_for_any_tool_or_link_height() {
    for r in [0.25, 1.0, 3.0, 6.0] {
        for flute_len in [0.1, 0.5, 2.0, 12.0, 15.0, 40.0] {
            for s in [0.0, 0.3, 1.0] {
                for ball_top in [-5.0, 0.0, 0.5, 2.0, 7.0, 14.0, 60.0, 200.0] {
                    let c = tool(r, flute_len, r * 0.8);
                    let got = spans(r, s, &c, ball_top);
                    assert!(uncovered(&got).is_empty(), "r {r} flute {flute_len} s {s} top {ball_top}: {got:?}");
                    let low = got.iter().map(|x| x.0.0).fold(f64::INFINITY, f64::min);
                    let high = got.iter().map(|x| x.0.1).fold(0.0, f64::max);
                    assert!(low <= 0.0, "the column starts at the centre: {got:?}");
                    let holder_top = c.flute_len + c.shank_len + c.holder_len - r;
                    assert!(high >= holder_top.max(ball_top) - 1e-9, "it reaches the holder top: {got:?}");
                    // The flute is read at its radius grown by s over all of
                    // its length, whatever the link height.
                    assert!(
                        got.iter().any(|x| x.2 == "flute" && x.0.0 <= 0.0 && x.0.1 >= flute_len - r - 1e-12 && (x.1 - (r + s)).abs() < 1e-12),
                        "{got:?}"
                    );
                }
            }
        }
    }
}

#[test]
fn a_shank_band_that_does_not_read_leaves_no_gap_in_the_column() {
    // A shank of radius 0 is dropped as a band: its stretch is read at the
    // wider neighbour (the holder), never left unread.
    let got = spans(1.0, 0.0, &tool(1.0, 15.0, 0.0), 2.0);
    assert!(uncovered(&got).is_empty(), "{got:?}");
    assert!(got.contains(&((14.0, 44.0), 10.0, "body")), "{got:?}");
}

#[test]
fn a_stretch_no_band_covers_is_read_at_the_wider_neighbour() {
    let raw = vec![((0.0, 2.0), 1.0, "flute"), ((5.0, 9.0), 1.5, "shank"), ((12.0, 20.0), 4.0, "holder")];
    let got = closed(raw);
    assert!(uncovered(&got).is_empty(), "{got:?}");
    assert!(got.contains(&((2.0, 5.0), 1.5, "body")), "{got:?}");
    assert!(got.contains(&((9.0, 12.0), 4.0, "body")), "{got:?}");
}

/// The review's probe P1b: a 1 mm ball on a 15 mm flute and a 1 mm
/// shank, posed 60 degrees off the radial in the pass's plane, cuts
/// along +x at centre radius 4 under the radius-7 link cylinder. A plate
/// at z 6.8 (under the cylinder) stands where the lead-in's flute passes
/// 3.6 mm above its centre - above the link height, below the shank.
const TILT: [f64; 3] = [0.866_025_403_784_438_6, 0.0, 0.5];

fn mv(kind: MoveKind, from: Point3, c: Point3, r: f64) -> Move {
    let tip = add(c, scale(pt(TILT), -r));
    Move { axis: Some(TILT), ..Move::new(kind, from, tip, Some(500.0)) }
}

fn tilted_pass() -> Toolpath {
    tilted_pass_r(1.0)
}

/// The tilted pass for a ball of radius `r` (its centres as above).
fn tilted_pass_r(r: f64) -> Toolpath {
    let c = |x: f64, z: f64| p3(x, 0.0, z);
    let mut ms = vec![mv(MoveKind::Rapid, c(5.0, 7.0), c(5.0, 7.0), r)];
    for (k, to) in [(MoveKind::Plunge, c(5.0, 4.0)), (MoveKind::Feed, c(8.0, 4.0)), (MoveKind::Feed, c(11.0, 4.0)), (MoveKind::Feed, c(15.0, 4.0)), (MoveKind::Feed, c(15.0, 7.0))] {
        let from = ms.last().map_or(to, |m: &Move| m.to);
        ms.push(mv(k, from, to, r));
    }
    let from = ms.last().map_or(c(0.0, 0.0), |m| m.to);
    ms.push(Move { axis: Some(TILT), ..Move::new(MoveKind::Rapid, from, p3(15.0, 7.0 * 0.3f64.sin(), 7.0 * 0.3f64.cos()), None) });
    Toolpath::new(ms)
}

/// A level plate at z 6.8 over `x` and `y`.
fn plate((x0, x1): (f64, f64), (y0, y1): (f64, f64)) -> Vec<Triangle> {
    let z = 6.8;
    vec![Triangle::new(p3(x0, y0, z), p3(x1, y0, z), p3(x1, y1, z)), Triangle::new(p3(x0, y0, z), p3(x1, y1, z), p3(x0, y1, z))]
}

fn led(facets: &[Triangle], s: f64) -> Toolpath {
    let axis = Axis { origin: p3(0.0, 0.0, 0.0), dir: p3(1.0, 0.0, 0.0) };
    rotary_lead_posed(tilted_pass(), facets, &axis, (1.0, s, &tool(1.0, 15.0, 1.0)), RotaryLead::Tangential { radius: 1.0 }, 0.01, "Rotary Parallel").unwrap()
}

#[test]
fn a_tilted_lead_whose_upper_flute_meets_a_plate_under_the_link_cylinder_keeps_its_plunge() {
    let clear = led(&[], 0.0);
    assert!(clear.notes.iter().any(|n| n.contains("1 lead-ins and 1 lead-outs written")), "{:?}", clear.notes);
    let got = led(&plate((7.1, 7.3), (-2.0, 2.0)), 0.0);
    assert!(
        got.notes.iter().any(|n| n.contains("pass 1 keeps its plunge") && n.contains("tool's flute")),
        "the upper flute meets the plate: {:?}",
        got.notes
    );
    assert!(got.notes.iter().any(|n| n.contains("0 lead-ins and 1 lead-outs written")), "{:?}", got.notes);
}

#[test]
fn a_tilted_lead_whose_upper_flute_enters_the_stock_to_leave_keeps_its_plunge() {
    // The plate's edge runs 1.2 mm beside the lead-in's flute: outside the
    // 1 mm flute, inside the flute grown by 0.5 mm.
    let facets = plate((7.0, 7.3), (1.2, 3.0));
    let bare = led(&facets, 0.0);
    assert!(bare.notes.iter().any(|n| n.contains("1 lead-ins and 1 lead-outs written")), "{:?}", bare.notes);
    let got = led(&facets, 0.5);
    assert!(
        got.notes.iter().any(|n| n.contains("pass 1 keeps its plunge")
            && n.contains("tool's flute")
            && n.contains("(the flute read grown by the 0.500 mm stock to leave)")),
        "{:?}",
        got.notes
    );
    assert!(got.notes.iter().any(|n| n.contains("0 lead-ins and 1 lead-outs written")), "{:?}", got.notes);
}

#[test]
fn a_refused_lead_marks_no_lost_coverage_and_keeps_the_path_lost_mark() {
    let mut p = tilted_pass();
    p.notes.push("kernel: a lost stretch".into());
    p.lost.push("kernel: a lost stretch".into());
    let axis = Axis { origin: p3(0.0, 0.0, 0.0), dir: p3(1.0, 0.0, 0.0) };
    let got = rotary_lead_posed(p, &plate((7.1, 7.3), (-2.0, 2.0)), &axis, (1.0, 0.0, &tool(1.0, 15.0, 1.0)), RotaryLead::Tangential { radius: 1.0 }, 0.01, "Rotary Parallel").unwrap();
    assert!(got.notes.iter().any(|n| n.contains("keeps its plunge")), "{:?}", got.notes);
    assert_eq!(got.lost, vec!["kernel: a lost stretch".to_owned()], "the lead keeps the kernel's mark and adds none");
}

/// The pre-review of the fix: the column was read at the lead's chord
/// ends only. A 0.25 mm ball on a 15 mm flute, a 1.4 mm lead at a 0.3 mm
/// chord tolerance (chords near 1.8 mm, far wider than the tool): a speck
/// 3 mm up the pose from the middle of the lead-in's longest chord lies on
/// the flute the chord sweeps, out of reach of the flute at either end.
#[test]
fn the_flute_is_read_along_each_chord_not_only_at_its_ends() {
    let r = 0.25;
    let axis = Axis { origin: p3(0.0, 0.0, 0.0), dir: p3(1.0, 0.0, 0.0) };
    let run = |facets: &[Triangle]| {
        rotary_lead_posed(tilted_pass_r(r), facets, &axis, (r, 0.0, &tool(r, 15.0, r)), RotaryLead::Tangential { radius: 1.4 }, 0.3, "Rotary Parallel").unwrap()
    };
    let clear = run(&[]);
    assert!(clear.notes.iter().any(|n| n.contains("1 lead-ins and 1 lead-outs written")), "{:?}", clear.notes);
    let centre = |m: &Move| add(m.to, scale(pt(TILT), r));
    let plunge = clear.moves.iter().position(|m| m.kind == MoveKind::Plunge).expect("the plunge");
    let join = clear.moves.iter().position(|m| centre(m) == p3(5.0, 0.0, 4.0)).expect("the join");
    let (a, b) = (plunge..join)
        .map(|i| (centre(&clear.moves[i]), centre(&clear.moves[i + 1])))
        .max_by(|x, y| norm(sub(x.1, x.0)).total_cmp(&norm(sub(y.1, y.0))))
        .expect("a chord");
    assert!(norm(sub(b, a)) > 4.0 * r, "the chord is wider than the tool: {}", norm(sub(b, a)));
    let at = add(scale(add(a, b), 0.5), scale(pt(TILT), 3.0));
    let speck = [Triangle::new(at, add(at, p3(0.0, 0.01, 0.0)), add(at, p3(0.0, 0.0, 0.01)))];
    let got = run(&speck);
    assert!(
        got.notes.iter().any(|n| n.contains("pass 1 keeps its plunge") && n.contains("the tool's ") && n.contains("R 4.000 mm")),
        "the tool the chord sweeps meets the speck: {:?}",
        got.notes
    );
}

/// A plunge that turns the pose (the rapid above stands upright, the
/// lead holds the tilt) sweeps the tool through every blended pose
/// between: a speck on the tool's axis at the blend's middle, 8 mm up
/// the flute, is met, though neither end pose's flute comes near it.
#[test]
fn a_plunge_that_turns_the_pose_is_read_through_the_blend() {
    let up = [0.0, 0.0, 1.0];
    let axis = Axis { origin: p3(0.0, 0.0, 0.0), dir: p3(1.0, 0.0, 0.0) };
    let upright = |mut p: Toolpath| {
        let c = p3(5.0, 0.0, 7.0);
        p.moves[0] = Move { axis: Some(up), ..Move::new(MoveKind::Rapid, c, add(c, p3(0.0, 0.0, -1.0)), None) };
        p.moves[1].from = p.moves[0].to;
        p
    };
    let run = |facets: &[Triangle]| {
        rotary_lead_posed(upright(tilted_pass()), facets, &axis, (1.0, 0.0, &tool(1.0, 15.0, 1.0)), RotaryLead::Tangential { radius: 1.0 }, 0.01, "Rotary Parallel").unwrap()
    };
    let clear = run(&[]);
    assert!(clear.notes.iter().any(|n| n.contains("1 lead-ins and 1 lead-outs written")), "{:?}", clear.notes);
    let plunge = clear.moves.iter().position(|m| m.kind == MoveKind::Plunge).expect("the plunge");
    let (t0, t1) = (clear.moves[plunge].from, clear.moves[plunge].to);
    let mid = pose_at(up, TILT, 0.5).expect("a blend");
    let at = add(scale(add(t0, t1), 0.5), scale(pt(mid), 9.0));
    for end in [up, TILT] {
        for t in [t0, t1] {
            let foot = scale(pt(end), sub(at, t).dot(pt(end)));
            assert!(norm(sub(sub(at, t), foot)) > 3.0, "the speck stands clear of each end pose's axis");
        }
    }
    let speck = [Triangle::new(at, add(at, p3(0.0, 0.01, 0.0)), add(at, p3(0.0, 0.0, 0.01)))];
    let got = run(&speck);
    assert!(got.notes.iter().any(|n| n.contains("pass 1 keeps its plunge") && n.contains("the tool's ")), "{:?}", got.notes);
    // The blend is cut fine enough that its charge stays near the chord
    // tolerance: the same speck moved 1.5 mm to the side of the blend's
    // middle axis (0.5 mm outside the flute) leaves the lead written. Read
    // in one piece, the charge would be the whole turn times the column's
    // height and refuse it.
    let side = add(at, p3(0.0, 1.5, 0.0));
    let beside = [Triangle::new(side, add(side, p3(0.0, 0.01, 0.0)), add(side, p3(0.0, 0.0, 0.01)))];
    let got = run(&beside);
    assert!(got.notes.iter().any(|n| n.contains("1 lead-ins and 1 lead-outs written")), "a lead clear of the speck is written: {:?}", got.notes);
}

fn boxed(f: &[Triangle]) -> Vec<[f64; 6]> {
    f.iter()
        .map(|t| {
            let (xs, ys, zs) = ([t.a.x, t.b.x, t.c.x], [t.a.y, t.b.y, t.c.y], [t.a.z, t.b.z, t.c.z]);
            let lo = |v: [f64; 3]| v.iter().copied().fold(f64::INFINITY, f64::min);
            let hi = |v: [f64; 3]| v.iter().copied().fold(f64::NEG_INFINITY, f64::max);
            [lo(xs), lo(ys), lo(zs), hi(xs), hi(ys), hi(zs)]
        })
        .collect()
}

#[test]
fn the_join_exception_is_each_facets_own_not_the_steps() {
    // The last lead-in chord ends on the join. A shoulder stands 0.5 mm
    // from the join (the pass itself keeps only that much); a second face
    // 3 mm back along the chord comes 0.8 mm near, inside the 1 mm need
    // but farther than the shoulder. The shoulder's leave is its own: the
    // second face is read at the full 1 mm and refused.
    let up = p3(0.0, 0.0, 1.0);
    let join = p3(0.0, 0.0, 0.0);
    let shoulder = Triangle::new(p3(0.5, -1.0, 2.0), p3(0.5, 1.0, 2.0), p3(0.5, 0.0, 4.0));
    let face = Triangle::new(p3(-3.5, 0.8, 2.0), p3(-2.5, 0.8, 2.0), p3(-3.0, 0.8, 4.0));
    let facets = vec![shoulder, face];
    let bx = boxed(&facets);
    let c = sheet(p3(-5.0, 0.0, 0.0), join, up, (0.0, 10.0));
    let at = sheet(join, join, up, (0.0, 10.0));
    let got = short(&c, (&facets, &bx), 1.0, Some((&at, 0.0)));
    assert!(got.is_some_and(|d| (d - 0.8).abs() < 1e-9), "{got:?}");
    // The shoulder alone keeps its own 0.5 mm: no shortfall.
    let got = short(&c, (&facets[..1], &bx[..1]), 1.0, Some((&at, 0.0)));
    assert_eq!(got, None);
}
