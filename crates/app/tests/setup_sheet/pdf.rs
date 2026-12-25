//! #5911: the setup sheet as a PDF. Pinned: the PDF holds the sheet text
//! of each setup; the numbered steps are an option, come from the project
//! data (tool, work offset, operations), and a setup with no such data gets
//! none and no invented step; the run steps keep the program order when a
//! tool comes back, and leave out a suppressed operation, as the operation
//! table, the tool list and the times do (#8818); the MCP tool
//! writes the same bytes and refuses an unwriteable path by name. The
//! writer's own file-structure test is with the writer
//! (`crates/post/tests/post_engine/text_pdf.rs`).
//! Provenance: our own tests over our own sheet. The world helpers are
//! those of the suite root, `tests/setup_sheet.rs`.

use flecs_ecs::prelude::World;
use serde_json::{json, Value};

use camcraft_app::commands::{
    ActivateSetup, CreateOperation, EditOperationParams, GenerateOperation, History, SetWcsOrigin,
};
use camcraft_app::mcp::Server;
use camcraft_app::operation::SrcRef;
use camcraft_app::program_time;
use camcraft_app::setup_sheet::{self, pdf::render_pdf};
use camcraft_app::tool_list;
use camcraft_app::world::new_world;

use super::{add_tool, at, create_face, face_params, run, two_setup_world};

fn text(bytes: &[u8]) -> String {
    bytes.iter().map(|b| char::from(*b)).collect()
}

/// The marks of a whole PDF file: the header, the end, and a
/// cross-reference table where `startxref` says.
fn assert_pdf(bytes: &[u8]) {
    let s = text(bytes);
    assert!(s.starts_with("%PDF-1.4\n") && s.ends_with("%%EOF\n"), "{s}");
    let at = s.rfind("startxref\n").expect("startxref");
    let xref: usize = s[at + 10..].lines().next().expect("offset line").parse().expect("offset");
    assert!(s[xref..].starts_with("xref\n"), "startxref does not point at the table");
}

fn world_with_ops() -> (World, History) {
    let (world, mut history) = two_setup_world();
    run(&world, &mut history, SetWcsOrigin::new(&world, at(10.0, 0.0, 5.0)), "place offset");
    run(&world, &mut history, ActivateSetup::new(&world, Some("Setup1")), "Setup1 active");
    create_face(&world, &mut history, "F1", 19.5);
    (world, history)
}

/// A generated face operation with the tool `tool`, in the active setup.
fn face_with(world: &World, history: &mut History, name: &str, tool: &str) {
    run(world, history, CreateOperation::new(world, name, tool, SrcRef::Stock, face_params()), "create");
    run(world, history, GenerateOperation::new(world, name), "generate");
}

/// The numbered step lines of the first setup's section that start with
/// `word`, without their numbers.
fn steps_of_setup1(pdf: &str, word: &str) -> Vec<String> {
    let from = pdf.find("SETUP SHEET - Setup1").expect("Setup1 section");
    let to = pdf.find("SETUP SHEET - Setup2").expect("Setup2 section");
    pdf[from..to]
        .lines()
        .filter_map(|l| l.trim_start_matches('(').trim_start().split_once(". "))
        .filter(|(n, rest)| n.parse::<usize>().is_ok() && rest.starts_with(word))
        .map(|(_, rest)| rest.to_string())
        .collect()
}

#[test]
fn the_pdf_holds_the_sheet_and_the_steps_only_when_asked() {
    let (world, _history) = world_with_ops();
    let plain = render_pdf(&world, false);
    assert_pdf(&plain);
    let s = text(&plain);
    assert!(s.contains("SETUP SHEET - Setup1") && s.contains("SETUP SHEET - Setup2"), "{s}");
    assert!(!s.contains("STEPS FOR A NEW OPERATOR"), "the steps are off by default");
    let detailed = render_pdf(&world, true);
    assert_pdf(&detailed);
    let d = text(&detailed);
    assert!(d.contains("STEPS FOR A NEW OPERATOR"), "{d}");
    // From the data: the tool, its diameter, the operation and the offset.
    assert!(d.contains("1. Load tool EM-0400-2FL:"), "{d}");
    assert!(d.contains("diameter 4.000 mm"), "{d}");
    assert!(d.contains("Run F1 with tool EM-0400-2FL. Estimated time"), "{d}");
}

#[test]
fn a_setup_without_the_data_gets_no_step() {
    // Setup2 has a tool in the document but no operation: no tool row, no
    // operation step. Its work offset is placed, so that step stays.
    let (world, _history) = world_with_ops();
    let d = text(&render_pdf(&world, true));
    let setup2 = &d[d.find("SETUP SHEET - Setup2").expect("Setup2 section")..];
    assert!(!setup2.contains("Load tool") && !setup2.contains("Run "), "{setup2}");
    // A document with no setup, tool or operation: the sheet, and no steps.
    let empty = text(&render_pdf(&new_world(), true));
    assert!(empty.contains("SETUP SHEET"), "{empty}");
    assert!(!empty.contains("STEPS FOR A NEW OPERATOR"), "{empty}");
}

#[test]
fn the_run_steps_keep_the_program_order_when_a_tool_comes_back() {
    // Program order: A and B with the 4 mm tool, C with the 6 mm tool, D
    // with the 4 mm tool again. A and B are adjacent and share a step. D
    // stays after C: a step never moves an operation.
    let (world, mut history) = two_setup_world();
    run(&world, &mut history, ActivateSetup::new(&world, Some("Setup1")), "Setup1 active");
    add_tool(&world, &mut history, "EM-0600-4FL");
    face_with(&world, &mut history, "A_Face", "EM-0400-2FL");
    face_with(&world, &mut history, "B_Face", "EM-0400-2FL");
    face_with(&world, &mut history, "C_Face", "EM-0600-4FL");
    face_with(&world, &mut history, "D_Face", "EM-0400-2FL");
    let d = text(&render_pdf(&world, true));
    let runs: Vec<String> = steps_of_setup1(&d, "Run ")
        .iter()
        .map(|r| r.split(". Estimated").next().unwrap_or("").to_string())
        .collect();
    assert_eq!(
        runs,
        [
            "Run A_Face, B_Face with tool EM-0400-2FL",
            "Run C_Face with tool EM-0600-4FL",
            "Run D_Face with tool EM-0400-2FL",
        ],
        "{d}"
    );
    // Each tool is loaded one time, in the order of its first use.
    let loads = steps_of_setup1(&d, "Load tool ");
    assert_eq!(loads.len(), 2, "{d}");
    assert!(loads[0].starts_with("Load tool EM-0400-2FL:") && loads[1].starts_with("Load tool EM-0600-4FL:"), "{d}");
}

#[test]
fn a_suppressed_operation_gets_no_step() {
    // Kept with the 4 mm tool, Gone with the 6 mm tool. Suppressed, Gone is
    // not in the program that posts: no run step, and its tool is not
    // loaded for it. The steps come back when it is active again.
    let (world, mut history) = two_setup_world();
    run(&world, &mut history, ActivateSetup::new(&world, Some("Setup1")), "Setup1 active");
    add_tool(&world, &mut history, "EM-0600-4FL");
    face_with(&world, &mut history, "Kept", "EM-0400-2FL");
    face_with(&world, &mut history, "Gone", "EM-0600-4FL");
    let before = text(&render_pdf(&world, true));
    assert_eq!(steps_of_setup1(&before, "Run ").len(), 2, "{before}");
    run(&world, &mut history, EditOperationParams::with_suppressed(&world, "Gone", true), "suppress");
    let d = text(&render_pdf(&world, true));
    let runs = steps_of_setup1(&d, "Run ");
    assert_eq!(runs.len(), 1, "{d}");
    assert!(runs[0].starts_with("Run Kept with tool EM-0400-2FL."), "{d}");
    let loads = steps_of_setup1(&d, "Load tool ");
    assert_eq!(loads.len(), 1, "{d}");
    assert!(loads[0].starts_with("Load tool EM-0400-2FL:"), "{d}");
    run(&world, &mut history, EditOperationParams::with_suppressed(&world, "Gone", false), "unsuppress");
    assert_eq!(steps_of_setup1(&text(&render_pdf(&world, true)), "Run ").len(), 2);
}

/// The lines of the section that starts with `head`, up to the blank line
/// after it.
fn section<'a>(sheet: &'a str, head: &str) -> Vec<&'a str> {
    let lines: Vec<&str> = sheet.lines().skip_while(|l| !l.starts_with(head)).take_while(|l| !l.is_empty()).collect();
    assert!(!lines.is_empty(), "no section {head}:\n{sheet}");
    lines
}

/// Setup1's part of the PDF as plain lines: each shown string without its
/// PDF operator and escapes.
fn setup1_of_pdf(world: &World) -> String {
    let pdf = text(&render_pdf(world, true));
    let from = pdf.find("(SETUP SHEET - Setup1").expect("Setup1 section");
    let to = pdf.find("(SETUP SHEET - Setup2").expect("Setup2 section");
    let shown = pdf[from..to].lines().filter_map(|l| l.strip_prefix('(')?.strip_suffix(") '"));
    shown.map(|l| l.replace("\\(", "(").replace("\\)", ")") + "\n").collect()
}

#[test]
fn a_suppressed_operation_leaves_the_table_the_tool_list_and_the_times() {
    // #8818: the steps left the suppressed operation out, the table and
    // the tool list did not. Each section is judged on its own, on the
    // text sheet and on the PDF.
    let (world, mut history) = two_setup_world();
    run(&world, &mut history, ActivateSetup::new(&world, Some("Setup1")), "Setup1 active");
    add_tool(&world, &mut history, "EM-0600-4FL");
    face_with(&world, &mut history, "Kept", "EM-0400-2FL");
    face_with(&world, &mut history, "Gone", "EM-0600-4FL");
    let sheet = |w: &World| setup_sheet::render(w, Some("Setup1")).expect("sheet");
    let before = sheet(&world);
    for head in ["OPERATIONS", "TOOL LIST", "CUTTING TIME"] {
        let s = section(&before, head).join("\n");
        assert!(s.contains("Gone") && s.contains("EM-0600-4FL"), "{s}");
    }
    run(&world, &mut history, EditOperationParams::with_suppressed(&world, "Gone", true), "suppress");
    let total = setup_sheet::minutes(tool_list::setup_minutes(&world, Some("Setup1")));
    let pdf = setup1_of_pdf(&world);
    for sheet in [sheet(&world), pdf.clone()] {
        for head in ["OPERATIONS", "TOOL LIST", "CUTTING TIME"] {
            let s = section(&sheet, head).join("\n");
            assert!(s.contains("Kept") && s.contains("EM-0400-2FL"), "{s}");
            assert!(!s.contains("Gone") && !s.contains("EM-0600-4FL"), "{s}");
        }
        let list = section(&sheet, "TOOL LIST").join("\n");
        assert!(list.contains("TOTAL: 1 tool(s)") && list.ends_with(&format!(", {total}")), "{list}");
        let times = section(&sheet, "CUTTING TIME").join("\n");
        assert!(times.contains(&format!("TOTAL {total} min")), "{times}");
    }
    let steps = section(&pdf, "STEPS FOR A NEW OPERATOR").join("\n");
    assert_eq!((steps.matches("Load tool ").count(), steps.matches(". Run ").count()), (1, 1), "{steps}");
    assert!(steps.contains("Load tool EM-0400-2FL:") && steps.contains("Run Kept with tool EM-0400-2FL."), "{steps}");

    // The numbers behind the two sections, to the same program.
    let near = |a: f64, b: f64| (a - b).abs() <= 1e-6 * a.max(b).max(1.0);
    let (rows, time) = (tool_list::for_setup(&world, Some("Setup1")), program_time::for_setup(&world, Some("Setup1")));
    let sum = |f: fn(&tool_list::ToolRow) -> f64| rows.iter().map(f).sum::<f64>();
    assert!(near(sum(|r| r.cut_mm), time.feed_mm()) && near(sum(|r| r.rapid_mm), time.rapid_mm()), "{rows:?} {time:?}");
    assert!(near(sum(|r| r.minutes) * 60.0, time.total_s()), "{rows:?} {time:?}");
    assert_eq!(rows.iter().map(|r| r.changes).sum::<usize>(), time.tool_changes);

    run(&world, &mut history, EditOperationParams::with_suppressed(&world, "Gone", false), "unsuppress");
    assert_eq!(sheet(&world), before, "active again, the sheet is as it was");
}

#[test]
fn the_mcp_tool_writes_the_same_bytes_and_refuses_a_bad_path_by_name() {
    let dir = std::env::temp_dir().join(format!("camcraft-sheet-pdf-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("dir");
    let mut s = Server::new();
    s.handle(&json!({ "jsonrpc": "2.0", "id": 0, "method": "initialize", "params": { "protocolVersion": "2025-06-18" } }));
    let call = |s: &mut Server, id: i64, args: Value| {
        let msg = json!({ "jsonrpc": "2.0", "id": id, "method": "tools/call", "params": { "name": "export_setup_sheet_pdf", "arguments": args } });
        let r = s.handle(&msg).expect("a reply")["result"].clone();
        let err = r["isError"] == json!(true);
        (err, if err { r["content"][0]["text"].clone() } else { r["structuredContent"].clone() })
    };
    let file = dir.join("sheet.pdf");
    let (err, body) = call(&mut s, 1, json!({ "path": file.display().to_string(), "detailed_steps": true }));
    assert!(!err, "{body}");
    let bytes = std::fs::read(&file).expect("file");
    assert_pdf(&bytes);
    assert_eq!(body["bytes"], json!(bytes.len()));
    let (err, msg) = call(&mut s, 2, json!({ "path": dir.join("no/such/dir/x.pdf").display().to_string() }));
    assert!(err && msg.as_str().is_some_and(|m| m.contains("setup sheet PDF not written")), "{msg}");
    let (err, msg) = call(&mut s, 3, json!({ "path": file.display().to_string(), "detailed_steps": "yes" }));
    assert!(err && msg.as_str().is_some_and(|m| m.contains("detailed_steps")), "{msg}");
    let _ = std::fs::remove_dir_all(&dir);
}
