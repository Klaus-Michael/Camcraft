//! The stated axis in the project file: its round trip and the version
//! older readers refuse (moved out of `rotary_stated_axis.rs` by the
//! 400-line law; a pure move).
//!
//! Provenance: our own tests over our own machine files and commands;
//! nothing of vendor binaries.

use super::*;

#[test]
fn the_stated_axis_round_trips_the_project_file() {
    // v81 (#2772): the op's stated direction saves, opens and reads
    // back whole; a v77 file (no key) opens as unstated, following the
    // machine, else the fit.
    let world = world_on(bar(0), parallel(Some([0.0, 1.0, 0.0])), None);
    let out = std::env::temp_dir().join(format!("camcraft_stated_axis_{}.camproj", std::process::id()));
    project::save(&world, &out).expect("save");
    let text = std::fs::read_to_string(&out).expect("the saved document");
    let _ = std::fs::remove_file(&out);
    assert!(text.contains("stated_axis"), "the stated direction is written: {text}");
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&text).expect("json")["version"],
        serde_json::json!(project::PROJECT_VERSION),
        "the file states the current version"
    );
    let read_back = |text: &str| {
        let back = camcraft_app::world::new_world();
        project::open(&back, text).expect("open");
        let e = model::find_by_name(&back, "OP").expect("op");
        let op = model::operation_of(&back, &e).expect("operation");
        match op.params {
            OpParams::RotaryParallel { stated_axis, .. } => stated_axis,
            _ => panic!("the op kept its kind"),
        }
    };
    assert_eq!(read_back(&text), Some([0.0, 1.0, 0.0]), "the stated direction survives the round trip");
    // A v77 file (the key pried out of the saved document) opens as
    // unstated: absent means follow the machine, else the fit.
    let mut old: serde_json::Value = serde_json::from_str(&text).expect("json");
    old["version"] = serde_json::json!(77);
    for e in old["entities"].as_array_mut().expect("entities") {
        if e["kind"] == "operation" {
            e["operation"]["params"]["rotary_parallel"]
                .as_object_mut()
                .expect("the op's params")
                .remove("stated_axis");
        }
    }
    assert_eq!(read_back(&serde_json::to_string(&old).expect("json")), None, "absent is unstated");
}

#[test]
fn a_v77_file_opens_and_a_newer_file_is_refused() {
    // The v81 rule (#2772, reviewed in PR #3674): an older reader -
    // upstream's v78, and its v79 tip-form build - must refuse this
    // file rather than drop a stated axis and turn the part about one
    // the user never named. A v77 file steps up unchanged.
    const { assert!(project::PROJECT_VERSION >= 81, "the stated rotation axis needs a distinct version older readers refuse") };
    let world = world_on(bar(0), parallel(None), Some(MICROARC));
    let out = std::env::temp_dir().join(format!("camcraft_stated_version_{}.camproj", std::process::id()));
    project::save(&world, &out).expect("save");
    let text = std::fs::read_to_string(&out).expect("the saved document");
    let _ = std::fs::remove_file(&out);
    let saved: serde_json::Value = serde_json::from_str(&text).expect("json");
    assert_eq!(saved["version"], serde_json::json!(project::PROJECT_VERSION), "{text}");
    let mut future = saved.clone();
    future["version"] = serde_json::json!(project::NEWEST_PROJECT_VERSION + 1);
    let back = camcraft_app::world::new_world();
    let raw = serde_json::to_string(&future).expect("json");
    let err = project::open(&back, &raw).expect_err("a future version is refused");
    assert!(err.to_string().contains("unsupported project version"), "{err}");
}

#[test]
fn a_stated_axis_on_every_rotary_kind_needs_the_new_reader() {
    // The old-reader boundary, one op of each rotary kind (the review
    // of PR #3674): a file whose op states a rotation axis says v81,
    // a version upstream's v78 reader - and its v79 tip-form build -
    // refuses rather than drop the statement and re-save the op about
    // an axis the user never named.
    const { assert!(project::PROJECT_VERSION >= 81, "the stated rotation axis needs a distinct version older readers refuse") };
    for (kind, params) in [
        ("rotary_contour", contour(Some([1.0, 0.0, 0.0]))),
        ("rotary_parallel", parallel(Some([1.0, 0.0, 0.0]))),
        ("rotary_offset", offset(Some([1.0, 0.0, 0.0]))),
    ] {
        let world = world_on(bar(0), params, None);
        let out = std::env::temp_dir().join(format!("camcraft_stated_kind_{}_{}.camproj", kind, std::process::id()));
        project::save(&world, &out).expect("save");
        let text = std::fs::read_to_string(&out).expect("the saved document");
        let _ = std::fs::remove_file(&out);
        assert!(text.contains("stated_axis"), "{kind}: the stated direction is written: {text}");
        let saved: serde_json::Value = serde_json::from_str(&text).expect("json");
        assert_eq!(saved["version"], serde_json::json!(project::PROJECT_VERSION), "{kind}: {text}");
        assert!(
            saved["version"].as_u64().is_some_and(|v| v >= 81),
            "{kind}: a v79 reader must refuse a file that states a rotation axis"
        );
        // This build reopens its own file whole.
        let back = camcraft_app::world::new_world();
        project::open(&back, &text).expect("open");
        let e = model::find_by_name(&back, "OP").expect("op");
        let op = model::operation_of(&back, &e).expect("operation");
        let read = match op.params {
            OpParams::RotaryContour { stated_axis, .. }
            | OpParams::RotaryParallel { stated_axis, .. }
            | OpParams::RotaryOffset { stated_axis, .. } => stated_axis,
            _ => panic!("{kind}: the op kept its kind"),
        };
        assert_eq!(read, Some([1.0, 0.0, 0.0]), "{kind}: the stated direction survives the round trip");
    }
}
