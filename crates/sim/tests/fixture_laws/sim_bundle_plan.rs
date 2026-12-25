//! The optional plan of a `camcraft.sim-bundle.v1` directory (#2588): it
//! loads as written, each bad entry is refused by name, and a bundle without
//! one loads as before. Every mesh, path and manifest is invented here.
//!
//! Gate map: covers sim::sim_bundle.
//!
//! Provenance: our own bundle layout and CL text format.

use camcraft_cl::cl::{Move, MoveKind, Toolpath};
use camcraft_sim::geometry::Point3;
use camcraft_sim::sim_bundle::{load_bundle, write_plan, SimBundle, PlanOpSource, SimBundleError, BUNDLE_SCHEMA};
use serde_json::{json, Value};

use super::urdf_fixture::{binary_stl, box_tris, TempDir};

fn path(z: f64) -> Toolpath {
    let (a, b, c) = (Point3::new(0.0, 0.0, 25.0), Point3::new(0.0, 0.0, z), Point3::new(12.345, -6.789, z));
    Toolpath::new(vec![Move::new(MoveKind::Plunge, a, b, Some(300.0)), Move::new(MoveKind::Feed, b, c, Some(1200.0))])
}

fn source<'a>(name: &'a str, tool_number: u32, path: &'a Toolpath) -> PlanOpSource<'a> {
    PlanOpSource { name, tool_number, work_offset: 2, clearance_z_mm: 25.0, retract_z_mm: 22.0, path }
}

/// A bundle whose manifest holds `plan`; `None` leaves the key out and gives
/// the old `program.nc` toolpath.
fn write_setup(dir: &TempDir, plan: Option<&Value>) {
    let part = binary_stl(&box_tris([0.0, 0.0, 0.0], [50.0, 40.0, 20.0]));
    dir.write("part.stl", &part);
    dir.write("stock.stl", &part);
    let tools = json!({ "units": "mm", "source_units": "mm", "tools": [
        { "number": 3, "name": "a", "dia_mm": 6.0, "shank_dia_mm": 8.0 },
        { "number": 5, "name": "b", "dia_mm": 4.0 },
    ]});
    dir.write("tools.json", tools.to_string().as_bytes());
    let mut manifest = json!({
        "schema": BUNDLE_SCHEMA, "units": "mm", "source_units": "mm", "frame": "setup",
        "part": { "file": "part.stl", "bytes": part.len() },
        "stock_source": "mesh",
        "stock": { "file": "stock.stl", "bytes": part.len() },
    });
    if let Some(plan) = plan {
        manifest["plan"] = plan.clone();
    } else {
        let nc = b"%\nM30\n%\n";
        dir.write("program.nc", nc);
        manifest["toolpath"] = json!({ "nc": { "file": "program.nc", "bytes": nc.len() } });
    }
    let setup = json!({
        "units": "mm", "source_units": "mm",
        "wcs_frames": { "G55": { "origin": [1.0, 2.0, 3.0], "units": "mm" } },
        "sim_bundle": manifest,
    });
    dir.write("setup.json", setup.to_string().as_bytes());
}

fn written(dir: &TempDir) -> Value {
    let (one, two) = (path(19.0), path(18.5));
    let ops = [source("Face", 3, &one), source("Contour", 5, &two)];
    let manifest = write_plan(dir.path(), &ops).expect("the plan is written");
    serde_json::to_value(manifest).expect("the plan serializes")
}

fn load(dir: &TempDir) -> Result<SimBundle, SimBundleError> {
    load_bundle(dir.path())
}

#[test]
fn a_plan_loads_as_written() {
    let dir = TempDir::new("plan-ok");
    let plan = written(&dir);
    write_setup(&dir, Some(&plan));
    let bundle = load(&dir).expect("a plan alone is a toolpath");
    let ops = bundle.plan.as_ref().expect("the plan is exposed");
    assert_eq!(ops.len(), 2);
    assert_eq!((ops[0].name.as_str(), ops[0].tool_number, ops[0].work_offset), ("Face", 3, 2));
    assert_eq!((ops[1].name.as_str(), ops[1].tool_number), ("Contour", 5));
    assert_eq!((ops[0].clearance_z_mm, ops[0].retract_z_mm), (25.0, 22.0));
    assert_eq!((ops[0].file.as_str(), ops[1].file.as_str()), ("plan/01.cl", "plan/02.cl"));
    assert_eq!(ops[0].toolpath, path(19.0));
    assert_eq!(ops[1].toolpath, path(18.5));
    assert_eq!(bundle.tools[0].shank_dia_mm, Some(8.0));
    assert_eq!(bundle.tools[1].shank_dia_mm, None);
    let summary: Value = serde_json::from_str(&bundle.summary_json()).expect("summary");
    assert_eq!(summary["plan"][1]["moves"], 2);
}

#[test]
fn a_bundle_without_a_plan_is_unchanged() {
    let dir = TempDir::new("plan-none");
    write_setup(&dir, None);
    let bundle = load(&dir).expect("loads");
    assert!(bundle.plan.is_none());
    let summary: Value = serde_json::from_str(&bundle.summary_json()).expect("summary");
    assert!(summary.get("plan").is_none());
}

#[test]
fn each_bad_plan_entry_is_refused_by_name() {
    let cases: [(&str, Value, &str); 12] = [
        ("name", Value::Null, "name"),
        ("tool_number", Value::Null, "tool_number"),
        ("tool_number", json!(9), "tool 9"),
        ("work_offset", json!(7), "work_offset"),
        ("work_offset", json!(3), "G56"),
        ("clearance_z_mm", Value::Null, "clearance_z_mm"),
        ("retract_z_mm", json!(26.0), "retract_z_mm"),
        ("file", json!("../01.cl"), "unsafe"),
        ("file", json!("plan/09.cl"), "plan/09.cl"),
        ("file", json!(""), "plan/09"),
        ("bytes", Value::Null, "bytes"),
        ("bytes", json!(1), "plan/01.cl"),
    ];
    for (i, (field, bad, word)) in cases.iter().enumerate() {
        let dir = TempDir::new("plan-bad");
        let mut plan = written(&dir);
        plan["operations"][0][*field] = bad.clone();
        write_setup(&dir, Some(&plan));
        let why = load(&dir).expect_err("refused").to_string();
        // The empty path names the operation, not a file.
        let word = if i == 9 { "plan.operations[0]" } else { word };
        assert!(why.contains(word), "{field}={bad}: {why}");
    }
}

#[test]
fn a_damaged_cl_file_and_an_empty_plan_are_refused() {
    let dir = TempDir::new("plan-cl");
    let mut plan = written(&dir);
    let junk = b"not a cl file\n";
    dir.write("plan/01.cl", junk);
    plan["operations"][0]["bytes"] = json!(junk.len());
    write_setup(&dir, Some(&plan));
    let why = load(&dir).expect_err("refused").to_string();
    assert!(why.contains("plan/01.cl") && why.contains("line"), "{why}");

    write_setup(&dir, Some(&json!({ "operations": [] })));
    let why = load(&dir).expect_err("refused").to_string();
    assert!(why.contains("no operations"), "{why}");
}

#[test]
fn the_writer_refuses_what_it_cannot_state() {
    let dir = TempDir::new("plan-write");
    let good = path(19.0);
    let empty = Toolpath::new(Vec::new());
    let cases = [
        (PlanOpSource { clearance_z_mm: f64::NAN, ..source("A", 1, &good) }, "non-finite"),
        (PlanOpSource { work_offset: 0, ..source("A", 1, &good) }, "work_offset"),
        (source("A", 0, &good), "tool_number"),
        (source("A", 1, &empty), "empty toolpath"),
    ];
    for (op, word) in cases {
        let why = write_plan(dir.path(), &[op]).expect_err("refused").to_string();
        assert!(why.contains(word), "{why}");
    }
    assert!(write_plan(dir.path(), &[]).is_err());
}

#[test]
fn a_plan_needs_the_setup_frame() {
    let dir = TempDir::new("plan-frame");
    let plan = written(&dir);
    for frame in [Some("world"), None] {
        write_setup(&dir, Some(&plan));
        edit_manifest(&dir, |m| match frame {
            Some(f) => m["frame"] = json!(f),
            None => {
                m.as_object_mut().expect("manifest").remove("frame");
            }
        });
        let why = load(&dir).expect_err("refused").to_string();
        assert!(why.contains("plan: needs the manifest frame \"setup\""), "{why}");
    }
    // A bundle with no plan keeps any frame.
    write_setup(&dir, None);
    edit_manifest(&dir, |m| m["frame"] = json!("world"));
    assert_eq!(load(&dir).expect("loads").provenance.frame, "world");
}

#[test]
fn a_plan_tool_listed_two_times_is_refused() {
    let dir = TempDir::new("plan-twice");
    let plan = written(&dir);
    write_setup(&dir, Some(&plan));
    let tool = json!({ "number": 3, "name": "a", "dia_mm": 6.0 });
    let other = json!({ "number": 5, "name": "b", "dia_mm": 4.0 });
    let tools = json!({ "units": "mm", "source_units": "mm", "tools": [tool, other, tool] });
    dir.write("tools.json", tools.to_string().as_bytes());
    let why = load(&dir).expect_err("refused").to_string();
    assert!(why.contains("tools.json does not list tool 3 exactly once"), "{why}");
}

fn edit_manifest(dir: &TempDir, change: impl FnOnce(&mut Value)) {
    let file = dir.path().join("setup.json");
    let mut setup: Value = serde_json::from_slice(&std::fs::read(file).expect("setup")).expect("json");
    change(&mut setup["sim_bundle"]);
    dir.write("setup.json", setup.to_string().as_bytes());
}
