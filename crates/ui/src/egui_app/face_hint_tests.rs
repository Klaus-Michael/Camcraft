//! #8123: each Face field row has a hint, and a stated start and exit
//! stay on the automatic path until the user moves the point.
//! Provenance: our own page law; no vendor material consulted.

use egui::accesskit::Role;
use egui_kittest::kittest::{NodeT, Queryable};

use camcraft_app::geo2d::{Loop, Point2, Region};
use camcraft_app::machining2d::{FaceParams, face_picked};
use camcraft_app::model;
use camcraft_app::operation::OpParams;
use camcraft_app::path_picks::{PathPick, PathPicks};

use super::super::dialog_tests::{face, opened, page};
use super::super::op_tabs::{SEC_FEEDS, SEC_GEO, SEC_HEIGHTS, SEC_PASSES};
use super::super::test_harness::Harness;
use crate::state::State;

fn page_on(tab: usize) -> Harness<'static, State> {
    let mut state = opened(face());
    state.op_tab = tab;
    let mut harness = page(state);
    harness.run();
    harness.run_steps(2);
    harness
}

fn description(h: &Harness<'static, State>, label: &str) -> String {
    h.get_by_role_and_label(Role::Label, label)
        .accesskit_node()
        .description()
        .unwrap_or_default()
}

/// Hint text on labels that sit under `top` and above `bottom`.
fn hints_between(h: &Harness<'static, State>, top: &str, bottom: &str) -> String {
    let y0 = h.get_by_label(top).rect().bottom();
    let y1 = h.get_by_label(bottom).rect().top();
    let mut out = String::new();
    for n in h.query_all_by(|n| n.role() == Role::Label) {
        let y = n.rect().center().y;
        if y > y0
            && y < y1
            && let Some(d) = n.accesskit_node().description()
        {
            out.push_str(&d);
            out.push('\n');
        }
    }
    out
}

#[test]
fn each_face_field_row_has_a_hint() {
    let heights = page_on(SEC_HEIGHTS);
    let clearance = hints_between(&heights, "Clearance Z", "Cut Z");
    assert!(
        clearance.contains("rapid") && clearance.contains("From"),
        "{clearance}"
    );
    let cut = hints_between(&heights, "Cut Z", "Levels");
    assert!(cut.contains("finished") && cut.contains("From"), "{cut}");
    let floor = description(&heights, "Floor stock");
    assert!(
        floor.contains("Floor stock") || floor.contains("material"),
        "{floor}"
    );

    heights
        .get_by_role_and_label(Role::CheckBox, "Stage down to Cut Z")
        .click();
    let mut heights = heights;
    heights.run_steps(3);
    let top = hints_between(&heights, "Top Z (first cut level)", "Stepdown");
    assert!(top.contains("first cut") && top.contains("From"), "{top}");
    let step = description(&heights, "Stepdown");
    assert!(
        step.contains("Stepdown") || step.contains("depth"),
        "{step}"
    );

    let passes = page_on(SEC_PASSES);
    let stepover = description(&passes, "Stepover (Y spacing)");
    assert!(
        stepover.contains("row") && stepover.contains("Y"),
        "{stepover}"
    );

    let feeds = page_on(SEC_FEEDS);
    let feed = description(&feeds, "Feed");
    assert!(feed.contains("Feed") || feed.contains("cutting"), "{feed}");
    let plunge = description(&feeds, "Plunge feed");
    assert!(
        plunge.contains("plunge") || plunge.contains("Plunge"),
        "{plunge}"
    );
    let climb = description(&feeds, "Climb milling");
    assert!(
        climb.contains("climb") || climb.contains("Climb"),
        "{climb}"
    );
}

fn draft_points(h: &Harness<'static, State>) -> (Option<Point2>, Option<Point2>) {
    let picks = h.state().op_ui.params.path_picks();
    use camcraft_app::path_picks::PickRole;
    let xy = |role| picks.first(role).map(|p| p.xy);
    (xy(PickRole::Start), xy(PickRole::Exit))
}

fn plate(region: &Region) -> Region {
    let (lo, hi) = region.bounds().expect("bounds");
    Region::new(vec![
        Loop::new(vec![
            Point2::new(lo.x, lo.y),
            Point2::new(hi.x, lo.y),
            Point2::new(hi.x, hi.y),
            Point2::new(lo.x, hi.y),
        ])
        .expect("loop"),
    ])
    .expect("region")
}

fn face_params(stepover: f64, climb: bool, diameter: f64) -> FaceParams {
    FaceParams {
        tool_diameter: diameter,
        edge_over: [0.0; 2],
        stepover,
        clearance_z: 25.0,
        cut_z: 10.0,
        top_z: None,
        stepdown: None,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb,
        blend_turns: false,
        blend_radius: None,
        holes: Default::default(),
        stock_top: None,
    }
}

/// Click both switches and compare the generated path with the automatic one.
fn stated_matches_automatic(stepover: f64, climb: bool) {
    let mut state = opened(face());
    if let OpParams::Face {
        stepover: s,
        climb: c,
        ..
    } = &mut state.op_ui.params
    {
        *s = stepover;
        *c = climb;
    }
    state.op_tab = SEC_GEO;
    let mut harness = page(state);
    harness.run();
    harness.run_steps(2);
    assert!(
        harness.query_all_by_label_contains("Automatic").count() >= 2,
        "each group says Automatic while the switch is off"
    );
    let start = if harness.query_by_label("Choose the start point").is_some() {
        "Choose the start point"
    } else {
        "Start point stated"
    };
    let exit = if harness.query_by_label("Choose the exit point").is_some() {
        "Choose the exit point"
    } else {
        "Exit point stated"
    };
    assert_eq!(
        start, "Choose the start point",
        "the start switch says what it does"
    );
    harness.get_by_label(start).click();
    harness.run();
    harness.get_by_label(exit).click();
    harness.run();
    let (s, e) = draft_points(&harness);
    assert!(s.is_some() && e.is_some(), "both switches seed a point");
    let origin = Some(Point2::new(0.0, 0.0));
    assert_ne!(s, origin, "the start is the automatic corner, not the origin: {s:?}");
    assert_ne!(e, origin, "the exit is the automatic side, not the origin: {e:?}");

    let world = &harness.state().world;
    let entity = model::find_by_name(world, "Op").expect("op");
    let op = model::operation_of(world, &entity).expect("operation");
    let mut draft = op.clone();
    draft.params = harness.state().op_ui.params.clone();
    let region = camcraft_app::operation::region_of(world, &draft).expect("region");
    let tool = model::find_by_name(world, &op.tool)
        .and_then(|t| model::tool_of(world, &t))
        .expect("tool");
    let p = face_params(stepover, climb, tool.diameter);
    let band = plate(&region);
    let auto =
        face_picked(&band, &p, 0.0, None, None, &PathPicks::default()).expect("automatic path");
    let stated = PathPicks {
        start: vec![PathPick::xy(s.expect("start"))],
        exit: vec![PathPick::xy(e.expect("exit"))],
        tabs: Vec::new(),
    };
    let got = face_picked(&band, &p, 0.0, None, None, &stated).expect("stated path");
    assert_eq!(
        auto, got,
        "stepover {stepover} climb {climb}: stating the switches leaves the path"
    );
}

#[test]
fn stating_start_and_exit_keeps_an_odd_and_an_even_raster() {
    // Stock 60 mm in Y, a 4 mm tool: stepover 3 mm is an even row count (20),
    // stepover 4 mm is an odd one (15; the band from the low coverage centre).
    // #8127: a stepover over the 4 mm that the tool clears is refused.
    stated_matches_automatic(3.0, true);
    stated_matches_automatic(4.0, true);
    stated_matches_automatic(3.0, false);
}
