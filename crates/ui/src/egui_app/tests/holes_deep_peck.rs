//! #4095: the Drill page's "Deep-hole pecking" group: drawn for the Deep cycle only (or while it
//! is on), folded by default, its header switch writes the group into the page draft with its
//! seeds, and turning the switch off writes none back. Every value of the draft then edits through
//! the operation command, which refuses by name what makes no chain.
use super::*;
use camcraft_app::cl::DeepPeck;
use camcraft_app::drilling::CycleChoice;

fn page() -> Harness<'static, ShellUi> {
    let mut h = Harness::builder()
        .with_size(Vec2::new(1600.0, 1100.0))
        .build_ui_state(frame, ShellUi::seeded());
    let st = &mut h.state_mut().state;
    rack(st, &["DR-0400"]);
    let index = camcraft_app::operation::ALL_LABELS.iter().position(|s| *s == "Drill").unwrap();
    st.pending.push_back(CommandKind::CreateOperation {
        name: "Drill".into(),
        tool: "DR-0400".into(),
        src: SrcRef::Stock,
        params: crate::operations::quick_params(index),
    });
    st.drain_actions();
    crate::actions::target(st, UiTarget::Operation("Drill".into()));
    st.op_tab = super::super::op_tabs::SEC_PASSES;
    h.run_steps(3);
    h
}

fn set_cycle(h: &mut Harness<'static, ShellUi>, c: CycleChoice) {
    if let OpParams::Drill { cycle, .. } = &mut h.state_mut().state.op_ui.params {
        *cycle = c;
    }
    h.run_steps(3);
}

fn group(h: &Harness<'static, ShellUi>) -> Option<DeepPeck> {
    match &h.state().state.op_ui.params {
        OpParams::Drill { deep_peck, .. } => *deep_peck,
        _ => panic!("a Drill page"),
    }
}

const TITLE: &str = super::super::holes_page::deep_peck::TITLE;

#[test]
fn the_group_shows_for_the_deep_cycle_only_folded_and_off() {
    let _g = snapshot_guard();
    let mut h = page();
    assert!(h.query_by_label(TITLE).is_none(), "Auto: no group; {:?}", structural::painted(&h));
    set_cycle(&mut h, CycleChoice::Drill);
    assert!(h.query_by_label(TITLE).is_none(), "Drill: no group");
    set_cycle(&mut h, CycleChoice::Deep);
    assert!(h.query_by_label(TITLE).is_some(), "Deep: the group; {:?}", structural::painted(&h));
    assert_eq!(group(&h), None, "off by default");
    assert!(h.query_by_label("Decrement per peck").is_none(), "folded by default");
}

#[test]
fn the_pre_positioning_row_asks_the_seed_law_and_seeds_200_mm_per_min() {
    // #6888: the row's number comes from the app's law, for its own kind and field.
    use camcraft_app::operation::{AutoField, OpType};
    let _g = snapshot_guard();
    let mut h = page();
    set_cycle(&mut h, CycleChoice::Deep);
    if let OpParams::Drill { deep_peck, .. } = &mut h.state_mut().state.op_ui.params {
        *deep_peck = Some(super::super::holes_page::deep_peck::SEED);
    }
    h.run_steps(3);
    if h.query_by_label("Decrement per peck").is_none() {
        h.get_by_label(TITLE).click();
        h.run_steps(3);
    }
    super::super::layout::auto_probe::start();
    h.run_steps(1);
    let rows = super::super::layout::auto_probe::take();
    let seed = &rows.iter().find(|(l, _)| l == "Pre-positioning feed").expect("the row is drawn").1;
    assert_eq!((seed.kind(), seed.field()), (OpType::Drill, AutoField::PrepositionFeed));
    assert_eq!(seed.number().ok(), Some(200.0));
}

#[test]
fn the_header_switch_writes_the_seeds_and_off_writes_none() {
    let _g = snapshot_guard();
    let mut h = page();
    set_cycle(&mut h, CycleChoice::Deep);
    h.get_by_role_and_label(egui::accesskit::Role::CheckBox, &format!("Use {TITLE}")).click();
    h.run_steps(3);
    assert_eq!(group(&h), Some(super::super::holes_page::deep_peck::SEED), "on: the seeds");
    // The group stays drawn while it is on, even if the cycle is moved off Deep.
    set_cycle(&mut h, CycleChoice::Drill);
    assert!(h.query_by_label(TITLE).is_some(), "on: it can still be turned off");
    h.get_by_role_and_label(egui::accesskit::Role::CheckBox, &format!("Use {TITLE}")).click();
    h.run_steps(3);
    assert_eq!(group(&h), None, "off: nothing is kept");
}
