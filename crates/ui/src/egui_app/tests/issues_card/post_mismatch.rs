//! #6132: a machine/post mismatch stays visible as a non-blocking Issues
//! note after posting, persists when a later action replaces the toast,
//! and disappears once the post matches the mounted machine.
//! Provenance: our own regression test over `issues_card::rows`.

use super::*;
use camcraft_app::commands::{AddTool, CreateOperation, LoadMachine, SetStock};
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::stock::StockShape;
use camcraft_app::units::Unit;

fn face_params() -> OpParams {
    OpParams::Face {
        holes: Default::default(),
        blend_turns: false,
        blend_radius: None,
        tilt: None,
        stepover: 3.0,
        clearance_z: Height::fixed(25.0),
        cut_z: Height::fixed(19.5),
        top_z: None,
        stepdown: None,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        picks: Default::default(),
        floor_stock: 0.0,
    }
}

/// A document that posts with a Fanuc post on a machine that names another post (#6132): its post
/// has one warning.
fn mismatched_state() -> State {
    let mut state = State::new();
    let mut tool = camcraft_app::tools::catalog()
        .into_iter()
        .find(|(n, _)| *n == "EM-0400-2FL")
        .map(|(_, t)| t)
        .expect("catalog tool");
    tool.rpm = 6000.0;
    state.history.execute(&state.world, AddTool::new(&state.world, "EM-0400-2FL", tool).expect("tool"));
    state.history.execute(
        &state.world,
        SetStock::new(&state.world, StockShape::Box { dx: 50.0, dy: 50.0, dz: 20.0 }, Default::default()).expect("stock"),
    );
    state.history.execute(
        &state.world,
        CreateOperation::new(&state.world, "Face1", "EM-0400-2FL", SrcRef::Stock, face_params()).expect("op"),
    );
    state.history.execute(&state.world, LoadMachine::builtin(&state.world, "Tormach 770MX").expect("machine"));
    state.pending.push_back(CommandKind::SelectPostNamed("Fanuc".into()));
    state.drain_actions();
    state.generate_operation("Face1");
    state
}

#[test]
fn post_mismatch_note_persists_in_issues_after_toast_change_and_clears_when_fixed() {
    let mut state = mismatched_state();

    // Post with user-picked Fanuc on Tormach 770MX (which names Tormach PathPilot):
    // succeeds with a toast warning AND a non-blocking Issues note naming both posts.
    let out = std::env::temp_dir().join(format!("camcraft-6132-post-mismatch-{}.nc", std::process::id()));
    let _ = std::fs::remove_file(&out);
    state.pending.push_back(CommandKind::PostProgramFile(out.clone()));
    state.drain_actions();
    assert!(out.exists(), "mismatched post must still write program: {}", state.status);
    let _ = std::fs::remove_file(&out);
    assert!(
        state.reason_only_in_card("Tormach PathPilot") && state.status.contains("WARNING"),
        "post toast must warn of the mismatch: {}",
        state.issues_view.reasons.text()
    );

    let has_mismatch_note = |s: &State| {
        rows::collect(s).into_iter().any(|r| {
            r.level == Level::Note
                && matches!(r.fix, Fix::ChoosePost(_))
                && r.subject().is_none()
                && r.cause.contains("Fanuc")
                && r.cause.contains("Tormach PathPilot")
                && r.cause.contains("Tormach 770MX")
        })
    };
    assert!(has_mismatch_note(&state), "Issues card must show the mismatch note after posting: {:?}", rows::collect(&state));
    assert!(state.reason_only_in_card("Tormach PathPilot"), "the warning is a stored row, not on the bar");

    // Another action replaces the status toast, but the Issues note persists.
    state.pending.push_back(CommandKind::SetUnits(Unit::Inches));
    state.drain_actions();
    assert!(!state.status.contains("Tormach PathPilot"), "toast was replaced: {}", state.status);
    assert!(has_mismatch_note(&state), "Issues note must persist after toast replacement: {:?}", rows::collect(&state));

    // Selecting the machine's named post clears the Issues note.
    state.pending.push_back(CommandKind::SelectPostNamed("Tormach PathPilot".into()));
    state.drain_actions();
    assert!(!has_mismatch_note(&state), "Issues note must clear once post matches machine: {:?}", rows::collect(&state));
    // A later post that wrote its file clears the stored warning row (#6300).
    state.pending.push_back(CommandKind::PostProgramFile(out.clone()));
    state.drain_actions();
    assert!(out.exists(), "the matching post writes its program: {}", *state.status);
    let _ = std::fs::remove_file(&out);
    // The stored warnings are those of the last post: the mismatch is gone, the
    // machine's own spindle note (a warning of every post) stays.
    assert!(!state.issues_view.reasons.text().contains("Fanuc"), "{:?}", state.issues_view.reasons);
}

/// #8720: each door that shows a posted file (the window post, one file for each operation, one for
/// each mount, the browser download) gives the viewer the script warnings of that file, and they
/// stay after the next edit of the document: the file on the disk did not change.
#[test]
fn every_door_that_shows_a_posted_file_keeps_its_warnings_after_an_edit() {
    use camcraft_app::posting::refusal::post_setup_unwritten;
    let note = |s: &State| s.post_view.as_ref().and_then(|v| v.not_judged.clone()).unwrap_or_default();
    let posted = |s: &State| post_setup_unwritten(&s.world).expect("the document posts");
    let dir = std::env::temp_dir().join(format!("camcraft-8720-doors-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    let out = dir.join("window.nc");
    for door in ["window", "per operation", "per mount", "download"] {
        let mut s = mismatched_state();
        s.settle();
        match door {
            "window" => {
                s.pending.push_back(CommandKind::PostProgramFile(out.clone()));
                s.drain_actions();
            }
            "per operation" => {
                let file = camcraft_app::posting::PostedFile { path: dir.join("op.nc"), op: "Face1".into(), posted: posted(&s) };
                assert!(s.show_per_op_post(dir.clone(), Ok((vec![file], Vec::new()))));
            }
            "per mount" => {
                let mount = camcraft_app::setup_mount::Mount { setups: vec![String::new()], machine: ("Tormach 770MX".into(), None), post: camcraft_app::schema::PostRef::Named("Fanuc".into()) };
                s.show_posted_mounts(vec![camcraft_app::posting::PostedMount { path: dir.join("mount.nc"), mount, posted: posted(&s) }]);
            }
            _ => s.download_program(),
        }
        assert!(note(&s).contains("Tormach PathPilot"), "{door}: the viewer has the warning of the file: {:?}", note(&s));
        s.doc_version += 1;
        assert!(!s.post_warning_current(), "{door}: the Issues row goes with the edit");
        assert!(note(&s).contains("Tormach PathPilot"), "{door}: the viewer keeps it for the file it shows");
    }
    let _ = std::fs::remove_dir_all(&dir);
}
