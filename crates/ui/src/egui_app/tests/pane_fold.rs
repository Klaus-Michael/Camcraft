//! #4483: docked panes fold. A side pane (Browser at the left, Properties
//! at the right) folds with the card's fold arrow to its header strip at
//! its own place and opens again with one click on that arrow (#5888, as
//! SolidCraft's panel host; the #5230 pill is gone); a stacked pane folds
//! natively to its tab bar. A fold survives a separator drag and a window
//! resize, rides the saved panel setups, and Reset layout clears it. A
//! setup from an older build loads with every pane unfolded. None of it
//! touches the command queue (layout is view state).
//! Gate map: covers ui::egui_app::workspace (fold, setups)
//! and fold_header (the state on the strip).
//! Provenance: our own tests, specced from the workspace seam and
//! the egui_kittest vendored sources; no HSMWorks material involved.

use camcraft_ui_kit::fold::CHIP_WIDTH;


use super::layout::leaf_rect;
use super::*;
use crate::state::{LayoutRequest, PanelSetupAsk};

pub(super) type H = Harness<'static, ShellUi>;

/// The plan's target screen (#4245): 1366 x 768.
pub(super) fn harness() -> H {
    let mut h = Harness::builder()
        .with_size(Vec2::new(1366.0, 768.0))
        .build_ui_state(frame, ShellUi::blank());
    h.run_steps(3);
    h
}

/// The width a pane takes (a folded card keeps it, #5888).
fn width(h: &H, tab: &Tab) -> f32 {
    leaf_rect(&h.state().dock, tab).map_or(0.0, |r| r.width())
}

/// Whether the card of `tab` shows as its header strip only (#5888).
fn is_strip(h: &H, tab: &Tab) -> bool {
    leaf_rect(&h.state().dock, tab).is_some_and(|r| r.height() < 40.0)
}

fn click(h: &mut H, at: egui::Pos2) {
    set_pos(h, at);
    button_at(h, egui::PointerButton::Primary, at, true);
    button_at(h, egui::PointerButton::Primary, at, false);
    h.run_steps(3);
}

/// The card's own fold arrow (#5229: the kit's collapse button in its
/// header).
fn click_fold_arrow(h: &mut H, tab: &Tab) {
    let r = h.state().dock.chrome(tab, workspace::Chrome::Collapse).expect("the card has its fold arrow");
    click(h, r.center());
}

fn chip(h: &H, title: &str) -> Option<egui::Rect> {
    if title == "Issues" { return super::issues_card::pill::issues_pill(h) }
    let label = camcraft_ui_kit::fold::chip_label(title);
    h.query_by_role_and_label(egui::accesskit::Role::Button, &label).map(|n| n.rect())
}

fn assert_no_commands(h: &H) {
    let st = &h.state().state;
    assert!(st.pending.is_empty(), "a fold queued a command: {:?}", st.pending);
    assert!(st.history.is_empty(), "a fold landed in the history");
}

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 2.0
}

#[test]
fn the_browser_folds_to_its_strip_and_its_arrow_opens_it() {
    let mut h = harness();
    let open = width(&h, &Tab::Browser);
    assert!(open > 4.0 * CHIP_WIDTH, "the browser starts open: {open}");
    click_fold_arrow(&mut h, &Tab::Browser);
    assert!(h.state().dock.is_folded(&Tab::Browser), "the arrow folds the browser");
    assert!(is_strip(&h, &Tab::Browser), "folded to its header strip (#5888)");
    assert!(chip(&h, "Browser").is_none(), "no pill (#5888)");
    assert!(h.state().dock.is_open(&Tab::Browser), "the folded pane stays docked");
    click_fold_arrow(&mut h, &Tab::Browser);
    assert!(!h.state().dock.is_folded(&Tab::Browser), "one click on the arrow opens it");
    assert!(near(width(&h, &Tab::Browser), open), "back at its open width {open}: {}", width(&h, &Tab::Browser));
    assert!(!is_strip(&h, &Tab::Browser), "a whole card again");
    assert_no_commands(&h);
}

#[test]
fn the_properties_pane_folds_at_the_right_and_its_arrow_opens_it() {
    let mut h = harness();
    let open = width(&h, &Tab::Properties);
    let vp_open = width(&h, &Tab::Viewport);
    assert!(h.state_mut().dock.fold(&Tab::Properties));
    h.run_steps(3);
    assert!(is_strip(&h, &Tab::Properties), "folded to its strip");
    assert!(width(&h, &Tab::Viewport) > vp_open + open - 2.0 * CHIP_WIDTH, "the viewport takes the room");
    let vp = leaf_rect(&h.state().dock, &Tab::Viewport).expect("the viewport");
    let Some(strip) = leaf_rect(&h.state().dock, &Tab::Properties) else { panic!("the strip") };
    assert!(strip.left() > vp.center().x, "the folded pane stays at the right side: {strip:?} on {vp:?}");
    click_fold_arrow(&mut h, &Tab::Properties);
    assert!(!h.state().dock.is_folded(&Tab::Properties), "its arrow opens it");
    assert!(near(width(&h, &Tab::Properties), open), "back at {open}: {}", width(&h, &Tab::Properties));
    let props = leaf_rect(&h.state().dock, &Tab::Properties).expect("docked again");
    assert!(props.left() > vp.center().x, "back at the right side");
    assert_no_commands(&h);
}

#[test]
fn a_stacked_pane_folds_natively_to_its_tab_bar() {
    let mut h = harness();
    assert!(h.state().dock.is_open(&Tab::Properties), "the default dock has Properties");
    h.state_mut().dock.split_pane(&Tab::Properties, workspace::Side::Below, 0.5, Tab::AiChat);
    h.run_steps(3);
    let open = leaf_rect(&h.state().dock, &Tab::AiChat).expect("AI Chat is docked");
    assert!(h.state_mut().dock.fold(&Tab::AiChat));
    h.run_steps(3);
    let folded = leaf_rect(&h.state().dock, &Tab::AiChat).expect("still docked");
    assert!(folded.height() < open.height() / 4.0, "folded to its tab bar: {folded:?} from {open:?}");
    assert!(near(folded.width(), open.width()), "a stacked fold keeps the width");
    assert!(chip(&h, "AI Chat").is_none(), "a stacked fold shows its own tab bar, no chip");
    h.state_mut().dock.unfold(&Tab::AiChat);
    h.run_steps(3);
    let back = leaf_rect(&h.state().dock, &Tab::AiChat).expect("still docked");
    assert!(near(back.height(), open.height()), "unfolded: {back:?} vs {open:?}");
}

#[test]
fn a_separator_drag_does_not_unfold_a_folded_pane() {
    let mut h = harness();
    assert!(h.state_mut().dock.fold(&Tab::Browser));
    h.run_steps(3);
    let view = leaf_rect(&h.state().dock, &Tab::Viewport).expect("the viewport");
    let from = egui::pos2(view.left() - 1.0, view.center().y);
    let to = from + Vec2::new(240.0, 0.0);
    set_pos(&mut h, from);
    button_at(&mut h, egui::PointerButton::Primary, from, true);
    set_pos(&mut h, from + Vec2::new(60.0, 0.0));
    set_pos(&mut h, to);
    button_at(&mut h, egui::PointerButton::Primary, to, false);
    h.run_steps(3);
    assert!(h.state().dock.is_folded(&Tab::Browser), "the drag left the fold on");
    assert!(is_strip(&h, &Tab::Browser), "still its strip");
}

/// #5229: the engine keeps a card's width in points, not as a share of
/// the window: after a resize the unfolded card has the same width it had.
#[test]
fn a_window_resize_keeps_the_fold() {
    let mut h = harness();
    let open = width(&h, &Tab::Browser);
    assert!(h.state_mut().dock.fold(&Tab::Browser));
    h.run_steps(3);
    h.set_size(Vec2::new(1920.0, 1080.0));
    h.run_steps(4);
    assert!(is_strip(&h, &Tab::Browser), "still its strip after the resize");
    click_fold_arrow(&mut h, &Tab::Browser);
    let back = width(&h, &Tab::Browser);
    assert!(near(back, open), "the open width comes back: {back} vs {open}");
}

#[test]
fn the_viewport_never_folds() {
    let mut h = harness();
    assert!(!h.state_mut().dock.fold(&Tab::Viewport), "the fold refuses the viewport");
    // #5229: the view is no card, so it has no fold arrow to click.
    assert!(h.state().dock.chrome(&Tab::Viewport, workspace::Chrome::Collapse).is_none(), "the view has no fold arrow");
    let open = width(&h, &Tab::Viewport);
    h.run_steps(3);
    assert!(!h.state().dock.is_folded(&Tab::Viewport), "the viewport stays open");
    assert!(near(width(&h, &Tab::Viewport), open), "and keeps its width");
}

#[test]
fn reset_layout_unfolds_every_pane() {
    let mut h = harness();
    let open = width(&h, &Tab::Browser);
    assert!(h.state_mut().dock.fold(&Tab::Browser));
    assert!(h.state_mut().dock.fold(&Tab::Properties));
    h.run_steps(3);
    h.state_mut().state.layout_request = Some(LayoutRequest::Reset);
    h.run_steps(3);
    for tab in [Tab::Browser, Tab::Properties] {
        assert!(!h.state().dock.is_folded(&tab), "{tab:?} is open after the reset");
    }
    assert!(h.state().dock.folds().is_empty(), "no stored width outlives the reset");
    assert!(near(width(&h, &Tab::Browser), open), "the default width: {}", width(&h, &Tab::Browser));
    assert_no_commands(&h);
}

#[test]
fn a_saved_setup_keeps_its_folds_and_their_open_width() {
    let mut h = harness();
    let open = width(&h, &Tab::Browser);
    assert!(h.state_mut().dock.fold(&Tab::Browser));
    h.run_steps(3);
    h.state_mut().state.panel_setup_ask = Some(PanelSetupAsk::Save(String::from("Folded")));
    h.run_steps(2);
    assert_eq!(h.state().state.status, "panel setup 'Folded' saved");
    h.state_mut().state.layout_request = Some(LayoutRequest::Reset);
    h.run_steps(3);
    assert!(!h.state().dock.is_folded(&Tab::Browser), "the reset unfolded it");
    h.state_mut().state.panel_setup_ask = Some(PanelSetupAsk::Load(String::from("Folded")));
    h.run_steps(4);
    assert!(h.state().dock.is_folded(&Tab::Browser), "the load folds it again");
    assert!(is_strip(&h, &Tab::Browser), "folded to its strip");
    click_fold_arrow(&mut h, &Tab::Browser);
    assert!(near(width(&h, &Tab::Browser), open), "the saved open width {open}: {}", width(&h, &Tab::Browser));
    assert_no_commands(&h);
}

#[test]
fn an_older_setup_loads_with_every_pane_unfolded() {
    let mut dock = Workspace::default_layout();
    assert!(dock.fold(&Tab::Browser));
    let json = dock.save().expect("an arrangement is writable");
    assert!(
        Workspace::load(&json).is_ok_and(|d| d.is_folded(&Tab::Browser)),
        "a setup of this build keeps its fold"
    );
    // #5229: real setups of older builds (the old dock's form). One with the
    // fold mark keeps its fold; one without it (before folds) had collapsed
    // flags that did nothing, so it loads open.
    let marked = Workspace::load(&workspace::old_setup("properties_folded")).expect("a marked old setup loads");
    assert!(marked.is_folded(&Tab::Properties), "the fold mark keeps the fold");
    let loaded = Workspace::load(&workspace::old_setup("old_build_collapsed_flag")).expect("an older setup loads");
    for tab in [Tab::Browser, Tab::Viewport, Tab::Properties] {
        assert!(!loaded.is_folded(&tab), "{tab:?} loads open");
    }
}

/// #5229: the engine keeps no open width for a folded card; the seam
/// does. A card resized by hand folds and unfolds to its own width.
#[test]
fn a_resized_card_unfolds_to_its_own_width() {
    let mut h = harness();
    h.state_mut().dock.set_width(&Tab::Properties, 380.0);
    h.run_steps(3);
    let open = width(&h, &Tab::Properties);
    assert!((open - 380.0).abs() < 2.0, "resized: {open}");
    assert!(h.state_mut().dock.fold(&Tab::Properties));
    h.run_steps(3);
    assert_eq!(h.state().dock.fold_width(&Tab::Properties), Some(open), "the seam keeps the open width");
    h.state_mut().dock.unfold(&Tab::Properties);
    h.run_steps(3);
    assert!(near(width(&h, &Tab::Properties), open), "back at {open}: {}", width(&h, &Tab::Properties));
    assert_no_commands(&h);
}

// ------------------------------------------------ the state on the chips

/// The seeded shell (Contour1, generated) at the plan's screen size.
pub(super) fn seeded() -> H {
    let mut h = Harness::builder()
        .with_size(Vec2::new(1366.0, 768.0))
        .build_ui_state(frame, ShellUi::seeded());
    h.run_steps(3);
    h
}

/// Make the seed's Contour1 stale through the command queue (an edit
/// that changes what generation read).
pub(super) fn make_stale(h: &mut H) {
    let edited = {
        let st = &h.state().state;
        let e = model::find_by_name(&st.world, "Contour1").expect("the seed's op");
        let mut p = model::operation_of(&st.world, &e).expect("op").params;
        if let OpParams::Contour { plunge_feed, .. } = &mut p {
            *plunge_feed = 150.0;
        }
        p
    };
    h.state_mut()
        .state
        .pending
        .push_back(CommandKind::EditOperationParams { name: "Contour1".into(), params: edited });
    h.run_steps(3);
}

/// The warnings of the seed's one cached toolpath, as the tree row counts them.
fn seed_warnings(h: &H) -> usize {
    let w = &h.state().state.world;
    let e = model::find_by_name(w, "Contour1").expect("the seed's op");
    let n = model::with_toolpath(w, &e, |tp| tp.warnings.len()).unwrap_or(0);
    // A literal, so that a miscount in the chip's counter fails here.
    // The chip counts all 93 warnings. Main's sim reach checks (#4696,
    // #4697, #2586) add four to this seed: #4793 reads law (c) along each
    // straight move, and the seed's 15 mm flute cuts 32 mm deep
    // (`FluteShort`), so its buried shank gives 4 more `ShankHit`s in the
    // middle of moves.
    assert_eq!(n, 93, "the seed's cached toolpath warnings");
    n
}

/// The texts painted on the folded pane `tab`: on its pill (the Issues
/// card, #5503), else on its header strip (a side card, #5888).
pub(super) fn chip_texts(h: &H, tab: &Tab) -> Vec<String> {
    let Some(pill) = chip(h, tab.title()) else { return super::fold_card::strip_texts(h, tab) };
    super::structural::painted(h).into_iter().filter(|(_, p)| pill.expand(1.0).contains(*p)).map(|(t, _)| t).collect()
}

#[test]
fn a_stale_operation_shows_on_the_folded_browser_chip() {
    let mut h = seeded();
    assert!(h.state_mut().dock.fold(&Tab::Browser));
    h.run_steps(3);
    let texts = chip_texts(&h, &Tab::Browser);
    // The seed's toolpath has warnings, which the chip counts (#4503), so
    // it is not "Up to date" and it is not stale either.
    let want = format!("\u{26A0} 1 post refused \u{b7} {} warnings", seed_warnings(&h));
    assert!(texts.contains(&want), "a current job: {texts:?}");
    make_stale(&mut h);
    let texts = chip_texts(&h, &Tab::Browser);
    let want = format!("\u{26A0} 1 stale \u{b7} {} warnings", seed_warnings(&h));
    assert!(texts.contains(&want), "the stale count stays on screen: {texts:?}");
}

#[test]
fn the_folded_properties_chip_names_the_operation_state() {
    let mut h = seeded();
    crate::actions::target(&mut h.state_mut().state, UiTarget::Operation("Contour1".into()));
    h.run_steps(2);
    assert!(h.state_mut().dock.fold(&Tab::Properties));
    h.run_steps(3);
    let texts = chip_texts(&h, &Tab::Properties);
    // The seed's current toolpath is refused by the post (#5488).
    assert!(texts.iter().any(|t| t.starts_with("\u{26A0} Post refused")), "the open operation is refused: {texts:?}");
    make_stale(&mut h);
    let texts = chip_texts(&h, &Tab::Properties);
    assert!(texts.iter().any(|t| t == "\u{26A0} Stale"), "the open operation needs work: {texts:?}");
}

#[test]
fn a_fold_does_not_move_the_camera() {
    let mut h = seeded();
    let before = h.state().state.cam;
    for tab in [Tab::Browser, Tab::Properties] {
        assert!(h.state_mut().dock.fold(&tab));
    }
    h.run_steps(3);
    let folded = h.state().state.cam;
    h.state_mut().state.layout_request = Some(LayoutRequest::Reset);
    h.run_steps(3);
    let after = h.state().state.cam;
    for cam in [folded, after] {
        assert_eq!(cam.target, before.target, "the orbit target stays");
        assert_eq!((cam.yaw, cam.pitch, cam.dist), (before.yaw, before.pitch, before.dist), "the view stays");
    }
}

/// Add a Bore operation through the command queue, with Contour1's tool.
fn add_op(h: &mut H, name: &str) {
    let tool = contour_tool(h);
    add_op_with(h, name, &tool);
}

fn add_op_with(h: &mut H, name: &str, tool: &str) {
    let index = camcraft_app::operation::ALL_LABELS.iter().position(|s| *s == "Bore").expect("a Bore kind");
    h.state_mut().state.pending.push_back(CommandKind::CreateOperation {
        name: name.into(),
        tool: tool.into(),
        src: SrcRef::Stock,
        params: crate::operations::quick_params(index),
    });
    h.run_steps(3);
}

fn contour_tool(h: &H) -> String {
    let w = &h.state().state.world;
    let e = model::find_by_name(w, "Contour1").expect("the seed's op");
    model::operation_of(w, &e).expect("op").tool
}

#[test]
fn a_never_generated_operation_shows_on_both_folded_chips() {
    let mut h = seeded();
    add_op(&mut h, "Bore9");
    crate::actions::target(&mut h.state_mut().state, UiTarget::Operation("Bore9".into()));
    for tab in [Tab::Browser, Tab::Properties] {
        assert!(h.state_mut().dock.fold(&tab));
    }
    h.run_steps(3);
    let browser = chip_texts(&h, &Tab::Browser);
    let want = format!("\u{26A0} 1 post refused \u{b7} 1 not generated \u{b7} {} warnings", seed_warnings(&h));
    assert!(browser.contains(&want), "Browser: {browser:?}");
    let props = chip_texts(&h, &Tab::Properties);
    assert!(props.iter().any(|t| t == "\u{26A0} Not generated"), "Properties: {props:?}");
}

#[test]
fn a_blocked_operation_shows_on_both_folded_chips() {
    let mut h = seeded();
    // Deleting a tool entity by name leaves its operations without it.
    let tool = contour_tool(&h);
    h.state_mut().state.pending.push_back(CommandKind::DeleteByName(tool));
    h.run_steps(3);
    crate::actions::target(&mut h.state_mut().state, UiTarget::Operation("Contour1".into()));
    for tab in [Tab::Browser, Tab::Properties] {
        assert!(h.state_mut().dock.fold(&tab));
    }
    h.run_steps(3);
    let browser = chip_texts(&h, &Tab::Browser);
    let want = format!("\u{26A0} 1 blocked \u{b7} {} warnings", seed_warnings(&h));
    assert!(browser.contains(&want), "Browser: {browser:?} ({})", h.state().state.status);
    let props = chip_texts(&h, &Tab::Properties);
    assert!(props.iter().any(|t| t == "\u{26A0} Blocked"), "Properties: {props:?}");
}
