//! #1557: the hole kinds expose the stated allowance and the document unit.
use super::*;
use egui_kittest::kittest::NodeT;

fn page(kind: &str, unit: Unit) -> Harness<'static, ShellUi> {
    let mut h = Harness::builder()
        .with_size(Vec2::new(1600.0, 1100.0))
        .build_ui_state(frame, ShellUi::seeded());
    let st = &mut h.state_mut().state;
    if unit != Unit::Millimeters {
        st.pending.push_back(CommandKind::SetUnits(unit));
        st.drain_actions();
    }
    rack(st, &["DR-0400", "TM-0600-P125"]);
    let index = camcraft_app::operation::ALL_LABELS
        .iter()
        .position(|s| *s == kind)
        .unwrap();
    let tool = match kind {
        "Drill" => "DR-0400",
        "Thread" => "TM-0600-P125",
        _ => "EM-0600-4FL",
    };
    st.pending.push_back(CommandKind::CreateOperation {
        name: kind.into(),
        tool: tool.into(),
        src: SrcRef::Stock,
        params: crate::operations::quick_params(index),
    });
    st.drain_actions();
    crate::actions::target(st, UiTarget::Operation(kind.into()));
    st.op_tab = super::super::op_tabs::SEC_HEIGHTS;
    h.run_steps(3);
    h
}

fn allowance(params: &OpParams) -> Option<f64> {
    match params {
        OpParams::Drill { break_through, .. }
        | OpParams::Bore { break_through, .. }
        | OpParams::Thread { break_through, .. } => *break_through,
        _ => panic!("hole kind"),
    }
}

#[test]
fn hole_break_through_default_controls_and_document_units() {
    let _g = snapshot_guard();
    for kind in ["Drill", "Bore", "Thread"] {
        for (unit, derived, entered) in [
            (Unit::Millimeters, "1.000 mm", "1.0 mm"),
            (Unit::Inches, "0.03937 in", "0.0394 in"),
        ] {
            let mut h = page(kind, unit);
            assert_eq!(
                h.query_all_by_label("Break-through").count(),
                1,
                "{kind}; text {:?}",
                structural::painted(&h)
            );
            let toggle = h.get_by_role_and_label(egui::accesskit::Role::CheckBox, "Default");
            assert_eq!(
                toggle.accesskit_node().toggled(),
                Some(egui::accesskit::Toggled::True)
            );
            let expected = if kind == "Thread" {
                "one pitch"
            } else {
                derived
            };
            assert!(
                h.query_by_label(expected).is_some(),
                "{kind} default {expected}"
            );
            assert_eq!(allowance(&h.state().state.op_ui.params), None);
            toggle.click();
            h.run_steps(3);
            assert_eq!(
                allowance(&h.state().state.op_ui.params),
                Some(1.0),
                "{kind} default toggle states length"
            );
            let label_y = h.get_by_label("Break-through").rect().center().y;
            assert!(
                h.query_all_by_role(egui::accesskit::Role::SpinButton)
                    .any(|n| n.value().as_deref() == Some(entered)
                        && (n.rect().center().y - label_y).abs() < 15.0),
                "{kind} numeric allowance uses document units {entered}; values {:?}",
                h.query_all_by_role(egui::accesskit::Role::SpinButton)
                    .map(|n| n.value())
                    .collect::<Vec<_>>()
            );
            h.get_by_role_and_label(egui::accesskit::Role::CheckBox, "Default")
                .click();
            h.run_steps(3);
            assert_eq!(
                allowance(&h.state().state.op_ui.params),
                None,
                "{kind} restores kind default"
            );
            h.state_mut().state.op_tab = super::super::op_tabs::SEC_PASSES;
            h.run_steps(3);
            assert!(
                h.query_by_label("Break-through").is_none(),
                "{kind}: Heights only"
            );
        }
    }
}

#[test]
fn external_thread_has_no_hole_break_through_control() {
    let _g = snapshot_guard();
    let mut h = page("Thread", Unit::Millimeters);
    let OpParams::Thread { external, .. } = &mut h.state_mut().state.op_ui.params else {
        unreachable!()
    };
    *external = true;
    h.run_steps(3);
    assert!(h.query_by_label("Break-through").is_none());
}

#[test]
fn drill_break_through_from_defaults_to_full_diameter_and_switches_to_tip() {
    use camcraft_app::drilling::BreakThroughFrom;
    let _g = snapshot_guard();
    let mut h = page("Drill", Unit::Millimeters);
    let current = |h: &Harness<'static, ShellUi>| -> BreakThroughFrom {
        let OpParams::Drill { break_through_from, .. } = &h.state().state.op_ui.params else {
            panic!("drill params");
        };
        *break_through_from
    };
    assert_eq!(current(&h), BreakThroughFrom::FullDiameter);
    // #2528: the choice acts only on a through hole.
    set_holes(&mut h, vec![through_hole()]);
    assert_eq!(h.query_all_by_label("Break-through from").count(), 1);
    let combo = h.get_by_label("Break-through from");
    let y = combo.rect().center().y;
    let box_btn = h
        .query_all_by_role(egui::accesskit::Role::ComboBox)
        .find(|n| (n.rect().center().y - y).abs() < 15.0)
        .expect("Break-through from combo");
    box_btn.click();
    h.run_steps(2);
    h.get_by_label("Tip").click();
    h.run_steps(2);
    assert_eq!(current(&h), BreakThroughFrom::Tip);
}

fn through_hole() -> camcraft_app::drilling::Hole {
    camcraft_app::drilling::Hole {
        xy: camcraft_app::geo2d::Point2::new(0.0, 0.0),
        radius: 2.0,
        entry_z: 10.0,
        floor_z: 0.0,
        through: true,
        stepped: false,
    }
}

fn set_holes(h: &mut Harness<'static, ShellUi>, list: Vec<camcraft_app::drilling::Hole>) {
    let OpParams::Drill { holes, .. } = &mut h.state_mut().state.op_ui.params else {
        panic!("drill params");
    };
    *holes = list;
    h.run_steps(3);
}

/// #2528: the Break-through from choice is disabled, with the reason,
/// where it changes nothing: no through hole, a stated Bottom, a spot,
/// tap or ream cycle, and a lathe's axial drill.
#[test]
fn drill_break_through_from_is_disabled_where_it_has_no_effect() {
    use camcraft_app::drilling::CycleChoice as C;
    use super::super::holes_page::break_through_from_idle as idle;
    let through = [through_hole()];
    let blind = [camcraft_app::drilling::Hole { through: false, ..through_hole() }];
    let drill = catalog_tool("DR-0400");
    let d = Some(&drill);
    assert_eq!(idle(false, false, &through, &[], &C::Auto, d), None, "a through hole on a mill");
    assert_eq!(idle(false, false, &through, &[], &C::Peck, d), None);
    assert_eq!(idle(false, false, &through, &[], &C::Auto, None), None, "no tool: the choice stays live");
    assert!(idle(true, false, &through, &[], &C::Auto, d).is_some_and(|w| w.contains("lathe")));
    assert!(idle(false, true, &through, &[], &C::Auto, d).is_some_and(|w| w.contains("Bottom")));
    for c in [C::Spot, C::SpotTo { mouth_um: 4000 }, C::Tap, C::FloatingTap, C::ChipBreakTap, C::Ream] {
        assert!(idle(false, false, &through, &[], &c, d).is_some_and(|w| w.contains("spot, tap or ream")), "{c:?}");
    }
    assert!(idle(false, false, &blind, &[], &C::Auto, d).is_some_and(|w| w.contains("no hole in the list is through")));
    assert!(idle(false, false, &[], &[], &C::Auto, d).is_some());

    // On the page: disabled with the reason, enabled once a hole is through.
    let _g = snapshot_guard();
    let mut h = page("Drill", Unit::Millimeters);
    let disabled = |h: &Harness<'static, ShellUi>| {
        let y = h.get_by_label("Break-through from").rect().center().y;
        h.query_all_by_role(egui::accesskit::Role::ComboBox)
            .find(|n| (n.rect().center().y - y).abs() < 15.0)
            .expect("Break-through from combo")
            .accesskit_node()
            .is_disabled()
    };
    // The reason is the disabled row's hover text: hover the label.
    let hover_says = |h: &mut Harness<'static, ShellUi>, w: &str| {
        let at = h.get_by_role_and_label(egui::accesskit::Role::Label, "Break-through from").rect().center();
        h.input_mut().events.push(egui::Event::PointerMoved(at));
        h.run_steps(60);
        structural::painted(h).iter().any(|(t, _)| t.contains(w))
    };
    assert!(disabled(&h), "no hole yet: the combo is disabled");
    assert!(hover_says(&mut h, "no hole in the list is through"), "{:?}", structural::painted(&h));
    set_holes(&mut h, vec![through_hole()]);
    assert!(!disabled(&h), "a through hole: the combo is live");
    assert!(!hover_says(&mut h, "no hole in the list is through"), "{:?}", structural::painted(&h));
    assert!(hover_says(&mut h, "adds the drill point cone"), "{:?}", structural::painted(&h));
}

fn catalog_tool(name: &str) -> camcraft_app::tools::Tool {
    camcraft_app::tools::catalog()
        .into_iter()
        .find(|(n, _)| *n == name)
        .map(|(_, t)| t)
        .expect("catalog entry")
}

/// A drill with a flat bottom: a 180 degree tip has no point cone.
fn flat_drill() -> camcraft_app::tools::Tool {
    camcraft_app::tools::Tool { tip_angle: 180.0, ..catalog_tool("DR-0400") }
}

/// #2528 review: the choice is idle for each tool whose tip run it cannot
/// change. The rule is the generator's (`through_tip_run`), not the cycle
/// name: Auto with a tap, a boring bar or an end mill, and a 180 degree
/// drill on each drilling cycle, add no point cone. A refused tip angle
/// stays live.
#[test]
fn drill_break_through_from_is_idle_for_a_tool_without_a_point() {
    use camcraft_app::drilling::CycleChoice as C;
    use super::super::holes_page::break_through_from_idle as idle;
    let through = [through_hole()];
    let no_cone = |w: Option<&str>| w.is_some_and(|w| w.contains("no point cone"));
    for name in ["TAP-M6", "BR-1000", "EM-0600-4FL"] {
        let t = catalog_tool(name);
        assert!(no_cone(idle(false, false, &through, &[], &C::Auto, Some(&t))), "Auto with {name}");
    }
    let flat = flat_drill();
    for c in [C::Auto, C::Drill, C::Peck] {
        assert!(no_cone(idle(false, false, &through, &[], &c, Some(&flat))), "flat-bottom drill, {c:?}");
    }
    let bad = camcraft_app::tools::Tool { tip_angle: 0.0, ..catalog_tool("DR-0400") };
    assert_eq!(idle(false, false, &through, &[], &C::Auto, Some(&bad)), None, "a refused tip angle stays live");
}

/// #2528 review, on the page: Auto with a Tap tool, and Auto with a
/// flat end mill (a flat-bottom tool), show the combo disabled with the
/// reason. The twist drill shows it live.
#[test]
fn drill_break_through_from_page_disables_a_tap_and_a_flat_drill_on_auto() {
    let _g = snapshot_guard();
    let mut h = page("Drill", Unit::Millimeters);
    {
        let st = &mut h.state_mut().state;
        rack(st, &["TAP-M6"]);
        crate::actions::target(st, UiTarget::Operation("Drill".into()));
        st.op_tab = super::super::op_tabs::SEC_HEIGHTS;
    }
    h.run_steps(3);
    set_holes(&mut h, vec![through_hole()]);
    assert_eq!(h.state().state.op_ui.tool, "DR-0400");
    let OpParams::Drill { cycle, .. } = &h.state().state.op_ui.params else { panic!("drill params") };
    assert_eq!(*cycle, camcraft_app::drilling::CycleChoice::Auto, "the quick Drill starts on Auto");
    let disabled = |h: &Harness<'static, ShellUi>| {
        let y = h.get_by_label("Break-through from").rect().center().y;
        h.query_all_by_role(egui::accesskit::Role::ComboBox)
            .find(|n| (n.rect().center().y - y).abs() < 15.0)
            .expect("Break-through from combo")
            .accesskit_node()
            .is_disabled()
    };
    assert!(!disabled(&h), "a twist drill on Auto: the combo is live");
    // The seeded flat end mill stands for a flat-bottom drilling tool: the
    // tool check refuses a 180 degree Drill, so no document holds one.
    for tool in ["TAP-M6", "EM-0600-4FL"] {
        h.state_mut().state.op_ui.tool = tool.into();
        h.run_steps(3);
        assert!(disabled(&h), "Auto with {tool}: the combo is disabled");
        let at = h.get_by_role_and_label(egui::accesskit::Role::Label, "Break-through from").rect().center();
        h.input_mut().events.push(egui::Event::PointerMoved(at));
        h.run_steps(60);
        assert!(
            structural::painted(&h).iter().any(|(t, _)| t.contains("no point cone")),
            "{tool}: {:?}",
            structural::painted(&h)
        );
    }
}

#[test]
fn radial_break_through_from_is_enabled_and_switches_to_tip() {
    use camcraft_app::drilling::{BreakThroughFrom, CrossHole};
    use camcraft_app::geometry::Point3;
    let _g = snapshot_guard();
    let mut h = page("Drill", Unit::Millimeters);
    let OpParams::Drill { holes, cross, .. } = &mut h.state_mut().state.op_ui.params else {
        panic!("drill params");
    };
    holes.clear();
    *cross = vec![CrossHole {
        origin: Point3::new(20.0, 0.0, 0.0),
        dir: Point3::new(-1.0, 0.0, 0.0),
        radius: 2.0,
        entry_d: 0.0,
        floor_d: -40.0,
        through: true,
    }];
    h.run_steps(3);
    let at = h.get_by_role_and_label(egui::accesskit::Role::Label, "Break-through from").rect().center();
    h.input_mut().events.push(egui::Event::PointerMoved(at));
    h.run_steps(60);
    let y = h.get_by_label("Break-through from").rect().center().y;
    let control = h.query_all_by_role(egui::accesskit::Role::ComboBox)
        .find(|n| (n.rect().center().y - y).abs() < 15.0)
        .expect("Break-through from combo");
    assert!(!control.accesskit_node().is_disabled(), "a radial through hole uses the point choice");
    assert!(structural::painted(&h).iter().any(|(text, _)| text.contains("Axial and radial through holes")), "the help describes the radial through depth");
    control.click();
    h.run_steps(2);
    h.get_by_label("Tip").click();
    h.run_steps(2);
    let OpParams::Drill { break_through_from, .. } = &h.state().state.op_ui.params else {
        panic!("drill params");
    };
    assert_eq!(*break_through_from, BreakThroughFrom::Tip);
}

// #6370: the Drill Geometry tab at 1280x720 (optional evidence renders: CAMCRAFT_DRILL_SUMMARY_EVIDENCE_DIR).
fn drill_shell(detect: bool) -> Harness<'static, ShellUi> {
    let mut h = Harness::builder().with_size(Vec2::new(1280.0, 720.0)).build_ui_state(frame, ShellUi::blank());
    let st = &mut h.state_mut().state;
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/models/hole_on_pocket_wall.step");
    st.pending.push_back(CommandKind::ImportFile(path));
    st.settle();
    for (name, tool) in camcraft_app::tools::catalog() {
        st.history.execute(&st.world, camcraft_app::commands::AddTool::new(&st.world, name, tool).expect("tool"));
    }
    let drill = camcraft_app::operation::KindInfo::ALL.iter().position(|k| k.label == "Drill").expect("Drill");
    let mut params = crate::operations::retype(&crate::egui_app::dialog_tests::face(), drill);
    if let OpParams::Drill { holes, .. } = &mut params {
        holes.clear();
    }
    let op = camcraft_app::commands::CreateOperation::new(&st.world, "Op", "DR-0600", SrcRef::Entity("hole_on_pocket_wall".into()), params).expect("operation");
    st.history.execute(&st.world, op);
    crate::actions::target(st, UiTarget::Operation("Op".into()));
    st.op_tab = super::super::op_tabs::SEC_GEO;
    if detect {
        st.detect_holes("Op");
        st.drain_actions();
    }
    h.run_steps(4);
    h
}

fn drill_evidence(h: &mut Harness<'static, ShellUi>, name: &str) {
    if let Some(dir) = std::env::var_os("CAMCRAFT_DRILL_SUMMARY_EVIDENCE_DIR") {
        let _gpu = crate::headless_gpu::gpu_guard();
        if let Ok(img) = h.render() {
            let _ = img.save(std::path::PathBuf::from(dir).join(format!("{name}.png")));
        }
    }
}

#[test]
fn the_drill_geometry_rows_fit_a_1280_by_720_window_empty_and_with_a_hole() {
    let _g = snapshot_guard();
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, Vec2::new(1280.0, 720.0));
    for (detect, name) in [(false, "fit-empty"), (true, "fit-detected")] {
        let mut h = drill_shell(detect);
        drill_evidence(&mut h, &format!("1280x720-{name}"));
        let shown = structural::painted(&h);
        let mut want = vec!["Detect holes".to_owned()];
        want.push(if detect { "Selected holes: 1".to_owned() } else { "Selected holes: 0".to_owned() });
        if detect {
            want.push("Deepest tip Z -2.803".to_owned());
        }
        for text in want {
            let n = h.query_by_label(&text).unwrap_or_else(|| panic!("{name}: no {text:?}; painted {shown:?}"));
            assert!(screen.contains_rect(n.rect()), "{name}: {text:?} at {:?} is off the 1280x720 screen", n.rect());
            // The fixed footer (Generate) must not cover it: the row is shown without a scroll.
            let footer = h.get_by_label("Generate").rect().top();
            assert!(n.rect().bottom() <= footer, "{name}: {text:?} (bottom {}) is under the footer (top {footer})", n.rect().bottom());
        }
    }
}
