//! #4585: the holding tabs on the Passes tab of the Plasma, Laser and
//! Waterjet Profile pages - the same rows on each: the switch, the
//! width, the automatic tabs by count or by spacing, the manual
//! positions and the per-contour overrides; the buttons edit the draft.
//! Provenance: our own tests over our own page.

use crate::state::State;
use camcraft_app::operation::{JetTabsOp, OpParams, OpType, TabOverrideOp};
use camcraft_app::waterjet::AutoTabs;
use egui::Vec2;
use egui_kittest::{kittest::Queryable, Harness};

fn tabs_of(p: &mut OpParams) -> &mut Option<JetTabsOp> {
    match p {
        OpParams::PlasmaProfile(op) => &mut op.tabs,
        OpParams::WaterjetProfile(op) => &mut op.tabs,
        OpParams::LaserProfile(op) => &mut op.tabs,
        _ => panic!("not a sheet profile"),
    }
}

fn page(kind: OpType, tabs: Option<JetTabsOp>) -> Harness<'static, State> {
    let mut state = State::new();
    state.op_ui.params = crate::operations::quick_params(kind.ordinal());
    *tabs_of(&mut state.op_ui.params) = tabs;
    Harness::builder()
        .with_size(Vec2::new(900.0, 1400.0))
        .build_ui_state(move |ui, state: &mut State| super::params_page::params_fields(ui, state, super::op_tabs::SEC_PASSES), state)
}

fn press(h: &mut Harness<'static, State>, label: &str) {
    h.get_by_label(label).scroll_to_me();
    h.run_steps(3);
    h.get_by_label(label).click();
    h.run_steps(3);
}

fn draft(h: &mut Harness<'static, State>) -> Option<JetTabsOp> {
    tabs_of(&mut h.state_mut().op_ui.params).clone()
}

const KINDS: [OpType; 3] = [OpType::PlasmaProfile, OpType::WaterjetProfile, OpType::LaserProfile];

#[test]
fn each_sheet_profile_page_shows_the_tab_switch_and_no_tab_rows_when_off() {
    for kind in KINDS {
        let mut h = page(kind, None);
        h.run();
        assert!(h.query_by_label("Hold with tabs").is_some(), "{kind:?} has the switch");
        for label in ["Tab width", "Automatic tabs", "Add tab position", "Add contour override"] {
            assert!(h.query_by_label(label).is_none(), "{kind:?}: {label} shows only with tabs on");
        }
    }
}

#[test]
fn each_sheet_profile_page_shows_the_automatic_and_override_rows() {
    let tabs = JetTabsOp {
        count: 1,
        width: 2.0,
        at: vec![[10.0, 0.0]],
        auto: Some(AutoTabs::Count(4)),
        overrides: vec![TabOverrideOp { near: [5.0, 5.0], auto: Some(AutoTabs::Spacing(80.0)) }],
        suppress: vec![[50.0, 0.0]],
        start_offset: 12.0,
    };
    for kind in KINDS {
        let mut h = page(kind, Some(tabs.clone()));
        h.run();
        for label in [
            "Tab width",
            "Automatic tabs",
            "Automatic tabs count",
            "Tab 1 X",
            "Tab 1 Y",
            "Remove tab position 1",
            "Add tab position",
            "Contour 1 X",
            "Contour 1 Y",
            "Contour 1 tabs",
            "Contour 1 tabs spacing",
            "Remove contour override 1",
            "Add contour override",
            "Suppressed tab 1 X",
            "Suppressed tab 1 Y",
            "Remove suppressed tab 1",
            "Suppress an automatic tab",
            "Automatic tabs start offset",
        ] {
            assert!(h.query_by_label(label).is_some(), "{kind:?}: {label} is on the page");
        }
        assert!(h.query_by_label("Automatic tabs spacing").is_none(), "{kind:?}: a count shows no spacing row");
        assert_eq!(draft(&mut h), Some(tabs.clone()), "{kind:?}: drawing the page edits nothing");
    }
}

#[test]
fn the_tab_buttons_edit_the_plasma_draft() {
    let mut h = page(OpType::PlasmaProfile, None);
    h.run();
    press(&mut h, "Hold with tabs");
    let t = draft(&mut h).expect("tabs on");
    assert_eq!((t.count, t.at.len(), t.auto, t.overrides.len()), (1, 1, None, 0), "one manual tab to start");
    press(&mut h, "Add tab position");
    press(&mut h, "Add contour override");
    let t = draft(&mut h).expect("tabs on");
    assert_eq!((t.count, t.at.len(), t.overrides.len()), (2, 2, 1), "the count follows the positions");
    assert_eq!(t.overrides[0].auto, None, "a new override turns its contour's automatic tabs off");
    press(&mut h, "Remove contour override 1");
    press(&mut h, "Remove tab position 2");
    // The last manual position stays while no contour takes automatic tabs.
    press(&mut h, "Remove tab position 1");
    let t = draft(&mut h).expect("tabs on");
    assert_eq!((t.count, t.at.len(), t.overrides.len()), (1, 1, 0));
    press(&mut h, "Hold with tabs");
    assert_eq!(draft(&mut h), None, "the switch clears the tabs");
}

/// #5169: the suppressed automatic tabs show only with automatic tabs;
/// the buttons add and remove them in the draft, and the automatic tabs
/// turned off empty the list.
#[test]
fn the_suppressed_tab_rows_edit_the_draft_only_with_automatic_tabs() {
    let manual = JetTabsOp { count: 1, width: 2.0, at: vec![[10.0, 0.0]], ..JetTabsOp::default() };
    let mut h = page(OpType::PlasmaProfile, Some(manual));
    h.run();
    assert!(h.query_by_label("Suppress an automatic tab").is_none(), "no automatic tabs: nothing to suppress");
    let auto = JetTabsOp { width: 2.0, auto: Some(AutoTabs::Count(4)), ..JetTabsOp::default() };
    let mut h = page(OpType::PlasmaProfile, Some(auto));
    h.run();
    press(&mut h, "Suppress an automatic tab");
    press(&mut h, "Suppress an automatic tab");
    assert_eq!(draft(&mut h).expect("tabs on").suppress.len(), 2);
    press(&mut h, "Remove suppressed tab 2");
    assert_eq!(draft(&mut h).expect("tabs on").suppress, vec![[0.0, 0.0]]);
    let mut stale = draft(&mut h).expect("tabs on");
    stale.auto = None;
    stale.at = vec![[10.0, 0.0]];
    *tabs_of(&mut h.state_mut().op_ui.params) = Some(stale);
    h.run();
    assert!(draft(&mut h).expect("tabs on").suppress.is_empty(), "no automatic tabs: the list empties");
}

/// #5319: with tabs on, the Passes tab offers the viewport's tab pick as
/// a pick button under the tab rows; a press arms it (the button reads
/// as toggled on and names the stop), a second press stops it. With
/// tabs off there is nothing to pick and no button.
#[test]
fn each_sheet_profile_passes_tab_offers_pick_tabs_only_with_tabs_on() {
    use egui::accesskit::Toggled;
    use egui_kittest::kittest::NodeT;
    for kind in KINDS {
        let mut h = page(kind, None);
        h.state_mut().op_tab = super::op_tabs::SEC_PASSES;
        h.run();
        assert!(h.query_by_label("Pick tabs").is_none(), "{kind:?}: no tabs, no tab pick");
        let tabs = JetTabsOp { width: 2.0, auto: Some(AutoTabs::Count(4)), ..JetTabsOp::default() };
        let mut h = page(kind, Some(tabs));
        h.state_mut().op_tab = super::op_tabs::SEC_PASSES;
        h.run();
        assert_eq!(h.get_by_label("Pick tabs").accesskit_node().toggled(), Some(Toggled::False), "{kind:?}");
        press(&mut h, "Pick tabs");
        assert_eq!(h.get_by_label("Stop picking tabs").accesskit_node().toggled(), Some(Toggled::True), "{kind:?}: armed");
        press(&mut h, "Stop picking tabs");
        assert!(h.query_by_label("Pick tabs").is_some(), "{kind:?}: stopped");
    }
}
