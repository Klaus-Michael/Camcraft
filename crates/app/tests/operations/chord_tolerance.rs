//! The chord tolerance over the command surface (#4627): an op at Auto
//! and an op stating today's derived quarter post the same moves, and a
//! stated finer chord re-fits the lines while the envelope verdict
//! still passes clean - the split the user asked for, pinned end to
//! end through create, generate and the cached path.
//! Provenance: our own fixture (the finishing suite's lug section).
//!
//! Gate map (M4.4): covers app::operation (Finish3D params through to
//! the cached toolpath) and the digest step that keeps an Auto op's
//! stamp; the fit law itself is pinned in the motion suite
//! (`finishing3d::chord_fit`).

use flecs_ecs::prelude::World;

use camcraft_app::commands::{
    AddTool, CreateOperation, CreateSetup, GenerateOperation, History, ImportModel, SetStock,
};
use camcraft_app::finishing3d::FinishPattern;
use camcraft_app::geometry::{Mesh, Point3, Triangle};
use camcraft_app::model;
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;

const TOL: f64 = 0.05;

fn p3(x: f64, y: f64, z: f64) -> Point3 {
    Point3::new(x, y, z)
}

/// The base slab under the convex ridge arc: the overhang suite's lug
/// section, standing as the part.
fn ridge_facets() -> Vec<Triangle> {
    let r_cyl = 9.66;
    let n = 350usize;
    let mut ridge = Vec::with_capacity(n + 1);
    for i in 0..=n {
        let th = std::f64::consts::PI * (i as f64) / (n as f64);
        ridge.push((r_cyl * th.cos(), r_cyl * th.sin()));
    }
    let base = vec![(-32.36, -4.0), (32.36, -4.0), (32.36, 0.0), (-32.36, 0.0)];
    let mut tris = Vec::new();
    for poly in [base, ridge] {
        let (y0, y1) = (-1.6, 1.6);
        let m = poly.len();
        for i in 1..(m - 1) {
            let (x0, z0) = poly[0];
            let (xa, za) = poly[i];
            let (xb, zb) = poly[i + 1];
            tris.push(Triangle::new(p3(x0, y0, z0), p3(xa, y0, za), p3(xb, y0, zb)));
            tris.push(Triangle::new(p3(x0, y1, z0), p3(xb, y1, zb), p3(xa, y1, za)));
        }
        for i in 0..m {
            let (ax, az) = poly[i];
            let (bx, bz) = poly[(i + 1) % m];
            tris.push(Triangle::new(p3(ax, y0, az), p3(ax, y1, az), p3(bx, y1, bz)));
            tris.push(Triangle::new(p3(ax, y0, az), p3(bx, y1, bz), p3(bx, y0, bz)));
        }
    }
    tris
}

fn finish(chord_tolerance: Option<f64>, top: f64, bottom: f64, stepover: Option<f64>) -> OpParams {
    OpParams::Finish3D {
        pattern: FinishPattern::Parallel,
        direction_angle: 0.0,
        pass_start: Default::default(),
        stepover,
        tolerance: TOL,
        chord_tolerance, stock_to_leave: 0.0,
        clearance_z: Height::fixed(20.0),
        retract_z: None,
        top_z: Height::fixed(top),
        bottom_z: Height::fixed(bottom),
        feed: 500.0,
        plunge_feed: 100.0,
        climb: true,
        ramp: false,
        min_step: None,
        ramp_angle: 45.0,
        entry_ramp: false,
        steep_stepover: None,
        pencil_reference: None,
        fill_openings: None,
        gap_link: camcraft_app::finishing3d::GapLink::Jump,
        waterlines: true,
        holder_tilt: None,
        stepdown: None,
        picks: Default::default(),
        boundary_pass: false,
        boundary_feed: None,
    }
}

/// The part, its stock, the 6 mm ball and one generated finish op.
fn generate_with(
    facets: Vec<camcraft_app::geometry::Triangle>,
    pos: Point3,
    stock: StockShape,
    params: OpParams,
) -> camcraft_app::schema::Toolpath {
    let world: World = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", Mesh::from_facets(facets)));
    let at = Location {
        pos,
        ..Default::default()
    };
    h.execute(&world, SetStock::new(&world, stock, at).expect("stock"));
    let tool = catalog()
        .into_iter()
        .find(|(n, _)| *n == "BN-0600")
        .expect("catalog ball")
        .1;
    h.execute(&world, AddTool::new(&world, "BN-0600", tool).expect("tool"));
    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
    h.execute(
        &world,
        CreateOperation::new(&world, "FIN", "BN-0600", SrcRef::Entity("part".into()), params).expect("create"),
    );
    h.execute(&world, GenerateOperation::new(&world, "FIN").expect("generate"));
    let e = model::find_by_name(&world, "FIN").expect("op");
    model::toolpath_of(&world, &e).expect("cached path")
}

fn generate(chord_tolerance: Option<f64>) -> camcraft_app::schema::Toolpath {
    generate_with(
        ridge_facets(),
        Point3::new(-32.36, -1.6, -4.0),
        StockShape::Box {
            dx: 64.72,
            dy: 3.2,
            dz: 4.0,
        },
        finish(chord_tolerance, 9.66, 7.0, None),
    )
}

/// A 24 x 14 mm solid with a shallow roof rising in both axes: the
/// tilted-wedge probe's shape, used here because its clean verdict
/// shows a coarse chord alone cannot add a post refusal.
fn wedge_facets() -> Vec<Triangle> {
    let corners = [
        (13.0, -12.0),
        (37.0, -12.0),
        (37.0, 2.0),
        (13.0, 2.0),
    ];
    let roof = |x: f64, y: f64| 4.0 + 0.125 * (x - 13.0) + 0.0625 * (y + 12.0);
    let bottom = corners.map(|(x, y)| p3(x, y, 0.0));
    let top = corners.map(|(x, y)| p3(x, y, roof(x, y)));
    let [a, b, c, d] = bottom;
    let [e, f, g, h] = top;
    [
        [a, d, c, b],
        [e, f, g, h],
        [a, b, f, e],
        [b, c, g, f],
        [c, d, h, g],
        [d, a, e, h],
    ]
    .into_iter()
    .flat_map(|[p, q, r, s]| [Triangle::new(p, q, r), Triangle::new(p, r, s)])
    .collect()
}

fn generate_wedge(chord_tolerance: Option<f64>) -> camcraft_app::schema::Toolpath {
    generate_with(
        wedge_facets(),
        Point3::new(25.0, -5.0, 0.0),
        StockShape::Box {
            dx: 28.0,
            dy: 18.0,
            dz: 8.0,
        },
        finish(chord_tolerance, 8.0, 0.0, Some(1.0)),
    )
}

fn blocking(c: &camcraft_app::schema::Toolpath) -> usize {
    c.warnings.iter().filter(|w| w.blocks_post()).count()
}

#[test]
fn auto_and_a_stated_quarter_emit_the_same_program() {
    // The byte-identical default on the command surface: the derived
    // quarter, stated, is the same moves and the same verdicts.
    let auto = generate(None);
    let stated = generate(Some(TOL * 0.25));
    assert_eq!(auto.path, stated.path, "a stated quarter must not move a single emitted move");
    // The ridge fixture carries a pre-existing envelope note (the
    // constant-Z band grazes the ball by ~0.002 mm). What this pins is
    // that stating the derived quarter does not change that verdict.
    assert_eq!(blocking(&auto), blocking(&stated), "auto: {auto:?} / stated: {stated:?}");
}

#[test]
fn a_stated_finer_chord_refits_the_lines_and_the_verdict_holds() {
    // User request: hold the cusp, tighten the chord. The program
    // gains fit points; the envelope verdict is unchanged - the ridge
    // fixture's pre-existing note stays, and no new blocker appears.
    let auto = generate(None);
    let fine = generate(Some(0.002));
    assert_ne!(auto.path, fine.path, "a stated finer chord must change the moves");
    assert!(
        fine.path.moves.len() > auto.path.moves.len(),
        "a finer fit adds points: auto {}, fine {}",
        auto.path.moves.len(),
        fine.path.moves.len()
    );
    assert_eq!(blocking(&fine), blocking(&auto), "finer chord changed the verdict: fine: {fine:?}");
}

#[test]
fn a_coarse_stated_chord_cannot_bypass_the_envelope_on_the_command_path() {
    // A stated coarse chord must not add a blocking envelope verdict:
    // the ring and shadow fits cap it at a quarter of the cusp height.
    // This walks the same create, generate and cached-toolpath path the
    // operation editor uses, so a post refusal from the chord is pinned.
    let auto = generate_wedge(None);
    assert_eq!(blocking(&auto), 0, "the fixture must verify clean: {auto:?}");
    for coarse in [0.4, 1.0, 10.0] {
        let c = generate_wedge(Some(coarse));
        assert_eq!(blocking(&c), 0, "chord {coarse} added a blocking verdict: {c:?}");
        assert_eq!(
            c.path, auto.path,
            "chord {coarse} bypassed the quarter-cusp envelope and moved the program"
        );
    }
}
