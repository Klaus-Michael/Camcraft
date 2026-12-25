//! #2588: the sim job of one setup is a `camcraft.sim-bundle.v1` directory
//! that the sim loads, every solid and path in that setup's frame; what the
//! job cannot state is refused by name and nothing is written.
//! Provenance: our own fixtures (a block with a blind off-centre hole).
//!
//! Gate map (#2588): covers app::sim_job, app::mcp::sim_job_tools,
//! sim::sim_bundle.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use flecs_ecs::prelude::World;

use camcraft_app::commands::{
    AddTool, AlignPartToSetup, CreateOperation, CreateSetup, GenerateOperation, History, ImportModel, SetSetupWorkOffset,
    SetStock, SetWcsOrigin, TagFixture,
};
use camcraft_app::geometry::{Mesh, Point3, Triangle, cube};
use camcraft_app::machining2d::{Lead, Side};
use camcraft_app::machining3d::Entry3D;
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::schema::Location;
use camcraft_app::setup_align::{self, AlignPreset};
use camcraft_app::sim_job::export_sim_job;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::{Tool, catalog};
use camcraft_app::world::new_world;
use camcraft_app::model;
use camcraft_sim::sim_bundle::{BundleToolKind, LoadedStock, SimBundle, load_bundle};

// The CLI and MCP doors, the drill, the refusals, and the unit and machine table cases.
#[path = "sim_job/doors.rs"]
mod doors;
#[path = "sim_job/drill.rs"]
mod drill;
#[path = "sim_job/machine.rs"]
mod machine;
#[path = "sim_job/refusals.rs"]
mod refusals;

const EM: &str = "EM-0400-2FL";
const BULL: &str = "BB-0600-R1";
const ORIGIN: [f64; 3] = [5.0, -7.0, 22.0];

struct Tmp(PathBuf);

impl Tmp {
    fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("camcraft-sim-job-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("temp dir");
        Self(dir)
    }

    fn join(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }

    fn names(&self) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(&self.0)
            .expect("temp dir")
            .map(|e| e.expect("entry").file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }
}

impl Drop for Tmp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A 40 x 40 x [0, 20] block with an off-centre square hole from the top,
/// blind to Z 6, so a flip over X is no symmetry of it.
fn part() -> Mesh {
    let quad = |a: Point3, b: Point3, c: Point3, d: Point3, f: &mut Vec<Triangle>| {
        f.push(Triangle::new(a, b, c));
        f.push(Triangle::new(a, c, d));
    };
    let flip = |t: &Triangle| Triangle::new(t.a, t.c, t.b);
    let mut f = Vec::new();
    let outer = cube(Point3::new(-20.0, -20.0, 0.0), Point3::new(20.0, 20.0, 20.0));
    f.extend(outer.facets[4..12].iter().cloned());
    let o = [(-20.0, -20.0), (20.0, -20.0), (20.0, 20.0), (-20.0, 20.0)];
    let i = [(-2.0, 0.0), (12.0, 0.0), (12.0, 14.0), (-2.0, 14.0)];
    for k in 0..4 {
        let n = (k + 1) % 4;
        let p = |(x, y): (f64, f64)| Point3::new(x, y, 20.0);
        quad(p(o[k]), p(o[n]), p(i[n]), p(i[k]), &mut f);
    }
    let inner = cube(Point3::new(-2.0, 0.0, 6.0), Point3::new(12.0, 14.0, 20.0));
    f.extend(inner.facets[4..12].iter().map(flip));
    f.extend(outer.facets[0..2].iter().cloned());
    f.extend(inner.facets[0..2].iter().map(flip));
    Mesh::from_facets(f)
}

fn contour(clearance: f64) -> OpParams {
    OpParams::Contour {
        floor_stock: 0.0,
        stock_to_leave: 0.0,
        clearance_z: Height::fixed(clearance),
        retract_z: Height::fixed(30.0),
        top_z: Height::fixed(20.0),
        bottom_z: Height::fixed(12.0),
        stepdown: 4.0,
        feed: 1000.0,
        plunge_feed: 300.0,
        climb: true,
        side: Side::Auto,
        lead: Lead::None,
        tolerance: 0.01,
        tab_count: 0,
        tab_width: 5.0,
        tab_height: 1.0,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        blend_turns: false,
        blend_radius: None,
        tilt: None,
        links: camcraft_app::links::Links::PLANAR,
        chain_overrides: Vec::new(),
        finish: None,
        finish_feed: None,
        picks: Default::default(),
    }
}

fn catalog_tool(name: &str) -> Tool {
    catalog().into_iter().find(|(n, _)| *n == name).map(|(_, t)| t).expect("catalog tool")
}

fn add_tool(world: &World, h: &mut History, name: &str, tool: Tool) {
    h.execute(world, AddTool::new(world, name, tool).expect("add tool"));
}

fn add_op(world: &World, h: &mut History, name: &str, tool: &str, params: OpParams) {
    let op = CreateOperation::new(world, name, tool, SrcRef::Entity("part".into()), params).expect("create");
    h.execute(world, op);
}

fn generate(world: &World, h: &mut History, name: &str) {
    let cmd = GenerateOperation::new(world, name).expect("generates");
    h.execute(world, cmd);
}

fn stock(world: &World, h: &mut History, shape: StockShape, pos: Point3) {
    let at = Location { pos, ..Default::default() };
    h.execute(world, SetStock::new(world, shape, at).expect("stock"));
}

/// Part, offset box stock, two tools, a jaw, Setup1 flipped over X with its
/// G55 origin away from zero, and two generated contours.
fn document() -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", part()));
    stock(&world, &mut h, StockShape::Box { dx: 60.0, dy: 50.0, dz: 22.0 }, Point3::new(1.5, -2.5, -2.0));
    add_tool(&world, &mut h, EM, catalog_tool(EM));
    let mut bull = catalog_tool(BULL);
    (bull.shank_d, bull.shank_len, bull.holder_d, bull.holder_len) = (8.0, 22.0, 30.0, 25.0);
    add_tool(&world, &mut h, BULL, bull);
    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
    let jaw = cube(Point3::new(50.0, -20.0, -2.0), Point3::new(60.0, 20.0, 8.0));
    h.execute(&world, ImportModel::from_mesh("jaw", jaw));
    h.execute(&world, TagFixture::new(&world, "jaw", Some("Setup1")).expect("fixture"));
    h.execute(&world, SetSetupWorkOffset::new(&world, "Setup1", Some(1)).expect("G55"));
    let at = Location { pos: Point3::new(ORIGIN[0], ORIGIN[1], ORIGIN[2]), ..Default::default() };
    h.execute(&world, SetWcsOrigin::for_setup(&world, Some("Setup1"), at).expect("origin"));
    h.execute(&world, AlignPartToSetup::preset(&world, "Setup1", AlignPreset::FlipX).expect("flip"));
    add_op(&world, &mut h, "Outline", EM, contour(40.0));
    add_op(&world, &mut h, "Again", BULL, contour(45.0));
    generate(&world, &mut h, "Outline");
    generate(&world, &mut h, "Again");
    (world, h)
}

fn files(dir: &Path) -> BTreeMap<String, Vec<u8>> {
    let mut out = BTreeMap::new();
    let mut folders = vec![dir.to_path_buf()];
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(folder).expect("read job") {
            let path = entry.expect("entry").path();
            if path.is_dir() {
                folders.push(path);
            } else {
                let name = path.strip_prefix(dir).expect("inside").to_string_lossy().replace('\\', "/");
                out.insert(name, std::fs::read(&path).expect("read"));
            }
        }
    }
    out
}

fn path_of(world: &World, name: &str) -> camcraft_app::cl::Toolpath {
    let e = model::find_by_name(world, name).expect("op");
    model::toolpath_of(world, &e).expect("generated").path
}

fn bounds(tris: &[Triangle]) -> ([f64; 3], [f64; 3]) {
    let (mut lo, mut hi) = ([f64::MAX; 3], [f64::MIN; 3]);
    for p in tris.iter().flat_map(|t| [t.a, t.b, t.c]) {
        for (i, v) in [p.x, p.y, p.z].into_iter().enumerate() {
            lo[i] = lo[i].min(v);
            hi[i] = hi[i].max(v);
        }
    }
    (lo, hi)
}

/// The corners of a triangle list, in the order of the list, as STL floats.
fn corners(tris: &[Triangle]) -> Vec<[f32; 3]> {
    tris.iter().flat_map(|t| [t.a, t.b, t.c]).map(|p| [p.x as f32, p.y as f32, p.z as f32]).collect()
}

fn export(world: &World, dir: &Path) -> SimBundle {
    export_sim_job(world, None, dir).expect("exports");
    load_bundle(dir).expect("the sim loads the job")
}

#[test]
fn the_job_loads_with_every_value_in_the_setup_frame() {
    let (world, _h) = document();
    let tmp = Tmp::new("round");
    let dir = tmp.join("job");
    let done = export_sim_job(&world, None, &dir).expect("exports");
    assert_eq!(done.setup.as_deref(), Some("Setup1"));
    assert_eq!((done.operations.len(), done.tools.len(), done.work_offset, done.stock), (2, 2, 2, "analytic"));
    assert_eq!(tmp.names(), ["job"], "no temporary folder stays");
    let job = load_bundle(&dir).expect("the sim loads the job");
    assert_eq!(job.provenance.frame, "setup");
    assert!(!job.provenance.collision_free_claim);

    // The part is the flipped one, not the model as imported.
    let placed = setup_align::parts_facets_in(&world, Some("Setup1"));
    assert_eq!(corners(&job.part.triangles), corners(&placed));
    let imported = model::world_facets(&world, &model::find_by_name(&world, "part").expect("part")).expect("facets");
    assert_ne!(corners(&job.part.triangles), corners(&imported));

    // The alignment turned the stock with the part; the job states it as it
    // now stands.
    let LoadedStock::Analytic(stock) = &job.stock else { panic!("a square box is analytic") };
    let extents = stock.extents_mm.expect("extents");
    assert_eq!((extents.min, extents.max), ([-28.5, -22.5, 0.0], [31.5, 27.5, 22.0]));
    assert_eq!(stock.size_mm, [60.0, 50.0, 22.0]);

    assert_eq!(job.wcs_frames.keys().collect::<Vec<_>>(), ["G55"]);
    assert_eq!(job.wcs_frames["G55"].origin_mm, Some(ORIGIN));

    let jaw = &job.workholding[0];
    assert_eq!((jaw.aabb.min.x, jaw.aabb.min.z, jaw.aabb.max.x, jaw.aabb.max.z), (50.0, -2.0, 60.0, 8.0));
    assert!(jaw.is_closed_mesh());
    assert_eq!(jaw.provenance, "job_setup_fixture");

    let plan = job.plan.as_ref().expect("plan");
    let names: Vec<&str> = plan.iter().map(|o| o.name.as_str()).collect();
    assert_eq!(names, ["Outline", "Again"]);
    for (op, clearance) in plan.iter().zip([40.0, 45.0]) {
        assert_eq!((op.work_offset, op.clearance_z_mm, op.retract_z_mm), (2, clearance, 30.0));
        let text = camcraft_app::cl::text::to_text(&path_of(&world, &op.name)).expect("text");
        assert_eq!(op.toolpath, camcraft_app::cl::text::from_text(&text).expect("reads"));
        // The cutter goes round this part, at this part's heights.
        let (lo, hi) = bounds(&placed);
        let cuts: Vec<_> = op.toolpath.moves.iter().filter(|m| m.to.z < 19.0).collect();
        assert!(!cuts.is_empty());
        let reach = job.tools.iter().find(|t| t.number == Some(i64::from(op.tool_number))).and_then(|t| t.dia_mm);
        let reach = reach.expect("diameter") / 2.0 + 0.01;
        for m in cuts {
            assert!(m.to.x >= lo[0] - reach && m.to.x <= hi[0] + reach, "{:?}", m.to);
            assert!(m.to.y >= lo[1] - reach && m.to.y <= hi[1] + reach, "{:?}", m.to);
            assert!(m.to.z >= 12.0 - 1e-9, "{:?}", m.to);
        }
    }

    let tool = |name: &str| job.tools.iter().find(|t| t.name.as_deref() == Some(name)).expect("tool");
    assert_eq!([plan[0].tool_number, plan[1].tool_number].map(i64::from), [EM, BULL].map(|n| tool(n).number.expect("n")));
    let flat = tool(EM);
    let stored = catalog_tool(EM);
    assert_eq!((flat.dia_mm, flat.corner_radius_mm, flat.loc_mm), (Some(stored.diameter), Some(0.0), Some(stored.flute_len)));
    let bull = tool(BULL);
    assert_eq!((flat.kind, bull.kind), (Some(BundleToolKind::EndMill), Some(BundleToolKind::BullNose)));
    let flute = catalog_tool(BULL).flute_len;
    assert_eq!((bull.dia_mm, bull.corner_radius_mm, bull.shank_dia_mm), (Some(6.0), Some(1.0), Some(8.0)));
    assert_eq!(bull.stickout_mm, Some(flute + 22.0));
    assert_eq!((bull.holder_dia_mm, bull.holder_length_mm), (Some(30.0), Some(25.0)));

    for (name, bytes) in files(&dir) {
        let text = String::from_utf8_lossy(&bytes);
        assert!(!text.contains(tmp.0.to_str().expect("utf8")), "{name} names no local path");
    }
}

#[test]
fn a_cylinder_stock_is_analytic_and_an_open_fixture_is_reported() {
    let (world, mut h) = document();
    stock(&world, &mut h, StockShape::Cylinder { diameter: 70.0, height: 22.0 }, Point3::new(0.0, 0.0, -2.0));
    let mut open = cube(Point3::new(-70.0, -5.0, 0.0), Point3::new(-60.0, 5.0, 10.0)).facets.to_vec();
    open.pop();
    h.execute(&world, ImportModel::from_mesh("sheet", Mesh::from_facets(open)));
    h.execute(&world, TagFixture::new(&world, "sheet", Some("Setup1")).expect("fixture"));
    generate(&world, &mut h, "Outline");
    generate(&world, &mut h, "Again");
    let tmp = Tmp::new("cylinder");
    let job = export(&world, &tmp.join("job"));
    let LoadedStock::Analytic(stock) = &job.stock else { panic!("an upright cylinder is analytic") };
    let extents = stock.extents_mm.expect("extents");
    assert_eq!((extents.min, extents.max), ([-35.0, -35.0, -2.0], [35.0, 35.0, 20.0]));
    assert_eq!(job.workholding.iter().filter(|f| !f.is_closed_mesh()).count(), 1);
    assert!(!job.provenance.fixtures_ready_for_mesh_collision);
}

#[test]
fn a_turned_box_stock_is_written_as_its_mesh() {
    let (world, mut h) = document();
    let s = std::f64::consts::FRAC_PI_8.sin();
    let at = Location { pos: Point3::new(0.0, 0.0, -2.0), rot: [0.0, 0.0, s, std::f64::consts::FRAC_PI_8.cos()] };
    let shape = StockShape::Box { dx: 70.0, dy: 70.0, dz: 22.0 };
    h.execute(&world, SetStock::new(&world, shape, at).expect("turned stock"));
    generate(&world, &mut h, "Outline");
    generate(&world, &mut h, "Again");
    let tmp = Tmp::new("turned");
    let job = export(&world, &tmp.join("job"));
    let LoadedStock::Mesh(mesh) = &job.stock else { panic!("a turned box is no axis-square box") };
    assert!(mesh.closed);
    let entity = model::find_by_name(&world, "Stock").expect("stock");
    assert_eq!(corners(&mesh.triangles), corners(&model::world_facets(&world, &entity).expect("facets")));
}
