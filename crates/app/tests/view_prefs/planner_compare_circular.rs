//! #4888: Circular under both planners. One job of a round pocket or hole,
//! generated on v1 and on v2 through the application, each path read by the
//! independent measure of `motion/tests/kernel_laws/circular_measure.rs`
//! (built from the emitted moves, the circle and the stock only). The seeded
//! Circular of the window is here; the stock, the steel, the picks, the
//! staleness and the post are in `planner_compare_circular_cases.rs`.
//! Provenance: our own tests, specced from the plan of the issue.

use camcraft_app::cl::Toolpath;
use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, SetStock};
use camcraft_app::geometry::{Mesh, Point3, Triangle};
use camcraft_app::model;
use camcraft_app::operation::planner_choice::{planner_env_override, set_planner_choice};
use camcraft_app::operation::{self, Height, OpParams, OpType, SrcRef};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;
use flecs_ecs::prelude::World;

pub(super) use super::super::{OP, Planned, cached};
#[path = "planner_compare_circular_cases.rs"]
mod cases;

#[path = "../../../motion/tests/kernel_laws/circular_measure.rs"]
pub(super) mod measure;

pub(super) const EM6: &str = "EM-0600-4FL";
pub(super) const EM10: &str = "EM-1000-4FL";
pub(super) const CLEAR: f64 = 60.0;

/// The part under the job: a square block with one round pocket (radius, floor), or a hole through it (floor 0).
#[derive(Clone, Copy, Debug)]
pub(super) struct Part {
    pub half: f64,
    pub top: f64,
    pub radius: f64,
    pub floor: f64,
    pub sides: usize,
    /// The centre of the pocket.
    pub at: [f64; 2],
}

/// One Circular job: a block of stock about the origin in X and Y from Z0 up, the tool, the part and the edit of the
/// seeded Circular.
#[derive(Clone)]
pub(super) struct Fix {
    pub stock: [f64; 3],
    pub tool: &'static str,
    pub part: Option<Part>,
    pub edit: fn(&mut OpParams),
}

impl Fix {
    /// The block of 100 x 100 with the hole of the seeded Circular (R25) through a part of `top`.
    pub(super) fn seeded(tool: &'static str, top: f64, stock: f64) -> Self {
        Self { stock: [100.0, 100.0, stock], tool, part: Some(Part { half: 45.0, top, radius: 25.0, floor: 0.0, sides: 128, at: [0.0; 2] }), edit: |_| {} }
    }
}

/// The facets of [`Part`].
pub(super) fn block(p: Part) -> Vec<Triangle> {
    let n = p.sides;
    let dir = |i: usize| {
        let a = std::f64::consts::TAU * (i % n) as f64 / n as f64;
        (a.cos(), a.sin())
    };
    let inner = |i: usize, z: f64| Point3::new(p.at[0] + p.radius * dir(i).0, p.at[1] + p.radius * dir(i).1, z);
    let outer = |i: usize, z: f64| {
        let (x, y) = dir(i);
        let s = x.abs().max(y.abs());
        Point3::new(x * p.half / s, y * p.half / s, z)
    };
    let mut f = Vec::new();
    for i in 0..n {
        let j = i + 1;
        let mut quad = |a: Point3, b: Point3, c: Point3, d: Point3| {
            f.push(Triangle::new(a, b, c));
            f.push(Triangle::new(a, c, d));
        };
        quad(inner(j, p.top), inner(i, p.top), outer(i, p.top), outer(j, p.top));
        quad(inner(i, p.top), inner(j, p.top), inner(j, p.floor), inner(i, p.floor));
        quad(outer(j, p.top), outer(i, p.top), outer(i, 0.0), outer(j, 0.0));
        if p.floor > 0.0 {
            f.push(Triangle::new(Point3::new(p.at[0], p.at[1], p.floor), inner(i, p.floor), inner(j, p.floor)));
            f.push(Triangle::new(Point3::new(0.0, 0.0, 0.0), outer(j, 0.0), outer(i, 0.0)));
        } else {
            quad(inner(i, 0.0), inner(j, 0.0), outer(j, 0.0), outer(i, 0.0));
        }
    }
    f
}

/// The seeded Circular on the tool, with a fixed clearance plane, then the edit of the job.
pub(super) fn params(world: &World, f: &Fix) -> OpParams {
    let mut p = operation::seed_params(OpType::Circular.ordinal());
    let e = model::find_by_name(world, f.tool).expect("tool entity");
    operation::seed_for_tool(world, &mut p, &model::tool_of(world, &e).expect("tool"));
    if let OpParams::Circular { clearance_z, .. } = &mut p {
        *clearance_z = Height::fixed(CLEAR);
    }
    (f.edit)(&mut p);
    p
}

/// The world of the job without its operation.
pub(super) fn base(f: &Fix) -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    let [dx, dy, dz] = f.stock;
    if let Some(p) = f.part {
        h.execute(&world, ImportModel::from_mesh("part", Mesh::from_facets(block(p))));
    }
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx, dy, dz }, Location::default()).expect("stock"));
    let (_, t) = catalog().into_iter().find(|(n, _)| *n == f.tool).expect("catalog");
    h.execute(&world, AddTool::new(&world, f.tool, t).expect("tool"));
    (world, h)
}

pub(super) fn world_of(f: &Fix, src: SrcRef) -> (World, History) {
    let (world, mut h) = base(f);
    let p = params(&world, f);
    h.execute(&world, CreateOperation::new(&world, OP, f.tool, src, p).expect("create the Circular"));
    (world, h)
}

/// The operation of `world` generated under one Settings choice: its path, or the refusal text.
pub(super) fn generated(world: &World, h: &mut History, v2: bool) -> Planned {
    assert_eq!(planner_env_override(), None, "CAMCRAFT_PLANNER is set: unset it to run this pin");
    set_planner_choice(world, v2);
    match GenerateOperation::new(world, OP) {
        Ok(cmd) => {
            h.execute(world, cmd);
            Planned::Path(Box::new(cached(world).expect("a generated op has its path")))
        }
        Err(e) => Planned::Refused(e.to_string()),
    }
}

pub(super) fn under(f: &Fix, v2: bool) -> Planned {
    let (world, mut h) = world_of(f, SrcRef::Stock);
    generated(&world, &mut h, v2)
}

pub(super) fn path_of(p: Planned, what: &str) -> Toolpath {
    match p {
        Planned::Path(t) => *t,
        Planned::Refused(why) => panic!("{what}: refused: {why}"),
    }
}

pub(super) fn refusal(p: Planned, what: &str) -> String {
    match p {
        Planned::Refused(why) => why,
        Planned::Path(_) => panic!("{what}: V2 planned a job that it must refuse"),
    }
}

/// The measure's view of the job: the parameters as they are typed, the real bands of the catalog tool, the stock.
pub(super) fn measure_job(f: &Fix) -> measure::Job {
    let (world, _) = base(f);
    let t = model::tool_of(&world, &model::find_by_name(&world, f.tool).expect("tool entity")).expect("tool");
    let OpParams::Circular { center, radius, stock_to_leave, stepdown, feed, plunge_feed, climb, links, .. } = params(&world, f) else { panic!("a Circular") };
    let shank = t.flute_len + t.shank_len;
    let [dx, dy, dz] = f.stock;
    measure::Job {
        c: [center.x, center.y],
        bore: radius,
        leave: stock_to_leave,
        r: 0.5 * t.diameter,
        stock: [-0.5 * dx, -0.5 * dy, 0.5 * dx, 0.5 * dy],
        top: dz,
        bottom: 0.0,
        patches: Vec::new(),
        floor: 0.0,
        stepdown,
        feed,
        plunge_feed,
        clearance: CLEAR,
        climb,
        plunge_r: 0.5 * t.diameter,
        helix_deg: links.ramp_angle,
        slot_mm: 3.0,
        contact: 125.0,
        wall_stock: 0.2,
        jaws: Vec::new(),
        bands: vec![(0.0, t.flute_len, 0.5 * t.diameter), (t.flute_len, shank, 0.5 * t.shank_d), (shank, shank + t.holder_len, 0.5 * t.holder_d)],
    }
}

/// The path of `f` on V2, marked experimental, with no warning of the shared laws and clean by the measure `j`.
pub(super) fn clean(label: &str, world: &World, planned: Planned, j: &measure::Job) -> measure::Report {
    use camcraft_app::operation::planner_choice::V2_EXPERIMENTAL;
    let path = path_of(planned, label);
    assert!(path.notes.iter().any(|n| n.starts_with(V2_EXPERIMENTAL)), "{label}: marked experimental: {:?}", path.notes);
    let r = measure::measure(&path.moves, j);
    eprintln!("V2 | {label} | {} | {:?}", r.line(), path.notes);
    assert_eq!(r.problems(j), Vec::<&str>::new(), "{label}: {}", r.line());
    let e = model::find_by_name(world, OP).expect("op");
    let warnings = model::toolpath_of(world, &e).expect("path").warnings.clone();
    assert!(warnings.is_empty(), "{label}: the shared laws are silent on V2: {warnings:?}");
    r
}

/// Jobs 5 and 6: the seeded Circular (R25, stepover 3, stepdown 5, Plunge) on both planners.
#[test]
fn the_seeded_circular_is_planned_and_beats_the_old_path_on_the_wall() {
    let jobs = [("EM-1000 part 20 stock 22", Fix::seeded(EM10, 20.0, 22.0), vec![17.0, 12.0, 7.0, 2.0, 0.0]), ("EM-0600 part 12 stock 14", Fix::seeded(EM6, 12.0, 14.0), vec![9.0, 4.0, 0.0])];
    for (name, f, levels) in jobs {
        let j = measure_job(&f);
        let old = path_of(under(&f, false), name);
        let was = measure::measure(&old.moves, &j);
        eprintln!("old | {name} | {:?} {}", was.problems(&j), was.line());
        let (world, mut h) = world_of(&f, SrcRef::Stock);
        let planned = generated(&world, &mut h, true);
        let r = clean(name, &world, planned, &j);
        assert_eq!(r.levels, levels, "{name}: the ladder starts at the stock top");
        assert!(was.slot_mm > 50.0 && r.slot_mm < 3.0, "{name}: the old first ring is a slot");
    }
}

/// Job 4: the same Circular with the 6 mm mill 22 deep: its shank (8 mm, from 15 mm up) hits the wall.
#[test]
fn a_seeded_circular_deeper_than_the_neck_of_its_tool_is_refused_with_the_depth_and_the_band() {
    let f = Fix::seeded(EM6, 20.0, 22.0);
    let why = refusal(under(&f, true), "job 4");
    assert!(why.contains("at Z7.000: the shank (Ø8.0) is 1.000 mm too wide for the hole, from Z22.000 up"), "{why}");
    let j = measure_job(&f);
    let old = measure::measure(&path_of(under(&f, false), "old").moves, &j);
    assert!(old.band_in_stock > 0, "the old path strikes the wall: {}", old.line());
}
