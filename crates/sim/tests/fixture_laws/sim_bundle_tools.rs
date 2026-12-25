//! The tool kind and drill point angle of a `camcraft.sim-bundle.v1` `tools.json` (#2588):
//! each record loads as written, one without them loads as before, and a shape that is not
//! stated once is refused by name.
//!
//! Gate map: covers sim::sim_bundle.
//!
//! Provenance: the bundles of `sim_bundle`.

use camcraft_sim::sim_bundle::{load_bundle, BundleToolKind, SimBundle, SimBundleError, BUNDLE_SCHEMA};
use serde_json::{json, Value};

use super::sim_bundle::{write_base_files, write_tools};
use super::urdf_fixture::TempDir;

/// A bundle whose tools are `tools`, loaded.
fn with_tools(dir: &TempDir, tools: Value) -> Result<SimBundle, SimBundleError> {
    let (part_b, stock_b, nc_b) = write_base_files(dir);
    write_tools(dir, "mm", "mm", tools);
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
            "toolpath": { "nc": { "file": "program.nc", "bytes": nc_b } },
        }
    });
    dir.write("setup.json", setup.to_string().as_bytes());
    load_bundle(dir.path())
}

#[test]
fn a_tool_kind_and_point_angle_load_and_a_record_without_them_loads_as_before() {
    let dir = TempDir::new("bundle-kinds");
    let tools = json!([
        { "number": 1, "dia_mm": 6.0, "corner_radius_mm": 0.0, "kind": "drill", "tip_angle_deg": 118.0 },
        { "number": 2, "dia_mm": 6.0, "corner_radius_mm": 0.0, "kind": "end_mill" },
        { "number": 3, "dia_mm": 6.0, "corner_radius_mm": 3.0, "kind": "ball_nose" },
        { "number": 4, "dia_mm": 6.0, "corner_radius_mm": 1.0, "kind": "bull_nose" },
        { "number": 5, "dia_mm": 6.0, "corner_radius_mm": 1.0 },
    ]);
    let b = with_tools(&dir, tools).expect("loads");
    let kinds: Vec<_> = b.tools.iter().map(|t| (t.kind, t.tip_angle_deg)).collect();
    assert_eq!(
        kinds,
        [
            (Some(BundleToolKind::Drill), Some(118.0)),
            (Some(BundleToolKind::EndMill), None),
            (Some(BundleToolKind::BallNose), None),
            (Some(BundleToolKind::BullNose), None),
            (None, None),
        ]
    );
    let plain = serde_json::to_value(&b.tools[4]).expect("serializes");
    assert!(plain.get("kind").is_none() && plain.get("tip_angle_deg").is_none(), "{plain}");
    assert_eq!(serde_json::to_value(&b.tools[0]).expect("serializes")["kind"], json!("drill"));
}

#[test]
fn a_tool_shape_that_is_not_stated_once_is_refused_by_name() {
    let angle = "a drill's included point angle must be over 0 and under 180 degrees";
    let only_drill = "a point angle is stated for a tool whose kind is not drill";
    let cases = [
        (json!({ "kind": "tap" }), "tools[0].kind", "\"tap\" is not a tool kind of the bundle (end_mill, ball_nose, bull_nose, drill)"),
        (json!({ "kind": "drill" }), "tools[0].tip_angle_deg", "a drill states no point angle"),
        (json!({ "kind": "drill", "tip_angle_deg": 0.0 }), "tools[0].tip_angle_deg", angle),
        (json!({ "kind": "drill", "tip_angle_deg": -118.0 }), "tools[0].tip_angle_deg", angle),
        (json!({ "kind": "drill", "tip_angle_deg": 180.0 }), "tools[0].tip_angle_deg", angle),
        (json!({ "kind": "end_mill", "tip_angle_deg": 118.0 }), "tools[0].tip_angle_deg", only_drill),
        (json!({ "tip_angle_deg": 118.0 }), "tools[0].tip_angle_deg", only_drill),
        (json!({ "kind": "end_mill", "corner_radius_mm": 1.0 }), "tools[0].kind", "kind end_mill contradicts corner_radius_mm 1"),
        (json!({ "kind": "drill", "tip_angle_deg": 118.0, "corner_radius_mm": 3.0 }), "tools[0].kind", "kind drill contradicts corner_radius_mm 3"),
        (json!({ "kind": "ball_nose", "corner_radius_mm": 0.0 }), "tools[0].kind", "kind ball_nose contradicts corner_radius_mm 0"),
        (json!({ "kind": "bull_nose", "corner_radius_mm": 4.0 }), "tools[0].kind", "kind bull_nose contradicts corner_radius_mm 4"),
    ];
    for (i, (more, label, reason)) in cases.into_iter().enumerate() {
        let dir = TempDir::new(&format!("bundle-kind-{i}"));
        let mut tool = json!({ "number": 1, "dia_mm": 6.0 });
        for (k, v) in more.as_object().expect("object") {
            tool[k] = v.clone();
        }
        let err = with_tools(&dir, json!([tool])).expect_err(reason);
        let SimBundleError::InvalidField { label: at, reason: why } = &err else { panic!("{err:?}") };
        assert_eq!(at, label, "{err}");
        assert!(why.contains(reason), "{err}");
    }
}
