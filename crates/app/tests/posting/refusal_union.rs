//! #5859 I3 and I4 in one refusal: `findings` and `hint` are what the
//! window groups, `gate` and `beside` are what the clients get on top. A
//! refusal that says more than its list of warnings keeps `findings` empty,
//! so the window shows its reason whole, and the clients still get the data.
//! Provenance: our own gate contract; the model and scripts are written here.

use super::*;
use camcraft_app::commands::{CreateSetup, LoadMachine, SetPostOptions};
use camcraft_app::machine::Machine;
use camcraft_app::posting::{refusal, GateProblemKind, Refusal};
use camcraft_app::schema::{BetweenSetups, PostOptions};
use serde_json::json;

/// The window groups a finding with a move, so this one must stay out of
/// `findings` when the refusal is about more than the finding.
const HIT: Warning = Warning::RapidInPart { at: 5 };

/// A post script that refuses each command record (#7820).
const SWALLOWS: &str = "function onLinear() { writeBlock(\"LIN\", formatUnit(properties.X)); }\nfunction onCommand() { return false; }\n";

/// [`two_contours`] in one setup, and `Third` in a second one, one file each.
fn two_files(tag: &str, cps: &str) -> World {
    let (world, _) = two_contours(tag, cps);
    let mut history = History::default();
    history.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1 takes the operations"));
    history.execute(&world, CreateSetup::new(&world, None, Some("Setup1")).expect("Setup2"));
    let third = CreateOperation::new(&world, "Third", "EM-0600-4FL", SrcRef::Entity("part".into()), contour_params());
    history.execute(&world, third.expect("create"));
    history.execute(&world, GenerateOperation::new(&world, "Third").expect("generate"));
    let split = PostOptions { between_setups: BetweenSetups::FilePerSetup, ..posting::post_options(&world) };
    history.execute(&world, SetPostOptions::new(&world, split).expect("one file per setup"));
    world
}

fn load(world: &World, machine: Machine) {
    History::default().execute(world, LoadMachine::new(world, "test.mch".into(), Some(machine)).expect("sane"));
}

/// A swallowed record: the reason alone for the window, `op`'s finding for a client.
fn assert_swallowed(world: &World, refused: &Refusal, op: &str) {
    assert!(refused.reason.contains("onCommand swallowed"), "{}", refused.reason);
    assert_eq!((refused.findings.as_slice(), refused.hint.as_str()), (&[][..], ""), "the window shows the reason whole");
    let hit = json!({ "op": op, "move": 5, "kind": "rapid_in_part", "message": format!("{op}: {HIT}"), "blocks_post": true });
    assert!(refused.to_json(world).contains(&hit), "{:#?}", refused.to_json(world));
}

#[test]
fn a_swallowed_record_keeps_its_reason_whole_and_gives_the_clients_its_warnings() {
    let dir = tempfile::tempdir().expect("temp dir");
    let nc = dir.path().join("prog.nc");
    let (world, _) = two_contours("union-swallow", SWALLOWS);
    hold(&world, HOSTILE, &[HIT]);
    assert_swallowed(&world, &refusal::post_mounts(&world, &nc).expect_err("one file"), HOSTILE);
    assert_swallowed(&world, &refusal::post_per_op(&world, dir.path(), "prog").expect_err("per operation"), HOSTILE);

    let world = two_files("union-swallow-two", SWALLOWS);
    hold(&world, HOSTILE, &[HIT]);
    assert_swallowed(&world, &refusal::post_mounts(&world, &nc).expect_err("one file per setup"), HOSTILE);
    assert_eq!(std::fs::read_dir(dir.path()).expect("dir").count(), 0, "a refused post writes nothing");
}

#[test]
fn a_gate_problem_has_its_clause_from_each_writer_and_no_finding_for_the_window() {
    let slow = || Machine { model: "TestMill 2".into(), spindle_max: Some(100.0), ..Default::default() };
    let dir = tempfile::tempdir().expect("temp dir");
    let nc = dir.path().join("prog.nc");
    let (one, _) = two_contours("union-gate", LINEAR_CPS);
    let two = two_files("union-gate-two", LINEAR_CPS);
    load(&one, slow());
    load(&two, slow());
    let refusals = [
        (&one, refusal::post_mounts(&one, &nc).expect_err("one file")),
        (&one, refusal::post_per_op(&one, dir.path(), "prog").expect_err("per operation")),
        (&two, refusal::post_mounts(&two, &nc).expect_err("one file per setup")),
    ];
    for (world, refused) in refusals {
        let limits = refused.gate.iter().find(|p| p.kind == Some(GateProblemKind::MachineLimits));
        let limits = limits.unwrap_or_else(|| panic!("the clause is kept: {refused:#?}"));
        assert!(refused.findings.is_empty() && refused.beside.is_empty(), "no engine ran: {refused:#?}");
        let texts: Vec<&str> = refused.gate.iter().map(|p| p.text.as_str()).collect();
        assert_eq!(refused.reason, format!("post blocked - {}", texts.join("; ")), "the reason is the problems");
        let given = refused.to_json(world);
        assert_eq!(given.len(), refused.gate.len());
        assert!(given.iter().any(|f| f["gate_kind"] == "machine_limits" && f["message"] == limits.text.as_str()), "{given:#?}");
    }
    assert_eq!(std::fs::read_dir(dir.path()).expect("dir").count(), 0, "a refused post writes nothing");
}

/// #4422: the offer that ends the reason. The operation's name makes the
/// warning read as the default post's own rotary warning.
#[test]
fn the_offer_of_another_post_stays_in_the_hint() {
    let (world, _) = two_contours("union-hint", LINEAR_CPS);
    let mut history = History::default();
    let name = "tilted move commands B";
    let op = CreateOperation::new(&world, name, "EM-0600-4FL", SrcRef::Entity("part".into()), contour_params());
    history.execute(&world, op.expect("create"));
    history.execute(&world, GenerateOperation::new(&world, name).expect("generate"));
    history.execute(&world, SelectPost::new(&world, PostRef::Builtin).expect("the default post"));
    load(&world, Machine { model: "TestMill 3".into(), kind: Some("mill".into()), post: Some("Haas".into()), ..Default::default() });
    hold(&world, name, &[HIT]);
    let refused = refusal::post_setup_unwritten(&world).expect_err("held");
    assert!(refused.hint.contains("The machine names Haas"), "{refused:#?}");
    assert!(refused.reason.ends_with(&refused.hint), "{}", refused.reason);
    assert_eq!(refused.findings.len(), 1, "the window groups the finding and adds the offer");
}

/// The job asks for this before it copies the document: the reason of the
/// post itself, as text.
#[test]
fn a_missing_folder_refuses_the_per_operation_job_early_in_the_words_of_the_post() {
    let (world, _) = two_contours("union-early", LINEAR_CPS);
    let parent = tempfile::tempdir().expect("temp dir");
    let dir = parent.path().join("missing");
    let refused = refusal::post_per_op(&world, &dir, "prog").expect_err("no folder");
    let request = posting::job::PostRequest::PerOp { dir, program: "prog".into() };
    assert_eq!(posting::job::early_refusal(&world, &request), Some(refused.reason));
}

/// #6896: the one post of the window and `cam.post` keeps the findings with
/// a named post and with per-run options too, not only for the window.
#[test]
fn the_shared_post_keeps_the_findings_with_a_named_post_and_with_options() {
    use camcraft_app::post_run::{run_post, PostTarget};
    let (world, cps) = two_contours("union-run", LINEAR_CPS);
    hold(&world, HOSTILE, &[HIT]);
    let named = (posting::document_post_of(&world), cps);
    let options = std::collections::BTreeMap::new();
    let dir = tempfile::tempdir().expect("temp dir");
    let nc = dir.path().join("prog.nc");
    let hit = json!([{ "op": HOSTILE, "move": 5, "kind": "rapid_in_part", "message": format!("{HOSTILE}: {HIT}"), "blocks_post": true }]);
    for script in [None, Some(&named)] {
        for extra in [None, Some(&options)] {
            for target in [PostTarget::Mounts(&nc), PostTarget::PerOp { dir: dir.path(), program: "prog" }] {
                let refused = run_post(&world, target, script, extra).expect_err("held");
                assert_eq!(json!(refused.to_json(&world)), hit, "{target:?}, named {}, options {}", script.is_some(), extra.is_some());
            }
        }
    }
    assert_eq!(std::fs::read_dir(dir.path()).expect("dir").count(), 0, "a refused post writes nothing");
}

/// #6896: the named script writes the program on both writers, and not the
/// script of the document.
#[test]
fn the_shared_post_writes_with_the_named_script_on_both_writers() {
    use camcraft_app::post_run::{run_post, PostTarget, PostedFiles};
    let (world, _) = two_contours("union-named", LINEAR_CPS);
    let named = (posting::document_post_of(&world), LINEAR_CPS.replace("LIN", "NAMED"));
    let dir = tempfile::tempdir().expect("temp dir");
    let nc = dir.path().join("prog.nc");
    for target in [PostTarget::Mounts(&nc), PostTarget::PerOp { dir: dir.path(), program: "each" }] {
        for (script, word) in [(None, "LIN"), (Some(&named), "NAMED")] {
            let programs: Vec<String> = match run_post(&world, target, script, None).expect("the program goes out").files {
                PostedFiles::PerOp(files) => files.into_iter().map(|f| f.posted.program).collect(),
                PostedFiles::Mounts(files) => files.into_iter().map(|f| f.posted.program).collect(),
            };
            assert!(!programs.is_empty(), "{target:?} wrote a file");
            for program in programs {
                assert!(program.contains(word), "{target:?}: {word} is not in {program}");
            }
        }
    }
}

/// #8206's refusal comes from the walk, before a record is built: the post
/// of one file per setup gives it to the clients as verify's gate problem.
#[test]
fn a_missing_setup_refuses_one_file_per_setup_with_its_gate_problem() {
    let dir = tempfile::tempdir().expect("temp dir");
    let world = two_files("union-missing-setup", LINEAR_CPS);
    let e = model::find_by_name(&world, PLAIN).expect("op");
    let op = model::operation_of(&world, &e).expect("an operation");
    e.entity_view(&world).set(camcraft_app::schema::Operation { setup: Some("Gone".into()), ..op });
    let refused = refusal::post_mounts(&world, &dir.path().join("prog.nc")).expect_err("the setup is gone");
    assert!(refused.reason.starts_with(&format!("{PLAIN}: its setup \"Gone\" is not in this document")), "{}", refused.reason);
    let kinds: Vec<_> = refused.gate.iter().map(|p| (p.kind, p.text.as_str())).collect();
    assert_eq!(kinds, [(Some(GateProblemKind::MissingSetup), refused.reason.as_str())]);
}
