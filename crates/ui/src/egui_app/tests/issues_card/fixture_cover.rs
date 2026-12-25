//! #6372: the Fixture check names the bodies it covered, and never more
//! than it judged: a check that did not run covers nothing, a setup with no
//! judged operation covers none of its bodies, and a model with no geometry
//! is named as not checked. The readout line and the Checks row show it.
//! Gate map: covers ui::egui_app::issues_card (fixture_cover, checks, checks_cache).
//! Provenance: our own tests over our own UI; no HSMWorks material.

use camcraft_app::commands::{AddTool, CreateOperation, CreateSetup, GenerateOperation, ImportModel, LoadMachine, SetStock, TagFixture};
use camcraft_app::geometry::{Mesh, Point3, cube};
use camcraft_app::machine::{AxisLimits, Machine};
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;

use crate::egui_app::issues_card::checks::{Check, Verdict};
use crate::egui_app::issues_card::fixture_cover::{Cover, Coverage};
use crate::state::State;
use egui_kittest::kittest::Queryable;

const TOOL: &str = "EM-0400-2FL";

/// A mill with a table, one faced operation, a clamp the face does not touch, and
/// (when `ghost`) a tagged model with no facets.
fn job(machine: bool, ghost: bool) -> State {
    let mut state = State::new();
    let (w, hist) = (&state.world, &mut state.history);
    hist.execute(w, SetStock::new(w, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, Location::default()).expect("stock"));
    let tool = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("tool");
    hist.execute(w, AddTool::new(w, TOOL, tool).expect("add tool"));
    if machine {
        let axis = |name: &str| AxisLimits { name: name.into(), travel: Some((-1000.0, 1000.0)), ..Default::default() };
        let mill = Machine { kind: Some("mill".into()), axes: vec![axis("X"), axis("Y"), axis("Z")], ..Default::default() };
        hist.execute(w, LoadMachine::new(w, "mill.mch".to_owned(), Some(mill)).expect("document machine"));
    }
    hist.execute(w, CreateSetup::new(w, None, None).expect("setup"));
    hist.execute(w, ImportModel::from_mesh("clamp", cube(Point3::new(100.0, 100.0, 0.0), Point3::new(110.0, 110.0, 10.0))));
    hist.execute(w, TagFixture::new(w, "clamp", None).expect("tag"));
    if ghost {
        hist.execute(w, ImportModel::from_mesh("ghost", Mesh::from_facets(Vec::new())));
        hist.execute(w, TagFixture::new(w, "ghost", None).expect("tag"));
    }
    let face = OpParams::Face {
        floor_stock: 0.0,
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
    };
    hist.execute(w, CreateOperation::new(w, "Face1", TOOL, SrcRef::Stock, face).expect("create"));
    hist.execute(w, GenerateOperation::new(w, "Face1").expect("generate"));
    state
}

fn read(state: &mut State) -> (Verdict, Cover, String) {
    let rows = state.check_rows();
    let verdict = rows.iter().find(|r| r.check == Check::Fixture).map(|r| r.verdict).expect("a Fixture row");
    let cover = &state.checks_cache.cover;
    (verdict, cover.cover(), cover.names_text())
}

#[test]
fn a_passed_check_names_each_body_it_judged() {
    let mut state = job(true, false);
    let (verdict, cover, names) = read(&mut state);
    assert_eq!(verdict, Verdict::Passed, "{names}");
    assert_eq!(cover, Cover { checked: 2, not_checked: 0 }, "the clamp and the table: {names}");
    assert!(names.contains("clamp") && names.contains("Machine/Table"), "{names}");
    assert_eq!(cover.short(), "2 bodies checked");
}

#[test]
fn a_model_with_no_geometry_is_named_as_not_checked() {
    let mut state = job(true, true);
    let (verdict, cover, names) = read(&mut state);
    assert_eq!(verdict, Verdict::Partial, "a skipped body is never a pass: {names}");
    assert_eq!(cover, Cover { checked: 2, not_checked: 1 }, "{names}");
    assert!(names.contains("Not checked: ghost (no geometry to read)"), "{names}");
    assert!(!names.split('\n').next().unwrap_or("").contains("ghost"), "the checked line never lists it: {names}");
    assert_eq!(cover.short(), "2 of 3 bodies checked");
}

#[test]
fn a_check_that_did_not_run_covers_no_body() {
    // No machine: the Fixture row did not run, so nothing was judged.
    let mut state = job(false, false);
    let (verdict, cover, names) = read(&mut state);
    assert_eq!(verdict, Verdict::DidNotRun);
    assert_eq!(cover.checked, 0, "{names}");
    assert_eq!(cover.not_checked, 1, "{names}");
    assert!(names.contains("Not checked: clamp (the check did not run)"), "{names}");
}

#[test]
fn a_setup_with_no_judged_operation_covers_none_of_its_bodies() {
    let mut state = job(true, false);
    // A second setup with a clamp of its own and no operation.
    let (w, hist) = (&state.world, &mut state.history);
    hist.execute(w, CreateSetup::new(w, None, None).expect("setup 2"));
    hist.execute(w, ImportModel::from_mesh("vise2", cube(Point3::new(200.0, 0.0, 0.0), Point3::new(210.0, 10.0, 10.0))));
    hist.execute(w, TagFixture::new(w, "vise2", Some("Setup2")).expect("tag"));
    let (_, cover, names) = read(&mut state);
    assert!(names.contains("Not checked: vise2 (no operation of its setup was judged)"), "{names}");
    assert!(cover.not_checked >= 1 && names.contains("Checked: "), "{names}");
}

#[test]
fn the_readout_line_shows_the_count_beside_the_verdict() {
    let mut state = job(true, true);
    let (v, cover, _) = read(&mut state);
    let t = crate::sim_readout::Tail { wcs: None, deepest: None, fixture: Some((v, cover)), unit: camcraft_app::units::Unit::Millimeters };
    assert_eq!(crate::sim_readout::tail_text(&t), "Fixture partly checked (2 of 3 bodies checked)");
}

/// The row text of the Fixture row of `state`.
fn fixture_row(state: &mut State) -> crate::egui_app::issues_card::checks::CheckRow {
    state.check_rows().into_iter().find(|r| r.check == Check::Fixture).expect("a Fixture row")
}

#[test]
fn a_partly_checked_row_names_the_body_and_the_reason_and_is_not_passed() {
    let mut state = job(true, true);
    let row = fixture_row(&mut state);
    assert_eq!(row.verdict, Verdict::Partial);
    assert_eq!(row.verdict.word(), "partly checked");
    assert_ne!(row.verdict.glyph(), Verdict::Passed.glyph(), "not the check mark");
    assert_eq!(row.cause, "Not checked: ghost (no geometry to read).");
    assert_eq!(crate::egui_app::issues_card::checks::label(&state.check_rows()), "Checks", "partly checked is not a failure");
}

#[test]
fn the_partial_cause_lists_skipped_bodies_in_one_sentence() {
    let coverage = Coverage {
        checked: vec!["Machine/Table".to_owned()],
        not_checked: vec![
            ("ghost".to_owned(), "no geometry to read"),
            ("vise2".to_owned(), "no operation of its setup was judged"),
        ],
    };
    assert_eq!(
        coverage.partial_cause().as_deref(),
        Some("Not checked: ghost (no geometry to read), vise2 (no operation of its setup was judged)."),
    );
}

#[test]
fn every_body_checked_still_reads_passed() {
    let mut state = job(true, false);
    let row = fixture_row(&mut state);
    assert_eq!(row.verdict, Verdict::Passed);
    assert_eq!(row.verdict.word(), "passed");
    let t = crate::sim_readout::Tail { wcs: None, deepest: None, fixture: Some((row.verdict, state.checks_cache.cover.cover())), unit: camcraft_app::units::Unit::Millimeters };
    assert_eq!(crate::sim_readout::tail_text(&t), "Fixture passed (2 bodies checked)");
}

#[test]
fn a_collision_with_a_skipped_body_stays_a_failure() {
    let mut state = job(true, true);
    // A clamp in the way of the faced path.
    let (w, hist) = (&state.world, &mut state.history);
    hist.execute(w, ImportModel::from_mesh("block", cube(Point3::new(-5.0, -5.0, 0.0), Point3::new(5.0, 5.0, 30.0))));
    hist.execute(w, TagFixture::new(w, "block", None).expect("tag"));
    hist.execute(w, GenerateOperation::new(w, "Face1").expect("generate"));
    let row = fixture_row(&mut state);
    assert_eq!(row.verdict, Verdict::Failed, "{}", row.cause);
}

#[test]
fn the_words_change_no_post_decision() {
    // The post gate reads the document, never the Checks cache: the same
    // hold with the partial row and with the ghost body removed from view.
    let mut state = job(true, true);
    assert_eq!(fixture_row(&mut state).verdict, Verdict::Partial);
    let partial = camcraft_app::posting::post_hold(&state.world, false);
    let mut full = job(true, false);
    assert_eq!(fixture_row(&mut full).verdict, Verdict::Passed);
    let passed = camcraft_app::posting::post_hold(&full.world, false);
    assert_eq!(partial, passed, "a skipped body neither blocks nor lifts the post");
}

/// #7058 (the short list's one case): the Checks tab names the housing gap
/// the source reports. This job's machine states no spindle body, and its
/// clamp is workholding, so `housing_gaps` holds one Body gap; the Collision
/// row names the unchecked housing and its operations, and never reads as
/// clear.
#[test]
fn the_collision_row_names_the_housing_gap_the_source_reports() {
    let mut state = job(true, false);
    let gaps = camcraft_app::fixture_housing::housing_gaps(&state.world);
    assert_eq!(gaps.len(), 1, "the source holds one Body gap: {gaps:?}");
    assert_eq!(gaps[0].0, camcraft_app::fixture_housing::HousingGap::Body, "{gaps:?}");
    let collision = state.check_rows().into_iter().find(|r| r.check == Check::Collision).expect("a Collision row");
    let line = camcraft_app::fixture_housing::housing_not_judged(&state.world).expect("the coverage line");
    assert!(
        collision.cause.contains(camcraft_app::fixture_housing::HOUSING_NOT_JUDGED) && collision.cause.contains("Face1"),
        "the collision row names the housing gap and its operation: {collision:?} (the source says: {line})"
    );
}

#[test]
fn the_checks_tab_paints_partly_checked_with_the_count_and_never_passed() {
    let mut h = super::super::pane_fold::harness();
    h.state_mut().state = job(true, true);
    h.run_steps(3);
    super::open_card(&mut h);
    h.get_by_label("Checks").click();
    h.run_steps(3);
    let texts: Vec<String> = super::super::structural::painted(&h).into_iter().map(|(t, _)| t).collect();
    assert!(texts.iter().any(|t| t.ends_with("partly checked")), "{texts:?}");
    assert!(texts.iter().any(|t| t == "(2 of 3 bodies checked)"), "{texts:?}");
    assert!(!texts.iter().any(|t| t.ends_with("\u{2714} passed") && t.contains("Fixture")), "{texts:?}");
}
