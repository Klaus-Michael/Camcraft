//! #5504 (revD slice 10b): the Checks tab of the Issues card. One row for
//! collision, machine travel and fixture, each with a glyph and a word;
//! a check that did not run is never shown as passed.
//! Gate map: covers ui::egui_app::issues_card (checks).
//! Provenance: our own tests over our own UI; no HSMWorks material.

use super::super::operation_state::generate_shallow;
use super::super::pane_fold::{make_stale, seeded};
use super::super::structural::painted;
use super::*;
use crate::egui_app::issues_card::checks::{self, Check, Verdict};

mod shots_6545;

#[test]
fn a_check_that_did_not_run_is_not_shown_as_passed() {
    let mut h = seeded();
    make_stale(&mut h);
    let rows = checks::collect(&h.state().state);
    assert_eq!(rows.iter().map(|r| r.check).collect::<Vec<_>>(), [Check::Collision, Check::Travel, Check::Fixture]);
    // The seed has no machine, and its one operation is stale now: no
    // check judged the program, so none may say passed.
    for r in &rows {
        assert_ne!(r.verdict, Verdict::Passed, "{:?} did not judge everything: {r:?}", r.check);
    }
    let travel = &rows[1];
    assert_eq!(travel.verdict, Verdict::DidNotRun, "{travel:?}");
    assert!(travel.cause.starts_with("No machine"), "{travel:?}");
    open_card(&mut h);
    h.get_by_label("Checks").click();
    h.run_steps(3);
    let texts: Vec<String> = painted(&h).into_iter().map(|(t, _)| t).collect();
    assert!(texts.iter().filter(|t| t.ends_with("did not run")).count() >= 2, "the words show: {texts:?}");
    assert!(!texts.iter().any(|t| t.ends_with(" passed")), "nothing reads passed: {texts:?}");
}

/// The seed's path has collision hits that stop the post: the tab label
/// says "Checks · 1 failed" in words, and the row says failed.
#[test]
fn a_failed_check_is_named_in_the_tab_label() {
    let mut h = seeded();
    open_card(&mut h);
    assert!(h.query_by_label("Checks \u{b7} 1 failed").is_some(), "the label names the failure");
    h.get_by_label("Checks \u{b7} 1 failed").click();
    h.run_steps(3);
    let texts: Vec<String> = painted(&h).into_iter().map(|(t, _)| t).collect();
    assert!(texts.iter().any(|t| t.ends_with(" failed")), "the row says failed: {texts:?}");
}

/// A clean current path: collision passes in the GUI (every operation
/// judged, nothing found), while travel and fixture, with no machine, did
/// not run.
#[test]
fn a_clean_program_shows_collision_passed_in_the_tab() {
    let mut h = seeded();
    generate_shallow(&mut h);
    let rows = checks::collect(&h.state().state);
    assert_eq!(rows[0].verdict, Verdict::Passed, "{rows:?}");
    assert_eq!(rows[2].verdict, Verdict::DidNotRun, "no machine, no fixture check: {rows:?}");
    open_card(&mut h);
    h.get_by_label("Checks").click();
    h.run_steps(3);
    let texts: Vec<String> = painted(&h).into_iter().map(|(t, _)| t).collect();
    assert!(texts.iter().any(|t| t.ends_with(" passed")), "the passed row shows: {texts:?}");
    assert!(texts.iter().any(|t| t == "Collision"), "{texts:?}");
}

/// #4480 with #5504: an operation whose generation failed has no current
/// path, so its old path's hits are not judged and collision did not run
/// (it is not failed by the old path, and never passed).
#[test]
fn a_failed_operation_is_not_judged_by_the_checks() {
    let mut h = seeded();
    let (tx, rx) = std::sync::mpsc::channel();
    h.state_mut().state.gen_jobs.run_with("Contour1", rx);
    h.run_steps(1);
    let err = camcraft_app::commands::CommandError::Machining("Contour1: the test refuses it".into());
    assert!(tx.send(Err(err)).is_ok());
    h.run_steps(3);
    let rows = checks::collect(&h.state().state);
    let collision = &rows[0];
    assert_eq!(collision.verdict, Verdict::DidNotRun, "{collision:?}");
    assert_eq!(collision.cause, "No operation has a current toolpath.", "{collision:?}");
}

/// #6238: a gouge that only the stock simulation finds. The clean current
/// path is moved 4 mm sideways into the part, and no warning is stored on
/// it, so the per-operation laws say nothing. The post gate's sim clause
/// refuses it, so the collision row must not say passed: it fails with
/// the gate's own text.
#[test]
fn a_gouge_only_the_stock_sim_finds_fails_collision() {
    let mut h = seeded();
    generate_shallow(&mut h);
    move_into_part(&mut h);
    let gate = camcraft_app::posting::verification_report(&h.state().state.world);
    let gouge = gate.problems.iter().find(|p| p.starts_with("gouge:")).cloned();
    let Some(gouge) = gouge else { panic!("the post gate must refuse the moved path as a gouge: {:?}", gate.problems) };
    let rows = checks::collect(&h.state().state);
    let collision = &rows[0];
    assert_eq!(collision.verdict, Verdict::Failed, "the post gate refuses ({gouge}), so the row may not pass: {rows:?}");
    assert!(collision.cause.contains(&gouge), "the row names the gate's text: {collision:?}");
    let cached = h.state_mut().state.check_rows();
    assert_eq!(cached[0].verdict, Verdict::Failed, "the tab's cached rows agree: {cached:?}");
}

/// #6238: the same gouge is a Failed row of the Issues card before Post,
/// with the gate's own text, and the pill counts it. Its fix opens the
/// Checks tab. One sim run serves the card, the pill and the Checks tab
/// while the inputs stand; an edit reads it again.
#[test]
fn a_gouge_only_the_stock_sim_finds_is_a_failed_issue_before_post() {
    let mut h = seeded();
    generate_shallow(&mut h);
    assert!(!rows_of(&h).iter().any(|r| r.fix == Fix::ShowChecks), "a clean program has no sim row: {:?}", rows_of(&h));
    move_into_part(&mut h);
    assert!(h.state().state.post_refusal.is_none(), "nothing was posted");
    let gate = camcraft_app::posting::verification_report(&h.state().state.world);
    let Some(gouge) = gate.problems.iter().find(|p| p.starts_with("gouge:")).cloned() else { panic!("{:?}", gate.problems) };
    let rows = rows_of(&h);
    let Some(row) = rows.iter().find(|r| r.fix == Fix::ShowChecks) else { panic!("the sim's refusal is a row: {rows:?}") };
    assert_eq!(row.level, Level::Failed, "{row:?}");
    assert!(row.cause.contains(&gouge), "the row names the gate's text: {row:?}");
    assert!(Counts::from_rows(&rows).failed >= 1, "the pill counts it: {rows:?}");
    let runs = h.state().state.checks_cache.sim.runs();
    let _ = rows_of(&h);
    let _ = h.state_mut().state.check_rows();
    assert_eq!(h.state().state.checks_cache.sim.runs(), runs, "a still frame runs no sim, and the Checks tab shares the reading");
    h.state_mut().state.doc_version += 1;
    let _ = rows_of(&h);
    assert_eq!(h.state().state.checks_cache.sim.runs(), runs + 1, "an edit reads the sim again");
    // The pill draws the new counts on the next frames.
    h.run_steps(3);
    open_card(&mut h);
    h.get_by_label("Show checks").click();
    h.run_steps(3);
    let texts: Vec<String> = painted(&h).into_iter().map(|(t, _)| t).collect();
    assert!(texts.iter().any(|t| t == "Collision"), "the fix opens the Checks tab: {texts:?}");
}

#[test]
fn a_program_gouge_issue_opens_the_operation_in_another_setup() {
    use camcraft_app::cl::{Move, MoveKind, Toolpath as ClPath};
    use camcraft_app::geometry::Point3;
    use camcraft_app::schema::Toolpath;

    let attribution = "reached by Contour1 (setup First)";
    let mut h = seeded();
    generate_shallow(&mut h);
    {
        let st = &mut h.state_mut().state;
        let e = model::find_by_name(&st.world, "Contour1").expect("seed operation");
        let op = model::operation_of(&st.world, &e).expect("seed parameters");
        st.pending.extend([
            CommandKind::CreateSetup { name: Some("First".into()), datum_from: None },
            CommandKind::CreateSetup { name: Some("Second".into()), datum_from: Some("First".into()) },
            CommandKind::SetSetupStockSource {
                setup: "Second".into(),
                source: camcraft_app::setup_stock::StockSource::FromPrevious,
            },
            CommandKind::SetSetupWorkOffset { setup: "Second".into(), slot: Some(1) },
            CommandKind::CreateOperation {
                name: "Contour2".into(),
                tool: op.tool,
                src: op.src,
                params: op.params,
            },
            CommandKind::Select(Some("Contour2".into())),
        ]);
        crate::actions::target(st, UiTarget::Operation("Contour2".into()));
        st.settle();
        assert_eq!(
            camcraft_app::setup_stock::effective(&st.world, "Second"),
            Some(camcraft_app::setup_stock::StockSource::FromPrevious),
        );
        // The block top is at z30. Isolate the program check from the
        // cached generator findings: one cut into the solid, one in air.
        for (name, x, z) in [("Contour1", 15.0, 25.0), ("Contour2", 45.0, 34.0)] {
            let e = model::find_by_name(&st.world, name).expect("operation");
            let mut op = model::operation_of(&st.world, &e).expect("operation parameters");
            let path = ClPath::new(vec![Move::new(
                MoveKind::Feed,
                Point3::new(x, 30.0, 42.0),
                Point3::new(x, 30.0, z),
                Some(100.0),
            )]);
            // Generation stamps the path of any predecessor that cut the
            // arriving stock, so stamp against the fixture's own inputs.
            op.stamp = Some(camcraft_app::operation::op_stamp(&st.world, &op, name).expect("current fixture stamp"));
            e.entity_view(&st.world).set(op);
            e.entity_view(&st.world).set(Toolpath::new(path, Vec::new()));
        }
        st.doc_version += 1;
    }
    h.run_steps(3);
    let rows = rows_of(&h);
    let st = &h.state().state;
    let row = rows.iter().find(|r| r.cause.contains("gouge: program cuts below"))
        .unwrap_or_else(|| panic!("program gouge issue: {:?}; {rows:?}", camcraft_app::posting::sim_clause(&st.world)));
    assert_eq!(row.fix, Fix::Open("Contour1".into()), "{row:?}");
    assert!(row.cause.contains(attribution), "{row:?}");
    assert_eq!(camcraft_app::setup::active(&st.world).as_deref(), Some("Second"));
    assert_eq!(st.pane_target(), UiTarget::Operation("Contour2".into()));

    open_card(&mut h);
    h.query_by_role_and_label(egui::accesskit::Role::DisclosureTriangle, &row.cause)
        .expect("the Issues row carries the full attribution")
        .click();
    h.run_steps(3);
    assert!(painted(&h).iter().any(|(text, _)| text.contains(attribution)), "the Issues details show the earlier setup");
    h.get_by_label("Show warnings").click();
    h.run_steps(3);
    let st = &h.state().state;
    assert_eq!(st.pane_target(), UiTarget::Operation("Contour1".into()));
    assert_eq!(st.selected_names(), ["Contour1"]);
    assert_eq!(camcraft_app::setup::active(&st.world).as_deref(), Some("Second"));

    let path = std::env::temp_dir().join(format!("camcraft-6545-gouge-{}.nc", std::process::id()));
    assert!(!path.exists());
    h.state_mut().state.pending.push_back(CommandKind::PostProgramFile(path.clone()));
    h.run_steps(3);
    assert!(!path.exists(), "a refused post writes no program");
    let state = &h.state().state;
    let reason = state.post_refusal.as_ref().unwrap_or_else(|| panic!("post refusal: {}", state.status)).reason.clone();
    assert!(reason.contains(attribution), "{reason}");
    h.get_by_label("Show refusal").click();
    h.run_steps(3);
    let said = crate::egui_app::post_refusal::words::shop_text(&reason);
    assert!(h.query_by_label(&said).is_some(), "Details shows the reason: {said}");
    assert!(h.query_by_label(&reason).is_none(), "the words of the gate are folded");
    h.get_by_label("Gate report").click();
    h.run_steps(2);
    assert!(h.query_by_label(&reason).is_some(), "the exact gated text is in the report: {reason}");
    h.get_by_label("OK").click();
    h.run_steps(3);

    h.state_mut().state.pending.push_back(CommandKind::SuppressOperation { name: "Contour1".into(), suppressed: true });
    h.run_steps(3);
    assert!(!rows_of(&h).iter().any(|r| r.cause.starts_with("The post gate refuses: gouge")));
    h.state_mut().state.pending.push_back(CommandKind::Undo);
    h.run_steps(3);
    assert!(rows_of(&h).iter().any(|r| r.fix == Fix::Open("Contour1".into()) && r.cause.contains("gouge: program cuts below")));
    h.state_mut().state.pending.push_back(CommandKind::Redo);
    h.run_steps(3);
    assert!(!rows_of(&h).iter().any(|r| r.cause.starts_with("The post gate refuses: gouge")));
    assert!(rows_of(&h).iter().any(|r| r.fix == Fix::ShowRefusal && r.cause.contains("The document has changed since.")));
}

/// Move the generated `Contour1` path 4 mm sideways into the part, and
/// store it with no warning, so the per-operation laws say nothing.
fn move_into_part(h: &mut H) {
    {
        let w = &h.state().state.world;
        let e = model::find_by_name(w, "Contour1").expect("op");
        let tp = model::toolpath_of(w, &e).expect("generated");
        let mut path = tp.path.clone();
        for m in &mut path.moves {
            m.from.x += 4.0;
            m.to.x += 4.0;
            if let Some(a) = &mut m.arc {
                a.center.x += 4.0;
            }
        }
        e.entity_view(w).set(camcraft_app::schema::Toolpath::new(path, Vec::new()));
    }
    h.state_mut().state.doc_version += 1;
}
