//! #6370: the Drill Geometry tab shows the selected-hole count with Detect
//! holes beside it, and a depth summary (floor, break-through basis, point
//! extension, deepest tip Z) whose tip Z is the one the generator posts. On
//! the public part `testdata/models/hole_on_pocket_wall.step`.
//! Optional page renders for PR evidence: `CAMCRAFT_DRILL_SUMMARY_EVIDENCE_DIR`.
//! Provenance: our own page law; no vendor material consulted.

use egui_kittest::kittest::Queryable;

use camcraft_app::commands::{AddTool, CreateOperation};
use camcraft_app::model;
use camcraft_app::operation::{self, KindInfo, OpParams, SrcRef};

use crate::egui_app::dialog_tests::{face, page};
use crate::frame_cache::drill_tip_cache::{TipInput, lines, tip_summary};
use crate::egui_app::holes_page::summary;
use crate::egui_app::op_tabs::SEC_GEO;
use crate::egui_app::test_harness::Harness;
use crate::state::{CommandKind, State, UiTarget};
use super::kind;

const PART: &str = "hole_on_pocket_wall";

fn drill_page() -> Harness<'static, State> {
    let mut st = State::new();
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/models/hole_on_pocket_wall.step");
    st.pending.push_back(CommandKind::ImportFile(path));
    st.settle();
    for (name, tool) in camcraft_app::tools::catalog() {
        st.history.execute(&st.world, AddTool::new(&st.world, name, tool).expect("tool"));
    }
    let tool = operation::tool_gate::fitting_tools(&st.world, &KindInfo::ALL[kind("Drill")]).into_iter().find(|t| t == "DR-0600").expect("DR-0600 fits a drill");
    let mut params = crate::operations::retype(&face(), kind("Drill"));
    if let OpParams::Drill { holes, .. } = &mut params {
        holes.clear();
    }
    let op = CreateOperation::new(&st.world, "Op", &tool, SrcRef::Entity(PART.into()), params).expect("operation");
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

fn evidence(h: &mut Harness<'static, State>, name: &str) {
    if let Some(dir) = std::env::var_os("CAMCRAFT_DRILL_SUMMARY_EVIDENCE_DIR") {
        let _gpu = crate::headless_gpu::gpu_guard();
        if let Ok(img) = h.render() {
            let _ = img.save(std::path::PathBuf::from(dir).join(format!("{name}.png")));
        }
    }
}

#[test]
fn an_empty_drill_shows_a_zero_count_and_one_detect_holes_beside_it() {
    let mut h = drill_page();
    evidence(&mut h, "empty");
    assert!(h.query_by_label(&summary::count_text(0)).is_some(), "count of an empty list");
    assert_eq!(h.query_all_by_label("Detect holes").count(), 1, "one Detect holes");
    assert!(h.query_by_label_contains("Deepest tip Z").is_none(), "no summary without holes");
}

fn draft(h: &mut Harness<'static, State>) -> (Vec<camcraft_app::drilling::Hole>, camcraft_app::schema::Operation) {
    let st = h.state();
    let op = model::find_by_name(&st.world, "Op").and_then(|e| model::operation_of(&st.world, &e)).expect("Op");
    // The page draws the draft, so the draft is what the summary reads.
    let op = camcraft_app::schema::Operation { params: st.op_ui.params.clone(), ..op };
    let OpParams::Drill { holes, .. } = &op.params else { panic!("a drill") };
    (holes.clone(), op)
}

#[test]
fn detect_fills_the_count_and_the_summary_tip_is_the_posted_one() {
    let mut h = drill_page();
    // The page's Detect holes button calls this one state entry.
    h.state_mut().detect_holes("Op");
    h.state_mut().drain_actions();
    h.run();
    evidence(&mut h, "detected");
    let (holes, op) = draft(&mut h);
    assert!(!holes.is_empty(), "the part has a hole; status {:?}", h.state().status);
    assert!(h.query_by_label(&summary::count_text(holes.len())).is_some(), "the count is the list length");
    let st = h.state();
    let (path, _) = operation::generate(&st.world, &op, "Op").expect("the drill generates");
    let note = path.notes.iter().find(|n| n.contains("the deepest to Z")).cloned().expect("the generator says its deepest tip");
    let said = note.rsplit("the deepest to Z").next().unwrap_or("").trim().to_owned();
    assert!(h.query_by_label(&format!("Deepest tip Z {said}")).is_some(), "the page shows the posted tip Z {said}");
    assert_eq!(said, "-2.803", "the public fixture, 6 mm 118 deg drill, 1 mm break-through from the full diameter");
}

/// The page after `edit` changed the draft of the fixture hole.
fn shown(edit: impl FnOnce(&mut State)) -> Harness<'static, State> {
    let mut h = drill_page();
    h.state_mut().detect_holes("Op");
    h.state_mut().drain_actions();
    edit(h.state_mut());
    h.run_steps(3);
    h
}

/// `Some(tip line shown)` when the page shows a deepest tip, else `None`.
fn tip_line(h: &Harness<'static, State>, want: &str) -> Option<bool> {
    let any = h.query_by_label_contains("Deepest tip Z").is_some();
    any.then(|| h.query_by_label(want).is_some())
}

/// The draft's inputs, for a failure message.
fn draft_of(h: &Harness<'static, State>) -> String {
    match &h.state().op_ui.params {
        OpParams::Drill { cycle, bottom_z, cross, holes, .. } => format!("{cycle:?} {bottom_z:?} cross {} holes {}", cross.len(), holes.len()),
        _ => String::new(),
    }
}

/// Store `edit`'s change of the draft as the operation's params (the page
/// reads the draft; a stored change is the way the page itself would apply it).
fn set_params(st: &mut State, edit: impl FnOnce(&mut OpParams)) {
    let mut params = st.op_ui.params.clone();
    edit(&mut params);
    st.pending.push_back(CommandKind::DetectedHoles { name: "Op".into(), params, notes: Vec::new() });
    st.drain_actions();
    st.sync_ops_ui();
}

fn drill_of(p: &mut OpParams) -> (&mut Vec<camcraft_app::drilling::Hole>, &mut camcraft_app::drilling::CycleChoice, &mut Option<operation::Height>, &mut Vec<camcraft_app::drilling::CrossHole>) {
    let OpParams::Drill { holes, cycle, bottom_z, cross, .. } = p else { panic!("a drill") };
    (holes, cycle, bottom_z, cross)
}

/// The page wiring of each input: Spot, a stated Bottom, a lathe, a radial hole
/// and a blind hole deeper than the through tip.
#[test]
fn the_page_shows_only_depths_the_program_cuts() {
    let h = shown(|_| {});
    assert_eq!(tip_line(&h, "Deepest tip Z -2.803"), Some(true), "the mill, Auto cycle");
    let h = shown(|st| set_params(st, |p| *drill_of(p).1 = camcraft_app::drilling::CycleChoice::Spot));
    assert_eq!(tip_line(&h, ""), None, "Spot stops at the entry dimple; {}", draft_of(&h));
    let h = shown(|st| set_params(st, |p| *drill_of(p).2 = Some(operation::Height::fixed(-4.0))));
    assert_eq!(tip_line(&h, ""), None, "a stated Bottom sets the depth");
    let h = shown(|st| {
        let load = camcraft_app::commands::LoadMachine::new(
            &st.world,
            "lathe.mch".to_owned(),
            Some(camcraft_app::machine::Machine { kind: Some("lathe".into()), ..Default::default() }),
        )
        .expect("lathe machine");
        st.history.execute(&st.world, load);
    });
    // #7909: the height rows claim no work offset on a lathe: world Z, said so.
    assert!(h.query_by_label("Deepest tip world Z -1.000").is_some(), "a lathe measures to the tip");
    let radial = camcraft_app::drilling::CrossHole {
        origin: camcraft_app::geometry::Point3::new(0.0, 0.0, 0.0),
        dir: camcraft_app::geometry::Point3::new(1.0, 0.0, 0.0),
        radius: 3.0,
        entry_d: 0.0,
        floor_d: -5.0,
        through: false,
    };
    let h = shown(|st| set_params(st, |p| drill_of(p).3.push(radial)));
    assert_eq!(tip_line(&h, ""), None, "a mixed list is refused at generate, so no summary");
    let h = shown(|st| {
        set_params(st, |p| {
            let mut deep = drill_of(p).0[0];
            deep.through = false;
            deep.floor_z = -10.0;
            deep.xy.x += 20.0;
            drill_of(p).0.push(deep);
        })
    });
    assert_eq!(tip_line(&h, "Deepest tip Z -10.000"), Some(true), "the program drills the blind hole to its floor");
}

/// The cache holds on a still frame and builds again when an input changes.
#[test]
fn the_summary_is_built_once_for_a_still_page_and_again_when_an_input_changes() {
    let mut h = drill_page();
    h.state_mut().detect_holes("Op");
    h.state_mut().drain_actions();
    h.run();
    let once = h.state().frame_cache.drill_tip.builds();
    for _ in 0..5 {
        h.run();
    }
    assert_eq!(h.state().frame_cache.drill_tip.builds(), once, "a still frame builds nothing");
    set_params(h.state_mut(), |p| *drill_of(p).1 = camcraft_app::drilling::CycleChoice::Drill);
    h.run();
    assert_eq!(h.state().frame_cache.drill_tip.builds(), once + 1, "a changed cycle builds once");
    h.run();
    assert_eq!(h.state().frame_cache.drill_tip.builds(), once + 1);
}

/// Hostile inputs: no summary where the program's depth is not this rule, and
/// a non-finite break-through never gives a non-finite tip.
#[test]
fn the_summary_is_refused_where_no_through_depth_is_known() {
    use camcraft_app::drilling::{BreakThroughFrom, CycleChoice, Hole};
    let (_, tool) = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == "DR-0600").expect("DR-0600");
    let hole = |through: bool, floor: f64| Hole { xy: camcraft_app::geo2d::Point2::new(0.0, 0.0), radius: 3.0, entry_z: 0.0, floor_z: floor, through, stepped: false };
    let from = BreakThroughFrom::FullDiameter;
    let go = |holes: &[Hole], bottom: bool, lathe: bool, t: Option<&camcraft_app::tools::Tool>, run: Option<f64>, f, cycle| {
        tip_summary(&TipInput { holes, cross_empty: true, bottom_set: bottom, lathe, cycle, tool: t, break_through: run, from: f })
    };
    let auto = CycleChoice::Auto;
    let through = [hole(true, 0.0)];
    let s = go(&through, false, false, Some(&tool), Some(1.0), from, auto).expect("through hole");
    assert!((s.point - 1.803).abs() < 1e-3 && (s.tip_z + 2.803).abs() < 1e-3, "{s:?}");
    let tip = go(&through, false, false, Some(&tool), Some(1.0), BreakThroughFrom::Tip, auto).expect("tip");
    assert!(tip.point.abs() < 1e-9 && (tip.tip_z + 1.0).abs() < 1e-9, "{tip:?}");
    assert_eq!(go(&through, false, true, Some(&tool), Some(1.0), from, auto), Some(tip), "a lathe measures to the tip");
    let stated = go(&through, false, true, Some(&tool), Some(5.0), from, auto).expect("a lathe");
    assert!((stated.tip_z + 1.0).abs() < 1e-9, "a lathe ignores a stated run (the generator refuses it): {stated:?}");
    assert!(go(&through, true, false, Some(&tool), None, from, auto).is_none(), "a stated Bottom sets the depth");
    assert!(go(&through, false, false, Some(&tool), None, from, CycleChoice::Spot).is_none(), "Spot stops at the entry dimple");
    // #897, #5776: so do Spot to a diameter and Auto with a chamfer mill.
    let to = CycleChoice::SpotTo { mouth_um: 4000 };
    for t in [Some(&tool), None] {
        assert!(go(&[hole(false, -5.0)], false, false, t, None, from, to).is_none(), "the point sets the depth");
    }
    let head = camcraft_app::tools::Tool { kind: camcraft_app::tools::ToolKind::Taper, tip_angle: 90.0, ..tool.clone() };
    assert!(go(&through, false, false, Some(&head), None, from, auto).is_none(), "a chamfer mill spots on Auto");
    let radial = tip_summary(&TipInput { holes: &through, cross_empty: false, bottom_set: false, lathe: false, cycle: auto, tool: Some(&tool), break_through: None, from });
    assert!(radial.is_none(), "a mixed list is refused at generate");
    assert!(go(&[], false, false, Some(&tool), None, from, auto).is_none(), "an empty list");
    assert!(go(&through, false, false, None, None, from, auto).is_none(), "a through hole with an unknown tool");
    assert!(go(&[hole(true, f64::NAN)], false, false, Some(&tool), None, from, auto).is_none(), "a non-finite floor");
    let nan = go(&through, false, false, Some(&tool), Some(f64::NAN), from, auto).expect("a NaN run reads as none");
    assert!(nan.tip_z.is_finite() && nan.run == 0.0, "{nan:?}");
    let two = [hole(true, -2.0), hole(true, -8.0)];
    assert_eq!(go(&two, false, false, Some(&tool), Some(1.0), from, auto).map(|s| s.floor_z), Some(-8.0), "the deepest hole");
    // Mixed: a through hole at -2 (tip -3.803) and a blind hole at -10: the program drills to -10.
    let mixed = go(&[hole(true, -2.0), hole(false, -10.0)], false, false, Some(&tool), Some(1.0), from, auto).expect("mixed");
    assert!((mixed.tip_z + 10.0).abs() < 1e-9 && !mixed.through, "{mixed:?}");
    let blind_only = go(&[hole(false, -5.0)], false, false, None, None, from, auto).expect("a blind hole needs no tool");
    assert!((blind_only.tip_z + 5.0).abs() < 1e-9, "{blind_only:?}");
    assert!(lines(&mixed, camcraft_app::units::Unit::Millimeters, &Some).detail.contains("blind"), "the blind hole is said");
}
