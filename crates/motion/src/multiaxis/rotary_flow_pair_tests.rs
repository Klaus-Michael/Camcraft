//! Unit pins of the pairing and turns reads (#6076): the anchor a
//! closed pair takes when the picks started at mismatched vertices,
//! the band width the fixed pairing makes the whole kernel read on
//! the mitered tube, and the signed turns law. The fixtures are the
//! rotary_flow unit suite's own shapes, recreated here small and
//! local: each test layer keeps its fixtures independent.

use super::*;
use super::super::axis::Axis;
use super::super::rotary_flow::{rotary_flow, RotaryFlowParams, RotaryLinkStyle};
use super::super::rotary_flow_unwrap::{align_pair, basis, cross_width};
use super::super::tilt::AxisControl;
use crate::geometry::Triangle;
use crate::tools::{Tool, ToolKind};

fn p3(x: f64, y: f64, z: f64) -> Point3 {
    Point3::new(x, y, z)
}

/// The ball the kernel demands (the drilling tests' own tool shape,
/// kind swapped to the ball law).
fn ball(d: f64) -> Tool {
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
        flute_len: 30.0,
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

fn params<'a>(tool: &'a Tool) -> RotaryFlowParams<'a> {
    RotaryFlowParams {
        tool,
        stepover: Some(2.0),
        tolerance: 0.05,
        clearance: 35.0,
        retract: None,
        feed: 500.0,
        plunge_feed: 100.0,
        climb: true,
        link_style: RotaryLinkStyle::Lift,
        lateral_shift: 0.0,
        pass_lead: Default::default(),
        lean_about_axis: false,
    }
}

/// The tube along world X: square end at x = 0, the far end cut by the
/// 45-degree plane x + y = q.
fn mitered_tube(r: f64, q: f64, n: usize) -> Vec<Triangle> {
    let ring = |x: f64, j: usize| {
        let th = TAU * j as f64 / n as f64;
        Point3::new(x, r * th.cos(), r * th.sin())
    };
    let cut = |j: usize| q - r * (TAU * j as f64 / n as f64).cos();
    let mut f = Vec::new();
    for j in 0..n {
        let k = (j + 1) % n;
        let (a1, a2, b1, b2) = (ring(0.0, j), ring(0.0, k), ring(cut(j), j), ring(cut(k), k));
        f.push(Triangle::new(a1, a2, b2));
        f.push(Triangle::new(a1, b2, b1));
    }
    let (c0, cq) = (p3(0.0, 0.0, 0.0), p3(q, 0.0, 0.0));
    for j in 0..n {
        let k = (j + 1) % n;
        f.push(Triangle::new(c0, ring(0.0, k), ring(0.0, j)));
        f.push(Triangle::new(cq, ring(cut(j), j), ring(cut(k), k)));
    }
    f
}

/// A helical guide on the tube's wall: one full turn, `pitch` of axial
/// rise from `x0`, winding with the azimuth. `x0` stands in from the
/// square end so no station rides the cap's own rim.
fn wall_helix(r: f64, x0: f64, pitch: f64, n: usize) -> Vec<Point3> {
    (0..=n)
        .map(|j| {
            let th = TAU * j as f64 / n as f64;
            Point3::new(x0 + pitch * th / TAU, r * th.cos(), r * th.sin())
        })
        .collect()
}

#[test]
fn side_turns_reads_windings_about_the_axis() {
    // #6076: the exposed kernel read. A closed ring is one whole
    // turn; a one-pitch helix is one; a half arc is half; a ring
    // walked backwards reads MINUS one - the sign is the walk's own
    // read, and whole turns close either way (the review's NIT).
    let ax = Axis { origin: p3(0.0, 0.0, 0.0), dir: p3(1.0, 0.0, 0.0) };
    let ring: Vec<Point3> = (0..=12)
        .map(|i| {
            let th = TAU * i as f64 / 12.0;
            p3(5.0, 8.0 * th.cos(), 8.0 * th.sin())
        })
        .collect();
    let turns = side_turns(&ring, &ax).expect("ring unwinds");
    assert!((turns - 1.0).abs() < 1e-9, "a closed ring is one turn: {turns}");
    let mut rev = ring.clone();
    rev.reverse();
    let turns = side_turns(&rev, &ax).expect("reversed ring unwinds");
    assert!((turns + 1.0).abs() < 1e-9, "a backwards ring reads minus one: {turns}");
    let arc: Vec<Point3> = ring[..=6].to_vec();
    let turns = side_turns(&arc, &ax).expect("arc unwinds");
    assert!((turns - 0.5).abs() < 1e-9, "the half arc is half a turn: {turns}");
    let helix = wall_helix(8.0, 2.0, 10.0, 16);
    let turns = side_turns(&helix, &ax).expect("helix unwinds");
    assert!((turns - 1.0).abs() < 1e-9, "one pitch is one turn: {turns}");
    // A chain through the axis line reads None - the generation
    // refusals name that pick at its own vertex, this read never
    // guesses past one.
    let on_axis = vec![p3(5.0, 0.0, 0.0), p3(6.0, 8.0, 0.0)];
    assert!(side_turns(&on_axis, &ax).is_none(), "on-axis picks are None");
}

#[test]
fn closed_pairs_reanchor_their_walk_and_the_band_reads_its_offset() {
    // #6076 (the oval part's false "the band is narrower than the
    // tool"): a closed side chain's start vertex is the pick order's
    // accident. Matched place to place, two rings started at
    // different vertices wind against themselves - the width reads a
    // skew, the passes skew, and on a shaped end the stations drift
    // past the rim, where the ball cannot push out though the tool
    // fits the band. The pairing law re-anchors the second chain at
    // its own vertex nearest the first's start azimuth; the band
    // then reads the rings' own axial offset - for EITHER winding.
    let ax = Axis { origin: p3(0.0, 0.0, 0.0), dir: p3(1.0, 0.0, 0.0) };
    let bs = basis(&ax).expect("basis");
    let ring = |x: f64, off: usize| -> Vec<Point3> {
        (0..=16)
            .map(|i| {
                let j = (i + off) % 16;
                let th = TAU * j as f64 / 16.0;
                p3(x, 8.0 * th.cos(), 8.0 * th.sin())
            })
            .collect()
    };
    let a_pts = ring(12.0, 0);
    let b_pts = ring(22.0, 7); // the user's Side B started at vertex 7
    assert!(closed_ring(&a_pts, 1e-9) && closed_ring(&b_pts, 1e-9));
    assert!(!closed_ring(&wall_helix(8.0, 2.0, 10.0, 16), 1e-9), "a helix end does not close");
    let a = unwrap(&ax, &bs, &a_pts);
    let j = pair_rotation(a.th[0], &ax, &bs, &b_pts);
    // b's WALK started at its vertex 7 (azimuth 157.5 deg); the walk
    // index standing at a's start azimuth (0) is 9 - b's own vertex
    // 0. That is where the pairing re-anchors the walk.
    assert_eq!(j, 9, "the anchor is b's vertex standing at a's start");
    let mut b_fixed = unwrap(&ax, &bs, &rotated_closed(&b_pts, j));
    assert!(
        (b_fixed.th[0] - a.th[0]).abs() < 1e-9,
        "the re-anchored walk starts paired: {} vs {}",
        b_fixed.th[0],
        a.th[0]
    );
    // The OLD pairing (the pick order's accident kept): the same two
    // rings wound against themselves read far wider than the offset.
    let mut b_bad = unwrap(&ax, &bs, &b_pts);
    align_pair(&a, &mut b_bad, 64);
    let w_bad = cross_width(&a, &b_bad, 8.0, 64);
    // The developed skew of a 157.5 deg phase wound against a 10 mm
    // offset: sqrt(10^2 + (8 x 157.5 deg)^2) = 24.16, not the rings'
    // own 10 mm.
    assert!(
        (w_bad - (100.0 + (8.0 * 7.0 * TAU / 16.0).powi(2)).sqrt()).abs() < 0.01,
        "the unpaired band reads the skew: {w_bad}"
    );
    // The fixed pairing at the unit level: the width is the rings'
    // own axial offset again, exact.
    align_pair(&a, &mut b_fixed, 64);
    let w = cross_width(&a, &b_fixed, 8.0, 64);
    assert!((w - 10.0).abs() < 1e-9, "the paired width is the offset: {w}");
    // The fixed pairing: the whole kernel agrees - a program whose
    // band spans the rings' own 10.000 mm, on the mitered tube the
    // angled end stands on.
    let t = ball(2.0);
    let mut p = params(&t);
    p.stepover = Some(1.0);
    let facets = mitered_tube(10.0, 40.0, 16);
    // The rings on the tube's own wall: x = 12 and x = 22 stand on
    // it exactly at r = 10 - rebuild them at the fixture's radius.
    let wall = |x: f64, off: usize| -> Vec<Point3> {
        (0..=16)
            .map(|i| {
                let j = (i + off) % 16;
                let th = TAU * j as f64 / 16.0;
                p3(x, 10.0 * th.cos(), 10.0 * th.sin())
            })
            .collect()
    };
    let path = rotary_flow(&[wall(12.0, 0), wall(22.0, 7)], &facets, &ax, &p, &AxisControl::default())
        .expect("two closed rings generate on the mitered tube");
    let width_note = path
        .notes
        .iter()
        .find(|n| n.contains("band 1 spans"))
        .expect("the band width is stated");
    let width: f64 = width_note
        .split("band 1 spans ")
        .nth(1)
        .and_then(|s| s.split(" mm").next())
        .and_then(|s| s.parse().ok())
        .expect("the width parses");
    assert!(
        (width - 10.0).abs() < 0.01,
        "the band is the rings' offset, read {width}: {:?}",
        path.notes
    );
    assert!(
        path.notes.iter().any(|n| n.contains("winds from the vertex nearest")),
        "the re-anchor is said by name: {:?}",
        path.notes
    );
}
