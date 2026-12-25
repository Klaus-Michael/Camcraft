//! Kernel pins of the Rotary Contour rings (#7175, slice 2): each
//! refusal by its own words (a tilted tool, a radial band, a ladder past
//! the ring cap), the held-end stop and its note, the equator stop of
//! one station, and the body read on the radial lift.
//!
//! Provenance: our own fixtures (an elliptical bar, a plate, a floating
//! shelf, built from plane geometry). No vendor material consulted.

use super::*;
use super::super::rotary_contour_ring::{Body, Ring, Spot};
use crate::finishing3d::{self, Finish3DParams};
use crate::tools::ToolKind;

const BALL: f64 = 3.0;
const STILL: AxisControl = AxisControl { lead_deg: 0.0, lag_deg: 0.0, max_tilt_deg: None };

fn x_axis() -> Axis {
    Axis { origin: Point3::new(0.0, 0.0, 0.0), dir: Point3::new(1.0, 0.0, 0.0) }
}

/// A 6 mm ball whose shank is no wider than the ball and whose holder
/// is out of reach: no body stop unless a test states one.
fn ball() -> Tool {
    Tool {
        kind: ToolKind::BallNose,
        diameter: 2.0 * BALL,
        corner_r: BALL,
        tip_angle: 0.0,
        thread_form: Default::default(),
        pitch: 0.0,
        pitch_min: 0.0,
        thread_hand: Default::default(),
        cutter_hand: Default::default(),
        nose_radius: 0.0,
        width: 0.0,
        flute_len: 30.0,
        shank_d: 2.0 * BALL,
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

fn params(tolerance: f64) -> Finish3DParams {
    Finish3DParams {
        gap_link: finishing3d::GapLink::Jump,
        pattern: finishing3d::FinishPattern::Parallel,
        stepover: None,
        tool_diameter: 2.0 * BALL,
        tolerance,
        chord_tolerance: None,
        clearance_z: 45.0,
        retract_z: None,
        top_z: 10.0,
        bottom_z: -10.0,
        feed: 500.0,
        plunge_feed: 100.0,
        climb: true,
        ramp: false,
        min_step: None,
        ramp_angle: 45.0,
        entry_ramp: false,
        steep_stepover: None,
        pencil_reference: None,
        waterlines: true,
    }
}

/// A closed box from `lo` to `hi`.
fn cuboid(lo: Point3, hi: Point3) -> Vec<Triangle> {
    let p = |i: u8| {
        Point3::new(if i & 1 == 0 { lo.x } else { hi.x }, if i & 2 == 0 { lo.y } else { hi.y }, if i & 4 == 0 { lo.z } else { hi.z })
    };
    let mut f = Vec::new();
    for [a, b, c, d] in [[0, 2, 6, 4], [1, 5, 7, 3], [0, 4, 5, 1], [2, 3, 7, 6], [0, 1, 3, 2], [4, 6, 7, 5]] {
        f.push(Triangle::new(p(a), p(b), p(c)));
        f.push(Triangle::new(p(a), p(c), p(d)));
    }
    f
}

/// An elliptical bar along +X from `x0` to `x1`, semi-axes `a` (Y) and
/// `b` (Z), 96 points round, its ends fans to the axis.
fn ellipse(x0: f64, x1: f64, a: f64, b: f64) -> Vec<Triangle> {
    let n = 96;
    let pt = |i: usize, x: f64| {
        let th = std::f64::consts::TAU * (i % n) as f64 / n as f64;
        Point3::new(x, a * th.cos(), b * th.sin())
    };
    let (c0, c1) = (Point3::new(x0, 0.0, 0.0), Point3::new(x1, 0.0, 0.0));
    let mut f = Vec::new();
    for i in 0..n {
        f.push(Triangle::new(pt(i, x0), pt(i + 1, x0), pt(i + 1, x1)));
        f.push(Triangle::new(pt(i, x0), pt(i + 1, x1), pt(i, x1)));
        f.push(Triangle::new(c0, pt(i + 1, x0), pt(i, x0)));
        f.push(Triangle::new(c1, pt(i, x1), pt(i + 1, x1)));
    }
    f
}

fn bar() -> Vec<Triangle> {
    ellipse(0.0, 20.0, 8.0, 5.0)
}

fn plan(facets: &[Triangle], stock: Option<&[Triangle]>, tool: &Tool, p: &Finish3DParams, c: &AxisControl, radial: RadialHeights) -> Result<Toolpath, String> {
    rotary_contour_rings(facets, stock, &x_axis(), tool, p, c, radial).map_err(|e| e.to_string())
}

#[test]
fn a_tilted_tool_is_refused_by_name() {
    let lead = AxisControl { lead_deg: 5.0, ..STILL };
    let e = plan(&bar(), None, &ball(), &params(0.05), &lead, RadialHeights::NONE).expect_err("a lead is refused");
    assert!(e.contains("Rotary Contour poses the tool on the radial only"), "{e}");
    assert!(e.contains("5 degrees of lead and 0 degrees of side tilt"), "{e}");
    let lag = AxisControl { lag_deg: 3.0, ..STILL };
    let e = plan(&bar(), None, &ball(), &params(0.05), &lag, RadialHeights::NONE).expect_err("a lag is refused");
    assert!(e.contains("0 degrees of lead and 3 degrees of side tilt"), "{e}");
}

#[test]
fn a_radial_band_is_refused_by_name() {
    for band in [RadialHeights { top: Some(7.0), ..RadialHeights::NONE }, RadialHeights { bottom: Some(2.0), ..RadialHeights::NONE }] {
        let e = plan(&bar(), None, &ball(), &params(0.05), &STILL, band).expect_err("a band is refused");
        assert!(e.contains("Rotary Contour: a radial band (top or bottom radius) is not read yet"), "{e}");
    }
}

#[test]
fn a_ladder_past_the_ring_cap_is_refused_before_it_is_planned() {
    // A 2e-6 mm tolerance gives a stepover near 5 microns: the 26 mm the
    // rings span asks for over 5000 of them.
    let e = plan(&bar(), None, &ball(), &params(2e-6), &STILL, RadialHeights::NONE).expect_err("the cap refuses");
    assert!(e.contains("rings along the part - raise the tolerance or use a larger ball"), "{e}");
    assert!(e.contains(&format!("more than {MAX_RINGS} rings")), "{e}");
}

#[test]
fn a_held_end_stops_the_rings_at_the_models_end_and_says_so() {
    let ladder = |path: &Toolpath| path.notes.iter().find(|n| n.contains(" rings over axial stations ")).cloned().unwrap_or_default();
    // Free ends: the rings run a ball radius past each.
    let free = plan(&bar(), None, &ball(), &params(0.05), &STILL, RadialHeights::NONE).expect("a free bar plans");
    assert!(ladder(&free).contains("over axial stations -3.000 to 23.000 mm"), "{:?}", free.notes);
    assert!(!free.notes.iter().any(|n| n.contains("a held end")), "{:?}", free.notes);
    // Stock 10 mm past each end: both ends are held.
    let stock = ellipse(-10.0, 30.0, 9.0, 6.0);
    let held = plan(&bar(), Some(&stock), &ball(), &params(0.05), &STILL, RadialHeights::NONE).expect("a held bar plans");
    assert!(ladder(&held).contains("over axial stations 0.000 to 20.000 mm"), "{:?}", held.notes);
    for end in ["0.000", "20.000"] {
        let said = format!("the stock goes on past the model's end at axial station {end} mm (a held end)");
        assert!(held.notes.iter().any(|n| n.contains(&said)), "{end}: {:?}", held.notes);
    }
}

#[test]
fn a_face_beside_the_ball_at_its_equator_stops_the_station() {
    // The bar with a plate standing square to the axis at x = 20: a ball
    // centred r + 1.5 margins short of it rests on the bar with the
    // plate's face level with its equator, inside the contact guard's
    // reach (r + 2 margins) and outside the push-out's (r + 1 margin).
    let mut facets = bar();
    facets.extend(cuboid(Point3::new(20.0, -15.0, -15.0), Point3::new(22.0, 15.0, 15.0)));
    let ax = x_axis();
    let b = basis(&ax).expect("a basis");
    let drop = RadialDrop::new(&facets, &ax, BALL).expect("a drop");
    let boxes = boxes_of(&facets);
    let body = Body { segs: Vec::new(), rho_mesh: mesh_radius(&ax, &facets), facets: &facets, boxes: &boxes };
    let margin = ARC_FIT_TOL;
    let ring = |v: f64| Ring::new(&ax, &b, &drop, &body, &facets, BALL, margin, v);
    for th in [0.0, 1.0, 2.5, 4.0] {
        let beside = ring(20.0 - BALL - 1.5 * margin).spot(th).expect("a spot");
        assert!(matches!(beside, Spot::Side), "at {th} rad the plate's face is at the equator: {beside:?}");
        let clear = ring(10.0).spot(th).expect("a spot");
        assert!(matches!(clear, Spot::At(_)), "at {th} rad mid-bar the ball rests: {clear:?}");
    }
}

#[test]
fn a_shelf_beside_the_tools_way_out_refuses_the_program() {
    // A shelf floats over the bar (z 20..21, y from 4.5) - the ball
    // passes beside its edge and finishes the bar below, and a 10 mm
    // holder 5 mm past the ball centre clears it at every station, but on the
    // radial lift out to the retract cylinder the holder passes the
    // shelf's edge within half a millimetre. The program is refused.
    let mut facets = bar();
    facets.extend(cuboid(Point3::new(5.0, 4.5, 20.0), Point3::new(15.0, 30.0, 21.0)));
    let mut tool = ball();
    (tool.flute_len, tool.shank_len, tool.holder_d, tool.holder_len) = (2.0 * BALL, 2.0, 10.0, 2.0);
    let e = plan(&facets, None, &tool, &params(0.05), &STILL, RadialHeights::NONE).expect_err("the lift is refused");
    assert!(e.contains("on the radial lift between the ring at axial station"), "{e}");
    // The plain ball, holder out of the way, plans the same part.
    let mut plain = ball();
    plain.holder_d = 2.0 * BALL;
    assert!(plan(&facets, None, &plain, &params(0.05), &STILL, RadialHeights::NONE).is_ok(), "the part plans without the holder");
}

#[test]
fn the_rest_note_names_where_the_shank_stopped_the_rings_and_how_deep() {
    // The bar with a plate square to the axis at x = 20 and an 8 mm
    // shank 9 mm past the ball centre: rings within 4.5 mm of the plate
    // carry the shank within half a millimetre of its face and stop. The
    // stock is an elliptical blank 2 mm proud of the bar all round, so
    // the stations left stand under 2 mm of it.
    let mut facets = bar();
    facets.extend(cuboid(Point3::new(20.0, -15.0, -15.0), Point3::new(22.0, 15.0, 15.0)));
    let stock = ellipse(-5.0, 25.0, 10.0, 7.0);
    let mut tool = ball();
    (tool.flute_len, tool.shank_d) = (12.0, 8.0);
    let path = plan(&facets, Some(&stock), &tool, &params(0.05), &STILL, RadialHeights::NONE).expect("the flanged bar plans");
    let note = path.notes.iter().find(|n| n.contains("the rings stop where the radial ball cannot finish")).expect("a rest note");
    let body = note.split("; ").find(|s| s.contains("shank or holder")).unwrap_or_else(|| panic!("the body stops are named: {note}"));
    let nums: Vec<f64> = body
        .split(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-'))
        .filter_map(|s| s.parse::<f64>().ok())
        .collect();
    // [count, margin 0.5, lo, hi, depth]
    let [_, _, lo, hi, deep] = nums[..] else { panic!("count, margin, range and depth: {body}") };
    assert!((15.0..=17.1).contains(&lo) && (15.0..=17.1).contains(&hi), "the stops stand beside the plate: {body}");
    assert!((1.5..=2.6).contains(&deep), "under the blank's 2 mm: {body}");
    assert!(body.contains("of the stated stock deep"), "{body}");
}
