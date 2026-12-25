//! #7223: exact GJK/BVH signed distance between swept tool bands and
//! closed fixture meshes (and box fallback), matching hand geometry
//! within 0.01 mm for positive clearance and negative penetration.
//!
//! Gate map: covers sim::fixture_mesh::distance, sim::verify::clearance.
//! Provenance: our own analytic test geometry.

use camcraft_sim::cl::{Cycle, CycleKind, Move, MoveKind, Toolpath};
use camcraft_sim::fixture::FixtureBox;
use camcraft_sim::fixture_mesh::{band_signed_distance_box, FixtureMesh};
use camcraft_sim::geo2d::Point2;
use camcraft_sim::geometry::{Point3, Triangle};
use camcraft_sim::tools::ToolGeom;
use camcraft_sim::verify::clearance::{hole_for_move, path_clearance_to_fixture};
use camcraft_sim::verify::{steel_stack, FixturePart};
use camcraft_tools::holder_profile::HolderStack;

const IN: f64 = 25.4;

/// Build a closed outward-wound box mesh `[x0..x1] x [y0..y1] x [z0..z1]`.
fn box_tris(x0: f64, x1: f64, y0: f64, y1: f64, z0: f64, z1: f64) -> Vec<Triangle> {
    let p = |x, y, z| Point3::new(x, y, z);
    let v = [
        p(x0, y0, z0), p(x1, y0, z0), p(x1, y1, z0), p(x0, y1, z0),
        p(x0, y0, z1), p(x1, y0, z1), p(x1, y1, z1), p(x0, y1, z1),
    ];
    let quads = [
        [0, 3, 2, 1], // -Z
        [4, 5, 6, 7], // +Z
        [0, 1, 5, 4], // -Y
        [2, 3, 7, 6], // +Y
        [0, 4, 7, 3], // -X
        [1, 2, 6, 5], // +X
    ];
    let mut tris = Vec::with_capacity(12);
    for [a, b, c, d] in quads {
        tris.push(Triangle::new(v[a], v[b], v[c]));
        tris.push(Triangle::new(v[a], v[c], v[d]));
    }
    tris
}

/// Two parallel bars of thickness `thick` against `y = ±half_span`,
/// height `z in [-25.4, 0.0]`, length `x in [-76.2, 76.2]`.
fn parallels_mesh(half_span: f64, thick: f64) -> (FixtureBox, FixtureMesh) {
    let mut tris = box_tris(-76.2, 76.2, -half_span, -half_span + thick, -25.4, 0.0);
    tris.extend(box_tris(-76.2, 76.2, half_span - thick, half_span, -25.4, 0.0));
    let aabb = FixtureBox {
        min: Point3::new(-76.2, -half_span, -25.4),
        max: Point3::new(76.2, half_span, 0.0),
    };
    let mesh = FixtureMesh::build(&tris).expect("closed parallels mesh");
    (aabb, mesh)
}

#[test]
fn drill_through_holes_over_parallels_matches_hand_geometry_within_0_01_mm() {
    // 770MX-style test geometry:
    // - Stock spans y in [-25.4, +25.4] mm (±1.000 in), seated on parallels whose tops are at z = 0.0.
    // - 1/4 in twist drill: radius = 0.125 in = 3.175 mm, tip plunges to z = -3.0 mm (past part bottom).
    // - 4 holes at y = ±(1.000 - 0.344) in = ±16.6624 mm (center 0.344 in = 8.7376 mm from outer face).
    // Hand geometry:
    //   distance = 0.344 in - parallel_thickness - drill_radius
    //   1/8 in (0.125 in) parallel -> 0.344 - 0.125 - 0.125 = 0.0940 in = 2.3876 mm
    //   3/16 in (0.1875 in) parallel -> 0.344 - 0.1875 - 0.125 = 0.0315 in = 0.8001 mm
    //   1/4 in (0.250 in) parallel -> 0.344 - 0.250 - 0.125 = -0.0310 in = -0.7874 mm (HIT!)
    let half_span = 1.0 * IN;
    let drill_r = 0.125 * IN;
    let hole_y = half_span - 0.344 * IN;
    let hole_xy = [[-15.0, -hole_y], [15.0, -hole_y], [15.0, hole_y], [-15.0, hole_y]];

    let mut moves = Vec::new();
    let mut cycles = Vec::new();
    let mut cur = Point3::new(0.0, 0.0, 20.0);
    for [x, y] in hole_xy {
        let first_move = moves.len();
        let top = Point3::new(x, y, 20.0);
        let r_pt = Point3::new(x, y, 14.0);
        let bot = Point3::new(x, y, -3.0);
        moves.push(Move::new(MoveKind::Rapid, cur, top, None));
        moves.push(Move::new(MoveKind::Rapid, top, r_pt, None));
        moves.push(Move::new(MoveKind::Feed, r_pt, bot, Some(150.0)));
        moves.push(Move::new(MoveKind::Rapid, bot, top, None));
        cur = top;
        cycles.push(Cycle {
            kind: CycleKind::Drill,
            xy: Point2::new(x, y),
            r_z: 14.0,
            bottom_z: -3.0,
            entry_z: 12.7,
            peck: 0.0,
            dwell: 0.0,
            first_move,
            deep: None,
        });
    }
    let path = Toolpath { moves, cycles, ..Toolpath::default() };

    let tool = ToolGeom {
        radius: drill_r,
        nose_radius: 0.0,
        flute_len: 35.0,
        shank_radius: drill_r,
        shank_len: 20.0,
        holder_radius: 19.0,
        holder_len: 40.0,
    };
    let stack = steel_stack(&tool, &HolderStack::cylinder(&tool), None);

    for (thick_in, expected_in) in [(0.125, 0.094), (0.1875, 0.0315), (0.250, -0.031)] {
        let (aabb, mesh) = parallels_mesh(half_span, thick_in * IN);
        let cl = path_clearance_to_fixture(&path, &stack, &aabb, Some(&mesh), false, None, 0.01)
            .expect("clearance computed");
        assert!(cl.used_mesh, "must use exact triangle mesh, not AABB");
        assert_eq!(cl.unjudged_moves, 0);
        let expected_mm = expected_in * IN;
        assert!(
            (cl.min_distance_mm - expected_mm).abs() < 0.01,
            "thick={thick_in} in: got {:.4} mm, expected {:.4} mm",
            cl.min_distance_mm,
            expected_mm
        );
        assert_eq!(cl.holes.len(), 4, "must report per-hole clearance for all 4 holes");
        for (i, h) in cl.holes.iter().enumerate() {
            assert_eq!(h.hole, i + 1);
            assert!(
                (h.distance_mm - expected_mm).abs() < 0.01,
                "hole {} (thick={thick_in} in): got {:.4} mm, expected {:.4} mm",
                h.hole,
                h.distance_mm,
                expected_mm
            );
            assert_eq!(hole_for_move(&path, h.move_index), Some(i + 1));
        }
        assert!(cl.cutter.is_some());
        assert!(cl.shank.is_some());
        assert!(cl.holder.is_some());
        assert_eq!(cl.min_part, FixturePart::Flute);
    }
}

#[test]
fn box_fallback_flush_z_contact_is_zero_not_negative() {
    let table = FixtureBox {
        min: Point3::new(-100.0, -100.0, -1000.0),
        max: Point3::new(100.0, 100.0, 0.0),
    };
    // Flush on table top z = 0.0: not negative (strict-dip Z law).
    let d_flush = band_signed_distance_box(
        Point3::new(0.0, 0.0, 0.0),
        Point3::new(10.0, 0.0, 0.0),
        [0.0, 0.0, 1.0],
        0.0,
        20.0,
        3.0,
        &table,
        0.0,
    )
    .expect("finite");
    assert!((0.0..1e-6).contains(&d_flush), "flush contact should be 0.0, got {d_flush}");

    // Dipping 1.5 mm below table top: signed distance = -1.5 mm.
    let d_dip = band_signed_distance_box(
        Point3::new(0.0, 0.0, -1.5),
        Point3::new(10.0, 0.0, -1.5),
        [0.0, 0.0, 1.0],
        0.0,
        20.0,
        3.0,
        &table,
        0.0,
    )
    .expect("finite");
    assert!((d_dip + 1.5).abs() < 0.01, "expected -1.5 mm, got {d_dip}");
}

#[test]
fn mesh_flush_z_contact_is_zero_not_negative() {
    let tris = box_tris(-20.0, 20.0, -20.0, 20.0, -25.4, 0.0);
    let mesh = FixtureMesh::build(&tris).expect("closed box");
    // Tool tip rests flush on the top face z = 0.0 (strict-dip Z law -> 0.0, not negative).
    let d_flush = mesh
        .band_signed_distance(Point3::new(0.0, 0.0, 0.0), Point3::new(10.0, 0.0, 0.0), 0.0, 20.0, 3.0, 0.0)
        .expect("finite");
    assert!((0.0..1e-6).contains(&d_flush), "flush contact on closed mesh must be 0.0, got {d_flush}");

    // Dipping 1.25 mm below z = 0.0 -> strictly negative (-1.25 mm).
    let d_dip = mesh
        .band_signed_distance(Point3::new(0.0, 0.0, -1.25), Point3::new(10.0, 0.0, -1.25), 0.0, 20.0, 3.0, 0.0)
        .expect("finite");
    assert!((d_dip + 1.25).abs() < 0.01, "expected -1.25 mm, got {d_dip}");
}

#[test]
fn changing_pose_and_c_axis_moves_are_marked_unjudged() {
    let tris = box_tris(-10.0, 10.0, -10.0, 10.0, -10.0, 0.0);
    let aabb = FixtureBox { min: Point3::new(-10.0, -10.0, -10.0), max: Point3::new(10.0, 10.0, 0.0) };
    let mesh = FixtureMesh::build(&tris).expect("closed");
    let tool = ToolGeom { radius: 3.0, nose_radius: 0.0, flute_len: 20.0, shank_radius: 3.0, shank_len: 20.0, holder_radius: 15.0, holder_len: 30.0 };
    let stack = steel_stack(&tool, &HolderStack::cylinder(&tool), None);

    // Move 0: upright (judged); Move 1: simultaneous pose tilt from +Z to tilted (unjudged);
    // Move 2: C-axis rotary move (unjudged).
    let m0 = Move::new(MoveKind::Feed, Point3::new(0.0, 0.0, 10.0), Point3::new(5.0, 0.0, 10.0), Some(300.0));
    let mut m1 = Move::new(MoveKind::Feed, Point3::new(5.0, 0.0, 10.0), Point3::new(10.0, 0.0, 10.0), Some(300.0));
    m1.axis = Some([0.5, 0.0, 0.8660254]);
    let mut m2 = Move::new(MoveKind::Feed, Point3::new(10.0, 0.0, 10.0), Point3::new(15.0, 0.0, 10.0), Some(300.0));
    m2.axis = Some([0.5, 0.0, 0.8660254]);
    m2.rotary = Some(45.0);
    let path = Toolpath::new(vec![m0, m1, m2]);

    let cl = path_clearance_to_fixture(&path, &stack, &aabb, Some(&mesh), false, None, 0.01).expect("some judged");
    assert_eq!(cl.unjudged_moves, 2, "changing-pose and C-axis moves must be marked unjudged");
}

#[test]
fn horizontal_pass_through_block_reports_exact_mid_segment_penetration() {
    // Block at x in [-5, 5], y in [-5, 5], z in [-10, 0].
    // Tool (radius 3 mm) runs horizontally from x = -50 to x = +50 at y = 6.5, z = -4.0.
    // Endpoints are 45 mm away from the block, but mid-segment at x = 0 the cutter rim
    // reaches y = 6.5 - 3.0 = 3.5 mm, penetrating 5.0 - 3.5 = 1.5 mm into the block's +Y face!
    let tris = box_tris(-5.0, 5.0, -5.0, 5.0, -10.0, 0.0);
    let mesh = FixtureMesh::build(&tris).expect("closed block");
    let d = mesh
        .band_signed_distance(Point3::new(-50.0, 6.5, -4.0), Point3::new(50.0, 6.5, -4.0), 0.0, 20.0, 3.0, 0.0)
        .expect("finite");
    assert!((d + 1.5).abs() < 0.01, "mid-segment penetration should be -1.5 mm, got {d}");
}

#[test]
fn chord_inside_arc_pad_is_negative_while_flush_z_stays_zero() {
    use camcraft_sim::fixture::FIXTURE_HIT_TOL;
    let aabb = FixtureBox { min: Point3::new(-5.0, -5.0, -10.0), max: Point3::new(5.0, 5.0, 0.0) };
    let mesh = FixtureMesh::build(&box_tris(-5.0, 5.0, -5.0, 5.0, -10.0, 0.0)).expect("closed");
    let pad = 0.011;
    // Chord 8 um from the +Y face (r=3.0, y=8.008 -> gap=0.008 < pad=0.011), non-flush Z (-4.0):
    // both mesh and box must report strictly negative (collision), never 0.0.
    let d_mesh = mesh
        .band_signed_distance(Point3::new(-2.0, 8.008, -4.0), Point3::new(2.0, 8.008, -4.0), 0.0, 20.0, 3.0, pad)
        .expect("finite");
    assert!(d_mesh < 0.0, "mesh chord inside arc pad must be negative, got {d_mesh}");
    let d_box = band_signed_distance_box(
        Point3::new(-2.0, 8.008, -4.0),
        Point3::new(2.0, 8.008, -4.0),
        [0.0, 0.0, 1.0],
        0.0,
        20.0,
        3.0,
        &aabb,
        pad,
    )
    .expect("finite");
    assert!(d_box < 0.0, "box chord inside arc pad must be negative, got {d_box}");
    // Chord at pad + 0.5*FIXTURE_HIT_TOL (still inside gate hit limit): box must also be < 0.0.
    let y_edge = 5.0 + 3.0 + pad + 0.5 * FIXTURE_HIT_TOL;
    let d_edge = band_signed_distance_box(
        Point3::new(-2.0, y_edge, -4.0),
        Point3::new(2.0, y_edge, -4.0),
        [0.0, 0.0, 1.0],
        0.0,
        20.0,
        3.0,
        &aabb,
        pad,
    )
    .expect("finite");
    assert!(d_edge < 0.0, "box chord inside pad+FIXTURE_HIT_TOL must be negative, got {d_edge}");
    // Flush Z contact at z = 0.0 still returns 0.0 even with a non-zero arc pad.
    let d_flush_m = mesh
        .band_signed_distance(Point3::new(0.0, 0.0, 0.0), Point3::new(2.0, 0.0, 0.0), 0.0, 20.0, 3.0, pad)
        .expect("finite");
    assert!((0.0..1e-6).contains(&d_flush_m), "mesh flush Z contact must stay 0.0, got {d_flush_m}");
    let d_flush_b = band_signed_distance_box(
        Point3::new(0.0, 0.0, 0.0),
        Point3::new(2.0, 0.0, 0.0),
        [0.0, 0.0, 1.0],
        0.0,
        20.0,
        3.0,
        &aabb,
        pad,
    )
    .expect("finite");
    assert!((0.0..1e-6).contains(&d_flush_b), "box flush Z contact must stay 0.0, got {d_flush_b}");
}
