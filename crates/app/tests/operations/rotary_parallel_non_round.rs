//! #7175: Rotary Parallel on a part clamped on the stated A line that is
//! not a shape of revolution - an elliptical bar, a two-lobe cam and a
//! square bar with large corner radii, each a prism along world X on
//! the microARC 4's stated A line through the work offset origin.
//!
//! What "right" means here, read independently of the kernel:
//!
//! - no cutting ball centre stands inside the part: the model point
//!   nearest each of nine points along every feed move's centre segment
//!   (`rotary_contact::nearest_point`) is at least the ball radius
//!   away, less a micron;
//! - the finish is whole at the samples: on the side wall (clear of the
//!   end faces by a ball radius), every facet centroid has a swept ball
//!   centre within the ball radius plus `LEFT`. The samples are facet
//!   centroids, not the cusp crests between passes: they read the stock
//!   left there, not the worst cusp;
//! - a sphere off the stated line (its normals meet at one point the
//!   line misses) is refused with the align-the-part words, never taken
//!   as freeform;
//! - the verify in the generation reports no blocking warning;
//! - a round bar on the same line keeps the whole-model judge and the
//!   laid raster: in one run, Rotary Parallel's judge answers the
//!   whole-model judge's own line, equal, and no wrap; the program
//!   carries no wrap note. Past the judge the laid arm is main's call,
//!   unchanged (its 0 is pinned by `rotary_leave::zero_is_rotary_parallel_itself`).
//!
//! Provenance: our own fixtures and commands; the ellipse, the polar
//! cam and the rounded square are elementary plane curves. No vendor
//! material consulted.

use flecs_ecs::prelude::World;

use camcraft_app::cl::{MoveKind, Toolpath};
use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, LoadMachine, SetStock};
use camcraft_app::geometry::{Mesh, Point3, Triangle};
use camcraft_app::model;
use camcraft_app::multiaxis::axis_stated::judged_any;
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::rotary_stated::{axis_lines_of, judged_parallel};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;

use super::rotary_contact::nearest_point;

// The stock to leave (#7409) and "Do not touch" (#7407) on the wrap passes.
#[path = "rotary_parallel_non_round_avoid.rs"] mod avoid;
#[path = "rotary_parallel_non_round_lead.rs"] mod lead;
#[path = "rotary_parallel_non_round_leave.rs"] mod leave;
// #7912: the wrap passes' picked-faces refusal and the radial heights' judge.
#[path = "rotary_parallel_non_round_picks.rs"] mod picks;

pub(super) const TAU: f64 = std::f64::consts::TAU;
pub(super) const MICROARC: &str = "Tormach 770MX + microARC 4";
/// The BN-0600's ball radius.
pub(super) const R: f64 = 3.0;
/// The bar's half length along X.
pub(super) const HALF: f64 = 16.0;
/// The most stock the finish may leave on the side wall, mm: the op's
/// own tolerance. The stations stand the 0.01 mm chord margin off the
/// part, so the default stepover spends only the rest on the cusp.
pub(super) const LEFT: f64 = 0.05;

/// A prism along world X over the closed section `section(t)`, `t` in
/// [0, 1) once round counter-clockwise about +X, `n` points round and
/// 8 slabs along. The flat ends are fans to the axis, wound outward:
/// a closed solid.
fn prism(n: usize, section: &dyn Fn(f64) -> (f64, f64)) -> Vec<Triangle> {
    let pt = |i: usize, x: f64| {
        let (y, z) = section(i as f64 / n as f64);
        Point3::new(x, y, z)
    };
    let slabs = 8;
    let mut f = Vec::new();
    for i in 0..n {
        let k = (i + 1) % n;
        for s in 0..slabs {
            let x0 = -HALF + 2.0 * HALF * s as f64 / slabs as f64;
            let x1 = -HALF + 2.0 * HALF * (s + 1) as f64 / slabs as f64;
            let (a1, a2, b1, b2) = (pt(i, x0), pt(k, x0), pt(i, x1), pt(k, x1));
            f.push(Triangle::new(a1, a2, b2));
            f.push(Triangle::new(a1, b2, b1));
        }
        let (c0, c1) = (Point3::new(-HALF, 0.0, 0.0), Point3::new(HALF, 0.0, 0.0));
        f.push(Triangle::new(c0, pt(k, -HALF), pt(i, -HALF)));
        f.push(Triangle::new(c1, pt(i, HALF), pt(k, HALF)));
    }
    f
}

/// An elliptical bar: semi-axes 8 (Y) and 5 (Z).
pub(super) fn ellipse() -> Vec<Triangle> {
    prism(96, &|t| {
        let (s, c) = (TAU * t).sin_cos();
        (8.0 * c, 5.0 * s)
    })
}

/// A two-lobe cam: rho = 6 + cos(2 th), convex all round.
pub(super) fn cam() -> Vec<Triangle> {
    prism(96, &|t| {
        let th = TAU * t;
        let rho = 6.0 + (2.0 * th).cos();
        (rho * th.cos(), rho * th.sin())
    })
}

/// A 14 mm square bar with 4 mm corner radii.
pub(super) fn rounded_square() -> Vec<Triangle> {
    let (h, rc) = (7.0, 4.0);
    // The boundary as one closed walk: four flats, four quarter arcs,
    // each arc 12 points.
    let mut pts: Vec<(f64, f64)> = Vec::new();
    for q in 0..4 {
        let a0 = q as f64 * TAU / 4.0;
        let (cy, cz) = match q {
            0 => (h - rc, h - rc),
            1 => (-(h - rc), h - rc),
            2 => (-(h - rc), -(h - rc)),
            _ => (h - rc, -(h - rc)),
        };
        for j in 0..=12 {
            let a = a0 + TAU / 4.0 * j as f64 / 12.0;
            pts.push((cy + rc * a.cos(), cz + rc * a.sin()));
        }
    }
    let n = pts.len();
    prism(n, &move |t| pts[((t * n as f64).round() as usize) % n])
}

/// The round bar of the same reach: a circle of radius 6.
pub(super) fn round() -> Vec<Triangle> {
    prism(96, &|t| {
        let (s, c) = (TAU * t).sin_cos();
        (6.0 * c, 6.0 * s)
    })
}

/// The op's numbers; `stepover` None is the kind's default law.
pub(super) fn parallel(stepover: Option<f64>) -> OpParams {
    OpParams::RotaryParallel {
        tolerance: 0.05,
        chord_tolerance: None,
        stepover,
        clearance_z: Height::fixed(25.0),
        retract_z: None,
        top_z: Height::fixed(10.0),
        bottom_z: Height::fixed(-4.0),
        clearance_r: None,
        retract_r: None,
        top_r: None,
        bottom_r: None,
        feed: 500.0,
        plunge_feed: 100.0,
        climb: true,
        lead_deg: 0.0,
        lag_deg: 0.0,
        max_tilt_deg: 60.0,
        stated_axis: None,
        picks: Default::default(),
        stock_to_leave: 0.0,
        pass_lead: Default::default(),
        stepdown: None,
        max_passes: None,
    }
}

/// The part "bar" on the microARC 4 (A about X, stated), the stock
/// from the model, and the op "RP".
pub(super) fn world_of(mesh: Vec<Triangle>, stepover: Option<f64>) -> World {
    let world = camcraft_app::world::new_world();
    let mut h = History::default();
    let tool = catalog().into_iter().find(|(n, _)| *n == "BN-0600").map(|(_, t)| t).expect("catalog ball");
    h.execute(&world, AddTool::new(&world, "BN-0600", tool).expect("tool"));
    h.execute(&world, LoadMachine::builtin(&world, MICROARC).expect("machine"));
    h.execute(&world, ImportModel::from_mesh("bar", Mesh::from_facets(mesh)));
    // A finish pass: the stock is the part itself (a box stock would be
    // the uncut bar the finish's shank rides through).
    let stock = StockShape::FromModel { source: "bar".into() };
    h.execute(&world, SetStock::new(&world, stock, Location::default()).expect("stock"));
    let op = CreateOperation::new(&world, "RP", "BN-0600", SrcRef::Entity("bar".into()), parallel(stepover)).expect("create");
    h.execute(&world, op);
    world
}

/// The op's generation, as the command runs it; Err is the refusal.
pub(super) fn generate(world: &World) -> Result<Toolpath, String> {
    let cmd = GenerateOperation::new(world, "RP").map_err(|e| e.to_string())?;
    History::default().execute(world, cmd);
    let e = model::find_by_name(world, "RP").expect("op");
    let cached = model::toolpath_of(world, &e).expect("a cached path");
    let blocking: Vec<_> = cached.warnings.iter().filter(|w| w.blocks_post()).collect();
    assert!(blocking.is_empty(), "the program verifies with no blocking warning: {blocking:?}");
    Ok(cached.path)
}

/// The ball centre a posed point stands under: `r` up its pose.
pub(super) fn centre(at: Point3, axis: Option<[f64; 3]>) -> Point3 {
    let a = axis.unwrap_or([0.0, 0.0, 1.0]);
    Point3::new(at.x + R * a[0], at.y + R * a[1], at.z + R * a[2])
}

fn dist(a: Point3, b: Point3) -> f64 {
    ((a.x - b.x).powi(2) + (a.y - b.y).powi(2) + (a.z - b.z).powi(2)).sqrt()
}

/// The distance from `p` to the segment `a -> b`.
pub(super) fn seg_dist(p: Point3, a: Point3, b: Point3) -> f64 {
    let ab = Point3::new(b.x - a.x, b.y - a.y, b.z - a.z);
    let l2 = ab.x * ab.x + ab.y * ab.y + ab.z * ab.z;
    let t = if l2 > 0.0 {
        (((p.x - a.x) * ab.x + (p.y - a.y) * ab.y + (p.z - a.z) * ab.z) / l2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    dist(p, Point3::new(a.x + ab.x * t, a.y + ab.y * t, a.z + ab.z * t))
}

/// The note a stated line off the part's centre earns.
pub(super) const OFF_CENTRE: &str = "check the work offset";

/// The cut segments: every feed move's start and end ball centres, each
/// read at nine points along it (a chord may dip between its ends), none
/// inside the part by more than a micron.
pub(super) fn feed_cuts(name: &str, mesh: &[Triangle], path: &Toolpath) -> Vec<(Point3, Point3)> {
    let solid = Mesh::from_facets(mesh.to_vec());
    let mut cuts: Vec<(Point3, Point3)> = Vec::new();
    let mut prev: Option<Point3> = None;
    for m in &path.moves {
        let c = centre(m.to, m.axis);
        if m.kind == MoveKind::Feed {
            let p = prev.unwrap_or(c);
            for k in 0..=8 {
                let t = f64::from(k) / 8.0;
                let q = Point3::new(p.x + (c.x - p.x) * t, p.y + (c.y - p.y) * t, p.z + (c.z - p.z) * t);
                let d = dist(q, nearest_point(&solid, q));
                assert!(d >= R - 1e-6, "{name}: a swept ball centre {d:.6} mm off the part, inside its radius, at {q:?}");
            }
            cuts.push((p, c));
        }
        prev = Some(c);
    }
    assert!(cuts.len() > 40, "{name}: only {} cuts", cuts.len());
    cuts
}

/// The shape's whole-turn finish, read independently of the kernel;
/// returns the most stock left on the sampled side wall.
fn finishes_all_round(name: &str, mesh: Vec<Triangle>) -> f64 {
    let world = world_of(mesh.clone(), None);
    let path = generate(&world).unwrap_or_else(|e| panic!("{name}: the stated A line must carry the part: {e}"));
    assert!(
        path.notes.iter().any(|n| n.contains("not a shape of revolution")),
        "{name}: the program says how it was planned: {:?}",
        path.notes
    );
    assert!(!path.notes.iter().any(|n| n.contains(OFF_CENTRE)), "{name}: a centred part gets no off-centre note: {:?}", path.notes);
    let cuts = feed_cuts(name, &mesh, &path);
    // The side wall's sample points: the facet centroids of the prism's
    // slabs whose X stands a ball radius clear of both end faces.
    let mut worst = 0.0f64;
    for t in &mesh {
        let p = Point3::new((t.a.x + t.b.x + t.c.x) / 3.0, (t.a.y + t.b.y + t.c.y) / 3.0, (t.a.z + t.b.z + t.c.z) / 3.0);
        let on_wall = (t.a.x - t.b.x).abs() > 1e-9 || (t.a.x - t.c.x).abs() > 1e-9;
        if !on_wall || p.x.abs() > HALF - R - 0.5 {
            continue;
        }
        let near = cuts.iter().map(|&(a, b)| seg_dist(p, a, b)).fold(f64::INFINITY, f64::min);
        worst = worst.max(near - R);
    }
    assert!(worst <= LEFT, "{name}: the finish leaves {worst:.4} mm of stock on the side wall (over {LEFT})");
    worst
}

#[test]
fn rotary_parallel_finishes_an_elliptical_bar_on_the_stated_a() {
    let left = finishes_all_round("ellipse", ellipse());
    eprintln!("ellipse: the most stock left on the side wall is {left:.4} mm");
}

#[test]
fn rotary_parallel_finishes_a_two_lobe_cam_on_the_stated_a() {
    let left = finishes_all_round("cam", cam());
    eprintln!("cam: the most stock left on the side wall is {left:.4} mm");
}

#[test]
fn rotary_parallel_finishes_a_rounded_square_bar_on_the_stated_a() {
    let left = finishes_all_round("rounded square", rounded_square());
    eprintln!("rounded square: the most stock left on the side wall is {left:.4} mm");
}

#[test]
fn a_round_bar_on_the_stated_a_keeps_its_program() {
    // The audit of #7328: both judges of this run, compared whole, so
    // no host's constant is read.
    let world = world_of(round(), Some(1.0));
    let lines = axis_lines_of(&world, None, None).expect("the microARC 4 states its A").expect("the stated lines");
    let whole = judged_any(&round(), &lines).expect("the round bar turns about the stated A");
    let (ax, wrap) = judged_parallel(&round(), &lines).expect("Rotary Parallel's judge takes the round bar");
    assert!(!wrap && ax == whole, "the round bar keeps the whole-model judge's line {whole:?} and the laid raster: {ax:?}, wrap {wrap}");
    let path = generate(&world).expect("the round bar turns about the stated A");
    assert!(
        !path.notes.iter().any(|n| n.contains("not a shape of revolution")),
        "the round bar keeps the whole-model judge"
    );
}

/// A closed UV sphere of radius `r` about `(0, dy, 0)`.
pub(super) fn sphere(r: f64, dy: f64) -> Vec<Triangle> {
    let (nu, nv) = (48usize, 24usize);
    let p = |i: usize, j: usize| {
        let th = TAU * i as f64 / nu as f64;
        let ph = std::f64::consts::PI * j as f64 / nv as f64;
        Point3::new(r * ph.cos(), r * ph.sin() * th.cos() + dy, r * ph.sin() * th.sin())
    };
    let mut f = Vec::new();
    for i in 0..nu {
        let k = (i + 1) % nu;
        for j in 0..nv {
            let (a, b, c, d) = (p(i, j), p(k, j), p(i, j + 1), p(k, j + 1));
            if j > 0 {
                f.push(Triangle::new(a, c, b));
            }
            if j + 1 < nv {
                f.push(Triangle::new(b, c, d));
            }
        }
    }
    f
}

#[test]
fn a_sphere_off_the_stated_a_is_refused_not_wrapped() {
    // A sphere's fit answers every axis alike, but its normals meet at
    // its centre. Half a millimetre off, the whole-model judge refuses,
    // and the wrap fallback must not take the statement alone.
    let err = generate(&world_of(sphere(6.0, 0.5), None)).expect_err("a sphere off the line is refused");
    assert!(err.contains("disagree with the stated rotary line"), "{err}");
}

/// A closed UV ellipsoid about the origin, semi-axes 6 (X, the rotary
/// line), 8 (Y) and 4 (Z): it curves along the axis, so a chord between
/// two proved stations could dip into it.
pub(super) fn ellipsoid() -> Vec<Triangle> {
    let (nu, nv) = (48usize, 32usize);
    let p = |i: usize, j: usize| {
        let th = TAU * i as f64 / nu as f64;
        let ph = std::f64::consts::PI * j as f64 / nv as f64;
        Point3::new(6.0 * ph.cos(), 8.0 * ph.sin() * th.cos(), 4.0 * ph.sin() * th.sin())
    };
    let mut f = Vec::new();
    for i in 0..nu {
        let k = (i + 1) % nu;
        for j in 0..nv {
            let (a, b, c, d) = (p(i, j), p(k, j), p(i, j + 1), p(k, j + 1));
            if j > 0 {
                f.push(Triangle::new(a, c, b));
            }
            if j + 1 < nv {
                f.push(Triangle::new(b, c, d));
            }
        }
    }
    f
}

#[test]
fn rotary_parallel_never_cuts_into_an_ellipsoid_between_stations() {
    // The bars are straight along the axis, so a chord between two
    // stations cannot dip there; the ellipsoid curves along it, and the
    // nine-point read of every feed segment pins the chord itself.
    let mesh = ellipsoid();
    let path = generate(&world_of(mesh.clone(), None)).unwrap_or_else(|e| panic!("ellipsoid: {e}"));
    assert!(path.notes.iter().any(|n| n.contains("not a shape of revolution")), "{:?}", path.notes);
    assert!(!path.notes.iter().any(|n| n.contains(OFF_CENTRE)), "{:?}", path.notes);
    feed_cuts("ellipsoid", &mesh, &path);
}

#[test]
fn an_elliptical_bar_off_the_stated_a_is_cut_and_named() {
    // A freeform part has no axis the fit can read: a bar clamped 3 mm
    // off the stated line (a work-offset slip) is cut about the line as
    // stated, every move proved, and the program says how far off it is.
    let up = |q: Point3| Point3::new(q.x, q.y + 3.0, q.z);
    let mesh: Vec<Triangle> = ellipse().into_iter().map(|t| Triangle::new(up(t.a), up(t.b), up(t.c))).collect();
    let path = generate(&world_of(mesh.clone(), None)).unwrap_or_else(|e| panic!("off-centre ellipse: {e}"));
    let note = path.notes.iter().find(|n| n.contains(OFF_CENTRE));
    assert!(note.is_some_and(|n| n.contains("3.000 mm from the part's centre")), "{:?}", path.notes);
    feed_cuts("off-centre ellipse", &mesh, &path);
}
