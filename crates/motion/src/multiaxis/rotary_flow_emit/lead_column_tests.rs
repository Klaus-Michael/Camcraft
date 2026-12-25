//! #7985: the tool column a lead plan reads (`LeadRead::column`), at the
//! emitter's own planner. Each pin plans a lead with no part first, then
//! puts a small plate where the posted lead would carry the tool's flute
//! through it, and asks the planner again: the lead must not be proved.
//!
//! - The upper tool: a 60 degree lean climbs off the radial at half the
//!   rate, so a plate on the flute axis above the join, under the hop
//!   cylinder, stands past where a column read only up to the hop less
//!   the point's radius plus the ball radius would stop.
//! - The middle of a chord: a slim ball on a wide lead; a plate over the
//!   middle of the lead's first chord, farther from either end's column
//!   than the flute radius, inside the stretch the flute sweeps.

use crate::geometry::{Point3, Triangle};
use crate::tools::{Tool, ToolKind};

use super::super::super::axis::Axis;
use super::super::super::rotary_flow_unwrap::basis;
use super::super::super::rotary_lead::Body;
use super::super::super::rotary_lead_column::spans;
use super::super::super::tilt::AxisControl;
use super::super::Emitter;
use super::{LeadPlan, LeadRead, Rise};

fn ball(d: f64, flute_len: f64) -> Tool {
    Tool {
        kind: ToolKind::BallNose,
        diameter: d,
        corner_r: d * 0.5,
        tip_angle: 0.0,
        thread_form: Default::default(),
        pitch: 0.0,
        pitch_min: 0.0,
        thread_hand: Default::default(),
        cutter_hand: Default::default(),
        nose_radius: 0.0,
        width: 0.0,
        flute_len,
        shank_d: d,
        shank_len: 30.0,
        holder_d: 20.0,
        holder_len: 20.0,
        material_group: "aluminum".into(),
        center_cutting: true,
        rpm: 10_000.0,
        feed: 500.0,
        tool_material: None,
        flutes: None,
        orientation: None,
        catalog: camcraft_tools::catalog_fields::ToolCatalog::default(),
        cutting: Vec::new(),
        outline: Vec::new(),
        turning: None,
        tip_form: Default::default(),
        tip_diameter: 0.0,
        form: None,
        indexable: None,
        manual_load: false,
        max_chip_load: None,
    }
}

fn at(a: Point3, d: Point3, s: f64) -> Point3 {
    Point3::new(a.x + d.x * s, a.y + d.y * s, a.z + d.z * s)
}

fn unit(d: Point3) -> Point3 {
    let l = d.dot(d).sqrt();
    Point3::new(d.x / l, d.y / l, d.z / l)
}

fn cross(a: Point3, b: Point3) -> Point3 {
    Point3::new(a.y * b.z - a.z * b.y, a.z * b.x - a.x * b.z, a.x * b.y - a.y * b.x)
}

/// A small plate about `c`, normal to `n`, `w` across.
fn plate(c: Point3, n: Point3, w: f64) -> Vec<Triangle> {
    let n = unit(n);
    let seed = if n.x.abs() < 0.9 { Point3::new(1.0, 0.0, 0.0) } else { Point3::new(0.0, 1.0, 0.0) };
    let (u, v) = (unit(cross(n, seed)), unit(cross(n, cross(n, seed))));
    let (a, b, cc, d) = (at(at(c, u, -w), v, -w), at(at(c, u, w), v, -w), at(at(c, u, w), v, w), at(at(c, u, -w), v, w));
    vec![Triangle::new(a, b, cc), Triangle::new(a, cc, d)]
}

fn boxes(f: &[Triangle]) -> Vec<[f64; 6]> {
    f.iter()
        .map(|t| {
            let (xs, ys, zs) = ([t.a.x, t.b.x, t.c.x], [t.a.y, t.b.y, t.c.y], [t.a.z, t.b.z, t.c.z]);
            let lo = |v: [f64; 3]| v.iter().copied().fold(f64::INFINITY, f64::min);
            let hi = |v: [f64; 3]| v.iter().copied().fold(f64::NEG_INFINITY, f64::max);
            [lo(xs), lo(ys), lo(zs), hi(xs), hi(ys), hi(zs)]
        })
        .collect()
}

/// The lead-in onto `pass` about the X axis under `c`, read against
/// `model` with the column of `tool`.
fn plan(c: &AxisControl, tool: &Tool, pass: &[Point3], (radius, hop): (f64, f64), model: &[Triangle]) -> Result<LeadPlan, String> {
    let ax = Axis { origin: Point3::new(0.0, 0.0, 0.0), dir: Point3::new(1.0, 0.0, 0.0) };
    let b = basis(&ax).map_err(|e| e.to_string())?;
    let r = 0.5 * tool.diameter;
    let bx = boxes(model);
    let read = LeadRead { radius, hop, model: (model, &bx), tol: 0.01, column: Some(Body::of(tool)) };
    let mut e = Emitter::new(&ax, &b, c, r, hop, 500.0, 200.0);
    e.aim(pass).map_err(|e| e.to_string())?;
    e.plan_in(read, pass, hop)
}

/// The lead-out off `pass` about the X axis, the tool held radial at
/// its end, rising onto the `rise` cylinder; the lead read under the
/// `hop` cylinder against `model` with the column of `tool`.
fn plan_out(tool: &Tool, pass: &[Point3], (radius, hop, rise): (f64, f64, f64), model: &[Triangle]) -> Result<LeadPlan, String> {
    let ax = Axis { origin: Point3::new(0.0, 0.0, 0.0), dir: Point3::new(1.0, 0.0, 0.0) };
    let b = basis(&ax).map_err(|e| e.to_string())?;
    let bx = boxes(model);
    let read = LeadRead { radius, hop, model: (model, &bx), tol: 0.01, column: Some(Body::of(tool)) };
    let c = AxisControl::default();
    let mut e = Emitter::new(&ax, &b, &c, 0.5 * tool.diameter, rise, 500.0, 200.0);
    e.held = Some([0.0, 1.0, 0.0]);
    let n = pass.len();
    e.plan_out(read, pass[n - 2], pass[n - 1], Rise::Hop(rise))
}

/// A short tool: a 2 mm ball on a 2 mm flute, a 1 mm shank and a 1 mm
/// holder, all of the ball's radius, 3 mm over the ball centre. Its
/// column runs on at that radius up to the link cylinder (`run_on`).
fn stub() -> Tool {
    let mut t = ball(2.0, 2.0);
    (t.shank_len, t.holder_d, t.holder_len) = (1.0, 2.0, 1.0);
    t
}

/// The steps a lead reads past its circle (#8018's review): the plunge
/// a lead-in comes down and the lift a lead-out rises by, each read from
/// its lower end's point up to the hop as the tool sweeps it. A 2 mm
/// lead at R 13 under the hop at R 24: a plate on the radial over the
/// pass end at R 29.5 stands past where any circle point's column stops
/// (R 26), and inside the column the plunge's top or the lift's top
/// runs on to (R 32).
#[test]
fn a_plate_over_the_top_of_the_plunge_or_the_lift_is_read() {
    let tool = stub();
    let pass: Vec<Point3> = (0..8).map(|k| Point3::new(f64::from(k) * 0.5, 13.0, 0.0)).collect();
    let over = |x: f64| plate(Point3::new(x, 29.5, 0.0), Point3::new(0.0, 1.0, 0.0), 0.3);
    assert!(plan(&AxisControl::default(), &tool, &pass, (2.0, 24.0), &over(-20.0)).is_ok(), "the lead-in plans");
    let got = plan(&AxisControl::default(), &tool, &pass, (2.0, 24.0), &over(0.0));
    assert!(got.is_err(), "the plunge's top is not read");
    assert!(got.err().unwrap_or_default().contains("a face overhangs the lead"));
    assert!(plan_out(&tool, &pass, (2.0, 24.0, 24.0), &over(-20.0)).is_ok(), "the lead-out plans");
    let got = plan_out(&tool, &pass, (2.0, 24.0, 24.0), &over(3.5));
    assert!(got.is_err(), "the lift's top is not read");
    assert!(got.err().unwrap_or_default().contains("a face overhangs the lead"));
}

/// A lead-out that rises past the hop (onto a retract cylinder at R 30)
/// reads its column up to there: a plate at R 38 over the pass end.
#[test]
fn a_lift_past_the_hop_reads_the_tool_up_to_where_it_rises() {
    let tool = stub();
    let pass: Vec<Point3> = (0..8).map(|k| Point3::new(f64::from(k) * 0.5, 13.0, 0.0)).collect();
    let over = |x: f64| plate(Point3::new(x, 38.0, 0.0), Point3::new(0.0, 1.0, 0.0), 0.3);
    assert!(plan_out(&tool, &pass, (2.0, 20.0, 30.0), &over(-20.0)).is_ok(), "the lead-out plans");
    let got = plan_out(&tool, &pass, (2.0, 20.0, 30.0), &over(3.5));
    assert!(got.is_err(), "the column stops at the hop, not at the retract");
}

#[test]
fn a_plate_on_the_upper_flute_of_a_leaned_lead_is_read() {
    // A pass along +X at R 13 (a 6 mm ball on R 10), the tool leaned 60
    // degrees, the hop at R 40: the old read stopped 30 mm up the pose.
    let tool = ball(6.0, 60.0);
    let c = AxisControl { lead_deg: 60.0, ..AxisControl::default() };
    let pass: Vec<Point3> = (0..8).map(|k| Point3::new(f64::from(k) * 0.5, 13.0, 0.0)).collect();
    let free = plan(&c, &tool, &pass, (2.0, 40.0), &[]).expect("with no part the lead plans");
    let up = Point3::new(free.pose[0], free.pose[1], free.pose[2]);
    assert!(up.y < 0.6, "the pose leans 60 degrees off the radial: {up:?}");
    // 40 mm up the pose from the join: R 33, under the hop less the
    // ball, 37 mm below the flute top.
    let p = at(pass[0], up, 40.0);
    assert!((p.y * p.y + p.z * p.z).sqrt() < 37.0, "{p:?}");
    let model = plate(p, up, 0.5);
    let got = plan(&c, &tool, &pass, (2.0, 40.0), &model);
    assert!(got.is_err(), "a plate on the flute axis above the join is not read");
    let why = got.err().unwrap_or_default();
    assert!(why.contains("the tool above it") && why.contains("a face overhangs the lead"), "{why}");
}

#[test]
fn a_plate_over_the_middle_of_a_lead_chord_is_read() {
    // A 0.5 mm ball on a 6 mm lead: the first chord runs 0.69 mm along
    // the pass at the top of the circle.
    let tool = ball(0.5, 30.0);
    let c = AxisControl::default();
    let pass: Vec<Point3> = (0..8).map(|k| Point3::new(f64::from(k) * 0.5, 10.25, 0.0)).collect();
    let free = plan(&c, &tool, &pass, (6.0, 24.0), &[]).expect("with no part the lead plans");
    let (a, b) = (free.pts[0], free.pts[1]);
    let chord = (b - a).dot(b - a).sqrt();
    assert!(chord > 0.65, "a long chord: {chord}");
    let mid = at(a, b - a, 0.5);
    // One millimetre over the chord's middle, a plate across the pass,
    // 0.35 mm from either end's column (the flute radius is 0.25 mm).
    let model = plate(at(mid, Point3::new(0.0, 1.0, 0.0), 1.0), b - a, 0.05);
    let got = plan(&c, &tool, &pass, (6.0, 24.0), &model);
    assert!(got.is_err(), "a plate over the middle of a chord is not read");
    let why = got.err().unwrap_or_default();
    assert!(why.contains("a face overhangs the lead"), "{why}");
}

/// A plate past the join, 4.94 mm off a shank of 5 mm radius that stands
/// 3 mm over the ball centre: only the lead's last step comes that near,
/// and no nearer than the join itself does. The lead is refused all the
/// same (the read was as strict before #7985).
#[test]
fn a_plate_inside_the_shank_at_the_join_is_not_excused() {
    let mut tool = ball(6.0, 6.0);
    tool.shank_d = 10.0;
    let c = AxisControl::default();
    let pass: Vec<Point3> = (0..8).map(|k| Point3::new(f64::from(k) * 0.5, 13.0, 0.0)).collect();
    assert!(plan(&c, &tool, &pass, (2.0, 40.0), &[]).is_ok(), "with no part the lead plans");
    let model = plate(Point3::new(4.5, 16.5, 2.9), Point3::new(0.0, 0.0, 1.0), 0.5);
    let got = plan(&c, &tool, &pass, (2.0, 40.0), &model);
    assert!(got.is_err(), "a plate 4.94 mm off the 5 mm shank is not read");
    let why = got.err().unwrap_or_default();
    assert!(why.contains("the shank above it comes 4.9406 mm"), "{why}");
}

/// A wide holder on a leaned pose (the review of #7538 at 611d2a105e): it
/// starts 57 mm up a pose leaned 60 degrees, past where the pose's own
/// line stands on the hop cylinder plus the ball radius, and its foot
/// still reaches back in under the hop, onto a plate at R 31.
#[test]
fn a_wide_holder_past_the_hop_on_a_leaned_lead_is_read() {
    let mut tool = ball(6.0, 40.0);
    (tool.shank_len, tool.holder_d) = (20.0, 32.0);
    let c = AxisControl { lead_deg: 60.0, ..AxisControl::default() };
    let pass: Vec<Point3> = (0..8).map(|k| Point3::new(f64::from(k) * 0.5, 13.0, 0.0)).collect();
    let free = plan(&c, &tool, &pass, (2.0, 40.0), &[]).expect("with no part the lead plans");
    let up = Point3::new(free.pose[0], free.pose[1], free.pose[2]);
    let foot = at(pass[0], up, 57.0);
    assert!(foot.y > 41.0, "the holder starts past the hop: {foot:?}");
    // 14 mm square off the pose from 60 mm up, on the axis side.
    let inward = unit(Point3::new(up.y * up.x, up.y * up.y - 1.0, 0.0));
    let p = at(at(pass[0], up, 60.0), inward, 14.0);
    assert!(p.y < 37.0, "the plate stands under the hop less the ball: {p:?}");
    let got = plan(&c, &tool, &pass, (2.0, 40.0), &plate(p, up, 0.5));
    assert!(got.is_err(), "the holder's foot over the plate is not read");
    let why = got.err().unwrap_or_default();
    assert!(why.contains("the holder above it") && why.contains("inside its 16.000 mm radius"), "{why:?}");
}

/// The leave kernels' grown tool (`rotary_leave::grown`) keeps the real
/// flute top where it is and grows every band by `s`: the column of a
/// 2 mm ball grown by 0.5 reads the flute to the real top at 1.5 mm and
/// the shank and holder 0.5 mm wider.
#[test]
fn the_grown_tool_s_column_keeps_the_flute_top_and_grows_each_band() {
    let mut t = ball(2.0, 8.0);
    (t.shank_d, t.shank_len, t.holder_d, t.holder_len) = (1.6, 10.0, 20.0, 30.0);
    let g = super::super::super::rotary_leave::grown(&t, 0.5);
    let got = spans(1.5, 0.0, &crate::verify::Cutter::of(&g), 0.0);
    assert!(got.contains(&((0.0, 7.0), 1.5, "flute")), "the flute reads to the real top, 7 mm over the centre: {got:?}");
    assert!(got.contains(&((7.0, 17.0), 1.3, "shank")), "{got:?}");
    assert!(got.contains(&((17.0, 47.0), 10.5, "holder")), "{got:?}");
}
