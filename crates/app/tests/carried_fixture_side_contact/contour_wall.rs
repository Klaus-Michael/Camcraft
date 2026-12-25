//! #7363: a fixture at a contour-cut wall of a carried part: touching
//! is contact, into the part reads its real depth, never the depth of
//! the uncut blank. Provenance: our own synthetic contoured block.

use super::*;

// A flipped setup whose first setup cut an outside contour down a
// side wall (the blank under the contour depth stays uncut). Setup1:
// a 50 x 30 x 41 blank at Z -40..1, faced to Z 0, a 30 x 20 part
// (X +-15, Y +-10, Z -20..0) contoured with a 10 mm end mill to Z -20.
// Setup2: turned 180 deg about X about the part's centre, so the part
// stands on its faced top at Z -20, the contour wall spans Z -20..0 and
// the uncut blank is the slab Z 0..20 above it. The uncut block's
// bottom in that frame is Z -21 (the faced-off millimetre).
const CONTOUR_TOOL: &str = "EM-1000-4FL";

fn contour_to(top: f64, bottom: f64) -> OpParams {
    let mut p = contour();
    if let OpParams::Contour { top_z, bottom_z, stepdown, .. } = &mut p {
        *top_z = Height::fixed(top);
        *bottom_z = Height::fixed(bottom);
        *stepdown = 5.0;
    }
    p
}

fn flipped_contour_with(fixtures: &[(&str, Point3, Point3)]) -> World {
    let world = new_world();
    let mut h = History::default();
    h.execute(
        &world,
        ImportModel::from_mesh("part", cube(Point3::new(-15.0, -10.0, -20.0), Point3::new(15.0, 10.0, 0.0))),
    );
    let at = Location { pos: Point3::new(0.0, 0.0, -40.0), ..Default::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 50.0, dy: 30.0, dz: 41.0 }, at).expect("stock"));
    let tool = catalog().into_iter().find(|(n, _)| *n == CONTOUR_TOOL).map(|(_, t)| t).expect("tool");
    h.execute(&world, AddTool::new(&world, CONTOUR_TOOL, tool).expect("add tool"));
    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
    h.execute(&world, CreateOperation::new(&world, "Top", CONTOUR_TOOL, SrcRef::Stock, face_op(0.0)).expect("face"));
    h.execute(&world, GenerateOperation::new(&world, "Top").expect("gen face"));
    h.execute(
        &world,
        CreateOperation::new(&world, "Wall", CONTOUR_TOOL, SrcRef::Entity("part".into()), contour_to(0.0, -20.0))
            .expect("contour"),
    );
    h.execute(&world, GenerateOperation::new(&world, "Wall").expect("gen contour"));
    h.execute(&world, CreateSetup::new(&world, None, Some("Setup1")).expect("Setup2"));
    h.execute(&world, AlignPartToSetup::preset(&world, "Setup2", AlignPreset::FlipX).expect("flip"));
    h.execute(&world, CreateOperation::new(&world, "Back", CONTOUR_TOOL, SrcRef::Stock, face_op(20.0)).expect("op2"));
    h.execute(&world, GenerateOperation::new(&world, "Back").expect("gen2"));
    for (name, lo, hi) in fixtures {
        h.execute(&world, ImportModel::from_mesh(name, Mesh::from_facets(cube(*lo, *hi).facets.to_vec())));
        h.execute(&world, TagFixture::new(&world, name, Some("Setup2")).expect("tag fixture"));
    }
    world
}

/// Two jaws gripping the contoured X walls, `gap` mm outside each wall
/// (negative = into the part), jaw top Z -17, clear of the blank corners.
fn jaws(gap: f64) -> [(&'static str, Point3, Point3); 2] {
    [
        ("JawFixed", Point3::new(-24.0, -8.0, -30.0), Point3::new(-15.0 - gap, 8.0, -17.0)),
        ("JawMoving", Point3::new(15.0 + gap, -8.0, -30.0), Point3::new(24.0, 8.0, -17.0)),
    ]
}

/// Two parallels under the part's faced top (Z -20), running past both
/// contoured X walls as parallels do; `top` is their top face.
fn parallels(top: f64) -> [(&'static str, Point3, Point3); 2] {
    [
        ("ParallelA", Point3::new(-22.0, -9.0, -30.0), Point3::new(22.0, -5.0, top)),
        ("ParallelB", Point3::new(-22.0, 5.0, -30.0), Point3::new(22.0, 9.0, top)),
    ]
}

fn depths(world: &World) -> Vec<(String, f64)> {
    carried_fixture_problems(world)
        .iter()
        .map(|line| {
            let name = line.split("fixture '").nth(1).and_then(|s| s.split('\'').next()).unwrap_or_default();
            let d = line
                .split(" mm deep")
                .next()
                .and_then(|s| s.rsplit('(').next())
                .and_then(|s| s.parse::<f64>().ok())
                .unwrap_or(f64::NAN);
            (name.to_string(), d)
        })
        .collect()
}

#[test]
fn flipped_contour_wall_jaw_in_contact_is_held() {
    for gap in [0.002, 0.0, 0.005, 0.02] {
        let world = flipped_contour_with(&jaws(gap));
        let r = carried_fixture_problems(&world);
        assert!(r.is_empty(), "jaws {gap} mm off the contoured walls touch, never reach the blank: {r:?}");
    }
}

#[test]
fn flipped_contour_wall_jaw_into_the_part_reports_its_real_depth() {
    // The law's depth is the Z overlap of steel and material: a jaw
    // 0.05 or 0.5 mm into the X wall overlaps the part from its faced
    // top (Z -20) to the jaw top (Z -17), 3 mm - never the 4 mm down to
    // the uncut block's bottom (Z -21).
    for into in [0.05, 0.5] {
        let world = flipped_contour_with(&jaws(-into));
        let got = depths(&world);
        assert_eq!(got.len(), 2, "both jaws {into} mm into the part: {got:?}");
        for (name, d) in &got {
            assert!((d - 3.0).abs() < 0.011, "{name} {into} mm into the wall reads {d} mm, expected 3.00: {got:?}");
        }
    }
}

#[test]
fn flipped_contour_parallels_under_the_part() {
    for top in [-20.0, -20.005, -20.02] {
        let world = flipped_contour_with(&parallels(top));
        let r = carried_fixture_problems(&world);
        assert!(r.is_empty(), "parallels topped at {top} seat the part past its contoured walls: {r:?}");
    }
    for into in [0.05, 0.5] {
        let world = flipped_contour_with(&parallels(-20.0 + into));
        let got = depths(&world);
        assert_eq!(got.len(), 2, "both parallels {into} mm into the part: {got:?}");
        for (name, d) in &got {
            assert!((d - into).abs() < 0.011, "{name} {into} mm into the part reads {d} mm: {got:?}");
        }
    }
}

// The same contoured part carried into a setup turned on
// its side, where each read of the carried stock is an exact ray across
// every cut. Setup1: a 50 x 30 block at Z -40..0, the 30 x 20 outline
// (X +-15, Y +-10) contoured by a 10 mm end mill in levels at Z -5,
// -10, -15 and -20, round arc corners. Turned 90 deg about X (X' = X, Y' = -Z,
// Z' = Y): the contoured X walls stay upright at X +-15, the part spans
// Y' 0..20 and Z' -10..10, the uncut blank is Y' 20..40, and the
// carried block reaches down to Z' -15. Each level's floor is a plane
// Y' = 5, 10, 15, 20 that the side-on reads run in.
fn side_turned_contour_body() -> Body {
    let mut stock = CarriedStock::Column(Body::on_floor(
        Dexel::block(-25.0, -15.0, 25.0, 15.0, 0.0, 1.0).expect("block"),
        -40.0,
    ));
    let p = Point3::new;
    let arc = |from: Point3, to: Point3, cx: f64, cy: f64| {
        Move::new(MoveKind::Feed, from, to, Some(800.0)).with_arc(camcraft_app::geo2d::Point2::new(cx, cy), true)
    };
    let mut moves = Vec::new();
    for z in [-5.0, -10.0, -15.0, -20.0] {
        moves.extend([
            Move::new(MoveKind::Feed, p(20.0, -10.0, z), p(20.0, 10.0, z), Some(800.0)),
            arc(p(20.0, 10.0, z), p(15.0, 15.0, z), 15.0, 10.0),
            Move::new(MoveKind::Feed, p(15.0, 15.0, z), p(-15.0, 15.0, z), Some(800.0)),
            arc(p(-15.0, 15.0, z), p(-20.0, 10.0, z), -15.0, 10.0),
            Move::new(MoveKind::Feed, p(-20.0, 10.0, z), p(-20.0, -10.0, z), Some(800.0)),
            arc(p(-20.0, -10.0, z), p(-15.0, -15.0, z), -15.0, -10.0),
            Move::new(MoveKind::Feed, p(-15.0, -15.0, z), p(15.0, -15.0, z), Some(800.0)),
            arc(p(15.0, -15.0, z), p(20.0, -10.0, z), 15.0, -10.0),
        ]);
    }
    stock
        .simulate(&[SimOp { moves: &moves, radius: 5.0, ball: false, cone: None, corner: None }])
        .expect("contour");
    let side = CarryTurn::from_matrix([[1.0, 0.0, 0.0], [0.0, 0.0, -1.0], [0.0, 1.0, 0.0]], [0.0; 3]).expect("side turn");
    let body = stock.carry_through(&side).expect("carry").into_body().expect("body");
    assert!(body.has_continuous_history(), "the side carry keeps its exact history");
    body
}

/// Both readings of the law: the box verdict and the mesh judgement.
fn both_depths(body: &Body, b: &FixtureBox) -> (Option<f64>, Option<f64>) {
    (penetration(body, b), mesh_depth(body, b))
}

fn near(d: Option<f64>, want: f64) -> bool {
    d.is_some_and(|d| (d - want).abs() < 0.011)
}

#[test]
fn side_turned_contour_wall_jaw_in_contact_is_held_and_into_the_part_reads_its_real_depth() {
    let body = side_turned_contour_body();
    // Jaws on the X walls, inside the part's length (Y' 2..18), top Z' -3,
    // short of the blank corners the round contour leaves (X within +-20).
    let jaw = |gap: f64, right: bool| {
        if right {
            FixtureBox { min: Point3::new(15.0 + gap, 2.0, -20.0), max: Point3::new(20.0, 18.0, -3.0) }
        } else {
            FixtureBox { min: Point3::new(-20.0, 2.0, -20.0), max: Point3::new(-15.0 - gap, 18.0, -3.0) }
        }
    };
    for right in [true, false] {
        for gap in [0.002, 0.0, 0.005, 0.02] {
            let got = both_depths(&body, &jaw(gap, right));
            assert_eq!(got, (None, None), "jaw (right {right}) {gap} mm off the contoured wall is contact: {got:?}");
        }
        // Into the wall by less than the contact tolerance: the box flags
        // it, the mesh judgement holds it.
        assert_eq!(mesh_depth(&body, &jaw(-0.005, right)), None, "jaw (right {right}) 0.005 mm into the wall is contact");
        // Into the part: steel overlaps the part from Z' -10 to the jaw
        // top -3, 7 mm - never the 12 mm down to the block's bottom.
        for into in [0.05, 0.5] {
            let (boxed, meshed) = both_depths(&body, &jaw(-into, right));
            assert!(near(boxed, 7.0) && near(meshed, 7.0), "jaw (right {right}) {into} mm into the wall: box {boxed:?}, mesh {meshed:?}");
        }
    }
}

#[test]
fn side_turned_contour_parallels_under_the_contoured_wall() {
    let body = side_turned_contour_body();
    // Parallels under the part's contoured -Y wall (Z' -10), running past
    // both X walls as parallels do.
    let rail = |y0: f64, top: f64| FixtureBox { min: Point3::new(-22.0, y0, -20.0), max: Point3::new(22.0, y0 + 6.0, top) };
    for y0 in [2.0, 12.0] {
        for top in [-10.0, -10.005, -10.02] {
            let got = both_depths(&body, &rail(y0, top));
            assert_eq!(got, (None, None), "parallel at Y' {y0} topped at {top} seats the part: {got:?}");
        }
        for into in [0.05, 0.5] {
            let (boxed, meshed) = both_depths(&body, &rail(y0, -10.0 + into));
            assert!(near(boxed, into) && near(meshed, into), "parallel at Y' {y0} {into} mm into the part: box {boxed:?}, mesh {meshed:?}");
        }
    }
}


#[test]
fn side_turned_contour_steel_deep_in_the_part_reports_its_full_depth() {
    // The exact scan stops once the verdict is settled; the depth reported
    // is still the deepest the column reads prove, not the first region
    // past the contact tolerance the scan happens to settle.
    let body = side_turned_contour_body();
    let steel = |lo: (f64, f64, f64), hi: (f64, f64, f64)| FixtureBox {
        min: Point3::new(lo.0, lo.1, lo.2),
        max: Point3::new(hi.0, hi.1, hi.2),
    };
    for (what, b, want) in [
        // Sunk 4 mm into the part's +Z' face (Z' 10).
        ("plug in the top face", steel((-5.0, 4.0, 6.0), (5.0, 16.0, 14.0)), 4.0),
        // Up from below through the part's -Z' face (Z' -10) to Z' -3.
        ("block under the part", steel((-5.0, 4.0, -20.0), (5.0, 16.0, -3.0)), 7.0),
        // Through the whole part's height, Z' -10..10.
        ("bar through the part", steel((-5.0, 4.0, -20.0), (5.0, 16.0, 14.0)), 20.0),
        // A jaw 3 mm into the X' 15 wall, top Z' -3.
        ("jaw 3 mm into the wall", steel((12.0, 2.0, -20.0), (20.0, 18.0, -3.0)), 7.0),
    ] {
        let (boxed, meshed) = both_depths(&body, &b);
        assert!(near(boxed, want) && near(meshed, want), "{what}: box {boxed:?}, mesh {meshed:?}, want {want}");
    }
}
