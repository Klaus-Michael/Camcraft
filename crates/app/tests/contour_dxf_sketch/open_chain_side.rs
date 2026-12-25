//! Per-chain open contour sides through the app and MCP (#4717).
//! Gate map: covers app::mcp, app::operation (contour_sketch,
//! contour_sketch_pick, stamp), app::project.
//! Provenance: synthetic ASCII DXF lines and the public cutter-radius offset law.

use super::*;
use camcraft_app::mcp::Server;

#[path = "open_chain_side_boundary_side.rs"]
mod boundary_side;

#[path = "open_chain_side_compat.rs"]
mod compat;

#[path = "open_chain_side_helpers.rs"]
mod helpers;
use helpers::*;

#[path = "open_chain_side_motion.rs"]
mod motion;

#[path = "open_chain_side_persistence.rs"]
mod persistence;

#[path = "open_chain_side_safety.rs"]
mod safety;

#[path = "open_chain_review_direction.rs"]
mod review_direction;

#[path = "open_chain_review_safety.rs"]
mod review_safety;

#[path = "open_chain_review_rows.rs"]
mod review_rows;

#[path = "open_chain_review_avoid.rs"]
mod review_avoid;

#[path = "open_chain_review_compat.rs"]
mod review_compat;

#[path = "open_chain_review_standown.rs"]
mod review_standown;

#[path = "open_chain_drawn_direction.rs"]
mod drawn_direction;

fn mcp_call(server: &mut Server, name: &str, args: Value) -> (bool, Value) {
    let reply = server
        .handle(&json!({ "jsonrpc": "2.0", "id": 1,
        "method": "tools/call", "params": { "name": name, "arguments": args } }))
        .expect("MCP reply");
    let result = &reply["result"];
    let error = result["isError"] == json!(true);
    let body = if error {
        result["content"][0]["text"].clone()
    } else {
        result["structuredContent"].clone()
    };
    (error, body)
}

fn mcp_ok(server: &mut Server, name: &str, args: Value) -> Value {
    let (error, body) = mcp_call(server, name, args);
    assert!(!error, "{name} refused: {body}");
    body
}

fn mcp_fixture(tag: &str, wall_stock: f64) -> (PathBuf, Server, String) {
    let dir = tmp_dir(tag);
    let dxf = write_dxf(&dir, "plate.dxf", plate_dxf());
    let mut server = Server::new();
    server
        .handle(&json!({ "jsonrpc": "2.0", "id": 0, "method": "initialize",
        "params": { "protocolVersion": "2025-06-18" } }))
        .expect("initialize");
    mcp_ok(
        &mut server,
        "set_stock",
        json!({ "box": { "dx": 300.0, "dy": 240.0, "dz": 10.0 } }),
    );
    mcp_ok(&mut server, "add_tool", json!({ "catalog": TOOL }));
    mcp_ok(
        &mut server,
        "import_dxf",
        json!({ "path": dxf.to_string_lossy() }),
    );
    let features = mcp_ok(&mut server, "list_features", json!({ "model": "plate" }));
    let open = features["chains"]
        .as_array()
        .expect("chains")
        .iter()
        .find(|chain| chain["layer"] == json!("open") && chain["closed"] == json!(false))
        .and_then(|chain| chain["id"].as_str())
        .expect("open chain id")
        .to_owned();
    let mut params = stock_contour_params();
    if let OpParams::Contour { stock_to_leave, .. } = &mut params {
        *stock_to_leave = wall_stock;
    }
    mcp_ok(
        &mut server,
        "add_operation",
        json!({ "name": "Cut", "kind": "2D Contour", "tool": TOOL,
        "params": &project::params_to_json(&params)["contour"] }),
    );
    (dir, server, open)
}

fn save_mcp_world(dir: &Path, server: &mut Server) -> World {
    let path = dir.join("side.camproj");
    mcp_ok(
        server,
        "save_project",
        json!({ "path": path.to_string_lossy() }),
    );
    let world = new_world();
    project::load(&world, &path).expect("load MCP project");
    world
}

fn cached_path(world: &World, name: &str) -> camcraft_app::cl::Toolpath {
    let entity = model::find_by_name(world, name).expect("operation");
    assert_eq!(operation::status_of(world, &entity), OpStatus::Ok, "cached operation {name}");
    let cache = model::toolpath_of(world, &entity).expect("generated toolpath");
    assert!(
        !cache.warnings.iter().any(|warning| warning.blocks_post()),
        "{:?}",
        cache.warnings
    );
    cache.path
}

#[test]
fn mcp_left_and_right_offset_open_chain_after_reverse() {
    for side in ["left", "right"] {
        for reverse in [false, true] {
            for climb in [false, true] {
                let (dir, mut server, chain) =
                    mcp_fixture(&format!("open-side-{side}-{reverse}-{climb}"), 0.5);
                mcp_ok(
                    &mut server,
                    "edit_operation",
                    json!({ "name": "Cut", "params": { "climb": climb } }),
                );
                mcp_ok(
                    &mut server,
                    "set_operation_geometry",
                    json!({ "operation": "Cut",
                "picks": [{ "model": "plate", "id": chain, "side": side, "reverse": reverse }] }),
                );
                mcp_ok(&mut server, "generate", json!({ "name": "Cut" }));
                let world = save_mcp_world(&dir, &mut server);
                let path = cached_path(&world, "Cut");
                let direction = if reverse { -1.0 } else { 1.0 };
                let side_sign = if side == "left" { 1.0 } else { -1.0 };
                let expected_y = 10.0 + direction * side_sign * 2.5;
                let feeds: Vec<_> = path
                    .moves
                    .iter()
                    .filter(|motion| motion.kind == MoveKind::Feed)
                    .collect();
                assert!(!feeds.is_empty());
                assert!(
                    feeds
                        .iter()
                        .all(|motion| (motion.from.y - expected_y).abs() < 1e-6
                            && (motion.to.y - expected_y).abs() < 1e-6),
                    "{side}, reverse={reverse}: expected y{expected_y}, {feeds:?}"
                );
                assert!(feeds.iter().all(|motion| (motion.to.z - 8.0).abs() < 1e-6));
                let forward = (side == "left") ^ reverse ^ !climb;
                let (from_x, to_x) = if forward { (20.0, 100.0) } else { (100.0, 20.0) };
                for feed in &feeds {
                    assert!((feed.from.x - from_x).abs() < 1e-6
                        && (feed.to.x - to_x).abs() < 1e-6,
                        "directed main pass: {side}, reverse={reverse}, climb={climb}: {feed:?}");
                }
                std::fs::remove_dir_all(dir).expect("remove fixture");
            }
        }
    }
}

#[test]
fn inside_and_outside_open_chain_picks_refuse_by_chain_name() {
    for side in ["inside", "outside"] {
        let (dir, mut server, chain) = mcp_fixture(&format!("open-side-wrong-{side}"), 0.0);
        let (refused, message) = mcp_call(
            &mut server,
            "set_operation_geometry",
            json!({ "operation": "Cut",
            "picks": [{ "model": "plate", "id": chain, "side": side }] }),
        );
        assert!(
            refused,
            "{side} on an open chain must refuse at the pick door: {message}"
        );
        let message = message.as_str().expect("refusal text");
        assert!(
            message.contains("open")
                && message.contains("plate")
                && message.to_lowercase().contains(side),
            "{message}"
        );
        std::fs::remove_dir_all(dir).expect("remove fixture");
    }
}

#[test]
fn unset_open_side_keeps_the_base_centerline_motion() {
    let (dir, world, mut history) = sheet_world("open-side-unset-control");
    let ids = plate_ids(&world);
    let src = SrcRef::Selection(vec![GeoSel {
        entity: "plate".into(),
        feature: FeatureSel::SketchChain(ids.open_line),
    }]);
    let plain = stock_contour_params();
    let mut explicit_unset = plain.clone();
    if let OpParams::Contour {
        chain_overrides, ..
    } = &mut explicit_unset
    {
        *chain_overrides = vec![ChainOverride {
            entity: "plate".into(),
            chain: ids.open_line,
            side: None,
            reverse: false,
        }];
    }
    for (name, params) in [("Plain", plain), ("Unset", explicit_unset)] {
        run(
            &world,
            &mut history,
            CreateOperation::new(&world, name, TOOL, src.clone(), params),
            "create centerline",
        );
        run(
            &world,
            &mut history,
            GenerateOperation::new(&world, name),
            "generate centerline",
        );
    }
    let plain = cached_path(&world, "Plain");
    let unset = cached_path(&world, "Unset");
    assert_eq!(
        plain.moves, unset.moves,
        "unset side preserves the exact base program"
    );
    let feeds: Vec<_> = plain
        .moves
        .iter()
        .filter(|motion| motion.kind == MoveKind::Feed)
        .collect();
    assert!(!feeds.is_empty());
    assert!(
        feeds
            .iter()
            .all(|motion| motion.from.y == 10.0 && motion.to.y == 10.0)
    );
    assert!(feeds.iter().all(|motion| motion.to.z == 8.0));
    std::fs::remove_dir_all(dir).expect("remove fixture");
}
