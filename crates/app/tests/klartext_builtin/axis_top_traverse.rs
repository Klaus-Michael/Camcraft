//! #5769: the live first-traverse recheck reads the entry order of the
//! script that writes the program. The Klartext post retracts with
//! `M140 MB MAX`, stops for the operator's check, makes the first X/Y
//! traverse at the top of the tool axis and descends in the column of the
//! start point (`traverseAtAxisTop`), so a clamp far from that column and
//! over the clearance height does not hold its post. A clamp in the column
//! does, and so does the same far clamp under a script that traverses at
//! the clearance height.
//!
//! Provenance: our own fixtures on the synthetic job of the parent file;
//! no vendor material.
//! Gate map: covers app::operation (first_traverse_live, first_traverse_entry),
//! app::posting, post::dialect, assets/posts/heidenhain-klartext.cps.

use camcraft_app::commands::{GenerateOperation, History, TagFixture};
use camcraft_app::geometry::{cube, Point3};
use camcraft_app::{model, posting};
use flecs_ecs::prelude::World;
use std::path::Path;
use std::process::Command;

use super::generated_contour_and_face;

#[path = "../scratch_support/mod.rs"]
mod scratch;

/// The clearance height of both operations is Z 25; the clamp tops out at Z 30.
const CLAMP_TOP: f64 = 30.0;
const HELD: &str = "under the fixture top at Z30.000";

fn clamp(world: &World, history: &mut History, name: &str, min: Point3, max: Point3) {
    let clamp = model::spawn(world, name);
    model::set_facets(world, &clamp, cube(min, max).facets.to_vec().into());
    model::set_rev(world, &clamp, 1);
    history.execute(world, TagFixture::new(world, name, None).expect("tagged"));
}

/// A clamp far off the stock (60 x 60 x 20) and off every move.
fn far_clamp(world: &World, history: &mut History) {
    clamp(world, history, "Clamp1", Point3::new(150.0, 150.0, 0.0), Point3::new(160.0, 160.0, CLAMP_TOP));
}

fn regenerate(world: &World, history: &mut History) {
    for op in ["Face1", "Contour1"] {
        history.execute(world, GenerateOperation::new(world, op).expect("regenerate"));
    }
}

fn program(world: &World, what: &str) -> String {
    posting::post_setup_unwritten(world).unwrap_or_else(|e| panic!("{what} must post: {e}")).program
}

/// The first X/Y traverse of each section runs at the top of the tool
/// axis, not at Z 25: after the operator's check for a new tool, and after
/// the retract alone for the tool that runs again (#6547). The far clamp at
/// Z 30 leaves the 114-line program as it is, mounted after the generation
/// and at a new generation.
#[test]
fn a_far_clamp_over_the_clearance_height_posts_where_the_script_traverses_at_the_axis_top() {
    let world = generated_contour_and_face();
    let bare = program(&world, "the bare job");
    // #7026: the seam chord of each level is an arc (CC and C), and
    // #6549 adds one line to the Face: 114 lines.
    assert_eq!(bare.lines().count(), 114, "{bare}");
    let blocks: Vec<&str> = bare.lines().collect();
    let words = |from: usize| -> Vec<&str> {
        blocks[from..].iter().map(|b| b.split_once(' ').map_or("", |(_, w)| w)).filter(|w| !w.starts_with(';')).take(7).collect()
    };
    let calls: Vec<usize> = (0..blocks.len()).filter(|&i| blocks[i].ends_with("TOOL CALL 1 Z S3500")).collect();
    assert_eq!(calls.len(), 1, "the tool runs on for the second operation:\n{bare}");
    // The second operation: the retract, then the traverse, with no stop.
    let second = (0..blocks.len()).rev().find(|&i| blocks[i].contains("; OPERATION")).expect("second operation");
    assert_ne!(second, calls[0]);
    for (entry, stop) in [(words(calls[0] + 1), true), (words(second), false)] {
        assert_eq!(entry[0], "L M140 MB MAX", "{entry:?}");
        assert_eq!(entry.contains(&"M0"), stop, "{entry:?}");
        let xy = entry.iter().position(|w| w.starts_with("L X")).expect("the first X/Y traverse");
        assert!(!entry[..=xy].iter().any(|w| w.contains(" Z") || w.starts_with("L Z")), "no Z word before or in the first X/Y traverse: {entry:?}");
        assert!(entry[xy + 1].starts_with("L Z"), "then the descent: {entry:?}");
    }

    let mut history = History::default();
    far_clamp(&world, &mut history);
    assert_eq!(program(&world, "the job with a far clamp mounted after the generation"), bare);
    regenerate(&world, &mut history);
    assert_eq!(program(&world, "the job generated with the far clamp"), bare);
}

/// The descent runs in the column of the start point: a clamp that stands
/// in that column over the clearance height holds the post by name.
#[test]
fn a_clamp_in_the_start_column_still_holds_the_post_that_traverses_at_the_axis_top() {
    let world = generated_contour_and_face();
    let face = model::find_by_name(&world, "Face1").expect("op");
    let start = model::toolpath_of(&world, &face).expect("cached path").path.start().expect("a start");
    let tool = model::find_by_name(&world, "EM-0600-4FL").and_then(|t| model::tool_of(&world, &t)).expect("tool");
    let (flute, column) = (tool.diameter * 0.5, tool.diameter.max(tool.shank_d).max(tool.holder_d) * 0.5);
    assert!(column > flute + 1.0, "the holder is wider than the flute: {flute} / {column}");
    // Beside the start, on the side away from the stock (X and Y -30..30):
    // clear of the flute, so no move strikes it, and under the holder.
    let gap = (flute + column) * 0.5;
    let away = if start.x < 0.0 { -1.0 } else { 1.0 };
    let (near, far) = (start.x + away * gap, start.x + away * (gap + 10.0));
    for (shift, held) in [(0.0, true), (away * column, false)] {
        let world = generated_contour_and_face();
        let mut history = History::default();
        let (x0, x1) = (near.min(far) + shift, near.max(far) + shift);
        clamp(&world, &mut history, "Clamp1", Point3::new(x0, start.y - 5.0, 0.0), Point3::new(x1, start.y + 5.0, CLAMP_TOP));
        match posting::post_setup_unwritten(&world) {
            Err(err) if held => assert!(err.contains("Face1: ") && err.contains(HELD), "{err}"),
            Ok(_) if !held => {}
            other => panic!("shift {shift}: held {held}, but {:?}", other.map(|p| p.program)),
        }
    }
}

/// The order is the writing script's, and only a shipped post is taken at
/// its declaration. Under the Klartext mount the shipped text given at
/// post time writes the program; a copy that declares nothing, and a
/// user's edited copy that still declares it, are read at the clearance
/// height and the far clamp holds both operations.
#[test]
fn a_script_given_at_post_time_is_read_at_its_own_entry_order() {
    let world = generated_contour_and_face();
    let bare = program(&world, "the bare job");
    let mut history = History::default();
    far_clamp(&world, &mut history);
    let shipped = posting::builtin_post_text(super::POST).expect("heidenhain-klartext.cps");
    let declaration = "traverseAtAxisTop = true;";
    assert_eq!(shipped.matches(declaration).count(), 1, "the shipped post declares its entry order");
    let out = std::env::temp_dir().join(format!("camcraft_axis_top_{}.h", std::process::id()));
    let _ = std::fs::remove_file(&out);
    let posted = posting::post_script(&world, &out, shipped).unwrap_or_else(|e| panic!("the shipped text posts: {e}"));
    assert_eq!(posted.program, bare);
    let _ = std::fs::remove_file(&out);

    let undeclared = shipped.replace(declaration, "");
    let edited = format!("{shipped}\n// a user's edit\n");
    for (what, text) in [("a copy that declares nothing", &undeclared), ("a user's edited copy", &edited)] {
        let err = posting::post_script(&world, &out, text).map(|p| p.program).expect_err(what);
        assert!(!out.exists(), "{what}: a refused post writes nothing");
        for op in ["Face1", "Contour1"] {
            assert!(err.contains(&format!("{op}: ")), "{what}, {op}: {err}");
        }
        assert!(err.contains(HELD), "{what}: {err}");
    }
}

const EDITED_DATA_DIR_CHILD: &str = "CAMCRAFT_TEST_AXIS_TOP_EDITED_DATA_DIR";
const EDITED_DATA_DIR_TEST: &str = "axis_top_traverse::an_edited_data_dir_post_is_read_at_the_clearance_height";
const RETRACT_CALL: &str = "block(\"L M140 MB MAX\");";
const SAME_LEN_DROP: &str = "/* M140 MB MAX drop! */";
const LONGER_DROP: &str = "// #6078 test: axis-top retract dropped";

/// #6078: editing `heidenhain-klartext.cps` in place in the data directory
/// (keeping `traverseAtAxisTop = true` while dropping the axis-top retract,
/// both with a changed length and with an identical byte length) must not
/// satisfy the shipped-post check. Both the mounted post and the edited
/// data-dir text passed directly are read at the clearance height, while the
/// unmodified compiled-in shipped text still posts.
#[test]
fn an_edited_data_dir_post_is_read_at_the_clearance_height() {
    if std::env::var_os(EDITED_DATA_DIR_CHILD).is_some() {
        check_edited_data_dir();
        return;
    }

    assert_eq!(RETRACT_CALL.len(), SAME_LEN_DROP.len(), "same-length edit must preserve byte length");
    let repo_assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
    let shipped = std::fs::read_to_string(repo_assets.join("posts").join("heidenhain-klartext.cps"))
        .expect("read shipped klartext post");
    assert!(shipped.contains("traverseAtAxisTop = true;"), "shipped post must declare traverseAtAxisTop");
    let section_retract = format!("{RETRACT_CALL} // Positive Z is now established by TOOL CALL.");
    assert_eq!(shipped.matches(&section_retract).count(), 1, "shipped post must contain the section M140 retract");

    let cases = [
        ("length-changed", shipped.replace(&section_retract, LONGER_DROP), false),
        (
            "same-length",
            shipped.replace(&section_retract, &format!("{SAME_LEN_DROP} // Positive Z is now established by TOOL CALL.")),
            true,
        ),
    ];

    let source = std::env::current_exe().expect("test executable");
    for (label, edited, expect_same_len) in cases {
        assert_ne!(edited, shipped, "{label}: in-place edit must alter the post text");
        assert_eq!(edited.len() == shipped.len(), expect_same_len, "{label}: unexpected byte length");

        let root = scratch::Scratch::new(&format!("5769-{label}"));
        let posts_dir = root.path().join("assets").join("posts");
        let machines_dir = root.path().join("assets").join("machines");
        std::fs::create_dir_all(&posts_dir).expect("posts folder");
        std::fs::create_dir_all(&machines_dir).expect("machines folder");
        for machine in ["3axis-vmc.mch", "fehlmann-picomax55.mch"] {
            std::fs::copy(repo_assets.join("machines").join(machine), machines_dir.join(machine)).expect(machine);
        }
        std::fs::write(posts_dir.join("heidenhain-klartext.cps"), &edited).expect("write edited data-dir post");

        let exe = root.place_exe(&source);
        let output = Command::new(exe)
            .args(["--exact", EDITED_DATA_DIR_TEST, "--nocapture", "--test-threads=1"])
            .env(EDITED_DATA_DIR_CHILD, label)
            .output()
            .expect("run isolated edited data-dir test");
        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(output.status.success(), "{label} child failed: {}\n{stdout}\n{stderr}", output.status);
        assert!(stdout.contains("1 passed"), "{label}: the child must run the test, not zero tests: {stdout}");
    }
}

fn check_edited_data_dir() {
    let label = std::env::var(EDITED_DATA_DIR_CHILD).unwrap_or_default();
    let exe = std::env::current_exe().expect("isolated test executable");
    let install = exe.parent().expect("install folder");
    let post_path = posting::builtin_post_path(super::POST).expect("klartext post path");
    assert!(post_path.starts_with(install), "{label}: must read from isolated folder: {}", post_path.display());
    let edited = posting::builtin_post_text(super::POST).expect("edited klartext post reads from disk");
    assert!(edited.contains("traverseAtAxisTop = true;"), "{label}: edited post keeps the declaration");
    assert!(
        edited.contains(LONGER_DROP) || edited.contains(SAME_LEN_DROP),
        "{label}: edited post must drop the section retract"
    );

    let world = generated_contour_and_face();
    let mut history = History::default();
    far_clamp(&world, &mut history);

    let err = posting::post_setup_unwritten(&world)
        .map(|p| p.program)
        .expect_err("an edited data-dir post must not loosen the first-traverse recheck");
    for op in ["Face1", "Contour1"] {
        assert!(err.contains(&format!("{op}: ")), "{label} mounted edited post, {op}: {err}");
    }
    assert!(err.contains(HELD), "{label} mounted edited post: {err}");

    let out = install.join("edited_post_out.h");
    let _ = std::fs::remove_file(&out);
    let err = posting::post_script(&world, &out, edited)
        .map(|p| p.program)
        .expect_err("the edited data-dir text passed directly must still refuse");
    assert!(!out.exists(), "{label}: a refused post writes nothing");
    for op in ["Face1", "Contour1"] {
        assert!(err.contains(&format!("{op}: ")), "{label} direct edited post, {op}: {err}");
    }
    assert!(err.contains(HELD), "{label} direct edited post: {err}");

    let repo_shipped = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/posts/heidenhain-klartext.cps");
    let unmodified = std::fs::read_to_string(&repo_shipped).expect("read unmodified shipped post");
    let posted = posting::post_script(&world, &out, &unmodified)
        .unwrap_or_else(|e| panic!("{label}: the unmodified compiled-in shipped post must still pass: {e}"));
    assert!(posted.program.contains("L M140 MB MAX"), "{label}: unmodified post writes the M140 retract:\n{}", posted.program);
    let _ = std::fs::remove_file(&out);
}
