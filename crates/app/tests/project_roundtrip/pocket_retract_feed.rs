//! App, posting, `.camproj` round-trip (conditional v93), MCP, and stock-check
//! integration tests for #4719 (2D Pocket vertical retract feed).
//!
//! Provenance: NeoTech/Camcraft#4719; RS-274 / ISO 6983 G1/G0 vertical retract;
//! no vendor parameters, text or code.

use serde_json::{Value, json};

use camcraft_app::commands::{
    AddTool, CreateModelGroup, CreateOperation, EditOperationParams, GenerateOperation, History, ImportModel, SetStock,
};
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::links::{Approach, Link, Links};
use camcraft_app::machining2d::PocketStrategy;
use camcraft_app::machining3d::Entry3D;
use camcraft_app::mcp::Server;
use camcraft_app::model;
use camcraft_app::model_group;
use camcraft_app::operation::{self, Height, OpParams, OpStatus, OpType, SrcRef};
use camcraft_app::posting;
use camcraft_app::project::{self, NEWEST_PROJECT_VERSION, PROJECT_VERSION, ProjectError, RETRACT_FEED_PROJECT_VERSION};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::verify::Warning;
use camcraft_app::world::new_world;

const RF: f64 = 2540.0;

fn tool(name: &str) -> camcraft_app::tools::Tool {
    catalog()
        .into_iter()
        .find(|(n, _)| *n == name)
        .map(|(_, t)| t)
        .expect("catalog tool")
}

fn pocket_40x30(retract_feed: Option<f64>) -> OpParams {
    OpParams::Pocket {
        floor_stock: 0.0,
        stepover: 3.0,
        stock_to_leave: 0.0,
        clearance_z: Height::fixed(10.0),
        retract_z: Some(Height::fixed(5.0)),
        top_z: Height::fixed(0.0),
        bottom_z: Height::fixed(-5.0),
        stepdown: 2.5,
        feed: 800.0,
        plunge_feed: 200.0,
        climb: true,
        strategy: PocketStrategy::Zigzag,
        optimal_load: 0.2,
        entry: Entry3D::Plunge,
        helix_radius: 1.5,
        blend_turns: false,
        blend_radius: None,
        links: Links {
            level: Link::Clearance,
            pass: Link::Retract,
            approach: Approach { plunge_height: 1.0, retract_feed, ..Approach::DEFAULT },
            ..Links::PLANAR
        },
        tilt: None,
        rest: Default::default(),
        corner_relief: Default::default(),
        pass_start: Default::default(),
        picks: Default::default(),
    }
}

fn mcp_call(server: &mut Server, id: i64, name: &str, args: Value) -> (bool, Value) {
    let msg = json!({
        "jsonrpc": "2.0",
        "id": id,
        "method": "tools/call",
        "params": { "name": name, "arguments": args }
    });
    let reply = server.handle(&msg).expect("mcp reply");
    let result = &reply["result"];
    let is_err = result["isError"] == json!(true);
    let body = if is_err {
        result["content"][0]["text"].clone()
    } else {
        result["structuredContent"].clone()
    };
    (is_err, body)
}

fn pocket_world() -> (flecs_ecs::prelude::World, History) {
    let world = new_world();
    let mut history = History::default();
    let stock_cmd = SetStock::new(
        &world,
        StockShape::Box { dx: 40.0, dy: 30.0, dz: 10.0 },
        camcraft_app::schema::Location {
            pos: Point3::new(20.0, 15.0, -10.0),
            ..Default::default()
        },
    )
    .expect("stock");
    history.execute(&world, stock_cmd);
    history.execute(&world, AddTool::new(&world, "EM-0600-4FL", tool("EM-0600-4FL")).expect("tool"));
    history.execute(
        &world,
        ImportModel::from_mesh("boss", cube(Point3::new(15.0, 10.0, -10.0), Point3::new(25.0, 20.0, 0.0))),
    );
    (world, history)
}

#[test]
fn posted_gcode_emits_fed_vertical_lift_followed_by_rapid() {
    let (world, mut history) = pocket_world();
    history.execute(
        &world,
        CreateOperation::new(&world, "Pocket1", "EM-0600-4FL", SrcRef::Entity("boss".into()), pocket_40x30(Some(RF)))
            .expect("create pocket"),
    );
    history.execute(&world, GenerateOperation::new(&world, "Pocket1").expect("gen pocket"));
    let ep = model::find_by_name(&world, "Pocket1").expect("Pocket1");
    let cache = model::toolpath_of(&world, &ep).expect("cache");
    assert!(cache.warnings.is_empty(), "expected clean verify, got {:?}", cache.warnings);

    let path = std::env::temp_dir().join(format!("camcraft-4719-post-{}.nc", std::process::id()));
    let _ = std::fs::remove_file(&path);
    let posted = posting::post_setup(&world, &path).expect("post setup");
    assert_eq!(posted.ops, 1);
    let nc = std::fs::read_to_string(&path).expect("read nc");
    let _ = std::fs::remove_file(&path);

    let lines: Vec<&str> = nc.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    let found_pair = lines.windows(2).any(|w| {
        let a = w[0];
        let b = w[1];
        let a_is_fed_z = (a.contains("G01") || a.contains("G1 "))
            && a.contains('Z')
            && a.contains("F2540");
        let b_is_rapid_z = (b.contains("G00") || b.contains("G0 ")) && b.contains('Z');
        a_is_fed_z && b_is_rapid_z
    });
    assert!(found_pair, "expected G1 Z... F2540 immediately followed by G0 Z... in posted NC:\n{nc}");
}

/// #4719 after #4596: a file with a model group (v91) and a retract feed
/// writes the retract-feed step, the higher one, so that a v91 reader
/// refuses it. The file opens back with both records.
#[test]
fn a_retract_feed_with_a_model_group_writes_the_retract_feed_step() {
    let (world, mut history) = pocket_world();
    for name in ["Left", "Right"] {
        let _ = model::spawn(&world, name);
    }
    history.execute(
        &world,
        CreateModelGroup::new(&world, Some("Parts"), &["Left".to_owned(), "Right".to_owned()]).expect("group"),
    );
    history.execute(
        &world,
        CreateOperation::new(&world, "P1", "EM-0600-4FL", SrcRef::Entity("boss".into()), pocket_40x30(Some(RF)))
            .expect("create pocket"),
    );
    let text = project::save_text(&world).expect("save");
    let value: Value = serde_json::from_str(&text).expect("parse");
    assert_eq!(value["version"].as_u64(), Some(u64::from(RETRACT_FEED_PROJECT_VERSION)));
    assert!(text.contains("\"model_group\""), "the group is saved: {text}");

    let back = new_world();
    project::open(&back, &text).expect("open a group and retract-feed file");
    let ep = model::find_by_name(&back, "P1").expect("P1");
    assert_eq!(model::operation_of(&back, &ep).expect("op").params, pocket_40x30(Some(RF)));
    assert_eq!(model_group::groups(&back), model_group::groups(&world));
}

#[test]
fn camproj_roundtrip_uses_conditional_v93_and_keeps_ordinary_v88_when_unset() {
    let (world, mut history) = pocket_world();
    let src = SrcRef::Entity("boss".into());
    let p_none = pocket_40x30(None);
    let p_fed = pocket_40x30(Some(RF));

    // Unset retract_feed omits the key and saves at ordinary PROJECT_VERSION (88).
    let none_json = serde_json::to_string(&project::params_to_json(&p_none)).expect("p_none json");
    assert!(!none_json.contains("retract_feed"), "None must omit retract_feed: {none_json}");

    history.execute(&world, CreateOperation::new(&world, "P1", "EM-0600-4FL", src, p_none.clone()).expect("p1"));
    history.execute(&world, GenerateOperation::new(&world, "P1").expect("gen p1"));
    let ep1 = model::find_by_name(&world, "P1").expect("P1");
    assert_eq!(operation::status_of(&world, &ep1), OpStatus::Ok);

    let ordinary_text = project::save_text(&world).expect("save ordinary");
    let ordinary_val: Value = serde_json::from_str(&ordinary_text).expect("parse ordinary");
    assert_eq!(ordinary_val["version"].as_u64(), Some(u64::from(PROJECT_VERSION)));

    // Setting retract_feed invalidates cached stamp and bumps saved version to RETRACT_FEED_PROJECT_VERSION (93).
    history.execute(&world, EditOperationParams::new(&world, "P1", p_fed.clone()).expect("edit p1"));
    assert_eq!(operation::status_of(&world, &ep1), OpStatus::Stale);
    history.execute(&world, GenerateOperation::new(&world, "P1").expect("regen p1"));
    assert_eq!(operation::status_of(&world, &ep1), OpStatus::Ok);

    let fed_text = project::save_text(&world).expect("save fed");
    let fed_val: Value = serde_json::from_str(&fed_text).expect("parse fed");
    assert_eq!(fed_val["version"].as_u64(), Some(u64::from(RETRACT_FEED_PROJECT_VERSION)));

    // Reopen preserves retract_feed and fresh status.
    let loaded = new_world();
    project::open(&loaded, &fed_text).expect("open v93 project");
    let e_loaded = model::find_by_name(&loaded, "P1").expect("P1");
    assert_eq!(model::operation_of(&loaded, &e_loaded).expect("op").params, p_fed);
    assert_eq!(operation::status_of(&loaded, &e_loaded), OpStatus::Ok);

    // v93 stands above main's conditional v89 / v90 / v91 steps. Later
    // conditional steps can stand above it (#1449's "pre-drilled only" is
    // v94, #4670's coarse cause is v95, #5985's shared geometry is v96, #5455's
    // WCS-from-pivot is v97, #4718's floor stock is v98, #6132's doc work
    // offset is v99, #6509's edge follow is v100, #5172's op spindle rpm
    // is v101, #7127's manual load is v102, #5447's ramp limit is v112);
    // anything past the newest stays refused. v92 is a gap this build does
    // not know: it is refused too.
    const { assert!(RETRACT_FEED_PROJECT_VERSION > project::MODEL_GROUP_PROJECT_VERSION) };
    const { assert!(NEWEST_PROJECT_VERSION >= RETRACT_FEED_PROJECT_VERSION) };
    for bad_ver in [RETRACT_FEED_PROJECT_VERSION - 1, NEWEST_PROJECT_VERSION + 1, NEWEST_PROJECT_VERSION + 2] {
        let mut altered = fed_val.clone();
        altered["version"] = json!(bad_ver);
        let err = project::open(&new_world(), &altered.to_string()).expect_err("bad version refused");
        assert!(matches!(err, ProjectError::UnsupportedVersion(v) if v == bad_ver), "v{bad_ver}: {err}");
    }

    // Undo / redo restores retract_feed cleanly.
    history.undo(&world); // undo GenerateOperation
    history.undo(&world); // undo EditOperationParams
    assert_eq!(model::operation_of(&world, &ep1).expect("op").params.links().expect("links").approach.retract_feed, None);
    history.redo(&world);
    assert_eq!(
        model::operation_of(&world, &ep1).expect("op").params.links().expect("links").approach.retract_feed,
        Some(RF)
    );
}

#[test]
fn refusals_by_name_non_pocket_exclusion_and_mcp_edit() {
    let (world, mut history) = pocket_world();
    let src = SrcRef::Entity("boss".into());

    // Bad retract_feed values refused by name on Pocket.
    for bad in [0.0, -5.0, f64::NAN, f64::INFINITY] {
        let err = CreateOperation::new(&world, "BadP", "EM-0600-4FL", src.clone(), pocket_40x30(Some(bad)))
            .err()
            .expect("bad retract_feed refused");
        assert!(err.to_string().contains("retract feed"), "{bad}: {err}");
    }

    // Non-Pocket kinds refuse explicit retract_feed by name.
    for kind in [OpType::Contour, OpType::Adaptive2D, OpType::Offset2D, OpType::Pocket3D] {
        let mut params = operation::seed_params(kind.ordinal());
        params.links_mut().expect("links").approach.retract_feed = Some(RF);
        let err = CreateOperation::new(&world, "BadKind", "EM-0600-4FL", src.clone(), params)
            .err()
            .expect("non-pocket retract_feed refused");
        assert!(err.to_string().contains("2D Pocket only"), "{kind:?}: {err}");
    }

    // MCP edit_operation sets, resets to null, refuses invalid values and non-Pocket kinds.
    history.execute(&world, CreateOperation::new(&world, "P1", "EM-0600-4FL", src.clone(), pocket_40x30(None)).expect("p1"));
    history.execute(
        &world,
        CreateOperation::new(&world, "C1", "EM-0600-4FL", src, operation::seed_params(OpType::Contour.ordinal())).expect("c1"),
    );
    let file = std::env::temp_dir().join(format!("camcraft-4719-mcp-{}.camproj", std::process::id()));
    let _ = std::fs::remove_file(&file);
    project::save(&world, &file).expect("save");
    let mut srv = Server::new();
    let (err, r) = mcp_call(&mut srv, 1, "open_project", json!({ "path": file.to_string_lossy() }));
    let _ = std::fs::remove_file(&file);
    assert!(!err, "open_project: {r}");

    let (err, body) = mcp_call(
        &mut srv,
        2,
        "edit_operation",
        json!({ "name": "P1", "params": { "links": { "approach": { "retract_feed": RF } } } }),
    );
    assert!(!err, "MCP set retract_feed must succeed: {body}");

    let (err, body) = mcp_call(
        &mut srv,
        3,
        "edit_operation",
        json!({ "name": "P1", "params": { "links": { "approach": { "retract_feed": null } } } }),
    );
    assert!(!err, "MCP clear retract_feed with null must succeed: {body}");

    for (id, name, val) in [
        (4, "P1", json!(0.0)),
        (5, "P1", json!(-5.0)),
        (6, "C1", json!(RF)),
    ] {
        let (err, body) = mcp_call(
            &mut srv,
            id,
            "edit_operation",
            json!({ "name": name, "params": { "links": { "approach": { "retract_feed": val } } } }),
        );
        assert!(err, "MCP edit_operation on {name} with retract_feed={val} must fail, got {body}");
    }
}

#[test]
fn stock_and_part_checks_still_apply_to_fed_retract_rapid_tails() {
    // 1. Tall stock standing to Z = 8.0 above retract_z = 5.0: normal stock checks
    // still catch RapidInStock and block posting when retract_feed is set.
    let world = new_world();
    let mut history = History::default();
    let stock_cmd = SetStock::new(
        &world,
        StockShape::Box { dx: 40.0, dy: 30.0, dz: 18.0 },
        camcraft_app::schema::Location {
            pos: Point3::new(20.0, 15.0, -10.0),
            ..Default::default()
        },
    )
    .expect("tall stock");
    history.execute(&world, stock_cmd);
    history.execute(&world, AddTool::new(&world, "EM-0600-4FL", tool("EM-0600-4FL")).expect("tool"));
    history.execute(
        &world,
        ImportModel::from_mesh("boss", cube(Point3::new(15.0, 10.0, -10.0), Point3::new(25.0, 20.0, 0.0))),
    );
    history.execute(
        &world,
        CreateOperation::new(&world, "P1", "EM-0600-4FL", SrcRef::Entity("boss".into()), pocket_40x30(Some(RF)))
            .expect("create pocket"),
    );
    history.execute(&world, GenerateOperation::new(&world, "P1").expect("gen pocket"));
    let ep = model::find_by_name(&world, "P1").expect("P1");
    let cache = model::toolpath_of(&world, &ep).expect("cache");
    assert!(
        cache.path.moves.iter().any(|m| m.kind == camcraft_app::cl::MoveKind::Feed && m.feed == Some(RF)),
        "expected fed retract move"
    );
    assert!(
        cache.warnings.iter().any(|w| matches!(w, Warning::RapidInStock { .. })),
        "rapids at retract_z = 5.0 inside Z = 8.0 stock must still flag RapidInStock: {:?}",
        cache.warnings
    );
    let nc_stock = std::env::temp_dir().join(format!("camcraft-4719-stock-{}.nc", std::process::id()));
    let _ = std::fs::remove_file(&nc_stock);
    assert!(posting::post_setup(&world, &nc_stock).is_err(), "RapidInStock must block posting");
    assert!(!nc_stock.exists(), "refused post writes no NC file");

    // 2. #4062: an overhanging part canopy above the switch height (Z 3..4.5)
    // is still caught as RapidInPart on the vertical rapid tail and blocks posting.
    let (w2, mut h2) = pocket_world();
    h2.execute(
        &w2,
        ImportModel::from_mesh("canopy", cube(Point3::new(0.0, 0.0, 3.0), Point3::new(40.0, 30.0, 4.5))),
    );
    h2.execute(
        &w2,
        CreateOperation::new(&w2, "P1", "EM-0600-4FL", SrcRef::Entity("boss".into()), pocket_40x30(Some(RF)))
            .expect("create pocket under canopy"),
    );
    h2.execute(&w2, GenerateOperation::new(&w2, "P1").expect("gen pocket under canopy"));
    let ep2 = model::find_by_name(&w2, "P1").expect("P1");
    let c2 = model::toolpath_of(&w2, &ep2).expect("cache");
    let up_rapid_hit = c2.warnings.iter().any(|w| {
        matches!(w, Warning::RapidInPart { at } if c2.path.moves.get(*at).is_some_and(|m| {
            m.kind == camcraft_app::cl::MoveKind::Rapid
                && (m.to.x - m.from.x).abs() < 1e-6
                && (m.to.y - m.from.y).abs() < 1e-6
                && m.to.z > m.from.z + 1e-6
        }))
    });
    assert!(
        up_rapid_hit,
        "expected #4062 RapidInPart on vertical rapid retract tail into canopy, got {:?}",
        c2.warnings
    );
    let nc = std::env::temp_dir().join(format!("camcraft-4719-canopy-{}.nc", std::process::id()));
    let _ = std::fs::remove_file(&nc);
    assert!(posting::post_setup(&w2, &nc).is_err(), "canopy RapidInPart must block posting");
    assert!(!nc.exists(), "refused post writes no NC file");
}
