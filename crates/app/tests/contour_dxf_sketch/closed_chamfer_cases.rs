//! Synthetic closed-chain chamfer safety, motion and persistence pins (#4649).
//! Gate map: covers app::commands, app::operation (chamfer_sketch, generate,
//! stamp), app::sketch_model, app::project, app::posting, app::mcp.
//! Provenance: synthetic DXF circles and polygons, public cone geometry.

use super::*;
use camcraft_app::commands::ImportModel;
use camcraft_app::geometry::{Point3, cube};

#[path = "closed_chamfer_topology.rs"]
mod topology;

#[path = "closed_chamfer_kept.rs"]
mod kept;

#[path = "closed_chamfer_boundary.rs"]
mod boundary;

#[path = "closed_chamfer_review.rs"]
mod review;

#[path = "closed_chamfer_overlap.rs"]
mod overlap;

#[path = "closed_chamfer_curves.rs"]
mod curves;

#[path = "closed_chamfer_cache.rs"]
mod cache;

#[path = "closed_chamfer_stamp.rs"]
mod exact_stamp;

#[path = "closed_chamfer_band_span.rs"]
mod band_span;

#[path = "closed_chamfer_open_chain.rs"]
mod open_chain;

#[path = "closed_chamfer_retract.rs"]
mod retract;

fn circle_dxf() -> &'static str {
    "0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n\
     0\nCIRCLE\n8\nrim\n10\n0\n20\n0\n40\n12\n0\nENDSEC\n0\nEOF\n"
}

pub(super) fn fixture(tag: &str, dxf: &str, params: OpParams) -> (PathBuf, World, History) {
    let dir = tmp_dir(tag);
    let world = new_world();
    let mut history = History::default();
    run(&world, &mut history, SetStock::new(&world,
        StockShape::Box { dx: 60.0, dy: 50.0, dz: 10.0 }, Location::default()), "stock");
    let tool = catalog().into_iter().find(|(n, _)| *n == CHAMFER_TOOL).expect("cone").1;
    run(&world, &mut history, AddTool::new(&world, CHAMFER_TOOL, tool), "cone");
    let path = write_dxf(&dir, "rim.dxf", dxf);
    run(&world, &mut history, ImportDxf::new(&world, None, &path, &DxfOptions::default()), "DXF");
    run(&world, &mut history, CreateOperation::new(&world, "Break", CHAMFER_TOOL,
        SrcRef::Entity("rim".into()), params), "chamfer");
    (dir, world, history)
}

pub(super) fn generate(world: &World, history: &mut History) -> camcraft_app::cl::Toolpath {
    run(world, history, GenerateOperation::new(world, "Break"), "closed sketch chamfer");
    let entity = model::find_by_name(world, "Break").expect("operation");
    let cache = model::toolpath_of(world, &entity).expect("toolpath");
    assert!(!cache.warnings.iter().any(|w| w.blocks_post()), "{:?}", cache.warnings);
    assert_eq!(operation::status_of(world, &entity), OpStatus::Ok);
    cache.path
}

pub(super) fn post(world: &World) -> String {
    posting::post_set(world, &camcraft_app::schema::PostRef::Named("Haas".into()));
    posting::post_setup_unwritten(world).expect("normal post check").program
}

#[test]
fn mcp_whole_profile_and_one_of_its_closed_chains_generate_and_reopen() {
    for picked_only in [false, true] {
        let (dir, mut server, _) = mcp_fixture(&format!("closed-chamfer-mcp-profile-{picked_only}"));
        let nested = rectangle_dxf().replace("0\nENDSEC\n0\nEOF\n",
            "0\nCIRCLE\n8\nhole\n10\n0\n20\n0\n40\n5\n0\nENDSEC\n0\nEOF\n");
        let dxf = write_dxf(&dir, "nested.dxf", &nested);
        mcp_ok(&mut server, "import_dxf", json!({ "path": dxf.to_string_lossy() }));
        let features = mcp_ok(&mut server, "list_features", json!({ "model": "nested" }));
        let picks: Vec<_> = features["chains"].as_array().expect("chains").iter()
            .filter(|chain| !picked_only || chain["layer"] == json!("hole"))
            .map(|chain| json!({ "model": "nested", "id": chain["id"] })).collect();
        assert_eq!(picks.len(), if picked_only { 1 } else { 2 });
        // MCP has chain/layer picks; all chains represent the whole profile.
        mcp_ok(&mut server, "set_operation_geometry", json!({ "operation": "Break", "picks": picks }));
        mcp_ok(&mut server, "generate", json!({ "name": "Break" }));
        let path = dir.join("nested.camproj");
        mcp_ok(&mut server, "save_project", json!({ "path": path.to_string_lossy() }));
        mcp_ok(&mut server, "open_project", json!({ "path": path.to_string_lossy() }));
        let world = new_world();
        project::load(&world, &path).expect("load MCP project");
        let entity = model::find_by_name(&world, "Break").expect("operation");
        assert_eq!(operation::status_of(&world, &entity), OpStatus::Ok);
        let path = model::toolpath_of(&world, &entity).expect("MCP toolpath").path;
        let feeds: Vec<_> = path.moves.iter().filter(|motion| motion.kind == MoveKind::Feed).collect();
        assert!(feeds.iter().any(|motion| motion.arc.is_some()), "selected circle");
        if picked_only {
            assert!(feeds.iter().all(|motion| motion.to.x.hypot(motion.to.y) < 5.02), "unpicked rectangle was machined");
        } else {
            assert!(feeds.iter().any(|motion| motion.to.x.abs() > 19.0), "whole profile omitted rectangle");
        }
        assert!(!post(&world).is_empty());
        std::fs::remove_dir_all(dir).expect("remove fixture");
    }
}

#[test]
fn whole_closed_profile_stays_linear_and_posts() {
    let (dir, world, mut history) = fixture("closed-chamfer-linear", rectangle_dxf(), chamfer_params());
    let entity = model::find_by_name(&world, "Break").expect("operation");
    let whole_op = model::operation_of(&world, &entity).expect("operation");
    let whole_region = operation::region_of(&world, &whole_op).expect("whole closed profile preview");
    let (_, sketch) = sketch::find(&world, "rim").expect("sketch");
    let chain = sketch.data.chains().by_layer("rim")[0].id();
    let picks = vec![GeoSel { entity: "rim".into(), feature: FeatureSel::SketchChain(chain) }];
    let mut picked_op = whole_op.clone();
    picked_op.src = SrcRef::Selection(picks.clone());
    let picked_region = operation::region_of(&world, &picked_op).expect("picked closed chain preview");
    assert_eq!(whole_region.loops().len(), 1);
    assert_eq!(picked_region.loops().len(), 1);
    assert_eq!(whole_region.loops()[0].points(), picked_region.loops()[0].points());
    let account = operation::selection_account(&world, None, &picks, &picked_op.params);
    assert!(account.1.is_none(), "closed chain preview refusal: {:?}", account.1);
    assert_eq!(account, operation::selection_account_fresh(&world, None, &picks, &picked_op.params));
    let walks = operation::selection_walks();
    assert_eq!(operation::selection_account(&world, None, &picks, &picked_op.params), account, "memo hit");
    assert_eq!(operation::selection_walks(), walks, "repeated account must hit the memo");
    for op in [&whole_op, &picked_op] {
        assert_eq!(operation::contour_auto_side(&world, None, &op.src, &op.params), Some(false));
        assert_eq!(operation::contour_auto_side(&world, None, &op.src, &op.params),
            operation::contour_auto_side_fresh(&world, None, &op.src, &op.params));
    }
    let path = generate(&world, &mut history);
    let feeds: Vec<_> = path.moves.iter().filter(|m| m.kind == MoveKind::Feed).collect();
    assert!(!feeds.is_empty());
    assert!(feeds.iter().all(|m| m.arc.is_none()), "straight sides must stay linear");
    assert!(feeds.iter().all(|m| (m.to.z - 9.5).abs() < 1e-8), "cone ride Z");
    assert!(!post(&world).is_empty());
    std::fs::remove_dir_all(dir).expect("remove fixture");
}

#[test]
fn circle_fits_both_directions_within_tolerance_and_posts_g2_g3() {
    for side in [Side::Inside, Side::Outside] {
        for climb in [false, true] {
          for offset in [0.0, 0.6] {
            let mut params = chamfer_params();
            if let OpParams::Chamfer2D { side: s, climb: c, minimum_cone_radius, .. } = &mut params {
                *s = side; *c = climb; *minimum_cone_radius = offset;
            }
            let expected_radius = 12.0 + if side == Side::Inside { -offset } else { offset };
            let (dir, world, mut history) = fixture(&format!("closed-chamfer-circle-{side:?}-{climb}-{offset}"), circle_dxf(), params);
            let path = generate(&world, &mut history);
            let arcs: Vec<_> = path.moves.iter().filter_map(|m| m.arc.map(|a| (m, a))).collect();
            assert!(!arcs.is_empty(), "sampled circle must become XY arcs");
            for (motion, arc) in arcs {
                assert_eq!(arc.ccw, (side == Side::Inside) == climb);
                assert!((arc.center.x).abs() < 0.01 && arc.center.y.abs() < 0.01);
                let radius = arc.radius_sweep(motion.from, motion.to).0;
                let error_bound = arc.center.x.hypot(arc.center.y) + (radius - expected_radius).abs();
                assert!(error_bound <= 0.01, "entire fitted circle deviates {error_bound} mm");
                for point in [motion.from, motion.to] {
                    assert!((point.x.hypot(point.y) - expected_radius).abs() <= 0.01);
                }
            }
            let program = post(&world);
            let expected = if (side == Side::Inside) == climb { ["G3", "G03"] } else { ["G2", "G02"] };
            assert!(program.lines().any(|line| line.split_whitespace().any(|word| expected.contains(&word))), "{program}");
            std::fs::remove_dir_all(dir).expect("remove fixture");
          }
        }
    }
}

#[test]
fn automatic_side_respects_nested_closed_loops() {
    let nested = rectangle_dxf().replace("0\nENDSEC\n0\nEOF\n",
        "0\nCIRCLE\n8\nhole\n10\n0\n20\n0\n40\n5\n0\nENDSEC\n0\nEOF\n");
    let (dir, world, mut history) = fixture("closed-chamfer-nested", &nested, chamfer_params());
    let path = generate(&world, &mut history);
    let feeds: Vec<_> = path.moves.iter().filter(|m| m.kind == MoveKind::Feed).collect();
    assert!(feeds.iter().any(|m| m.arc.is_none() && m.to.x.abs() > 19.0), "outer rim");
    let inner: Vec<_> = feeds.iter().filter_map(|m| m.arc).collect();
    assert!(!inner.is_empty(), "inner loop not skipped");
    assert!(inner.iter().all(|arc| arc.ccw), "climb cuts the hole on the inside");
    assert!(!post(&world).is_empty());
    std::fs::remove_dir_all(dir).expect("remove fixture");
}

#[test]
fn open_and_mixed_profiles_refuse_with_the_chain_name() {
    let open = "0\nLINE\n8\nopen-rim\n10\n-10\n20\n0\n11\n10\n21\n0\n";
    for mixed in [false, true] {
        let text = if mixed { rectangle_dxf().replace("0\nENDSEC\n0\nEOF\n", &format!("{open}0\nENDSEC\n0\nEOF\n")) }
            else { format!("0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n{open}0\nENDSEC\n0\nEOF\n") };
        let (dir, world, _history) = fixture(&format!("closed-chamfer-open-{mixed}"), &text, chamfer_params());
        let (_, sk) = sketch::find(&world, "rim").expect("sketch");
        let chain = sk.data.chains().by_layer("open-rim")[0].id();
        let label = camcraft_app::pick::geo_label(&world, &GeoSel {
            entity: "rim".into(), feature: FeatureSel::SketchChain(chain),
        });
        let message = GenerateOperation::new(&world, "Break").err().expect("open chain must refuse").to_string();
        assert!(message.to_lowercase().contains("open") && message.contains(&label), "name open chain {label}: {message}");
        let entity = model::find_by_name(&world, "Break").expect("operation");
        assert!(model::toolpath_of(&world, &entity).is_none(), "no partial closed-only result");
        std::fs::remove_dir_all(dir).expect("remove fixture");
    }
}

#[test]
fn sketch_chamfer_keeps_existing_cone_and_clearance_refusals() {
    for (tag, width, clearance, cause) in [("too-deep", 4.0, 20.0, "reaches"), ("clearance", 0.5, 9.0, "clearance")] {
        let mut params = chamfer_params();
        if let OpParams::Chamfer2D { width: w, clearance_z, .. } = &mut params { *w = width; *clearance_z = Height::fixed(clearance); }
        let (dir, world, _history) = fixture(&format!("closed-chamfer-{tag}"), rectangle_dxf(), chamfer_params());
        let entity = model::find_by_name(&world, "Break").expect("operation");
        let mut operation = model::operation_of(&world, &entity).expect("operation");
        operation.params = params;
        let message = operation::generate(&world, &operation, "Break").expect_err("invalid cone/clearance refuses").to_string();
        assert!(message.to_lowercase().contains(cause), "{message}");
        std::fs::remove_dir_all(dir).expect("remove fixture");
    }
}

#[test]
fn sketch_chamfer_into_retained_part_blocks_normal_post() {
    kept::assert_kept_part_blocks_both_sides();
}

#[test]
fn closed_sketch_chamfer_save_reopen_and_stale_stamp() {
    let (dir, world, mut history) = fixture("closed-chamfer-roundtrip", circle_dxf(), chamfer_params());
    let original = generate(&world, &mut history);
    let path = dir.join("circle.camproj");
    project::save(&world, &path).expect("save");
    let text = std::fs::read_to_string(&path).expect("saved project");
    let fresh = new_world();
    project::open(&fresh, &text).expect("reopen");
    let entity = model::find_by_name(&fresh, "Break").expect("reopened operation");
    assert_eq!(operation::status_of(&fresh, &entity), OpStatus::Ok);
    assert_eq!(model::toolpath_of(&fresh, &entity).expect("saved toolpath").path.moves, original.moves);
    assert!(!post(&fresh).is_empty());
    let original_entity = model::find_by_name(&world, "Break").expect("operation");
    let stamp = model::operation_of(&world, &original_entity).expect("operation").stamp.expect("stamp").0;
    let from = format!("\"stamp\": {stamp}");
    assert_eq!(text.matches(&from).count(), 1, "one operation stamp");
    let stale = text.replace(&from, &format!("\"stamp\": {}", stamp.wrapping_add(1)));
    let old = new_world();
    project::open(&old, &stale).expect("load a stale cache");
    let entity = model::find_by_name(&old, "Break").expect("stale operation");
    assert_eq!(operation::status_of(&old, &entity), OpStatus::Stale);
    posting::post_set(&old, &camcraft_app::schema::PostRef::Named("Haas".into()));
    assert!(posting::post_setup_unwritten(&old).is_err(), "stale sketch cache must not post");
    std::fs::remove_dir_all(dir).expect("remove fixture");
}
