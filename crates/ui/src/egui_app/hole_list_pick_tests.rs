//! #6098: the Drill, Bore and Thread Geometry tab's Pick holes. On the
//! public STEP part (`testdata/models/Milling-test.step`, one bore) and
//! the committed hole-work example plate (seven holes) a click on a
//! hole's round wall puts that one recognised hole in the list, a second
//! click takes it out, a click on no hole is refused by name, and each
//! landed pick is one undo step. The button is a toggle that a keyboard
//! reaches (AccessKit focus plus Enter).
//! Provenance: our own page law; no vendor material consulted.

use egui::accesskit::Toggled;
use egui_kittest::kittest::{NodeT, Queryable};

use camcraft_app::commands::{AddTool, CreateOperation};
use camcraft_app::drilling::Hole;
use camcraft_app::model;
use camcraft_app::operation::{self, KindInfo, OpParams, SrcRef};
use camcraft_app::pick::{FeaturePick, PickTarget};

use crate::egui_app::dialog_tests::{face, page};
use crate::egui_app::op_tabs::SEC_GEO;
use super::kind;
use crate::egui_app::test_harness::Harness;
use crate::hole_pick::{self, PICK_HOLES, STOP_PICKING};
use crate::state::{CommandKind, State, UiTarget};

const PART: &str = "Milling-test";
const PLATE: &str = "hole-work";

fn model_path(name: &str) -> std::path::PathBuf {
    let rel = if name == PART { "testdata/models/Milling-test.step" } else { "examples/catalog/2d/hole-work/model/hole-work.obj" };
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").join(rel)
}

/// A `label` operation "Op" on the imported part with an empty hole list,
/// opened on its Geometry tab.
fn part_page(label: &str) -> Harness<'static, State> {
    model_page(PART, label)
}

fn model_page(part: &str, label: &str) -> Harness<'static, State> {
    let mut st = State::new();
    st.pending.push_back(CommandKind::ImportFile(model_path(part)));
    st.settle();
    for (name, tool) in camcraft_app::tools::catalog() {
        st.history.execute(&st.world, AddTool::new(&st.world, name, tool).expect("tool"));
    }
    let tool = operation::tool_gate::fitting_tools(&st.world, &KindInfo::ALL[kind(label)]).last().cloned().expect("a tool for the kind");
    let mut params = crate::operations::retype(&face(), kind(label));
    if let OpParams::Drill { holes, .. } | OpParams::Bore { holes, .. } | OpParams::Thread { holes, .. } = &mut params {
        holes.clear();
    }
    let op = CreateOperation::new(&st.world, "Op", &tool, SrcRef::Entity(part.into()), params).expect("operation");
    st.history.execute(&st.world, op);
    st.pending.push_back(CommandKind::Select(Some("Op".into())));
    st.drain_actions();
    st.ui_target = UiTarget::Operation("Op".into());
    st.sync_ops_ui();
    st.op_tab = SEC_GEO;
    st.op_groups.show_only(st.op_ui.params.kind(), st.op_tab);
    st.properties_shown = true;
    st.panels_open.properties = true;
    let mut h = page(st);
    h.run();
    h
}

fn recognised(st: &State) -> Vec<Hole> {
    let op = model::find_by_name(&st.world, "Op").and_then(|e| model::operation_of(&st.world, &e)).expect("Op");
    operation::holes_of(&st.world, None, &op.src).expect("the part reads")
}

/// The stored list is the recognised one, to the project file's lattice.
fn same(a: &[Hole], b: &[Hole]) -> bool {
    let near = |x: f64, y: f64| (x - y).abs() <= 1e-6;
    a.len() == b.len()
        && a.iter().zip(b).all(|(p, q)| {
            near(p.xy.x, q.xy.x) && near(p.xy.y, q.xy.y) && near(p.radius, q.radius) && near(p.entry_z, q.entry_z) && near(p.floor_z, q.floor_z) && p.through == q.through
        })
}

fn stored(st: &State) -> Vec<Hole> {
    let op = model::find_by_name(&st.world, "Op").and_then(|e| model::operation_of(&st.world, &e)).expect("Op");
    match op.params {
        OpParams::Drill { holes, .. } | OpParams::Bore { holes, .. } | OpParams::Thread { holes, .. } => holes,
        _ => Vec::new(),
    }
}

fn hit(entity: &str, at: [f64; 3]) -> FeaturePick {
    FeaturePick { entity: entity.into(), target: PickTarget::Face { facet: 0, face: 0, sel: None }, at, surface: None }
}

fn wall(h: &Hole) -> [f64; 3] {
    [h.xy.x + h.radius, h.xy.y, 0.5 * (h.entry_z + h.floor_z)]
}

// Optional real page renders for PR evidence, never snapshot goldens.
fn evidence(h: &mut Harness<'static, State>, name: &str) {
    if let Some(dir) = std::env::var_os("CAMCRAFT_HOLE_PICK_EVIDENCE_DIR") {
        let _gpu = crate::headless_gpu::gpu_guard();
        if let Ok(img) = h.render() {
            let _ = img.save(std::path::PathBuf::from(dir).join(format!("{name}.png")));
        }
    }
}

fn click(h: &mut Harness<'static, State>, entity: &str, at: [f64; 3]) {
    hole_pick::take(h.state_mut(), &hit(entity, at));
    h.state_mut().drain_actions();
    h.run();
}

#[test]
fn a_wall_click_toggles_one_recognised_hole_and_each_pick_is_one_undo_step() {
    for (part, label) in [(PART, "Drill"), (PART, "Thread"), (PLATE, "Drill"), (PLATE, "Thread")] {
        let label_part = format!("{label} on {part}");
        let label = label_part.as_str();
        let mut h = model_page(part, label.split(' ').next().unwrap_or(label));
        let found = recognised(h.state());
        assert!(!found.is_empty(), "the part has holes");
        assert!(part == PART || found.len() > 1, "{label}: the plate has several holes");
        evidence(&mut h, &format!("{part}-{label}-idle").replace(' ', "-"));
        h.get_by_label(PICK_HOLES).click();
        h.run();
        assert!(hole_pick::collecting(h.state()), "{label}: the Geometry tab collects the click");
        assert_eq!(h.get_by_label(STOP_PICKING).accesskit_node().toggled(), Some(Toggled::True), "{label}: armed reads as on");
        for (i, hole) in found.iter().enumerate() {
            click(&mut h, part, wall(hole));
            assert_eq!(stored(h.state()).len(), i + 1, "{label}: {}", h.state().status);
            assert!(h.state().status.contains("added"), "{label}: {}", h.state().status);
        }
        assert!(same(&stored(h.state()), &found), "{label}: the picked holes are the recognised ones");
        h.run();
        evidence(&mut h, &format!("{part}-{label}-picked").replace(' ', "-"));
        let first = found[0];
        click(&mut h, part, wall(&first));
        assert!(h.state().status.contains("removed"), "{label}: {}", h.state().status);
        assert!(same(&stored(h.state()), &found[1..]), "{label}: a second click takes the hole out");
        let st = h.state_mut();
        st.history.undo(&st.world);
        assert!(same(&stored(h.state()), &found), "{label}: undo puts the removed hole back");
        let st = h.state_mut();
        st.history.undo(&st.world);
        assert_eq!(stored(h.state()).len(), found.len() - 1, "{label}: undo takes the last added hole out");
        let st = h.state_mut();
        st.history.redo(&st.world);
        assert!(same(&stored(h.state()), &found), "{label}: redo puts the added hole back");
    }
}

/// A pick never commits, and never drops, page edits that are not applied:
/// it is refused by name while the draft differs from the operation.
#[test]
fn a_pick_on_a_page_with_unapplied_edits_is_refused_and_commits_nothing() {
    let mut h = part_page("Drill");
    let found = recognised(h.state());
    let feed_of = |p: &OpParams| match p {
        OpParams::Drill { feed, .. } => *feed,
        _ => f64::NAN,
    };
    let stored_feed = {
        let st = h.state();
        let op = model::find_by_name(&st.world, "Op").and_then(|e| model::operation_of(&st.world, &e)).expect("Op");
        feed_of(&op.params)
    };
    h.get_by_label(PICK_HOLES).click();
    h.run();
    if let OpParams::Drill { feed, .. } = &mut h.state_mut().op_ui.params {
        *feed += 7.0;
    }
    click(&mut h, PART, wall(&found[0]));
    let st = h.state();
    assert!(st.status.contains("edits that are not applied"), "{}", st.status);
    assert!(stored(st).is_empty(), "no hole is stored");
    let op = model::find_by_name(&st.world, "Op").and_then(|e| model::operation_of(&st.world, &e)).expect("Op");
    assert_eq!(feed_of(&op.params), stored_feed, "the stored feed is unchanged");
    assert_eq!(feed_of(&st.op_ui.params), stored_feed + 7.0, "the typed feed stays on the page");
}

/// The viewport picks in the active setup's frame: when it aligns the part
/// differently from the operation's setup, the pick is refused by name.
#[test]
fn a_pick_across_a_different_setup_alignment_is_refused_by_name() {
    use camcraft_app::geometry::Point3;
    use camcraft_app::schema::Location;
    let mut h = part_page("Drill");
    let found = recognised(h.state());
    {
        let st = h.state_mut();
        st.pending.push_back(CommandKind::CreateSetup { name: None, datum_from: None });
        st.pending.push_back(CommandKind::CreateSetup { name: None, datum_from: None });
        st.drain_actions();
        let shifted = Location { pos: Point3::new(5.0, 0.0, 0.0), ..Default::default() };
        let align = camcraft_app::commands::AlignPartToSetup::new(&st.world, "Setup2", Some(shifted)).expect("align Setup2");
        st.history.execute(&st.world, align);
        st.pending.push_back(CommandKind::ActivateSetup(Some("Setup2".into())));
        st.drain_actions();
        st.op_ui.picks.holes = true;
    }
    click(&mut h, PART, wall(&found[0]));
    assert!(h.state().status.contains("activate this operation's setup"), "{}", h.state().status);
    assert!(stored(h.state()).is_empty(), "nothing is stored");
}

#[test]
fn a_click_on_no_hole_or_off_the_source_is_refused_by_name_and_changes_nothing() {
    for label in ["Drill", "Bore", "Thread"] {
        let mut h = part_page(label);
        let found = recognised(h.state());
        h.get_by_label(PICK_HOLES).click();
        h.run();
        let centre = [found[0].xy.x, found[0].xy.y, found[0].floor_z];
        click(&mut h, PART, centre);
        assert!(h.state().status.contains("on no round Z-axis hole"), "{label}: {}", h.state().status);
        click(&mut h, "Stock", wall(&found[0]));
        assert!(h.state().status.contains("not the source"), "{label}: {}", h.state().status);
        assert!(stored(h.state()).is_empty(), "{label}: a refusal stores nothing");
        // A Bore takes a hole only when its tool's ring makes it (#1556).
        click(&mut h, PART, wall(&found[0]));
        let st = h.state();
        assert!(st.status.starts_with(&format!("{label}:")), "{label}: {}", st.status);
        assert_eq!(stored(st).len(), usize::from(st.status.contains("added")), "{label}: {}", st.status);
    }
}

#[test]
fn the_pick_holes_button_is_reached_by_keyboard_and_shows_on_the_geometry_tab_only() {
    let mut h = part_page("Drill");
    h.get_by_label(PICK_HOLES).focus();
    h.run();
    h.key_press(egui::Key::Enter);
    h.run();
    assert!(h.state().op_ui.picks.holes, "Enter on the focused button arms the pick");
    h.get_by_label(STOP_PICKING).focus();
    h.run();
    h.key_press(egui::Key::Enter);
    h.run();
    assert!(!h.state().op_ui.picks.holes, "Enter again stops it");
    assert_eq!(h.get_by_label(PICK_HOLES).accesskit_node().toggled(), Some(Toggled::False));

    let mut other = part_page("Drill");
    hole_pick::arm(other.state_mut());
    other.state_mut().op_tab = crate::egui_app::op_tabs::SEC_HEIGHTS;
    let k = other.state().op_ui.params.kind();
    other.state_mut().op_groups.show_only(k, crate::egui_app::op_tabs::SEC_HEIGHTS);
    other.run();
    assert!(other.query_by_label(PICK_HOLES).is_none(), "no Pick holes off the Geometry tab");
    assert!(!other.state().op_ui.picks.holes, "leaving the Geometry tab stops the pick");

    // Another collector retires the hole pick (one collector at a time).
    let st = h.state_mut();
    hole_pick::arm(st);
    crate::start_exit_pick::arm(st, crate::start_exit_pick::StartExitRole::Start);
    assert!(!st.op_ui.picks.holes, "the start pick retires the hole pick");
}
