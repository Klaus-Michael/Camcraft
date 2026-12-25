//! #7820: a post whose `onCommand` returns false for a record is refused
//! by each app path (single file, per mount, per operation, document
//! preview), writes no file, and the refusal keeps the reason that the
//! post gave with `message()`. Provenance: our own post engine contract
//! (`PostOutput::swallowed`); nothing from vendor binaries or output.

use super::*;
use camcraft_app::commands::{CreateSetup, SetPostOptions};
use camcraft_app::schema::{BetweenSetups, PostOptions};

/// The reason the probe post gives before it swallows a record.
const REASON: &str = "PROBE REASON this post refuses";

/// A fresh scratch file path for one test.
fn tmp_nc(tag: &str) -> std::path::PathBuf {
    let p = std::env::temp_dir().join(format!("camcraft-swallow-{tag}-{}.nc", std::process::id()));
    let _ = std::fs::remove_file(&p);
    p
}

/// The built-in post with an `onCommand` that names its reason with
/// `message()` and then returns false for each record.
fn swallowing_post(world: &World) -> String {
    let (_, cps) = posting::script_source(world).expect("the built-in always resolves");
    format!(
        "{cps}\n\
         onCommand = function (command) {{\n\
         \x20   message(\"{REASON} \" + command);\n\
         \x20   return false;\n\
         }};\n"
    )
}

/// The refusal states the count and keeps the post's reason.
fn assert_refusal(why: &str) {
    assert!(why.contains("onCommand swallowed"), "the refusal states the swallowed count: {why}");
    assert!(why.contains("not written"), "the refusal says no program was written: {why}");
    assert!(why.contains(REASON), "the refusal keeps the reason the post gave: {why}");
}

#[test]
fn the_single_file_post_refuses_a_swallowed_record_with_its_reason() {
    let (world, _h) = two_faces(["Face1", "Face2"]);
    let cps = swallowing_post(&world);
    let out = tmp_nc("swallow-single");
    let why = posting::post_script(&world, &out, &cps).expect_err("a swallowed record never posts");
    assert_refusal(&why);
    assert!(!out.exists(), "no file is written");
}

#[test]
fn the_mount_post_refuses_a_swallowed_record_with_its_reason() {
    let (world, _h) = two_faces(["Face1", "Face2"]);
    let cps = swallowing_post(&world);
    let out = tmp_nc("swallow-mount");
    let why = posting::post_mounts_script(&world, &out, &cps).expect_err("a swallowed record never posts");
    assert_refusal(&why);
    assert!(!out.exists(), "no file is written");
}

/// Two setups, one file each, so the refusal runs in `post_each`
/// (`posting_mounts.rs`), not only on the single-mount path (#7820).
/// `two_faces` has no setup yet, so the first create materializes
/// Setup1 onto those ops. The second create is the other mount.
/// `FilePerSetup` then splits them.
#[test]
fn the_two_mount_post_refuses_a_swallowed_record_with_its_reason() {
    let (world, mut history) = two_faces(["Face1", "Face2"]);
    history.execute(&world, CreateSetup::new(&world, None, None).expect("materialize Setup1"));
    history.execute(&world, CreateSetup::new(&world, None, Some("Setup1")).expect("Setup2"));
    history.execute(
        &world,
        CreateOperation::new(&world, "Face3", "EM-0600-4FL", SrcRef::Stock, face_params(18.5))
            .expect("create the second setup's face"),
    );
    history.execute(&world, GenerateOperation::new(&world, "Face3").expect("generate"));
    let next = PostOptions { between_setups: BetweenSetups::FilePerSetup, ..posting::post_options(&world) };
    history.execute(&world, SetPostOptions::new(&world, next).expect("one file per setup"));
    let cps = swallowing_post(&world);
    let out = tmp_nc("swallow-two-mounts");
    let why = posting::post_mounts_script(&world, &out, &cps).expect_err("each mount refuses a swallowed record");
    assert_refusal(&why);
    // `post_each` names the mount. The one-file path does not.
    assert!(why.contains(": onCommand swallowed"), "the refusal runs in post_each and names the mount: {why}");
    assert!(!out.exists(), "no file is written");
}

#[test]
fn the_per_operation_post_refuses_a_swallowed_record_with_its_reason() {
    let (world, _h) = two_faces(["Face1", "Face2"]);
    let cps = swallowing_post(&world);
    let mut dir = std::env::temp_dir();
    dir.push(format!("camcraft-posting-swallow-per-op-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("scratch dir");
    let why = posting::post_per_op_script(&world, &dir, "job", &cps).expect_err("a swallowed record never posts");
    assert_refusal(&why);
    let written = std::fs::read_dir(&dir).map(|d| d.count()).unwrap_or(0);
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(written, 0, "no file is written");
}

#[test]
fn the_document_preview_refuses_a_swallowed_record_with_its_reason() {
    let (world, _h) = two_faces(["Face1", "Face2"]);
    let cps = swallowing_post(&world);
    let req = camcraft_app::post_preview::PreviewRequest {
        cps: &cps,
        path: None,
        sample: None,
        machine: None,
        options: None,
    };
    let preview = camcraft_app::post_preview::preview(&world, req).expect("the document passes the gate");
    assert!(preview.program.is_none(), "a document preview gives no program: {preview:?}");
    assert!(preview.swallowed > 0, "{preview:?}");
    let why = preview.errors.first().map(|e| e.message.clone()).unwrap_or_default();
    assert_refusal(&why);
}
