//! Imported primitive direction and tiny returning joins (#4717).
//! Gate map: app::commands::ImportDxf, app::mcp, app::operation, app::project.
//! Provenance: synthetic ASCII DXF BLOCK/INSERT/LINE entities and analytic straight rides.

use super::*;
use camcraft_app::mcp::Server;

fn line(from: f64, to: f64, layer: &str) -> String {
    format!("0\nLINE\n8\n{layer}\n10\n{from}\n20\n10\n11\n{to}\n21\n10\n")
}

fn inserted_drawing(mixed: bool, mirrored: bool) -> String {
    let body = line(if mixed { 10.0 } else { 20.0 }, 0.0, "0");
    let block = format!("0\nBLOCK\n8\n0\n2\nDirected\n70\n0\n10\n0\n20\n0\n30\n0\n3\nDirected\n{body}0\nENDBLK\n8\n0\n");
    let scale = if mirrored { "41\n-1\n" } else { "" };
    let x = if mirrored { 20.0 } else { 0.0 };
    let insert = format!("0\nINSERT\n8\nedge\n2\nDirected\n10\n{x}\n20\n0\n30\n0\n{scale}");
    // The INSERT record comes first in the file, but the existing reader defers
    // expansion until EOF. A direct LINE therefore appears first in import order.
    // The review example is translated to Y10 so either side cuts inside stock.
    let direct = if !mixed { String::new() }
        else if mirrored { line(10.0, 0.0, "edge") } else { line(10.0, 20.0, "edge") };
    format!("0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nBLOCKS\n{block}0\nENDSEC\n0\nSECTION\n2\nENTITIES\n{insert}{direct}0\nENDSEC\n0\nEOF\n")
}

fn open_row(server: &mut Server) -> Value {
    let features = mcp_ok(server, "list_features", json!({ "model": "import-order" }));
    let rows = features["chains"].as_array().expect("MCP chain rows");
    assert_eq!(rows.len(), 1, "insert and direct primitive must form one chain");
    assert_eq!(rows[0]["closed"], json!(false));
    rows[0].clone()
}

fn assert_import_endpoints(row: &Value, westbound: bool) {
    assert_eq!(row["start"][0].as_f64(), Some(0.0));
    assert_eq!(row["end"][0].as_f64(), Some(20.0));
    assert_eq!(row["drawn_start"][0].as_f64(), Some(if westbound { 20.0 } else { 0.0 }));
    assert_eq!(row["drawn_end"][0].as_f64(), Some(if westbound { 0.0 } else { 20.0 }));
    for key in ["start", "end", "drawn_start", "drawn_end"] {
        assert_eq!(row[key][1].as_f64(), Some(10.0), "{key}: {row}");
    }
}

#[test]
fn insert_first_uses_import_order_with_direct_lines_alone_and_mirrored_after_reopen() {
    use camcraft_app::geometry::drawing::Entity2D as Primitive;
    for mixed in [true, false] {
        for mirrored in [false, true] {
            let (dir, mut server, _) = mcp_fixture(&format!("review-import-order-{mixed}-{mirrored}"), 0.0);
            let text = inserted_drawing(mixed, mirrored);
            let parsed = camcraft_app::geometry::dxf::parse(text.as_bytes()).expect("reader supports INSERT and mirror");
            assert_eq!(parsed.primitives.len(), if mixed { 2 } else { 1 });
            let westbound = mixed == mirrored;
            let Primitive::Line { start, end } = &parsed.primitives[0].primitive else { panic!("first imported primitive must be LINE") };
            assert_eq!(start.x > end.x, westbound, "reader import order is the direction source");
            assert!((end.x - start.x).abs() >= 10.0);
            let file = write_dxf(&dir, "import-order.dxf", &text);
            mcp_ok(&mut server, "import_dxf", json!({ "path": file.to_string_lossy() }));
            let original = open_row(&mut server);
            assert_import_endpoints(&original, westbound);
            for side in ["left", "right"] {
                for reverse in [false, true] {
                    mcp_ok(&mut server, "set_operation_geometry", json!({ "operation": "Cut", "picks": [{
                        "model": "import-order", "id": original["id"], "side": side, "reverse": reverse }] }));
                    mcp_ok(&mut server, "generate", json!({ "name": "Cut" }));
                    let y = 10.0 + if westbound ^ reverse ^ (side == "right") { -2.0 } else { 2.0 };
                    let world = save_mcp_world(&dir, &mut server);
                    assert_y(&world, "Cut", y);
                    mcp_ok(&mut server, "open_project", json!({ "path": dir.join("side.camproj").to_string_lossy() }));
                    let reopened = open_row(&mut server);
                    assert_import_endpoints(&reopened, westbound);
                    assert_eq!(reopened, original, "canonical and drawn endpoint rows survive save/reopen");
                    let reopened_world = save_mcp_world(&dir, &mut server);
                    assert_y(&reopened_world, "Cut", y);
                    mcp_ok(&mut server, "generate", json!({ "name": "Cut" }));
                    assert_y(&save_mcp_world(&dir, &mut server), "Cut", y);
                }
            }
            std::fs::remove_dir_all(dir).expect("remove fixture");
        }
    }
}

#[test]
fn tiny_returning_join_keeps_true_ends_without_a_reverse_cut_on_both_sides_and_reverse() {
    const GAP: f64 = 5e-7;
    for side in ["left", "right"] {
        for reverse in [false, true] {
            let (dir, world, mut history, _) = placed_world(&format!("review-tiny-return-{side}-{reverse}"),
                &[(0.0, 0.0), (20.0, 0.0)]);
            four_mm_tool(&world, &mut history);
            replace_drawing(&world, &entity_lines(&[
                ((0.0, 0.0), (10.0, 0.0)), ((10.0 - GAP, 0.0), (20.0, 0.0)),
            ]));
            let (_, profile) = sketch::find(&world, "edge").expect("profile");
            let chains: Vec<_> = profile.data.chains().all().collect();
            assert_eq!(chains.len(), 1);
            let samples = chains[0].sample(0.005);
            assert!(samples.len() >= 4);
            assert!(samples.windows(2).any(|w| w[1].x < w[0].x && w[0].x - w[1].x <= GAP + 1e-12),
                "fixture must retain a genuine sub-contact returning join: {samples:?}");
            let chain = chains[0].id();
            let mut params = sided_params("edge", chain, side, reverse);
            if let OpParams::Contour { climb, .. } = &mut params { *climb = true; }
            let op = operation_for("edge", chain, TOOL, params);
            let y = if (side == "right") ^ reverse { -2.0 } else { 2.0 };
            let preview = operation::chains_of(&world, &op);
            assert_eq!(preview.len(), 1);
            assert!(preview[0].len() >= 2);
            assert!(preview[0].iter().all(|p| (p.y - y).abs() < 1e-6));
            let lo = preview[0].iter().map(|p| p.x).fold(f64::INFINITY, f64::min);
            let hi = preview[0].iter().map(|p| p.x).fold(f64::NEG_INFINITY, f64::max);
            assert!(lo.abs() < 1e-6 && (hi - 20.0).abs() < 1e-6, "keep true chain ends: {preview:?}");
            let (path, _) = operation::generate(&world, &op, "Tiny returning join").expect("join gap is not a true retrace");
            let feeds: Vec<_> = path.moves.iter().filter(|m| m.kind == MoveKind::Feed).collect();
            assert!(!feeds.is_empty());
            assert!(feeds.iter().all(|m| (m.from.y - y).abs() < 1e-6 && (m.to.y - y).abs() < 1e-6
                && (m.from.z - 8.0).abs() < 1e-6 && (m.to.z - 8.0).abs() < 1e-6));
            let eastbound = (side == "left") ^ reverse;
            let travel: f64 = feeds.iter().map(|m| (m.to.x - m.from.x).abs()).sum();
            assert!(travel >= 19.99, "real end-to-end main pass required: {travel}");
            assert!(feeds.iter().all(|m| {
                let dx = if eastbound { m.to.x - m.from.x } else { m.from.x - m.to.x };
                dx >= -GAP - 1e-9
            }), "no reverse cut larger than the imported join gap: {feeds:?}");
            let first = feeds.first().expect("nonempty feeds").from.x;
            let last = feeds.last().expect("nonempty feeds").to.x;
            assert!((first - if eastbound { 0.0 } else { 20.0 }).abs() < 1e-6);
            assert!((last - if eastbound { 20.0 } else { 0.0 }).abs() < 1e-6);
            std::fs::remove_dir_all(dir).expect("remove fixture");
        }
    }
}

#[test]
fn a_real_returning_segment_still_refuses_by_chain_name_on_both_sides_and_reverse() {
    let (dir, world, mut history, _) = edge_world("review-real-return", &[(0.0, 0.0), (20.0, 0.0)]);
    four_mm_tool(&world, &mut history);
    replace_drawing(&world, &entity_lines(&[((0.0, 0.0), (10.0, 0.0)), ((10.0, 0.0), (5.0, 0.0))]));
    let chain = sketch::find(&world, "edge").expect("profile").1.data.chains().all().next().expect("open chain").id();
    for side in ["left", "right"] {
        for reverse in [false, true] {
            let op = operation_for("edge", chain, TOOL, sided_params("edge", chain, side, reverse));
            let why = operation::generate(&world, &op, "Real returning segment").expect_err("true retrace must refuse").to_string();
            assert!(why.contains(&label(&world, "edge", chain)), "{why}");
            assert!(why.contains("doubles back or retraces itself"), "{why}");
            assert!(operation::chains_of(&world, &op).is_empty(), "a refused retrace must not preview a ride");
        }
    }
    std::fs::remove_dir_all(dir).expect("remove fixture");
}
