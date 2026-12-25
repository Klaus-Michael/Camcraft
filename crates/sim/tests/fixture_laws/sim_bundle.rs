//! Integration tests for `camcraft_sim::sim_bundle` (`camcraft.sim-bundle.v1`).
//! Every STL mesh and JSON manifest is synthetic and invented here.
//!
//! Gate map: covers sim::sim_bundle.
//!
//! Provenance: public binary/ASCII STL and JSON bundle layout; reuses the
//! synthetic box helper in `urdf_fixture`.

use camcraft_sim::fixture_mesh::MeshError;
use camcraft_sim::geometry::Point3;
use camcraft_sim::sim_bundle::{
    load_bundle, AnalyticStockShape, FixtureGeometry, FixtureStatus, LengthUnit, LoadedStock,
    SimBundleError, StockSource, BUNDLE_SCHEMA, MM_PER_INCH,
};
use serde_json::{json, Value};

use super::urdf_fixture::{binary_stl, box_tris, TempDir};

pub(super) fn write_base_files(dir: &TempDir) -> (u64, u64, u64) {
    let part = binary_stl(&box_tris([0.0, 0.0, 0.0], [50.0, 40.0, 20.0]));
    let stock = binary_stl(&box_tris([-5.0, -5.0, -2.0], [55.0, 45.0, 22.0]));
    let nc = b"%\nO0001\nG90 G54 G0 X0. Y0. Z25.\nM30\n%\n";
    dir.write("part.stl", &part);
    dir.write("stock.stl", &stock);
    dir.write("program.nc", nc);
    (part.len() as u64, stock.len() as u64, nc.len() as u64)
}

pub(super) fn write_tools(dir: &TempDir, units: &str, source_units: &str, tools: Value) {
    let doc = json!({
        "units": units,
        "source_units": source_units,
        "tools": tools,
    });
    dir.write("tools.json", serde_json::to_string_pretty(&doc).expect("tools json").as_bytes());
}

fn default_tools(dir: &TempDir) {
    write_tools(
        dir,
        "mm",
        "inch",
        json!([{
            "number": 1,
            "name": "Flat Endmill",
            "dia_in": 0.5,
            "dia_mm": 12.7,
            "flute_length_in": 1.25,
            "flute_length_mm": 31.75,
            "overall_length_in": 3.0,
            "holder": {
                "name": "CAT40-ER32",
                "lib": "synthetic",
                "max_dia_in": 2.0,
                "max_dia_mm": 50.8,
                "overall_height_in": 2.5,
                "overall_height_mm": 63.5,
                "segments": [{
                    "height_in": 1.0,
                    "height_mm": 25.4,
                    "dia_lower_in": 1.5,
                    "dia_lower_mm": 38.1,
                    "dia_upper_in": 2.0,
                    "dia_upper_mm": 50.8
                }]
            }
        }]),
    );
}

#[test]
fn loads_closed_fixture_mesh_and_preserves_provenance() {
    let dir = TempDir::new("bundle-closed");
    let (part_b, stock_b, nc_b) = write_base_files(&dir);
    let jaw = binary_stl(&box_tris([-20.0, -30.0, -10.0], [70.0, -6.0, 15.0]));
    dir.write("workholding/fixture-10.stl", &jaw);
    default_tools(&dir);
    let setup = json!({
        "units": "mm",
        "source_units": "inch",
        "wcs_frames": {
            "G54": {
                "origin": [25.4, 50.8, 0.0],
                "x_axis": [1.0, 0.0, 0.0],
                "y_axis": [0.0, 1.0, 0.0],
                "z_axis": [0.0, 0.0, 1.0],
                "units": "mm"
            }
        },
        "sim_bundle": {
            "schema": BUNDLE_SCHEMA,
            "units": "mm",
            "source_units": "inch",
            "frame": "world",
            "weld_mm": 0.001,
            "part": { "file": "part.stl", "bytes": part_b, "entity_ids": [1], "closed": true },
            "stock_source": "mesh",
            "stock": { "file": "stock.stl", "bytes": stock_b, "closed": true },
            "workholding": [{
                "file": "workholding/fixture-10.stl",
                "bytes": jaw.len(),
                "entity_id": 10,
                "level": 200,
                "provenance": "job_setup_fixture",
                "provenances": ["job_setup_fixture"],
                "closed": true
            }],
            "toolpath": {
                "nc": { "file": "program.nc", "bytes": nc_b },
                "motion": null
            },
            "fixture_status": "complete",
            "fixtures_ready_for_mesh_collision": true,
            "collision_free_claim": false,
            "skips": [],
            "unresolved_external_files": [],
            "failures": [],
            "gaps": []
        }
    });
    dir.write("setup.json", serde_json::to_string_pretty(&setup).expect("setup json").as_bytes());

    let b = load_bundle(dir.path()).expect("bundle loads");
    assert_eq!(b.provenance.schema, BUNDLE_SCHEMA);
    assert_eq!(b.provenance.source_units, LengthUnit::Inch);
    assert_eq!(b.provenance.fixture_status, FixtureStatus::Complete);
    assert!(b.provenance.fixtures_ready_for_mesh_collision);
    assert!(!b.provenance.collision_free_claim);
    assert!(b.provenance.fixture_warning.is_none());
    assert_eq!(b.workholding.len(), 1);
    let f = &b.workholding[0];
    assert_eq!(f.provenance, "job_setup_fixture");
    assert_eq!(f.entity_id, Some(10));
    let mesh = f.mesh().expect("closed fixture builds FixtureMesh");
    assert!(mesh.contains(Point3::new(10.0, -15.0, 0.0)));
    assert!(!mesh.contains(Point3::new(10.0, 10.0, 0.0)));
    assert!(b.toolpath.nc.is_some());
    assert_eq!(b.stock_source, StockSource::Mesh);
    assert!(matches!(b.stock, LoadedStock::Mesh(ref m) if m.closed));

    let summary: Value = serde_json::from_str(&b.summary_json()).expect("valid summary json");
    assert_eq!(summary["fixtures_ready_for_mesh_collision"], true);
    assert_eq!(summary["collision_free_claim"], false);
    assert_eq!(summary["workholding"][0]["mesh_mode"], "triangle_mesh");
}

#[test]
fn falls_back_to_conservative_aabb_on_open_fixture_mesh() {
    let dir = TempDir::new("bundle-open");
    let (part_b, stock_b, nc_b) = write_base_files(&dir);
    let mut open_tris = box_tris([0.0, -25.0, -5.0], [40.0, -5.0, 10.0]);
    open_tris.pop(); // leave one open face so FixtureMesh::build returns MeshError::Open
    let open_stl = binary_stl(&open_tris);
    dir.write("workholding/fixture-open.stl", &open_stl);
    default_tools(&dir);
    let setup = json!({
        "units": "mm",
        "source_units": "mm",
        "sim_bundle": {
            "schema": BUNDLE_SCHEMA,
            "units": "mm",
            "source_units": "mm",
            "part": { "file": "part.stl", "bytes": part_b },
            "stock_source": "mesh",
            "stock": { "file": "stock.stl", "bytes": stock_b },
            "workholding": [{
                "file": "workholding/fixture-open.stl",
                "bytes": open_stl.len(),
                "provenance": "op_workholding",
                "closed": false,
                "fallback_reason": "open_mesh",
                "aabb_fallback_mm": { "min": [-2.0, -26.0, -6.0], "max": [42.0, -4.0, 12.0] }
            }],
            "toolpath": { "nc": { "file": "program.nc", "bytes": nc_b } },
            "fixture_status": "complete",
            "collision_free_claim": false
        }
    });
    dir.write("setup.json", serde_json::to_string_pretty(&setup).expect("setup json").as_bytes());

    let b = load_bundle(dir.path()).expect("open fixture falls back instead of crashing");
    assert!(!b.provenance.fixtures_ready_for_mesh_collision);
    assert!(!b.provenance.collision_free_claim);
    assert!(b.provenance.fixture_warning.as_deref().is_some_and(|w| w.contains("aabb_fallback_mm")));
    let f = &b.workholding[0];
    assert!(!f.is_closed_mesh());
    assert!(matches!(
        &f.geometry,
        FixtureGeometry::AabbFallback { error: MeshError::Open, manifest_reason: Some(r) } if r == "open_mesh"
    ));
    // Union with manifest aabb_fallback_mm keeps the wider conservative envelope.
    assert!((f.aabb.min.x - (-2.0)).abs() < 1e-6);
    assert!((f.aabb.max.x - 42.0).abs() < 1e-6);
}

#[test]
fn reports_missing_fixtures_and_refuses_false_collision_free_claim() {
    let dir = TempDir::new("bundle-missing-wh");
    let (part_b, stock_b, nc_b) = write_base_files(&dir);
    default_tools(&dir);
    let make_setup = |claim: bool| {
        json!({
            "units": "mm",
            "source_units": "inch",
            "sim_bundle": {
                "schema": BUNDLE_SCHEMA,
                "units": "mm",
                "source_units": "inch",
                "part": { "file": "part.stl", "bytes": part_b },
                "stock_source": "mesh",
                "stock": { "file": "stock.stl", "bytes": stock_b },
                "workholding": [],
                "toolpath": { "nc": { "file": "program.nc", "bytes": nc_b } },
                "fixture_status": "none_defined",
                "collision_free_claim": claim
            }
        })
    };

    dir.write("setup.json", serde_json::to_string_pretty(&make_setup(false)).expect("setup json").as_bytes());
    let b = load_bundle(dir.path()).expect("bundle without fixtures loads with warning");
    assert_eq!(b.provenance.fixture_status, FixtureStatus::NoneDefined);
    assert!(!b.provenance.fixtures_ready_for_mesh_collision);
    assert!(!b.provenance.collision_free_claim);
    assert!(b.provenance.fixture_warning.as_deref().is_some_and(|w| w.contains("no fixture solids")));

    dir.write("setup.json", serde_json::to_string_pretty(&make_setup(true)).expect("setup json").as_bytes());
    let err = load_bundle(dir.path()).expect_err("false collision_free_claim must be refused");
    assert!(matches!(err, SimBundleError::UnsafeCollisionClaim(_)), "got {err:?}");
}

#[test]
fn normalizes_inch_origin_tools_wcs_and_analytic_stock() {
    let dir = TempDir::new("bundle-inch-analytic");
    let part = binary_stl(&box_tris([0.0, 0.0, 0.0], [25.4, 25.4, 12.7]));
    let motion = b"fake-gzip-placeholder";
    dir.write("part.stl", &part);
    dir.write("motion.json.gz", motion);
    write_tools(
        &dir,
        "mm",
        "inch",
        json!([{
            "number": 7,
            "name": "Ball",
            "dia_in": 0.25,
            "corner_radius_in": 0.125,
            "holder": {
                "name": "HSK63A",
                "max_dia_in": 2.0,
                "overall_height_in": 3.0,
                "segments": [{
                    "height_in": 0.5,
                    "dia_lower_in": 1.0,
                    "dia_upper_in": 1.5
                }]
            }
        }]),
    );
    let setup = json!({
        "units": "mm",
        "source_units": "inch",
        "wcs_frames": {
            "G55": {
                "origin": [50.8, 0.0, 25.4],
                "x_axis": [1.0, 0.0, 0.0],
                "y_axis": [0.0, 1.0, 0.0],
                "z_axis": [0.0, 0.0, 1.0],
                "units": "mm"
            }
        },
        "sim_bundle": {
            "schema": BUNDLE_SCHEMA,
            "units": "mm",
            "source_units": "inch",
            "part": { "file": "part.stl", "bytes": part.len() },
            "stock_source": "analytic",
            "analytic_stock": {
                "machine_group_id": "1",
                "shape": "rectangular",
                "units": "mm",
                "size_mm": { "x": 50.8, "y": 50.8, "z": 25.4 },
                "top_z_mm": 12.7
            },
            "workholding": [],
            "toolpath": { "motion": { "file": "motion.json.gz", "bytes": motion.len() } },
            "fixture_status": "none_defined"
        }
    });
    dir.write("setup.json", serde_json::to_string_pretty(&setup).expect("setup json").as_bytes());

    let b = load_bundle(dir.path()).expect("analytic inch-origin bundle loads");
    assert_eq!(b.stock_source, StockSource::Analytic);
    let LoadedStock::Analytic(st) = &b.stock else { panic!("expected analytic stock") };
    assert_eq!(st.shape, AnalyticStockShape::Rectangular);
    assert!((st.size_mm[0] - 50.8).abs() < 1e-6);
    assert_eq!(b.wcs_frames["G55"].origin_mm, Some([50.8, 0.0, 25.4]));
    let tool = &b.tools[0];
    assert!((tool.dia_mm.expect("dia_mm") - 0.25 * MM_PER_INCH).abs() < 1e-6);
    let seg = &tool.holder.as_ref().expect("holder").segments[0];
    assert!((seg.height_mm.expect("height_mm") - 0.5 * MM_PER_INCH).abs() < 1e-6);
    assert!((seg.dia_upper_mm.expect("dia_upper_mm") - 1.5 * MM_PER_INCH).abs() < 1e-6);
    assert!(b.toolpath.motion.is_some());

    // Refuse non-mm top-level setup units.
    let mut bad = setup.clone();
    bad["units"] = json!("inch");
    dir.write("setup.json", bad.to_string().as_bytes());
    let err = load_bundle(dir.path()).expect_err("inch setup units must be refused");
    assert!(matches!(err, SimBundleError::UnsupportedUnits { .. }), "got {err:?}");

    // Refuse non-mm wcs_frames units so inch origins cannot enter origin_mm unscaled.
    let mut bad_wcs = setup;
    bad_wcs["wcs_frames"]["G55"]["units"] = json!("inch");
    dir.write("setup.json", bad_wcs.to_string().as_bytes());
    let err = load_bundle(dir.path()).expect_err("inch wcs_frames units must be refused");
    assert!(matches!(err, SimBundleError::UnsupportedUnits { .. }), "got {err:?}");
}

#[test]
fn detects_unlisted_fixture_and_refuses_unsafe_paths_and_bad_bytes() {
    let dir = TempDir::new("bundle-guards");
    let (part_b, stock_b, nc_b) = write_base_files(&dir);
    let jaw = binary_stl(&box_tris([-10.0, -20.0, -5.0], [10.0, -5.0, 5.0]));
    dir.write("workholding/listed.stl", &jaw);
    dir.write("workholding/unlisted.stl", &jaw);
    default_tools(&dir);
    let setup = json!({
        "units": "mm",
        "source_units": "mm",
        "sim_bundle": {
            "schema": BUNDLE_SCHEMA,
            "units": "mm",
            "source_units": "mm",
            "part": { "file": "part.stl", "bytes": part_b },
            "stock_source": "mesh",
            "stock": { "file": "stock.stl", "bytes": stock_b },
            "workholding": [{ "file": "workholding/listed.stl", "bytes": jaw.len() }],
            "toolpath": { "nc": { "file": "program.nc", "bytes": nc_b } },
            "fixture_status": "complete"
        }
    });
    dir.write("setup.json", serde_json::to_string_pretty(&setup).expect("setup json").as_bytes());

    let b = load_bundle(dir.path()).expect("loads with unlisted warning");
    assert_eq!(b.provenance.unlisted_workholding_files, vec!["workholding/unlisted.stl"]);
    assert_eq!(b.provenance.fixture_status, FixtureStatus::Partial);
    assert!(!b.provenance.fixtures_ready_for_mesh_collision);

    // Unsafe path traversal refused.
    let mut bad_path = setup.clone();
    bad_path["sim_bundle"]["part"]["file"] = json!("../escape.stl");
    dir.write("setup.json", bad_path.to_string().as_bytes());
    let err = load_bundle(dir.path()).expect_err("path traversal must be refused");
    assert!(matches!(err, SimBundleError::UnsafePath { .. }), "got {err:?}");

    // Byte count mismatch refused.
    let mut bad_bytes = setup;
    bad_bytes["sim_bundle"]["part"]["bytes"] = json!(part_b + 1);
    dir.write("setup.json", bad_bytes.to_string().as_bytes());
    let err = load_bundle(dir.path()).expect_err("byte mismatch must be refused");
    assert!(matches!(err, SimBundleError::ByteCountMismatch { .. }), "got {err:?}");
}
