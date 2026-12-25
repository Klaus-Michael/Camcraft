//! #258 in the surface: the Post page's Program number and Program
//! comment fields queue `SetProgramNumber` / `SetProgramComment` on
//! Enter (never a world poke), the drain lands each as one undo unit,
//! Ctrl+Z / Ctrl+Y walk it, and a refused value changes nothing and
//! says why.
//! Provenance: our own page law; no vendor material consulted.

use camcraft_app::posting;
use camcraft_app::schema::ProgramInfo;
use egui::accesskit::Role;
use egui::{Event, Key, Modifiers, Vec2};
use egui_kittest::kittest::Queryable;
use crate::egui_app::test_harness::Harness;

use crate::state::{CommandKind, State};

fn run(state: &mut State, k: CommandKind) {
    state.pending.push_back(k);
    state.drain_actions();
}

fn frame(ui: &mut egui::Ui, st: &mut State) {
    super::panes::shortcuts(ui, st);
    st.drain_actions();
    super::program_info::program_rows(ui, st);
}

fn key(h: &mut Harness<'static, State>, k: Key, modifiers: Modifiers) {
    h.input_mut().events.push(Event::ModifiersChanged(modifiers));
    h.input_mut().events.push(Event::Key { key: k, physical_key: None, pressed: true, repeat: false, modifiers });
    h.run_steps(2);
}

/// Type into the `nth` text field and press Enter.
fn enter(h: &mut Harness<'static, State>, nth: usize, text: &str) {
    h.query_all_by(|n| n.role() == Role::TextInput).nth(nth).expect("the field").click();
    h.run();
    h.query_all_by(|n| n.role() == Role::TextInput).nth(nth).expect("focused").type_text(text);
    h.run();
    key(h, Key::Enter, Modifiers::NONE);
}

#[test]
fn the_fields_set_the_program_through_the_command_and_undo() {
    let mut h = Harness::builder().with_size(Vec2::new(500.0, 200.0)).build_ui_state(frame, State::new());
    h.run();
    assert!(h.state().pending.is_empty(), "drawing the rows queues nothing");
    assert_eq!(h.query_all_by(|n| n.role() == Role::TextInput).count(), 2, "number and comment");
    enter(&mut h, 0, "1234");
    assert_eq!(posting::program_info(&h.state().world).number, Some(1234), "{}", h.state().status);
    enter(&mut h, 1, "Bracket A");
    let both = ProgramInfo { number: Some(1234), comment: Some("Bracket A".into()) };
    assert_eq!(posting::program_info(&h.state().world), both, "{}", h.state().status);
    assert!(
        h.query_all_by(|n| n.role() == Role::TextInput).any(|n| n.value().as_deref() == Some("1234")),
        "the unfocused field shows the document's number"
    );
    key(&mut h, Key::Z, Modifiers::COMMAND);
    assert_eq!(posting::program_info(&h.state().world).comment, None, "undo clears the comment");
    assert_eq!(posting::program_info(&h.state().world).number, Some(1234), "and keeps the number");
    key(&mut h, Key::Y, Modifiers::COMMAND);
    assert_eq!(posting::program_info(&h.state().world), both, "redo reapplies it");
}

/// Click the `nth` text field and type `text`, without leaving it.
fn type_in(h: &mut Harness<'static, State>, nth: usize, text: &str) {
    h.query_all_by(|n| n.role() == Role::TextInput).nth(nth).expect("the field").click();
    h.run();
    h.query_all_by(|n| n.role() == Role::TextInput).nth(nth).expect("focused").type_text(text);
    h.run();
}

/// #8224: Escape drops the typed text of each field and keeps the document's
/// value (egui takes the focus away on Escape; that is no commit). Tab after
/// the same typing still commits.
#[test]
fn escape_drops_the_typed_number_and_comment() {
    let mut h = Harness::builder().with_size(Vec2::new(500.0, 200.0)).build_ui_state(frame, State::new());
    h.run();
    run(h.state_mut(), CommandKind::SetProgramComment("Kept".into()));
    h.run();
    let kept = ProgramInfo { number: None, comment: Some("Kept".into()) };
    for (nth, typed) in [(0, "77"), (1, "Cancelled")] {
        type_in(&mut h, nth, typed);
        key(&mut h, Key::Escape, Modifiers::NONE);
        h.run();
        assert_eq!(posting::program_info(&h.state().world), kept, "Escape after {typed}: {}", h.state().status);
        assert!(h.state().pending.is_empty(), "Escape after {typed} queues nothing");
        let shown = h.query_all_by(|n| n.role() == Role::TextInput).nth(nth).and_then(|n| n.value());
        assert_eq!(shown.as_deref().unwrap_or_default(), ["", "Kept"][nth], "the field shows the kept value again");
    }
    type_in(&mut h, 0, "77");
    key(&mut h, Key::Tab, Modifiers::NONE);
    assert_eq!(posting::program_info(&h.state().world).number, Some(77), "Tab commits: {}", h.state().status);
}

#[test]
fn a_refused_value_changes_nothing_and_says_why() {
    let mut state = State::new();
    run(&mut state, CommandKind::SetProgramNumber("12a".into()));
    assert!(state.status.contains("program number not set") && state.status.contains("not a whole number"), "{}", state.status);
    run(&mut state, CommandKind::SetProgramNumber("10000".into()));
    assert!(state.status.contains("outside 1 to 9999"), "{}", state.status);
    run(&mut state, CommandKind::SetProgramComment("A (B)".into()));
    assert!(state.status.contains("program comment not set"), "{}", state.status);
    assert_eq!(posting::program_info(&state.world), ProgramInfo::default());
    assert!(!state.history.can_undo(), "a refusal pushes no undo unit");
}

/// #7014: with the Klartext post the page shows the name that BEGIN PGM and END PGM carry: the
/// number, else CAMCRAFT. The comment never replaces it. Another post shows no such row.
#[test]
fn the_klartext_page_shows_the_posted_program_name() {
    let mut h = Harness::builder().with_size(Vec2::new(600.0, 220.0)).build_ui_state(frame, State::new());
    h.run();
    let shows = |h: &Harness<'static, State>, text: &str| h.query_all_by(|n| n.value().as_deref() == Some(text)).count() > 0
        || h.query_all_by_label(text).count() > 0;
    assert!(!shows(&h, "Program name on control"), "the default post shows no name row");
    run(h.state_mut(), CommandKind::SelectPostNamed("Heidenhain Klartext".into()));
    h.run();
    assert!(shows(&h, "Program name on control"), "the row is there");
    assert!(shows(&h, "CAMCRAFT"), "no number: CAMCRAFT");
    run(h.state_mut(), CommandKind::SetProgramComment("TESTONLY".into()));
    run(h.state_mut(), CommandKind::SetProgramNumber("3155".into()));
    h.run();
    assert!(shows(&h, "3155"), "the number is the name");
    assert!(!shows(&h, "TESTONLY") || h.query_all_by(|n| n.role() == Role::TextInput).any(|n| n.value().as_deref() == Some("TESTONLY")), "the comment stays in its own field");
}

/// #7049: a Klartext job posted one file per setup shows the name of each file, in file order:
/// file k is program k, so a stated 203 is 203 for Setup1 and 204 for Setup2.
/// The #7049 job, one file per setup: setup n posts with `posts[n]` (None: default).
fn split_job(posts: [Option<&str>; 2], number: &str) -> State {
    use camcraft_app::commands::{AddTool, CreateOperation, CreateSetup, SetPostOptions, SetSetupPost, SetStock};
    use camcraft_app::operation::{Height, OpParams, SrcRef};
    use camcraft_app::schema::{BetweenSetups, PostOptions, PostRef};
    let mut state = State::new();
    let w = &state.world;
    let (tool, spec) = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == "EM-0600-4FL").expect("tool");
    state.history.execute(w, AddTool::new(w, tool, spec).expect("add tool"));
    for (setup, post) in ["Setup1", "Setup2"].into_iter().zip(posts) {
        state.history.execute(w, CreateSetup::new(w, Some(setup), None).expect("setup"));
        let post = post.map(|p| PostRef::Named(p.into()));
        state.history.execute(w, SetSetupPost::new(w, setup, post).expect("post"));
        let stock = camcraft_app::stock::StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 };
        state.history.execute(w, SetStock::new(w, stock, Default::default()).expect("stock"));
        let face = OpParams::Face {
            floor_stock: 0.0, holes: Default::default(), blend_turns: false, blend_radius: None, tilt: None, stepover: 3.0,
            clearance_z: Height::fixed(25.0), cut_z: Height::fixed(19.5), top_z: None, stepdown: None, feed: 1200.0,
            plunge_feed: 300.0, climb: true, picks: Default::default(),
        };
        state.history.execute(w, CreateOperation::new(w, &format!("Face {setup}"), tool, SrcRef::Stock, face).expect("op"));
    }
    let split = PostOptions { between_setups: BetweenSetups::FilePerSetup, ..posting::post_options(w) };
    state.history.execute(w, SetPostOptions::new(w, split).expect("one file per setup"));
    run(&mut state, CommandKind::SetProgramNumber(number.into()));
    state
}

fn shows_text(state: State, text: &str) -> bool {
    let mut h = Harness::builder().with_size(Vec2::new(600.0, 220.0)).build_ui_state(frame, state);
    h.run();
    h.query_all_by(|n| n.value().as_deref() == Some(text)).count() > 0
        || h.query_all_by_label(text).count() > 0
}

/// #7049: a Klartext job posted one file per setup shows the name of each file, in file order:
/// file k is program k, so a stated 203 is 203 for Setup1 and 204 for Setup2.
#[test]
fn a_split_klartext_job_shows_the_name_of_each_file() {
    let k = Some(posting::KLARTEXT_POST);
    let state = split_job([k, k], "203");
    assert!(shows_text(state, "203 (Setup1), 204 (Setup2)"), "each file's name, in file order");
}

/// #7049: ISO first, Klartext second: the Klartext file is file 2 and writes 204.
#[test]
fn a_mixed_job_shows_the_number_the_export_writes() {
    let state = split_job([Some("Heidenhain"), Some(posting::KLARTEXT_POST)], "203");
    let map = posting::posted_program_names(&state.world);
    assert_eq!(map, Ok(vec![("Setup2".to_owned(), "204".to_owned())]));
    assert!(shows_text(state, "204 (Setup2)"), "the row shows 204, not the stale 203");
}

/// #7049: a split past program 9999 is refused by the export: the row says so, with no number.
#[test]
fn a_split_job_past_9999_shows_the_refusal_not_a_number() {
    let k = Some(posting::KLARTEXT_POST);
    assert!(posting::posted_program_names(&split_job([k, k], "9999").world).is_err());
    assert!(shows_text(split_job([k, k], "9999"), "refused"), "the row says refused");
}
