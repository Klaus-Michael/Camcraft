//! #7523 slice 3: Rotary Guided with a flat end mill or a bull nose. The
//! programs are read from the RESULT by a checker of their own
//! (`oracle`): a cloud of points on the part's facets (their edges and
//! their faces) against the cutter's own shape, every emitted move walked
//! densely with its pose turning as the machine turns it, with none of
//! the seat's code.
//! The parts are a round bar, an oval bar, a bar with a flat, a bar with
//! a key along it (a wall beside the guide) and a stepped bar (a wall
//! across the passes).
//!
//! Provenance: our own fixtures; the depth of a point under the skin of
//! a cylinder with a rounded corner is elementary geometry.

use super::*;
use crate::multiaxis::retip::along;
use crate::multiaxis::rotary_shaped_geom::{lerp, p3, slerp};
use crate::multiaxis::RotaryLead;

#[path = "rotary_guided_shaped_oracle.rs"]
mod oracle;
use oracle::*;

const R: f64 = 3.0;
/// The deepest a proved move may go in, with the seat's graze margin.
const DEEP: f64 = 0.002 + 1.01e-4;

fn axis_x() -> Axis {
    Axis { origin: Point3::new(0.0, 0.0, 0.0), dir: Point3::new(1.0, 0.0, 0.0) }
}

fn tool(corner: f64) -> Tool {
    let mut t = crate::tools::catalog().into_iter().find(|(n, _)| *n == "EM-0600-4FL").map(|(_, t)| t).expect("catalog flat");
    (t.diameter, t.corner_r, t.shank_d, t.flute_len) = (2.0 * R, corner, 2.0 * R, 20.0);
    t.kind = if corner > 0.0 { ToolKind::BullNose } else { ToolKind::EndMill };
    t
}

fn cutter(t: &Tool) -> ShapedCutter {
    ShapedCutter::of(KIND, t).expect("a flat or bull-nose cutter")
}

fn params(t: &Tool, stepover: f64) -> RotaryGuidedParams<'_> {
    RotaryGuidedParams {
        tool: t,
        stepover: Some(stepover),
        tolerance: 0.05,
        clearance: 16.0,
        retract: None,
        feed: 400.0,
        plunge_feed: 100.0,
        climb: true,
        lateral_shift: 0.0,
        window: None,
        stock: None,
        min_lead: None,
        agree_deg: None,
        max_passes: None,
        angular_band: None,
        radial_band: None,
        links: RotaryGuidedLinks::OneWay,
        pass_lead: RotaryLead::None,
    }
}

fn level() -> AxisControl {
    AxisControl { lead_deg: 0.0, lag_deg: 0.0, max_tilt_deg: Some(60.0) }
}

const OPEN: GuidedShapedOptions = GuidedShapedOptions { leave: 0.0, avoid: false, stepdown: false };

fn cut_on(mesh: &[Triangle], t: &Tool, guides: &[Vec<Point3>], stepover: f64) -> Toolpath {
    rotary_guided_shaped(guides, (mesh, &axis_x()), &params(t, stepover), &level(), (&cutter(t), OPEN))
        .unwrap_or_else(|e| panic!("{} cuts the part: {e}", cutter(t).name()))
}

/// The gouge oracle on part `i` of [`parts`]: with a flat end mill and a
/// bull nose, every feed stays within the proved depth all the way
/// between its points, and every rapid stays clear.
fn never_gouges(i: usize) {
    let (name, mesh, guides) = parts().swap_remove(i);
    let cloud = Cloud::of(&mesh, 0.1);
    for corner in [0.0, 1.0] {
        let t = tool(corner);
        let path = cut_on(&mesh, &t, &guides, 2.5);
        let (feed, rapid) = deepest(&cutter(&t), &path, &cloud, 0.1, rho_of(&mesh));
        assert!(feed <= DEEP, "{name}, corner {corner}: a feed goes {feed} mm into the part");
        assert!(rapid <= 1.01e-4, "{name}, corner {corner}: a rapid goes {rapid} mm into the part");
        assert!(path.moves.iter().filter(|m| m.kind == MoveKind::Feed).count() > 20, "{name}: the passes cut");
    }
}

#[test]
fn a_flat_end_mill_and_a_bull_nose_never_gouge_the_round_bar() {
    never_gouges(0);
}

#[test]
fn a_flat_end_mill_and_a_bull_nose_never_gouge_the_round_bar_under_a_twisting_guide() {
    never_gouges(1);
}

#[test]
fn a_flat_end_mill_and_a_bull_nose_never_gouge_the_oval_bar() {
    never_gouges(2);
}

#[test]
fn a_flat_end_mill_and_a_bull_nose_never_gouge_the_flatted_bar() {
    never_gouges(3);
}

/// A wall beside the guide: the key's side along the passes.
#[test]
fn a_flat_end_mill_and_a_bull_nose_never_gouge_the_key_beside_the_guide() {
    never_gouges(4);
}

/// A wall across the passes: the step between two radii.
#[test]
fn a_flat_end_mill_and_a_bull_nose_never_gouge_the_stepped_bar() {
    never_gouges(5);
}

/// The cutter rests on the part at the end of each feed over it: moved
/// in by the tolerance it meets the part, on every round, oval and
/// flatted bar.
#[test]
fn every_cut_point_rests_the_real_cutter_on_the_part() {
    for (name, mesh, guides) in parts().into_iter().take(4) {
        let cloud = Cloud::of(&mesh, 0.1);
        for corner in [0.0, 1.0] {
            let t = tool(corner);
            let path = cut_on(&mesh, &t, &guides, 2.5);
            let share = resting(&cutter(&t), &path, &cloud, 0.05, 8.5);
            assert!(share > 0.95, "{name}, corner {corner}: only {share} of the cut points rest on the part");
        }
    }
}

/// The ball's own program read as the flat tool it would be cut with
/// goes deep into the oval bar: the seat is what keeps it out.
#[test]
fn the_ball_program_read_as_a_flat_tool_gouges_the_oval_bar() {
    let mesh = prism(&ellipse(8.0, 5.5, 64));
    let t = tool(0.0);
    let ball = ball_of(&t);
    let path = super::super::rotary_guided(&guide(9.0, 0.0, 0.0), &mesh, &axis_x(), &params(&ball, 2.5), &level()).expect("the ball program");
    let (feed, _) = deepest(&cutter(&t), &path, &Cloud::of(&mesh, 0.1), 0.1, rho_of(&mesh));
    assert!(feed > 0.1, "the ball's tips read as a flat face: {feed} mm into the part");
}

/// Across the flat, with the A axis held, each pass is one chord: the
/// seated pieces on one line at one pose are joined.
#[test]
fn a_pass_across_the_flat_is_one_long_chord() {
    let mesh = prism(&flatted());
    let t = tool(0.0);
    let path = cut_on(&mesh, &t, &guide(9.0, 0.3, 0.0), 2.5);
    let long = path.moves.iter().filter(|m| m.kind == MoveKind::Feed && (m.to.x - m.from.x).abs() > L - 1.0 && m.from.z > 5.0).count();
    assert!(long >= 2, "the passes over the flat run its length in one chord each: {long}");
    for w in path.moves.windows(2) {
        assert!(!continues(&w[0], &w[1]), "two cuts on one line at one pose stay apart: {w:?}");
    }
}

/// Joining never takes a cut off its line: a bend, a turn of pose, a
/// rapid or a change of feed keeps the moves apart.
#[test]
fn only_cuts_on_one_line_at_one_pose_are_joined() {
    let cut = |from: Point3, to: Point3, axis: [f64; 3], feed: f64| {
        let mut m = Move::new(MoveKind::Feed, from, to, Some(feed));
        m.axis = Some(axis);
        m
    };
    let (o, a, b) = (Point3::new(0.0, 0.0, 8.0), Point3::new(1.0, 0.0, 8.0), Point3::new(2.0, 0.0, 8.0));
    let up = [0.0, 0.0, 1.0];
    assert_eq!(joined(vec![cut(o, a, up, 400.0), cut(a, b, up, 400.0)]).len(), 1);
    assert_eq!(joined(vec![cut(o, a, up, 400.0), cut(a, Point3::new(2.0, 0.0, 8.001), up, 400.0)]).len(), 2, "a bend");
    assert_eq!(joined(vec![cut(o, a, up, 400.0), cut(a, b, [0.0, 0.01f64.sin(), 0.01f64.cos()], 400.0)]).len(), 2, "a turn");
    assert_eq!(joined(vec![cut(o, a, up, 400.0), cut(a, b, up, 100.0)]).len(), 2, "a feed change");
    assert_eq!(joined(vec![cut(o, a, up, 400.0), cut(a, o, up, 400.0)]).len(), 2, "a way back");
    let mut rapid = cut(a, b, up, 400.0);
    (rapid.kind, rapid.feed) = (MoveKind::Rapid, None);
    assert_eq!(joined(vec![cut(o, a, up, 400.0), rapid]).len(), 2, "a rapid");
}

/// A refusal of the seat speaks this kind's name.
#[test]
fn a_refusal_of_the_seat_names_rotary_guided() {
    let e = in_this_kind(GenError::Invalid("Rotary Parallel with a flat end mill: move 3 cannot be followed".into()));
    assert_eq!(e.to_string(), "invalid machining parameters: Rotary Guided with a flat end mill: move 3 cannot be followed");
}

fn refusal(t: &Tool, p: &RotaryGuidedParams<'_>, o: GuidedShapedOptions) -> String {
    let mesh = prism(&ellipse(8.0, 8.0, 32));
    rotary_guided_shaped(&guide(9.0, 0.0, 0.0), (&mesh, &axis_x()), p, &level(), (&cutter(t), o)).map(|_| ()).expect_err("refused").to_string()
}

/// Every setting this slice does not prove is refused by name.
#[test]
fn each_setting_not_proved_for_a_flat_tool_is_refused_by_name() {
    let (flat, bull) = (tool(0.0), tool(1.0));
    let shifted = RotaryGuidedParams { lateral_shift: 1.0, ..params(&flat, 2.5) };
    assert!(refusal(&flat, &shifted, OPEN).contains("Rotary Guided with a flat end mill: a lateral shift"));
    let left = GuidedShapedOptions { leave: 0.2, ..OPEN };
    assert!(refusal(&bull, &params(&bull, 2.5), left).contains("Rotary Guided with a bull-nose tool: a stock to leave"));
    let avoid = GuidedShapedOptions { avoid: true, ..OPEN };
    assert!(refusal(&flat, &params(&flat, 2.5), avoid).contains("\"Do not touch\" items"));
    let levels = GuidedShapedOptions { stepdown: true, ..OPEN };
    assert!(refusal(&flat, &params(&flat, 2.5), levels).contains("a stepdown"));
    let led = RotaryGuidedParams { pass_lead: RotaryLead::Tangential { radius: 2.0 }, ..params(&flat, 2.5) };
    assert!(refusal(&flat, &led, OPEN).contains("a pass lead"));
    let both = RotaryGuidedParams { links: RotaryGuidedLinks::BothWays, ..params(&flat, 2.5) };
    assert!(refusal(&flat, &both, OPEN).contains("a link style or a band"));
    let band = RotaryGuidedParams { angular_band: Some((0.0, 90.0)), ..params(&flat, 2.5) };
    assert!(refusal(&flat, &band, OPEN).contains("a link style or a band"));
    let ring = RotaryGuidedParams { radial_band: Some((7.0, 9.0)), ..params(&flat, 2.5) };
    assert!(refusal(&flat, &ring, OPEN).contains("a link style or a band"));
    let lead = AxisControl { lead_deg: 5.0, ..level() };
    let mesh = prism(&ellipse(8.0, 8.0, 32));
    let e = rotary_guided_shaped(&guide(9.0, 0.0, 0.0), (&mesh, &axis_x()), &params(&flat, 2.5), &lead, (&cutter(&flat), OPEN)).map(|_| ()).expect_err("a lead");
    assert!(e.to_string().contains("Rotary Guided poses the tool on the radial only"), "{e}");
}

/// Stock held on past an end of the model is refused; stock that ends
/// with the model, or past an end the window leaves out, is not.
#[test]
fn stock_held_past_an_end_is_refused_by_name() {
    let flat = tool(0.0);
    let mesh = prism(&ellipse(8.0, 8.0, 32));
    let held: Vec<Triangle> = mesh
        .iter()
        .map(|t| {
            let s = |p: Point3| Point3::new(if p.x > 0.5 * L { p.x + 10.0 } else { p.x }, p.y, p.z);
            Triangle::new(s(t.a), s(t.b), s(t.c))
        })
        .collect();
    let p = RotaryGuidedParams { stock: Some(&held), ..params(&flat, 2.5) };
    assert!(refusal(&flat, &p, OPEN).contains("stock that goes on past an end of the model"));
    // The reach is the diameter and the tolerance: 6.05 here. A window that
    // stops short of the held end by less is refused, a hair short too.
    for short in [0.001, 6.0] {
        let near = RotaryGuidedParams { window: Some((-5.0, L - short)), ..p };
        let e = refusal(&flat, &near, OPEN);
        assert!(e.contains("stop the axial window at least 6.050 mm short of that end"), "{short}: {e}");
    }
    let windowed = RotaryGuidedParams { window: Some((-5.0, L - 6.1)), ..p };
    rotary_guided_shaped(&guide(9.0, 0.0, 0.0), (&mesh, &axis_x()), &windowed, &level(), (&cutter(&flat), OPEN)).expect("the held end is windowed out");
    let flush = RotaryGuidedParams { stock: Some(&mesh), ..params(&flat, 2.5) };
    rotary_guided_shaped(&guide(9.0, 0.0, 0.0), (&mesh, &axis_x()), &flush, &level(), (&cutter(&flat), OPEN)).expect("the stock ends with the model");
}

/// The ball path is the kind's own: a ball nose through the kernel keeps
/// its program, and its refusal of a flat tool stands.
#[test]
fn the_ball_kernel_still_refuses_a_flat_tool() {
    let flat = tool(0.0);
    let mesh = prism(&ellipse(8.0, 8.0, 32));
    let e = super::super::rotary_guided(&guide(9.0, 0.0, 0.0), &mesh, &axis_x(), &params(&flat, 2.5), &level()).map(|_| ()).expect_err("a ball kernel");
    assert!(e.to_string().contains("Rotary Guided cuts with a ball-nose tool"), "{e}");
}

/// A cut turning through the A pole (the canonical B flips half a turn)
/// is split on its own proved motion until the controller's letters keep
/// near its great circle; a cut whose letters already do is left whole.
#[test]
fn a_cut_turning_through_the_a_pole_is_split_until_the_letters_hold_its_pose() {
    let pose = |a: f64, b: f64| crate::cl::angles_to_axis([a, b, 0.0]).expect("letters");
    let cut = |from: [f64; 3], to: [f64; 3]| {
        let mut m = Move::new(MoveKind::Feed, Point3::new(0.0, -6.0, 0.0), Point3::new(0.4, -6.0, 0.1), Some(500.0));
        m.axis = Some(to);
        let mut lead = Move::new(MoveKind::Feed, Point3::new(-0.4, -6.0, 0.0), Point3::new(0.0, -6.0, 0.0), Some(500.0));
        lead.axis = Some(from);
        vec![lead, m]
    };
    let (reach, room) = (20.0_f64.hypot(R), 0.0025);
    let out = held_to_letters(cut(pose(89.22, 180.0), pose(89.6, 0.0)), reach, room).expect("split");
    assert!(out.len() > 4, "the pole cut is split: {} moves", out.len());
    assert!(letter_stray(p3(pose(89.22, 180.0)), p3(pose(89.6, 0.0))) * reach > room, "the whole cut strays");
    for w in out.windows(2) {
        assert_eq!(w[0].to, w[1].from, "the pieces chain");
        let (a, b) = (p3(w[0].axis.expect("pose")), p3(w[1].axis.expect("pose")));
        assert!(letter_stray(a, b) * reach <= room, "{a:?} -> {b:?}");
    }
    assert_eq!(out.last().map(|m| m.to), Some(Point3::new(0.4, -6.0, 0.1)));
    let whole = held_to_letters(cut(pose(60.0, 0.0), pose(70.0, 0.0)), reach, room).expect("whole");
    assert_eq!(whole.len(), 2, "a turn on one B is the great circle already");
}

/// A cut whose letters cannot be brought within the room by the most
/// halvings allowed is refused by name, never kept.
#[test]
fn a_cut_the_halvings_cannot_hold_is_refused_by_name() {
    let pose = |a: f64, b: f64| crate::cl::angles_to_axis([a, b, 0.0]).expect("letters");
    let mut lead = Move::new(MoveKind::Feed, Point3::new(-0.4, -6.0, 0.0), Point3::new(0.0, -6.0, 0.0), Some(500.0));
    lead.axis = Some(pose(89.22, 180.0));
    let mut m = Move::new(MoveKind::Feed, Point3::new(0.0, -6.0, 0.0), Point3::new(0.4, -6.0, 0.1), Some(500.0));
    m.axis = Some(pose(89.6, 0.0));
    // A room of 1e-15 mm at a reach of 20: twenty halvings of a stray near
    // 0.01 rad leave it some ten thousand times over.
    let e = held_to_letters(vec![lead, m], 20.0, 1e-15).map(|_| ()).expect_err("the cap refuses");
    // It names the end of the piece the cap stopped at, a point of the move.
    let e = e.to_string();
    assert!(e.contains("Rotary Guided: the move to (") && e.contains(") turns where the machine's rotary letters cannot hold its pose"), "{e}");
}
