//! #899: the tool library import modes. Add keeps the duplicate law (see
//! tool_library.rs); Update puts the file's definition into a same-named
//! tool in place (same entity, same controller number, operations go
//! Stale, undo restores exactly); Replace is Update plus removing the
//! document tools the file lacks, refused by name when an operation uses
//! one. Every mode is one undo unit.
//! Provenance: our own tests over our own command model.
//!
//! Gate map (M4.4): covers app::commands (tool_import), app::script (importTools).

use camcraft_app::commands::{
    AddTool, CreateOperation, GenerateOperation, History, ImportMode, ImportTools, NumberAssignment, SetStock,
    SetToolNumber,
};
use camcraft_app::model;
use camcraft_app::operation::{Height, OpParams, OpStatus, SrcRef};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tool_library::{LibraryTool, export_tool_library, parse_tool_library};
use camcraft_app::tools::{Tool, catalog};
use camcraft_app::world::new_world;
use flecs_ecs::prelude::World;

fn cat(name: &str) -> Tool {
    catalog().into_iter().find(|(n, _)| *n == name).map(|(_, t)| t).expect("catalog tool")
}

fn lib(items: &[(&str, Tool)]) -> Vec<LibraryTool> {
    items.iter().map(|(n, t)| LibraryTool::bare(*n, t.clone())).collect()
}

fn tool_named(w: &World, n: &str) -> Option<Tool> {
    model::find_by_name(w, n).and_then(|e| model::tool_of(w, &e))
}

fn number_of(w: &World, n: &str) -> Option<u32> {
    model::find_by_name(w, n).and_then(|e| model::tool_number_of(w, &e))
}

fn do_import(w: &World, h: &mut History, items: &[(&str, Tool)], mode: ImportMode) -> Result<String, String> {
    let cmd = ImportTools::with_mode(w, lib(items), mode).map_err(|e| e.to_string())?;
    let s = cmd.report().summary();
    h.execute(w, cmd);
    Ok(s)
}

fn fatter(t: &Tool) -> Tool {
    Tool { diameter: t.diameter + 1.0, ..t.clone() }
}

/// Stock, tools `T1` (end mill, number 7) and `T2`, one generated Face op on `T1`.
fn world_with_op() -> (World, History) {
    let w = new_world();
    let mut h = History::default();
    let stock = StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 };
    h.execute(&w, SetStock::new(&w, stock, Location::default()).expect("stock"));
    h.execute(&w, AddTool::new(&w, "T1", cat("EM-0400-2FL")).expect("T1"));
    h.execute(&w, AddTool::new(&w, "T2", cat("EM-0600-4FL")).expect("T2"));
    h.execute(&w, SetToolNumber::new(&w, "T1", Some(7)).expect("number"));
    let params = OpParams::Face {
        floor_stock: 0.0,
        holes: Default::default(),
        tilt: None,
        blend_turns: false, blend_radius: None,
        stepover: 3.0,
        clearance_z: Height::fixed(25.0),
        cut_z: Height::fixed(19.5),
        top_z: None,
        stepdown: None,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        picks: Default::default(),
    };
    h.execute(&w, CreateOperation::new(&w, "Face1", "T1", SrcRef::Stock, params).expect("op"));
    h.execute(&w, GenerateOperation::new(&w, "Face1").expect("generate"));
    (w, h)
}

fn status(w: &World, n: &str) -> OpStatus {
    let e = model::find_by_name(w, n).expect("entity");
    camcraft_app::operation::status_of(w, &e)
}

#[test]
fn update_changes_in_place_keeps_identity_and_number_and_stales_ops() {
    let (w, mut h) = world_with_op();
    let before = model::find_by_name(&w, "T1").expect("T1");
    let old = tool_named(&w, "T1").expect("tool");
    assert_eq!(status(&w, "Face1"), OpStatus::Ok);
    let next = fatter(&old);
    let s = do_import(&w, &mut h, &[("T1", next.clone())], ImportMode::Update).expect("update");
    assert!(s.contains("1 updated (T1)") && !s.contains("imported"), "{s}");
    assert_eq!(model::find_by_name(&w, "T1"), Some(before), "same entity, not a rename");
    assert_eq!(tool_named(&w, "T1"), Some(next));
    assert_eq!(number_of(&w, "T1"), Some(7), "the controller number stays");
    assert_eq!(status(&w, "Face1"), OpStatus::Stale, "the op reads the new numbers");
    assert!(model::find_by_name(&w, "T1 (2)").is_none(), "Update never renames");
    h.undo(&w);
    assert_eq!(tool_named(&w, "T1"), Some(old), "undo restores the definition exactly");
    assert_eq!(number_of(&w, "T1"), Some(7));
    assert_eq!(status(&w, "Face1"), OpStatus::Ok, "and the op is fresh again");
    h.redo(&w);
    assert_eq!(number_of(&w, "T1"), Some(7));
    assert_ne!(status(&w, "Face1"), OpStatus::Ok);
}

#[test]
fn update_adds_unmatched_and_skips_identical_in_one_undo() {
    let (w, mut h) = world_with_op();
    let same = tool_named(&w, "T2").expect("T2");
    let items = [("T2", same), ("New", cat("EM-0800-4FL")), ("T1", fatter(&cat("EM-0400-2FL")))];
    let s = do_import(&w, &mut h, &items, ImportMode::Update).expect("update");
    assert!(s.contains("imported 1 tool") && s.contains("1 updated (T1)") && s.contains("already in the document (T2)"), "{s}");
    assert!(tool_named(&w, "New").is_some());
    assert_eq!(number_of(&w, "New"), Some(1));
    h.undo(&w);
    assert!(tool_named(&w, "New").is_none(), "one undo removes the add");
    assert_eq!(tool_named(&w, "T1"), Some(cat("EM-0400-2FL")), "and reverts the update");
}

#[test]
fn update_of_an_identical_library_has_nothing_to_do() {
    let (w, _h) = world_with_op();
    let same = tool_named(&w, "T1").expect("T1");
    let err = ImportTools::with_mode(&w, lib(&[("T1", same)]), ImportMode::Update).err().expect("nothing").to_string();
    assert!(err.contains("nothing to import"), "{err}");
}

#[test]
fn update_refuses_a_name_that_is_not_a_tool() {
    let (w, _h) = world_with_op();
    let err = ImportTools::with_mode(&w, lib(&[("Face1", cat("EM-0400-2FL"))]), ImportMode::Update)
        .err()
        .expect("refused")
        .to_string();
    assert!(err.contains("Face1") && err.contains("not a tool"), "{err}");
}

#[test]
fn update_refuses_a_retype_that_strands_an_operation() {
    let (w, _h) = world_with_op();
    let drill = catalog().into_iter().map(|(_, t)| t).find(|t| t.kind != cat("EM-0400-2FL").kind).expect("other kind");
    let e = ImportTools::with_mode(&w, lib(&[("T1", drill)]), ImportMode::Update).err().expect("stranded").to_string();
    assert!(e.contains("T1") && e.contains("Face1"), "{e}");
}

#[test]
fn replace_removes_unmatched_unused_tools_and_undo_restores_them_exactly() {
    let (w, mut h) = world_with_op();
    let t2 = tool_named(&w, "T2").expect("T2");
    h.execute(&w, SetToolNumber::new(&w, "T2", Some(9)).expect("number"));
    let items = [("T1", fatter(&cat("EM-0400-2FL"))), ("Fresh", cat("EM-0800-4FL"))];
    let s = do_import(&w, &mut h, &items, ImportMode::Replace).expect("replace");
    assert!(s.contains("1 replaced (T1)") && s.contains("1 removed (T2)") && s.contains("imported 1 tool"), "{s}");
    assert!(tool_named(&w, "T2").is_none(), "the library lacked T2");
    assert!(tool_named(&w, "Fresh").is_some());
    assert_eq!(number_of(&w, "T1"), Some(7));
    h.undo(&w);
    assert_eq!(tool_named(&w, "T2"), Some(t2), "T2 is back, exactly");
    assert_eq!(number_of(&w, "T2"), Some(9), "with its number");
    assert!(tool_named(&w, "Fresh").is_none());
    assert_eq!(tool_named(&w, "T1"), Some(cat("EM-0400-2FL")));
    h.redo(&w);
    assert!(tool_named(&w, "T2").is_none());
}

#[test]
fn replace_refuses_to_remove_a_tool_an_operation_uses() {
    let (w, h) = world_with_op();
    let before = tool_named(&w, "T2");
    // The library lacks T1, which Face1 cuts with.
    let err = ImportTools::with_mode(&w, lib(&[("T2", fatter(&cat("EM-0600-4FL")))]), ImportMode::Replace)
        .err()
        .expect("refused")
        .to_string();
    assert!(err.contains("T1") && err.contains("Face1") && err.contains("nothing imported"), "{err}");
    assert_eq!(tool_named(&w, "T2"), before, "nothing applied");
    assert!(tool_named(&w, "T1").is_some());
    drop(h);
}

#[test]
fn add_stays_the_default_and_renames_a_different_duplicate() {
    assert_eq!(ImportMode::default(), ImportMode::Add);
    let (w, mut h) = world_with_op();
    let next = fatter(&cat("EM-0400-2FL"));
    let s = do_import(&w, &mut h, &[("T1", next.clone())], ImportMode::Add).expect("add");
    assert!(s.contains("T1 -> T1 (2)"), "{s}");
    assert_eq!(tool_named(&w, "T1"), Some(cat("EM-0400-2FL")), "the original is untouched");
    assert_eq!(tool_named(&w, "T1 (2)"), Some(next));
    assert_eq!(status(&w, "Face1"), OpStatus::Ok);
}

#[test]
fn modes_parse_by_name() {
    assert_eq!(ImportMode::parse("Update"), Ok(ImportMode::Update));
    assert_eq!(ImportMode::parse(" replace "), Ok(ImportMode::Replace));
    assert_eq!(ImportMode::parse("add"), Ok(ImportMode::Add));
    assert!(ImportMode::parse("merge").expect_err("unknown").contains("merge"));
}

#[test]
fn camtools_roundtrip_keeps_free_numbers_and_renumbers_collisions_with_report() {
    let src = new_world();
    let mut src_h = History::default();
    src_h.execute(&src, AddTool::new(&src, "Alpha", cat("EM-0400-2FL")).unwrap());
    src_h.execute(&src, AddTool::new(&src, "Beta", cat("EM-0600-4FL")).unwrap());
    src_h.execute(&src, SetToolNumber::new(&src, "Beta", Some(7)).unwrap());
    let json = export_tool_library(&src).expect("export");
    let parsed = parse_tool_library(&json).expect("parse");
    assert_eq!(parsed[0].number, Some(1));
    assert_eq!(parsed[1].number, Some(7));

    let dst = new_world();
    let mut dst_h = History::default();
    dst_h.execute(&dst, AddTool::new(&dst, "DocTool", cat("EM-0800-4FL")).unwrap());

    let cmd = ImportTools::with_number_options(&dst, parsed, ImportMode::Add, true, true, true).expect("import");
    let report = cmd.report().clone();
    let summary = report.summary();
    dst_h.execute(&dst, cmd);

    let alpha_num = number_of(&dst, "Alpha").expect("alpha number");
    assert_ne!(alpha_num, 1, "T1 was taken by DocTool");
    assert_eq!(number_of(&dst, "Beta"), Some(7), "free T7 from file is kept");
    assert_eq!(
        report.numbers,
        vec![
            NumberAssignment { name: "Alpha".into(), old_number: Some(1), new_number: alpha_num, changed: true },
            NumberAssignment { name: "Beta".into(), old_number: Some(7), new_number: 7, changed: false },
        ]
    );
    assert!(summary.contains(&format!("Alpha: T1 -> T{alpha_num} (changed)")), "{summary}");
    assert!(summary.contains("Beta: T7 -> T7"), "{summary}");
}

#[test]
fn import_can_opt_out_of_keeping_file_numbers() {
    let mut entry = LibraryTool::bare("Beta", cat("EM-0600-4FL"));
    entry.number = Some(7);

    let dst = new_world();
    let mut dst_h = History::default();
    let cmd = ImportTools::with_number_options(&dst, vec![entry], ImportMode::Add, true, false, true).expect("import");
    let report = cmd.report().clone();
    let summary = report.summary();
    dst_h.execute(&dst, cmd);

    let beta_num = number_of(&dst, "Beta").expect("beta number");
    assert_eq!(beta_num, 1, "fresh document allocates T1 when file numbers are not kept");
    assert_eq!(
        report.numbers,
        vec![NumberAssignment { name: "Beta".into(), old_number: Some(7), new_number: 1, changed: true }]
    );
    assert!(summary.contains("Beta: T7 -> T1 (changed)"), "{summary}");
}

fn numbered(name: &str, tool: &str, number: u32) -> LibraryTool {
    let mut entry = LibraryTool::bare(name, cat(tool));
    entry.number = Some(number);
    entry.renumber_on_clash = true;
    entry
}

/// #7045 (review 6418614683): one collision moves only the colliding tool.
/// The new number of `Alpha` avoids T2 and T3, which later tools of the
/// same file keep, so the result does not depend on the order in the file.
#[test]
fn camtools_collision_does_not_take_a_later_tools_free_file_number() {
    let dst = new_world();
    let mut dst_h = History::default();
    dst_h.execute(&dst, AddTool::new(&dst, "DocTool", cat("EM-0800-4FL")).unwrap());
    let library = vec![
        numbered("Alpha", "EM-0400-2FL", 1),
        numbered("Beta", "EM-0600-4FL", 2),
        numbered("Gamma", "EM-0400-2FL", 3),
    ];
    let cmd = ImportTools::with_number_options(&dst, library, ImportMode::Add, true, true, false).expect("import");
    let report = cmd.report().clone();
    dst_h.execute(&dst, cmd);

    assert_eq!(number_of(&dst, "DocTool"), Some(1));
    assert_eq!(number_of(&dst, "Beta"), Some(2), "T2 is free in the document: kept");
    assert_eq!(number_of(&dst, "Gamma"), Some(3), "T3 is free in the document: kept");
    assert_eq!(number_of(&dst, "Alpha"), Some(4), "only the colliding tool moves");
    assert_eq!(
        report.numbers,
        vec![
            NumberAssignment { name: "Alpha".into(), old_number: Some(1), new_number: 4, changed: true },
            NumberAssignment { name: "Beta".into(), old_number: Some(2), new_number: 2, changed: false },
            NumberAssignment { name: "Gamma".into(), old_number: Some(3), new_number: 3, changed: false },
        ]
    );
}

/// #7045 (review 6418614683): a tool that the document has already is
/// skipped, and the report still names its file number and the number it
/// keeps, so the operator loads the carousel by the document's number.
#[test]
fn skipped_tool_reports_its_file_and_document_numbers() {
    let dst = new_world();
    let mut dst_h = History::default();
    dst_h.execute(&dst, AddTool::new(&dst, "Alpha", cat("EM-0400-2FL")).unwrap());
    assert_eq!(number_of(&dst, "Alpha"), Some(1));
    let library = vec![numbered("Alpha", "EM-0400-2FL", 5), numbered("Beta", "EM-0600-4FL", 6)];
    let cmd = ImportTools::with_number_options(&dst, library, ImportMode::Add, true, true, false).expect("import");
    let report = cmd.report().clone();
    let summary = report.summary();
    dst_h.execute(&dst, cmd);

    assert_eq!(report.skipped, vec!["Alpha".to_string()]);
    assert_eq!(number_of(&dst, "Alpha"), Some(1), "the document's number stays");
    assert_eq!(
        report.numbers,
        vec![
            NumberAssignment { name: "Alpha".into(), old_number: Some(5), new_number: 1, changed: true },
            NumberAssignment { name: "Beta".into(), old_number: Some(6), new_number: 6, changed: false },
        ]
    );
    assert!(summary.contains("Alpha: T5 -> T1 (changed)"), "{summary}");
}
