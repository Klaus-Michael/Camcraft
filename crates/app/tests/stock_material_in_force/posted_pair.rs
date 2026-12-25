//! #8143: the speed that posts and the feed beside it - Apply writes one row,
//! a typed feed stays and is judged, the stamp and the chip check follow the
//! posted speed, a drill follows the material's feed. A submodule of
//! `stock_material_in_force`.
//! Provenance: our own tests over our own commands.

use super::*;
use camcraft_app::commands::ApplyCuttingData;

fn stated_unknown_tool() -> Tool {
    let own = catalog_tool("EM-0600-4FL");
    let unknown = CuttingRow { stepdown: Some(2.0), ..CuttingRow::plain(None, own.rpm, own.feed) };
    Tool { tool_material: Some(ToolMaterial::Carbide), cutting: vec![unknown, ALU_ROW], ..own }
}

#[test]
fn apply_suggestion_writes_the_row_in_force_speed_and_feed_together() {
    // The document names aluminium (a row), the stock names steel (no row): the Unknown row is in force.
    let (w, mut h) = doc_with("EM", stated_unknown_tool(), "2D Pocket", "Pocket1");
    h.execute(&w, SetWorkMaterial::new(&w, Some(WorkMaterial::Aluminium6061)).expect("alu document"));
    h.execute(&w, SetStockMaterial::new(&w, Some(WorkMaterial::MildSteel)).expect("steel stock"));
    state_line(&w, "before Apply");
    let s = cutting::suggest(&w, "Pocket1").expect("a suggestion");
    h.execute(&w, ApplyCuttingData::new(&w, "Pocket1").expect("apply"));
    let (t, op) = (read(&w, "EM"), op_of(&w, "Pocket1"));
    eprintln!("suggestion {} rpm / {}; posted {} rpm; op feed {:?}", s.rpm, s.feed, camcraft_app::posting::posted_rpm_in(&w, &op, &t), cutting::feed_of(&op.params));
    assert_eq!(camcraft_app::posting::posted_rpm_in(&w, &op, &t), s.rpm, "the S that posts is the suggestion's");
    assert_eq!(cutting::feed_of(&op.params), Some(s.feed));
    let row = cutting_rows::row_of(&w, &t).expect("the row in force");
    assert_eq!((row.rpm, row.feed), (s.rpm, s.feed), "S and F are written together in the row");
    assert!(ApplyCuttingData::new(&w, "Pocket1").is_err(), "a second Apply: it runs the suggestion");
}

#[test]
fn a_typed_operation_feed_stays_through_material_changes() {
    let tool = Tool { cutting: vec![STEEL_ROW, ALU_ROW], tool_material: Some(ToolMaterial::Carbide), ..catalog_tool("EM-0600-4FL") };
    let (w, mut h) = doc_with("EM", tool, "2D Pocket", "Pocket1");
    let mut p = op_of(&w, "Pocket1").params;
    if let OpParams::Pocket { feed, .. } = &mut p {
        *feed = 333.0;
    }
    h.execute(&w, camcraft_app::commands::EditOperationParams::new(&w, "Pocket1", p).expect("typed feed"));
    for m in [WorkMaterial::MildSteel, WorkMaterial::Aluminium6061, WorkMaterial::MildSteel] {
        h.execute(&w, SetStockMaterial::new(&w, Some(m)).expect("stock material"));
        let feed = cutting::feed_of(&op_of(&w, "Pocket1").params);
        eprintln!("{m:?}: feed {feed:?}");
        assert_eq!(feed, Some(333.0), "{m:?}: the typed feed stays");
    }
}

#[test]
fn a_row_speed_edit_stales_the_operation_and_a_feed_typed_for_another_speed_is_refused() {
    use camcraft_app::operation::OpStatus;
    let tool = Tool { cutting: vec![STEEL_ROW], tool_material: Some(ToolMaterial::Carbide), ..catalog_tool("EM-0400-2FL") };
    let w = new_world();
    let mut h = History::default();
    h.execute(&w, AddTool::new(&w, "EM", tool.clone()).expect("tool"));
    h.execute(&w, SetStock::new(&w, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, Default::default()).expect("stock"));
    let face = OpParams::Face {
        floor_stock: 0.0, holes: Default::default(), blend_turns: false, blend_radius: None, tilt: None, stepover: 3.0,
        clearance_z: Height::fixed(25.0), cut_z: Height::fixed(19.5), top_z: Some(Height::fixed(20.0)), stepdown: Some(0.5),
        feed: 1200.0, plunge_feed: 300.0, climb: true, picks: Default::default(),
    };
    h.execute(&w, CreateOperation::new(&w, "Face1", "EM", SrcRef::Stock, face).expect("face"));
    h.execute(&w, SetStockMaterial::new(&w, Some(WorkMaterial::MildSteel)).expect("steel stock"));
    // The user types a feed chosen against the tool's own 12000 rpm.
    let mut p = op_of(&w, "Face1").params;
    if let OpParams::Face { feed, .. } = &mut p {
        *feed = 2000.0;
    }
    h.execute(&w, camcraft_app::commands::EditOperationParams::new(&w, "Face1", p).expect("typed feed"));
    h.execute(&w, GenerateOperation::new(&w, "Face1").expect("generate"));
    let status = |w: &World| camcraft_app::operation::status_of(w, &model::find_by_name(w, "Face1").expect("op"));
    assert_eq!(status(&w), OpStatus::Ok);
    let t = read(&w, "EM");
    let posted = camcraft_app::posting::posted_rpm_in(&w, &op_of(&w, "Face1"), &t);
    eprintln!("tool own {} rpm, posted {posted} rpm, feed 2000", t.rpm);
    // The steel row speed moves: the digest follows the speed that posts.
    let edited = cutting_rows::with_row_speed(&t, Some(WorkMaterial::MildSteel), 1200.0, None);
    h.execute(&w, camcraft_app::commands::ChangeTool::new(&w, "EM", edited).expect("row edit"));
    assert_eq!(status(&w), OpStatus::Stale, "a posted speed that moved reads out of date");
    // The pair the post would write: feed 2000 at the row's speed over the table's chip load.
    h.execute(&w, GenerateOperation::new(&w, "Face1").expect("regenerate"));
    let said = camcraft_app::chip_pair::problems(&w);
    assert!(said.iter().any(|p| p.starts_with("Face1: feed 2000 at 1200 rpm") && p.contains("mm/tooth")), "{said:?}");
}

/// A generated Face on the 4 mm two-flute cutter with a steel and an aluminium row (v3 probes N1 and N8a).
fn face_world(feed: f64) -> (World, History) {
    let tool = Tool { cutting: vec![STEEL_ROW, ALU_ROW], tool_material: Some(ToolMaterial::Carbide), ..catalog_tool("EM-0400-2FL") };
    let w = new_world();
    let mut h = History::default();
    h.execute(&w, AddTool::new(&w, "EM", tool).expect("tool"));
    h.execute(&w, SetStock::new(&w, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, Default::default()).expect("stock"));
    let face = OpParams::Face {
        floor_stock: 0.0, holes: Default::default(), blend_turns: false, blend_radius: None, tilt: None, stepover: 3.0,
        clearance_z: Height::fixed(25.0), cut_z: Height::fixed(19.5), top_z: Some(Height::fixed(20.0)), stepdown: Some(0.5),
        feed, plunge_feed: 300.0, climb: true, picks: Default::default(),
    };
    h.execute(&w, CreateOperation::new(&w, "Face1", "EM", SrcRef::Stock, face).expect("face"));
    (w, h)
}

fn status_of(w: &World, n: &str) -> camcraft_app::operation::OpStatus {
    camcraft_app::operation::status_of(w, &model::find_by_name(w, n).expect("op"))
}

#[test]
fn a_document_material_change_keeps_a_typed_feed_and_is_stale_and_checked() {
    use camcraft_app::operation::OpStatus;
    let (w, mut h) = face_world(2000.0);
    h.execute(&w, SetWorkMaterial::new(&w, Some(WorkMaterial::Aluminium6061)).expect("alu document"));
    h.execute(&w, GenerateOperation::new(&w, "Face1").expect("generate"));
    state_line(&w, "document aluminium, feed 2000 typed, generated");
    assert_eq!(status_of(&w, "Face1"), OpStatus::Ok);
    h.execute(&w, SetWorkMaterial::new(&w, Some(WorkMaterial::MildSteel)).expect("steel document"));
    let (t, op) = (read(&w, "EM"), op_of(&w, "Face1"));
    eprintln!("document steel: tool.rpm {}, posted {}, status {:?}", t.rpm, camcraft_app::posting::posted_rpm_in(&w, &op, &t), status_of(&w, "Face1"));
    assert_eq!(cutting::feed_of(&op.params), Some(2000.0), "the typed feed stays");
    assert_eq!(status_of(&w, "Face1"), OpStatus::Stale, "the posted speed moved with no tool.rpm difference: the stamp follows it");
    h.execute(&w, GenerateOperation::new(&w, "Face1").expect("regenerate"));
    // No machine is mounted: the post is judged all the same.
    let gate = camcraft_app::posting::verification_gate(&w);
    assert!(gate.iter().any(|p| p.starts_with("Face1: feed 2000 at 1500 rpm") && p.contains("mm/tooth")), "{gate:?}");
}

#[test]
fn a_row_speed_edit_on_the_document_material_is_stale_and_checked() {
    use camcraft_app::operation::OpStatus;
    let (w, mut h) = face_world(1200.0);
    h.execute(&w, SetWorkMaterial::new(&w, Some(WorkMaterial::MildSteel)).expect("steel document"));
    h.execute(&w, GenerateOperation::new(&w, "Face1").expect("generate"));
    assert_eq!(status_of(&w, "Face1"), OpStatus::Ok);
    let t = read(&w, "EM");
    let typo = cutting_rows::with_row_speed(&t, Some(WorkMaterial::MildSteel), 150.0, None);
    h.execute(&w, camcraft_app::commands::ChangeTool::new(&w, "EM", typo).expect("row edit"));
    let (t, op) = (read(&w, "EM"), op_of(&w, "Face1"));
    eprintln!("document steel, row 150: tool.rpm {}, posted {}, status {:?}", t.rpm, camcraft_app::posting::posted_rpm_in(&w, &op, &t), status_of(&w, "Face1"));
    assert_eq!(camcraft_app::posting::posted_rpm_in(&w, &op, &t), 150.0);
    assert_eq!(status_of(&w, "Face1"), OpStatus::Stale);
    h.execute(&w, GenerateOperation::new(&w, "Face1").expect("regenerate"));
    let gate = camcraft_app::posting::verification_gate(&w);
    assert!(gate.iter().any(|p| p.starts_with("Face1: plunge feed 300 at 150 rpm")), "{gate:?}");
}

#[test]
fn a_drill_follows_the_materials_feed_and_a_typed_drill_feed_is_judged_per_revolution() {
    let (w, mut h) = doc_with("DR", Tool { cutting: vec![STEEL_ROW, CuttingRow::plain(Some(WorkMaterial::Aluminium6061), 5000.0, 700.0)], ..drill() }, "Drill", "Drill1");
    h.execute(&w, SetStockMaterial::new(&w, Some(WorkMaterial::Aluminium6061)).expect("alu stock"));
    let feeds = |w: &World| match op_of(w, "Drill1").params {
        OpParams::Drill { feed, plunge_feed, .. } => (feed, plunge_feed),
        other => panic!("not a drill: {other:?}"),
    };
    state_line(&w, "stock aluminium");
    // The drill carries the aluminium row's feed (as `seed_for_tool` gives a new drill).
    let mut p = op_of(&w, "Drill1").params;
    if let OpParams::Drill { feed, plunge_feed, .. } = &mut p {
        (*feed, *plunge_feed) = (700.0, 700.0);
    }
    h.execute(&w, camcraft_app::commands::EditOperationParams::new(&w, "Drill1", p).expect("seeded feed"));
    eprintln!("drill feeds on aluminium {:?}", feeds(&w));
    h.execute(&w, SetStockMaterial::new(&w, Some(WorkMaterial::MildSteel)).expect("steel stock"));
    eprintln!("drill feeds on steel {:?}", feeds(&w));
    assert_eq!(feeds(&w), (120.0, 120.0), "the untyped drill feed and plunge follow the row");
    // A typed feed stays, and is judged at the posted speed (v3 probe N3b: 0.47 mm/rev).
    let mut p = op_of(&w, "Drill1").params;
    if let OpParams::Drill { feed, plunge_feed, .. } = &mut p {
        (*feed, *plunge_feed) = (650.0, 650.0);
    }
    h.execute(&w, camcraft_app::commands::EditOperationParams::new(&w, "Drill1", p).expect("typed"));
    h.execute(&w, SetStockMaterial::new(&w, Some(WorkMaterial::Aluminium6061)).expect("alu again"));
    h.execute(&w, SetStockMaterial::new(&w, Some(WorkMaterial::MildSteel)).expect("steel again"));
    assert_eq!(feeds(&w), (650.0, 650.0), "the typed drill feed stays");
    let (t, op) = (read(&w, "DR"), op_of(&w, "Drill1"));
    let said = camcraft_app::chip_pair::problem(&w, "Drill1", &op, &t, camcraft_app::posting::posted_rpm_in(&w, &op, &t));
    assert!(said.as_deref().is_some_and(|m| m.starts_with("Drill1: plunge feed 650 at 1500 rpm") && m.contains("mm/rev")), "{said:?}");
}

#[test]
fn a_speed_written_with_an_unknown_row_stored_changes_that_row_alone() {
    let own = catalog_tool("EM-0600-4FL");
    let unknown = CuttingRow { stepdown: Some(2.0), ..CuttingRow::plain(None, 9500.0, 1800.0) };
    let t = Tool { rpm: 1500.0, feed: 120.0, cutting: vec![unknown, STEEL_ROW], ..own };
    let edited = cutting_rows::with_row_speed(&t, Some(WorkMaterial::Brass), 8000.0, None);
    let row = edited.cutting.iter().find(|r| r.is_unknown()).expect("the stored Unknown row");
    eprintln!("tool {}/{}; Unknown row after: {}/{}", edited.rpm, edited.feed, row.rpm, row.feed);
    assert_eq!((row.rpm, row.feed), (8000.0, 1800.0), "its own feed stays");
    assert_eq!((edited.rpm, edited.feed), (1500.0, 120.0), "the tool's numbers stay the document's seed");
}

#[test]
fn a_typed_drill_plunge_feed_stays_and_the_refusal_names_the_tools_own_speed() {
    let (w, mut h) = doc_with("DR", Tool { cutting: vec![STEEL_ROW], ..drill() }, "Drill", "Drill1");
    let mut p = op_of(&w, "Drill1").params;
    if let OpParams::Drill { feed, plunge_feed, .. } = &mut p {
        (*feed, *plunge_feed) = (630.0, 100.0); // the Unknown row's feed, and a typed plunge
    }
    h.execute(&w, camcraft_app::commands::EditOperationParams::new(&w, "Drill1", p).expect("op"));
    h.execute(&w, SetStockMaterial::new(&w, Some(WorkMaterial::MildSteel)).expect("steel stock"));
    let pair = match op_of(&w, "Drill1").params {
        OpParams::Drill { feed, plunge_feed, .. } => (feed, plunge_feed),
        other => panic!("not a drill: {other:?}"),
    };
    eprintln!("drill (feed, plunge) after steel: {pair:?}");
    assert_eq!(pair, (120.0, 100.0), "the seeded feed follows the row; the typed plunge stays");
    // A rowless tool's pair names the tool's own speed, not a row.
    let rowless = Tool { tool_material: Some(ToolMaterial::Carbide), ..catalog_tool("EM-0600-4FL") };
    let (w, mut h) = doc_with("EM", rowless, "2D Pocket", "Pocket1");
    h.execute(&w, SetWorkMaterial::new(&w, Some(WorkMaterial::MildSteel)).expect("steel document"));
    let mut p = op_of(&w, "Pocket1").params;
    if let OpParams::Pocket { feed, .. } = &mut p {
        *feed = 6000.0;
    }
    h.execute(&w, camcraft_app::commands::EditOperationParams::new(&w, "Pocket1", p).expect("typed"));
    let said = camcraft_app::chip_pair::problems(&w);
    assert!(said.iter().any(|m| m.contains("the speed comes from the tool's own speed of tool EM")), "{said:?}");
}

/// The shipped milling tools at their own numbers against the table, for the decision file: prints a line for each tool over it.
#[test]
fn list_the_shipped_milling_tools_that_exceed_the_chip_table() {
    for material in [WorkMaterial::Aluminium6061, WorkMaterial::MildSteel, WorkMaterial::Stainless304] {
        let (mut over, mut judged) = (Vec::new(), 0);
        for (name, tool) in catalog() {
            if !camcraft_app::cutting::tabulated(tool.kind) || tool.tool_material.is_none() || tool.flutes.is_none() {
                continue;
            }
            let w = new_world();
            let mut h = History::default();
            h.execute(&w, SetWorkMaterial::new(&w, Some(material)).expect("material"));
            let Ok(add) = AddTool::new(&w, name, tool.clone()) else { continue };
            h.execute(&w, add);
            h.execute(&w, SetStock::new(&w, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, Default::default()).expect("stock"));
            for kind in ["Face", "2D Pocket", "2D Contour"] {
                let mut params = seed_params(KindInfo::ALL.iter().position(|k| k.label == kind).expect("kind"));
                camcraft_app::operation::seed_for_tool(&w, &mut params, &tool);
                let Ok(cmd) = CreateOperation::new(&w, "Op1", name, SrcRef::Stock, params) else { continue };
                h.execute(&w, cmd);
                let (op, t) = (op_of(&w, "Op1"), read(&w, name));
                let rpm = camcraft_app::posting::posted_rpm_in(&w, &op, &t);
                judged += 1;
                if let Some(m) = camcraft_app::chip_pair::problem(&w, "Op1", &op, &t, rpm) {
                    over.push(format!("{name} {kind}: {m}"));
                }
                h.undo(&w);
            }
        }
        eprintln!("CHIPLIST {material:?}: {} of {judged} (tool, op) pairs over the table", over.len());
        for l in &over {
            eprintln!("CHIPLIST   {l}");
        }
    }
}

#[test]
fn a_pair_up_to_twice_the_table_warns_and_posts_and_a_pair_over_twice_it_is_refused() {
    use camcraft_app::chip_pair;
    // The shipped EM-0400-2FL at the seed feed 1200 and its own 12000 rpm in aluminium: x1.5.
    let w = new_world();
    let mut h = History::default();
    h.execute(&w, AddTool::new(&w, "EM", catalog_tool("EM-0400-2FL")).expect("tool"));
    h.execute(&w, SetStock::new(&w, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, Default::default()).expect("stock"));
    let face = OpParams::Face {
        floor_stock: 0.0, holes: Default::default(), blend_turns: false, blend_radius: None, tilt: None, stepover: 3.0,
        clearance_z: Height::fixed(25.0), cut_z: Height::fixed(19.5), top_z: Some(Height::fixed(20.0)), stepdown: Some(0.5),
        feed: 1200.0, plunge_feed: 300.0, climb: true, picks: Default::default(),
    };
    h.execute(&w, CreateOperation::new(&w, "Face1", "EM", SrcRef::Stock, face).expect("face"));
    h.execute(&w, SetWorkMaterial::new(&w, Some(WorkMaterial::Aluminium6061)).expect("alu document"));
    h.execute(&w, GenerateOperation::new(&w, "Face1").expect("generate"));
    let warned = chip_pair::warnings(&w);
    eprintln!("x1.5 pair: warnings {warned:?}, problems {:?}", chip_pair::problems(&w));
    assert!(warned.len() == 1 && warned[0].message.contains("(x1.50)") && warned[0].kind == chip_pair::KIND, "{warned:?}");
    assert!(chip_pair::problems(&w).is_empty(), "x1.5 does not refuse");
    let nc = std::env::temp_dir().join(format!("cc8143-{}-warn.nc", std::process::id()));
    let posted = camcraft_app::posting::post_setup(&w, &nc).expect("a pair at x1.5 posts");
    let _ = std::fs::remove_file(&nc);
    // The post result carries the warning, with its kind.
    eprintln!("posted warnings {:?}", posted.warnings);
    assert!(posted.warnings.iter().any(|m| m.contains("(x1.50)")), "{:?}", posted.warnings);
    assert!(posted.warning_kinds.contains(&camcraft_app::posting::PostWarningKind::ChipLoad), "{:?}", posted.warning_kinds);
    // The same cutter in stainless steel: x2.5, refused.
    h.execute(&w, SetWorkMaterial::new(&w, Some(WorkMaterial::Stainless304)).expect("stainless document"));
    h.execute(&w, GenerateOperation::new(&w, "Face1").expect("regenerate"));
    let said = chip_pair::problems(&w);
    eprintln!("x2.5 pair: problems {said:?}");
    assert!(said.len() == 1 && said[0].contains("(x2.50)"), "{said:?}");
    assert!(chip_pair::warnings(&w).is_empty());
    assert!(camcraft_app::posting::post_setup(&w, &nc).is_err(), "a pair over twice the table is refused");
}

#[test]
fn each_per_operation_file_carries_only_its_own_chip_warning() {
    let w = new_world();
    let mut h = History::default();
    h.execute(&w, SetWorkMaterial::new(&w, Some(WorkMaterial::Aluminium6061)).expect("alu document"));
    h.execute(&w, SetStock::new(&w, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, Default::default()).expect("stock"));
    let face = |feed: f64| OpParams::Face {
        floor_stock: 0.0, holes: Default::default(), blend_turns: false, blend_radius: None, tilt: None, stepover: 3.0,
        clearance_z: Height::fixed(25.0), cut_z: Height::fixed(19.5), top_z: Some(Height::fixed(20.0)), stepdown: Some(0.5),
        feed, plunge_feed: 300.0, climb: true, picks: Default::default(),
    };
    // Face1: the shipped EM-0400-2FL at 1200 (x1.50). Face2: a 4-flute 6 mm cutter at 300 (inside).
    for (op, tool, feed) in [("Face1", "EM-0400-2FL", 1200.0), ("Face2", "EM-0600-4FL", 300.0)] {
        h.execute(&w, AddTool::new(&w, tool, catalog_tool(tool)).expect("tool"));
        h.execute(&w, CreateOperation::new(&w, op, tool, SrcRef::Stock, face(feed)).expect("op"));
        h.execute(&w, GenerateOperation::new(&w, op).expect("generate"));
    }
    let dir = std::env::temp_dir().join(format!("cc8143-perop-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    let files = camcraft_app::posting::post_per_op(&w, &dir, "job").expect("a per-operation post");
    let _ = std::fs::remove_dir_all(&dir);
    for f in &files {
        eprintln!("file {}: warnings {:?}", f.op, f.posted.warnings);
    }
    let of = |op: &str| files.iter().find(|f| f.op == op).map(|f| f.posted.warnings.clone()).expect("a file");
    assert!(of("Face1").iter().any(|m| m.starts_with("Face1:") && m.contains("(x1.50)")), "{:?}", of("Face1"));
    assert!(of("Face2").iter().all(|m| !m.contains("mm/tooth")), "Face2's file carries none of Face1's: {:?}", of("Face2"));
}
