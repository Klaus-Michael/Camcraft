//! A nest cut into a soft jaw (#1511, part 3): a jaw bored to a round
//! part's diameter holds it as contact, not a collision; the same jaws
//! with no nest, or with a nest too small, still collide. Read through
//! the jaw's mesh law (`FixtureMesh`, what the simulation's fixture hits
//! read), the sampled interpenetration check (`fixture_clash`), the
//! carried-workholding law of a second setup (`fixture_carried`), and
//! the three doors that cut a nest: the command, MCP and a script.
//!
//! Gate map: covers app::accessory::nest, app::accessory::jaw (the nest
//! on `JawSpec`), app::accessory::mesh (the soft jaw's solid),
//! app::mcp::accessory_tools (`nest`), app::fixture_clash,
//! app::fixture_carried, app::script (cam.call).
//! Provenance: our own synthetic parts (a 50 mm round bar, generic jaw
//! sizes) over plain shop practice (jaws bored to the part); no vendor
//! material consulted.

use super::*;

use camcraft_app::accessory::Accessory;
use camcraft_app::accessory::jaw::JawSpec;
use camcraft_app::accessory::nest::{NEST_SAG, Nest, NestShape, outline_from_part};
use camcraft_app::commands::{
    AccessoryPlacement, AddTool, AlignPartToSetup, CreateOperation, CreateSetup, GenerateOperation, History, ImportModel, InsertAccessory,
    SetStock,
};
use camcraft_app::fixture_carried::{FIXTURE_IN_CARRIED, carried_fixture_problems};
use camcraft_app::fixture_clash;
use camcraft_app::geometry::{Point3, Triangle, cylinder};
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::schema::Location;
use camcraft_app::setup_align::AlignPreset;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;
use camcraft_sim::fixture_mesh::FixtureMesh;
use flecs_ecs::prelude::World;

/// The bar: 50 mm across, 30 tall, standing on Z 0 about the Z axis.
const BAR_D: f64 = 50.0;
const BAR_H: f64 = 30.0;
/// The jaws: 80 long, 30 tall, 25 thick; their clamping faces 20 apart
/// (Y +-10), their tops at Z 10, so a 10 mm deep nest grips Z 0..10.
const GAP: f64 = 20.0;
const JAW: [f64; 3] = [80.0, 30.0, 25.0];
const DEPTH: f64 = 10.0;
const TOOL: &str = "EM-0600-4FL";

/// A 80 x 30 x 25 soft jaw with nest `nest`.
fn jaw(nest: Option<Nest>) -> Accessory {
    let [width, height, thickness] = JAW;
    Accessory::SoftJaw { width, height, thickness, spec: JawSpec { nest, ..JawSpec::default() } }
}

/// A bore of `diameter` for the bar between the two faces.
fn bore(diameter: f64) -> Option<Nest> {
    Some(Nest { shape: NestShape::Circle { diameter, centre: [0.0, -0.5 * GAP] }, depth: DEPTH, clearance: 0.0 })
}

/// The two jaws' poses: faces at Y +10 and -10, facing each other.
fn poses() -> [Location; 2] {
    let z = DEPTH - JAW[1];
    [
        Location { pos: Point3::new(0.0, 0.5 * GAP, z), rot: [0.0, 0.0, 0.0, 1.0] },
        Location { pos: Point3::new(0.0, -0.5 * GAP, z), rot: [0.0, 0.0, 1.0, 0.0] },
    ]
}

/// Signed volume of a closed outward mesh.
fn volume(tris: &[Triangle]) -> f64 {
    tris.iter().map(|t| t.a.dot(t.b.cross(t.c))).sum::<f64>() / 6.0
}

/// A bored jaw's volume against the true circle's `want`: never less steel
/// (but for the micron lattice), and at most the circle's whole rim
/// (radius `r`) times `NEST_SAG` more over the nest's `depth`.
fn within(got: f64, want: f64, r: f64, depth: f64) -> bool {
    got >= want - 0.01 && got <= want + std::f64::consts::TAU * r * NEST_SAG * depth
}

/// Area of the circle of radius `r` about (0, -c) that lies in y > 0.
fn cap_area(r: f64, c: f64) -> f64 {
    let h = r - c;
    r * r * ((r - h) / r).acos() - (r - h) * (2.0 * r * h - h * h).sqrt()
}

#[test]
fn a_bored_jaw_is_one_closed_mesh_whose_nest_is_empty_space() {
    let a = jaw(bore(BAR_D));
    let tris = a.mesh().expect("a bored jaw meshes");
    let mesh = FixtureMesh::build(&tris).expect("closed and outward");
    let [w, h, t] = JAW;
    let r = 0.5 * BAR_D;
    let want = w * h * t - cap_area(r, 0.5 * GAP) * DEPTH;
    assert!(within(volume(&tris), want, r, DEPTH), "volume {} want {want}", volume(&tris));
    let at = |x: f64, y: f64, z: f64| mesh.contains(Point3::new(x, y, z));
    // The nest is empty space down to its floor; the floor and the jaw
    // beside the nest are steel.
    assert!(!at(0.0, 5.0, h - 0.5 * DEPTH), "inside the bore");
    assert!(at(0.0, 5.0, h - DEPTH - 0.5), "under the nest floor");
    assert!(at(30.0, 5.0, h - 1.0), "beside the bore");
    // The wall touches the bar: air up to NEST_SAG inside the circle,
    // steel just past it (the bore's deepest point, on Y).
    let wall = r - 0.5 * GAP;
    assert!(!at(0.0, wall - NEST_SAG - 0.001, h - 1.0), "air inside the wall");
    assert!(at(0.0, wall + 0.001, h - 1.0), "steel past the wall");
    // A plain jaw has no such space.
    let plain = FixtureMesh::build(&jaw(None).mesh().expect("plain")).expect("closed");
    assert!(plain.contains(Point3::new(0.0, 5.0, h - 0.5 * DEPTH)));
}

#[test]
fn a_nest_inside_the_jaw_and_a_nest_cut_through_mesh_closed() {
    // A 10 mm pocket wholly inside the top (a hole in the top's outline).
    let pocket = Nest { shape: NestShape::Circle { diameter: 10.0, centre: [0.0, 12.5] }, depth: 5.0, clearance: 0.0 };
    let tris = jaw(Some(pocket)).mesh().expect("meshes");
    FixtureMesh::build(&tris).expect("closed");
    let [w, h, t] = JAW;
    let want = w * h * t - std::f64::consts::PI * 25.0 * 5.0;
    assert!(within(volume(&tris), want, 5.0, 5.0), "volume {} want {want}", volume(&tris));
    // A square outline with clearance, cut the full height.
    let sq = vec![vec![[-10.0, -10.0], [10.0, -10.0], [10.0, 10.0], [-10.0, 10.0]]];
    let through = Nest { shape: NestShape::Outline { loops: sq }, depth: h, clearance: 1.0 };
    let tris = jaw(Some(through)).mesh().expect("meshes");
    FixtureMesh::build(&tris).expect("closed");
    // 22 x 11 less the four rounded corners' share in y > 0 (two of them).
    let cut = 22.0 * 11.0 - 2.0 * (1.0 - std::f64::consts::FRAC_PI_4);
    assert!((volume(&tris) - (w * t - cut) * h).abs() < 1.0, "volume {}", volume(&tris));
}

#[test]
fn a_nest_that_misses_the_jaw_or_takes_its_top_is_refused_by_name() {
    let refused = |n: Nest| jaw(Some(n)).check().expect_err("refused");
    let circle = |diameter: f64, centre: [f64; 2]| NestShape::Circle { diameter, centre };
    let n = |shape, depth, clearance| Nest { shape, depth, clearance };
    let why = refused(n(circle(10.0, [0.0, -20.0]), DEPTH, 0.0));
    assert!(why.contains("Soft jaw nest does not reach the jaw"), "{why}");
    let why = refused(n(circle(500.0, [0.0, 0.0]), DEPTH, 0.0));
    assert!(why.contains("nest takes the whole jaw top"), "{why}");
    let why = refused(n(circle(50.0, [0.0, -10.0]), 31.0, 0.0));
    assert!(why.contains("nest depth 31.000 mm is more than the jaw height 30.000 mm"), "{why}");
    let why = refused(n(circle(50.0, [0.0, -10.0]), 0.0, 0.0));
    assert!(why.contains("nest depth must be more than zero"), "{why}");
    let why = refused(n(circle(50.0, [0.0, -10.0]), DEPTH, -0.1));
    assert!(why.contains("nest clearance must be zero or a finite length"), "{why}");
    let why = refused(n(circle(f64::NAN, [0.0, -10.0]), DEPTH, 0.0));
    assert!(why.contains("nest diameter must be a finite length"), "{why}");
    let bow = vec![vec![[-10.0, 0.0], [10.0, 10.0], [10.0, 0.0], [-10.0, 10.0]]];
    let why = refused(n(NestShape::Outline { loops: bow }, DEPTH, 0.0));
    assert!(why.contains("nest outline") && why.contains("crosses itself"), "{why}");
}

#[test]
fn a_nest_rides_the_project_file_and_an_old_jaw_reads_back_plain() {
    let a = jaw(bore(BAR_D));
    let text = serde_json::to_string(&a).expect("saved");
    assert_eq!(serde_json::from_str::<Accessory>(&text).expect("read"), a, "{text}");
    let old = json!({ "kind": "soft_jaw", "width": 80.0, "height": 30.0, "thickness": 25.0 });
    assert_eq!(serde_json::from_value::<Accessory>(old).expect("read"), jaw(None));
}

/// A world holding the bar as its part.
fn bar_world() -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("bar", cylinder(BAR_D, BAR_H, 128)));
    (world, h)
}

/// Place the two jaws `a` into `setup`; their names and poses.
fn place(world: &World, h: &mut History, a: &Accessory, setup: Option<&str>) -> Vec<(String, Location)> {
    poses()
        .into_iter()
        .map(|at| {
            let cmd = InsertAccessory::new(world, a, setup, AccessoryPlacement::At(at)).expect("placed");
            let name = cmd.name().to_owned();
            h.execute(world, cmd);
            (name, at)
        })
        .collect()
}

/// The interpenetration warnings of the jaws placed as `a`.
fn clashes(a: &Accessory) -> Vec<String> {
    let (world, mut h) = bar_world();
    let jaws = place(&world, &mut h, a, None);
    jaws.iter().filter_map(|(n, at)| fixture_clash::after_fixture_move(&world, n, *at)).collect()
}

#[test]
fn a_round_bar_in_bored_jaws_is_held_and_plain_or_undersize_jaws_clash() {
    let held = clashes(&jaw(bore(BAR_D)));
    assert!(held.is_empty(), "the bar sits in the bore: {held:?}");
    let plain = clashes(&jaw(None));
    assert!(plain.len() == 2 && plain.iter().all(|w| w.contains("'bar' would sit inside the fixture")), "{plain:?}");
    let small = clashes(&jaw(bore(BAR_D - 1.0)));
    assert!(small.len() == 2 && small.iter().all(|w| w.contains("'bar' would sit inside")), "{small:?}");
    // Contact: the bored jaws hold the bar.
    let (world, mut h) = bar_world();
    for (n, at) in place(&world, &mut h, &jaw(bore(BAR_D)), None) {
        assert_eq!(fixture_clash::held_by(&world, &n, at), vec!["bar".to_owned()], "{n}");
    }
    // A nest cut from the part's own outline, where each jaw stands.
    let (world, mut h) = bar_world();
    for at in poses() {
        let shape = outline_from_part(&world, "bar", None, at, JAW[1], DEPTH).expect("the bar's outline");
        let a = jaw(Some(Nest { shape, depth: DEPTH, clearance: 0.0 }));
        let cmd = InsertAccessory::new(&world, &a, None, AccessoryPlacement::At(at)).expect("placed");
        let name = cmd.name().to_owned();
        h.execute(&world, cmd);
        assert_eq!(fixture_clash::after_fixture_move(&world, &name, at), None, "the bar sits in its own outline");
    }
    // A jaw turned 90 degrees about Z, 30 mm off in X: the bar reads at
    // local Y 5..55 (turned the wrong way it would read -55..-5).
    let s45 = std::f64::consts::FRAC_1_SQRT_2;
    let turned = Location { pos: Point3::new(30.0, 0.0, -20.0), rot: [0.0, 0.0, s45, s45] };
    let NestShape::Outline { loops } = outline_from_part(&world, "bar", None, turned, JAW[1], DEPTH).expect("turned") else {
        panic!("an outline");
    };
    let ys: Vec<f64> = loops.iter().flatten().map(|p| p[1]).collect();
    let (lo, hi) = ys.iter().fold((f64::MAX, f64::MIN), |(l, h), y| (l.min(*y), h.max(*y)));
    assert!((lo - 5.0).abs() < 1e-3 && (hi - 55.0).abs() < 1e-3, "local Y {lo}..{hi}");
    let refused = outline_from_part(&world, "bar", None, poses()[0], JAW[1] + 40.0, DEPTH).expect_err("above the bar");
    assert!(refused.contains("part 'bar' has no material between the nest floor"), "{refused}");
}

fn face(cut_z: f64) -> OpParams {
    OpParams::Face {
        floor_stock: 0.0,
        holes: Default::default(),
        tilt: None,
        blend_turns: false,
        blend_radius: None,
        stepover: 4.0,
        clearance_z: Height::fixed(50.0),
        cut_z: Height::fixed(cut_z),
        top_z: None,
        stepdown: None,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        picks: Default::default(),
    }
}

/// The carried-workholding refusals of jaws `a` holding the bar in
/// Setup2, entered with the round stock Setup1 faced, turned over (a
/// carry: the same hold would be one block, not a carried one). The
/// faced end stands Z 0.5..30 in Setup2, its sides in the jaws' nest.
fn carried(a: &Accessory) -> Vec<String> {
    let (world, mut h) = bar_world();
    let at = Location { pos: Point3::new(0.0, 0.0, 0.0), ..Default::default() };
    let stock = StockShape::Cylinder { diameter: BAR_D, height: BAR_H };
    h.execute(&world, SetStock::new(&world, stock, at).expect("stock"));
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("tool");
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("add tool"));
    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
    h.execute(&world, CreateOperation::new(&world, "Top", TOOL, SrcRef::Stock, face(BAR_H - 0.5)).expect("create"));
    h.execute(&world, GenerateOperation::new(&world, "Top").expect("generate"));
    h.execute(&world, CreateSetup::new(&world, None, Some("Setup1")).expect("Setup2"));
    h.execute(&world, AlignPartToSetup::preset(&world, "Setup2", AlignPreset::FlipX).expect("flip"));
    h.execute(&world, CreateOperation::new(&world, "Again", TOOL, SrcRef::Stock, face(BAR_H - 1.0)).expect("create"));
    h.execute(&world, GenerateOperation::new(&world, "Again").expect("generate"));
    place(&world, &mut h, a, Some("Setup2"));
    carried_fixture_problems(&world)
}

#[test]
fn the_carried_law_holds_the_bar_in_bored_jaws_and_refuses_plain_or_undersize_ones() {
    let held = carried(&jaw(bore(BAR_D)));
    assert!(held.is_empty(), "the carried bar sits in the bore: {held:?}");
    let plain = carried(&jaw(None));
    assert!(plain.len() == 2 && plain.iter().all(|p| p.contains(FIXTURE_IN_CARRIED)), "{plain:?}");
    let small = carried(&jaw(bore(BAR_D - 1.0)));
    assert!(small.len() == 2 && small.iter().all(|p| p.contains(FIXTURE_IN_CARRIED)), "{small:?}");
}

/// The bar as an ASCII STL.
fn write_bar_stl(path: &std::path::Path) {
    let mut s = String::from("solid bar\n");
    for t in cylinder(BAR_D, BAR_H, 128).facets.iter() {
        s.push_str(" facet normal 0 0 0\n  outer loop\n");
        for p in [t.a, t.b, t.c] {
            s.push_str(&format!("   vertex {} {} {}\n", p.x, p.y, p.z));
        }
        s.push_str("  endloop\n endfacet\n");
    }
    s.push_str("endsolid bar\n");
    std::fs::write(path, s).expect("write stl");
}

#[test]
fn a_nest_is_cut_over_mcp_as_a_bore_or_from_the_part_and_undone() {
    let dir = tmp_dir("soft-jaw-nest");
    let stl = dir.join("bar.stl");
    write_bar_stl(&stl);
    let mut c = Client::new();
    c.ok("import_model", json!({ "path": stl.display().to_string(), "name": "bar" }));
    let [p0, p1] = poses();
    let arg = |l: &Location| (json!([l.pos.x, l.pos.y, l.pos.z]), json!(l.rot));
    let ((pos0, rot0), (pos1, rot1)) = (arg(&p0), arg(&p1));
    let dims = json!({ "width": JAW[0], "height": JAW[1], "thickness": JAW[2] });

    // A bore, with clearance.
    let nest = json!({ "diameter": BAR_D, "centre": [0.0, -0.5 * GAP], "depth": DEPTH, "clearance": 0.02 });
    let a = c.ok("add_accessory", json!({ "kind": "soft_jaw", "dimensions": dims, "position": pos0, "rotation": rot0, "nest": nest }));
    let n = &a["accessory"]["nest"];
    assert_eq!((&n["diameter"], &n["centre"], &n["depth"], &n["clearance"]), (&json!(50.0), &json!([0.0, -10.0]), &json!(10.0), &json!(0.02)), "{a}");
    // From the part, where the second jaw stands.
    let b = c.ok("add_accessory", json!({ "kind": "soft_jaw", "dimensions": dims, "position": pos1, "rotation": rot1,
        "nest": { "from_part": "bar", "depth": DEPTH } }));
    let o = &b["accessory"]["nest"]["outline"];
    assert!(o["loops"] == json!(1) && o["points"].as_u64().is_some_and(|n| n >= 128), "{b}");
    let (min, max) = (&o["min"], &o["max"]);
    assert!(min[1].as_f64().is_some_and(|y| (y - (-0.5 * GAP - 25.0)).abs() < 1e-3), "{b}");
    assert!(max[1].as_f64().is_some_and(|y| (y - (-0.5 * GAP + 25.0)).abs() < 1e-3), "{b}");
    let (ja, jb) = (a["fixture"].as_str().unwrap_or_default().to_owned(), b["fixture"].as_str().unwrap_or_default().to_owned());

    // Undersize, by set_accessory; then the nest removed; each undone.
    let small = c.ok("set_accessory", json!({ "name": ja, "nest": { "diameter": 40.0, "centre": [0.0, -10.0], "depth": DEPTH } }));
    assert_eq!(small["accessory"]["nest"]["diameter"], json!(40.0), "{small}");
    let plain = c.ok("set_accessory", json!({ "name": jb, "nest": null }));
    assert_eq!(plain["accessory"]["nest"], Value::Null, "{plain}");
    c.ok("undo", json!({}));
    c.ok("undo", json!({}));
    let back = c.ok("set_accessory", json!({ "name": ja, "material": "steel" }));
    assert_eq!(back["accessory"]["nest"]["diameter"], json!(50.0), "the undo put the bore back: {back}");

    // Refusals, by name.
    let refusals = [
        (json!({ "kind": "block", "nest": { "diameter": 10.0, "depth": 5.0 } }), "\"nest\" is for a soft_jaw, not a 1-2-3 block"),
        (json!({ "kind": "soft_jaw", "nest": { "diameter": 10.0 } }), "\"nest\" needs depth"),
        (json!({ "kind": "soft_jaw", "nest": { "diameter": 10.0, "outline": [], "depth": 5.0 } }), "takes one of diameter, outline or from_part (got 2)"),
        (json!({ "kind": "soft_jaw", "nest": { "diameter": 10.0, "depth": 5.0, "radius": 1.0 } }), "\"nest\" has no key \"radius\""),
        (json!({ "kind": "soft_jaw", "nest": { "diameter": 10.0, "centre": [0.0, -40.0], "depth": 5.0 } }), "nest does not reach the jaw"),
        (json!({ "kind": "soft_jaw", "nest": { "from_part": "nothing", "depth": 5.0 } }), "no part 'nothing'"),
        (json!({ "kind": "soft_jaw", "nest": { "outline": [[0, 0], [1]], "depth": 5.0 } }), "list of [x, y] points"),
    ];
    for (args, why) in refusals {
        let got = c.refused("add_accessory", args);
        assert!(got.contains(why), "{got}");
    }
}

#[test]
fn a_script_cuts_a_bored_soft_jaw_through_cam_call() {
    let dir = tempfile::tempdir().expect("a temp dir");
    std::fs::write(
        dir.path().join("nest.camscript"),
        r#"
const j = cam.call("add_accessory", {kind: "soft_jaw", dimensions: {width: 80, height: 30, thickness: 25},
  position: [0, 10, -20], nest: {diameter: 50, centre: [0, -10], depth: 10}});
if (j.accessory.nest.diameter !== 50 || j.accessory.nest.depth !== 10 || j.accessory.nest.clearance !== 0) {
  throw new Error("wrong nest: " + JSON.stringify(j));
}
"#,
    )
    .expect("the script is written");
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_camcraft-cli"))
        .current_dir(dir.path())
        .env("CAMCRAFT_NO_SEED", "1")
        .args(["script", "nest.camscript"])
        .output()
        .expect("the CLI runs");
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
}
