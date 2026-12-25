//! #7999: a stored tool name with a line break is refused by the document
//! preview and by each post, and no file is written. The entry checks of
//! #8000 refuse such a name before it is stored, so the test sets it in the
//! world, behind them.
//! Provenance: our own record stream (docs/CNC-INTERMEDIATE.md).

use super::*;
use camcraft_app::model;
use camcraft_app::post_preview::PreviewRequest;
use camcraft_app::schema::Name;

/// A tool name with a line break. The second line reads as a move record
/// of the CL text.
const BAD: &str = "EM-0400-2FL\nFeed X 9000 Y 8000 Z -50000";

/// A document whose tool `EM-0400-2FL` and operation `Face1` both store
/// the bad name. `Face1` is generated again, so its stamp is fresh and
/// each post reaches the name.
fn document_with_a_line_break_name() -> World {
    let (world, mut history) = two_faces(["Face1", "Face2"]);
    let tool = model::find_by_name(&world, "EM-0400-2FL").expect("the tool EM-0400-2FL is in the document");
    tool.entity_view(&world).set(Name(BAD.to_string()));
    let face = model::find_by_name(&world, "Face1").expect("the operation Face1 is in the document");
    let mut op = model::operation_of(&world, &face).expect("Face1 is an operation");
    op.tool = BAD.to_string();
    face.entity_view(&world).set(op);
    let regenerate = GenerateOperation::new(&world, "Face1").expect("Face1 generates again");
    history.execute(&world, regenerate);
    world
}

/// A fresh scratch file path for one test.
fn tmp_nc(tag: &str) -> std::path::PathBuf {
    let p = std::env::temp_dir().join(format!("camcraft-one-line-{tag}-{}.nc", std::process::id()));
    let _ = std::fs::remove_file(&p);
    p
}

/// The refusal names the control character and the TOOL record.
fn assert_refusal(why: &str) {
    assert!(why.contains("control character"), "the refusal names a control character: {why}");
    assert!(why.contains("the TOOL"), "the refusal names the TOOL record: {why}");
}

#[test]
fn the_document_preview_refuses_a_stored_tool_name_with_a_line_break() {
    let world = document_with_a_line_break_name();
    let (_, cps) = posting::script_source(&world).expect("the built-in always resolves");
    let req = PreviewRequest { cps: &cps, path: None, sample: None, machine: None, options: None };
    // The refusal is an `Err` or the first error of a preview with no program.
    let why = match camcraft_app::post_preview::preview(&world, req) {
        Err(why) => why,
        Ok(p) => {
            assert!(p.program.is_none(), "a refused preview gives no program: {p:?}");
            p.errors.first().map(|e| e.message.clone()).unwrap_or_default()
        }
    };
    assert_refusal(&why);
}

/// #5859: the refusal is the `Err` of the preview, as each refusal of the
/// document, not an error of the script.
#[test]
fn a_stored_line_break_is_a_refusal_of_the_document_and_not_a_script_error() {
    let world = document_with_a_line_break_name();
    let (_, cps) = posting::script_source(&world).expect("the built-in always resolves");
    let req = PreviewRequest { cps: &cps, path: None, sample: None, machine: None, options: None };
    let why = camcraft_app::post_preview::preview(&world, req).expect_err("the document is refused before the script runs");
    assert_refusal(&why);
}

#[test]
fn the_single_file_post_refuses_a_stored_tool_name_with_a_line_break() {
    let world = document_with_a_line_break_name();
    let (_, cps) = posting::script_source(&world).expect("the built-in always resolves");
    let out = tmp_nc("single");
    let why = posting::post_script(&world, &out, &cps).expect_err("a stored tool name with a line break never posts");
    assert_refusal(&why);
    assert!(!out.exists(), "no file is written at {}", out.display());
}

#[test]
fn the_mount_post_refuses_a_stored_tool_name_with_a_line_break() {
    let world = document_with_a_line_break_name();
    let (_, cps) = posting::script_source(&world).expect("the built-in always resolves");
    let out = tmp_nc("mount");
    let why = posting::post_mounts_script(&world, &out, &cps)
        .expect_err("a stored tool name with a line break never posts per mount");
    assert_refusal(&why);
    assert!(!out.exists(), "no file is written at {}", out.display());
}

#[test]
fn the_per_operation_post_refuses_a_stored_tool_name_with_a_line_break() {
    let world = document_with_a_line_break_name();
    let (_, cps) = posting::script_source(&world).expect("the built-in always resolves");
    let dir = folder("one-line-per-op");
    let why = posting::post_per_op_script(&world, &dir, "job", &cps)
        .expect_err("a stored tool name with a line break never posts per operation");
    assert_refusal(&why);
    let written = listing(&dir);
    let _ = std::fs::remove_dir_all(&dir);
    assert!(written.is_empty(), "no file is written in {}: {written:?}", dir.display());
}
