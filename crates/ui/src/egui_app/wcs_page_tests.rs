//! #739's WCS page tests: the layout law in structure (three sections,
//! label and field on one row with the fields in one column, the quarter
//! turns as equal buttons filling the pane, the anchor points as a centred
//! 3x3 compass of equal cells, every button live), and the turn tests that
//! moved here with `turn_wcs` from pages.rs (verbatim from the retired
//! imgui setup.rs at M-g: a turn moves the world, not just the drafts).
//! No pixels: structural assertions only (no snapshot PNG changes).
//! Provenance: our own page law; no vendor material consulted.

use egui::accesskit::Role;
use egui::{Rect, Vec2};
use crate::egui_app::test_harness::Harness;
use egui_kittest::kittest::{NodeT, Queryable};

use camcraft_app::geometry::{Point3, quat_from_euler, transform_point};
use camcraft_app::model;

use super::wcs_page::turn_wcs;
use crate::state::{CommandKind, State};

fn frame(ui: &mut egui::Ui, st: &mut State) {
    st.drain_actions();
    st.sync_setup_ui();
    super::wcs_page::wcs_page(ui, st);
}

/// A state with a stock box, so the anchor compass has points.
fn with_stock() -> State {
    let mut state = State::new();
    state.pending.push_back(CommandKind::SetStock {
        shape: camcraft_app::stock::StockShape::Box { dx: 40.0, dy: 30.0, dz: 10.0 },
        pos: [0.0, 0.0, 0.0],
        yaw_deg: 0.0,
    });
    state.drain_actions();
    state
}

/// The page alone at a properties pane's width.
pub(super) fn page(state: State) -> Harness<'static, State> {
    let mut h = Harness::builder().with_size(Vec2::new(320.0, 900.0)).build_ui_state(frame, state);
    h.run();
    h
}

fn rect(h: &Harness<'static, State>, label: &str) -> Rect {
    h.get_by_label(label).rect()
}

/// The rect of the visible text `label` itself: since #1119 the field of
/// a row takes its label's text as its name, so a by-label query can also
/// find the field.
fn label_rect(h: &Harness<'static, State>, label: &str) -> Rect {
    h.get_by(|n| n.role() == Role::Label && (n.label().as_deref() == Some(label) || n.value().as_deref() == Some(label)))
        .rect()
}

fn live(h: &Harness<'static, State>, label: &str) -> bool {
    !h.get_by_label(label).accesskit_node().is_disabled()
}

fn same_size(a: Rect, b: Rect) -> bool {
    (a.width() - b.width()).abs() < 0.5 && (a.height() - b.height()).abs() < 0.5
}

#[test]
fn the_page_has_three_sections_and_one_row_fields_in_one_column() {
    let h = page(with_stock());
    assert!(h.query_by_label("Origin and orientation").is_some());
    assert!(h.query_by_label("Quarter turns").is_some());
    assert!(h.query_all_by_label("Anchor on").count() >= 2, "the section and its choice row");
    let sections = [rect(&h, "Origin and orientation"), rect(&h, "Quarter turns"), rect(&h, "Turn X+")];
    assert!(sections[0].max.y < sections[1].min.y && sections[1].max.y < sections[2].min.y, "{sections:?}");

    let spins: Vec<Rect> = h.query_all_by(|n| n.role() == Role::SpinButton).map(|n| n.rect()).collect();
    let mut column: Vec<f32> = Vec::new();
    for label in [
        "X origin",
        "Y origin",
        "Z origin",
        "Tilt about X (roll)",
        "Tilt about Y (pitch)",
        "Turn about Z (yaw)",
    ] {
        let l = label_rect(&h, label);
        let field = spins
            .iter()
            .find(|s| (s.center().y - l.center().y).abs() <= l.height() * 0.5 + 1.0 && s.min.x > l.max.x)
            .unwrap_or_else(|| panic!("the {label} field is not on its label's row ({l:?} vs {spins:?})"));
        column.push(field.min.x);
    }
    assert!(column.iter().all(|x| (x - column[0]).abs() < 0.5), "the fields share one column: {column:?}");
}

#[test]
fn quarter_turns_are_equal_buttons_filling_the_pane() {
    let h = page(with_stock());
    let turns = ["Turn X+", "Turn Y+", "Turn Z+", "Turn X-", "Turn Y-", "Turn Z-"];
    let r: Vec<Rect> = turns.iter().map(|l| rect(&h, l)).collect();
    for (i, l) in turns.iter().enumerate() {
        assert_eq!(live(&h, l), l.starts_with("Turn Z"), "{l} enabled state on milling setup");
        assert!(same_size(r[i], r[0]), "{l} is the size of Turn X+: {:?} vs {:?}", r[i], r[0]);
    }
    for k in 0..3 {
        assert!((r[k].min.x - r[k + 3].min.x).abs() < 0.5, "the rows line up in columns");
        assert!(r[k].max.y <= r[k + 3].min.y, "X+ over X-, and so on");
    }
    // #870: Level has its row alone; the typed origin applies from the
    // footer's Set origin, so the body has no apply button.
    let level = rect(&h, "Level");
    assert!(live(&h, "Level"));
    assert!(h.query_by_label("Set Origin").is_none() && h.query_by_label("Set origin").is_none());
    // One width for every row: the action row spans exactly the turns'.
    assert!((level.min.x - r[0].min.x).abs() < 1.0 && (level.max.x - r[2].max.x).abs() < 1.0, "{level:?}");
    let span = r[2].max.x - r[0].min.x;
    assert!(span > 0.85 * 320.0, "the turns fill the pane's width ({span} px)");
}

#[test]
fn the_anchor_points_are_a_centred_compass_of_equal_cells() {
    let h = page(with_stock());
    let names = ["NW", "N", "NE", "W", "[C]", "E", "SW", "S", "SE"];
    let r: Vec<Rect> = names.iter().map(|l| rect(&h, l)).collect();
    for (i, l) in names.iter().enumerate() {
        assert!(live(&h, l), "{l} is live");
        assert!(same_size(r[i], r[0]), "{l}: {:?} vs {:?}", r[i], r[0]);
        let (row, col) = (i / 3, i % 3);
        assert!((r[i].min.x - r[col].min.x).abs() < 0.5, "{l} in column {col}");
        assert!((r[i].min.y - r[row * 3].min.y).abs() < 0.5, "{l} in row {row}");
    }
    assert!(r[0].max.x < r[1].min.x && r[0].max.y < r[3].min.y, "three distinct columns and rows");
    assert!(r[0].height() >= 28.0, "cells a bit larger than a plain button: {:?}", r[0]);
    // Centred on the turns' span.
    let turns = rect(&h, "Turn X+").min.x..=rect(&h, "Turn Z+").max.x;
    let mid = 0.5 * (turns.start() + turns.end());
    assert!((r[4].center().x - mid).abs() < 2.0, "the compass is centred: {} vs {mid} ({:?} {:?} / {:?})", r[4].center().x, r[3], r[5], turns);
    assert!(r[8].max.x <= 320.0, "the compass stays inside the pane: {:?}", r[8]);
    assert!(live(&h, "Pick markers in viewport"));
}

fn place(state: &mut State, pos: [f64; 3], yaw_deg: f64) {
    state.pending.push_back(CommandKind::SetWcs {
        pos,
        roll_deg: 0.0,
        pitch_deg: 0.0,
        yaw_deg,
    });
    state.drain_actions();
}

fn location(state: &State, slot: &str) -> camcraft_app::schema::Location {
    let entity = model::find_by_name(&state.world, slot).expect("offset entity");
    model::transform_of(&state.world, &entity).expect("location")
}

#[test]
fn a_turn_moves_the_world_not_just_the_drafts() {
    let mut state = State::new();
    place(&mut state, [10.0, 0.0, 0.0], 0.0);
    state.sync_setup_ui();
    turn_wcs(&mut state, 0, 1.0); // X+ quarter about the world X
    state.drain_actions();
    let loc = location(&state, "G54");
    assert_eq!([loc.pos.x, loc.pos.y, loc.pos.z], [10.0, 0.0, 0.0]);
    // Right-hand +90 about X takes +Z to -Y.
    let p = transform_point(Point3::new(0.0, 0.0, 1.0), loc.pos, loc.rot);
    assert!(
        [(p.x - 10.0), (p.y + 1.0), p.z]
            .iter()
            .all(|v| v.abs() < 1e-9),
        "{p:?}"
    );
}

#[test]
fn four_turns_about_one_axis_return_to_the_start() {
    let mut state = State::new();
    place(&mut state, [0.0, 0.0, 0.0], 30.0);
    state.sync_setup_ui();
    for _ in 0..4 {
        turn_wcs(&mut state, 2, 1.0);
    }
    state.drain_actions();
    let loc = location(&state, "G54");
    // Same rotation as the 30-degree start: quaternion equal up to sign.
    let start = quat_from_euler(0.0, 0.0, 30.0f64.to_radians());
    let dot: f64 = start.iter().zip(loc.rot).map(|(a, b)| a * b).sum();
    assert!(
        (dot.abs() - 1.0).abs() < 1e-9,
        "closed the circle: {:?}",
        loc.rot
    );
}

#[test]
fn turning_an_unplaced_wcs_applies_the_typed_position() {
    let mut state = State::new();
    state.wcs_ui.x = 5.0;
    turn_wcs(&mut state, 1, -1.0); // Y- quarter
    state.drain_actions();
    let loc = location(&state, "G54");
    assert_eq!([loc.pos.x, loc.pos.y, loc.pos.z], [5.0, 0.0, 0.0]);
    // Right-hand -90 about Y takes +X to +Z: the drafts, not just a
    // rotation, rode along.
    let p = transform_point(Point3::new(1.0, 0.0, 0.0), loc.pos, loc.rot);
    assert!(
        [(p.x - 5.0), p.y, (p.z - 1.0)]
            .iter()
            .all(|v| v.abs() < 1e-9),
        "{p:?}"
    );
}

#[test]
fn quarter_turns_follow_each_oblique_setup_axis_in_both_directions() {
    for axis in 0..3 {
        for sign in [-1.0, 1.0] {
            let mut state = State::new();
            let pos = [7.0, -11.0, 23.0];
            state.pending.push_back(CommandKind::SetWcs {
                pos,
                roll_deg: 23.0,
                pitch_deg: -31.0,
                yaw_deg: 47.0,
            });
            state.drain_actions();
            state.sync_setup_ui();
            let before = location(&state, "G54");
            turn_wcs(&mut state, axis, sign);
            assert!(matches!(state.pending.back(), Some(CommandKind::SetWcs { .. })));
            state.drain_actions();
            let after = location(&state, "G54");
            assert_eq!([after.pos.x, after.pos.y, after.pos.z], pos);
            for basis in [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]] {
                let [x, y, z] = basis;
                // Right-hand quarter turns in the setup frame, then map to world.
                let local = match axis {
                    0 => [x, -sign * z, sign * y],
                    1 => [sign * z, y, -sign * x],
                    _ => [-sign * y, sign * x, z],
                };
                let expected = transform_point(Point3::new(local[0], local[1], local[2]), before.pos, before.rot);
                let actual = transform_point(Point3::new(x, y, z), after.pos, after.rot);
                assert!(
                    [(actual.x - expected.x), (actual.y - expected.y), (actual.z - expected.z)]
                        .iter().all(|v| v.abs() < 1e-9),
                    "axis {axis}, sign {sign}, basis {basis:?}: {actual:?} != {expected:?}"
                );
            }
        }
    }
}

fn spin_live(h: &Harness<'static, State>, label: &str) -> bool {
    let l = label_rect(h, label);
    let spin = h
        .get_all_by_role(Role::SpinButton)
        .find(|s| (s.rect().center().y - l.center().y).abs() < 4.0 && s.rect().min.x > l.max.x)
        .unwrap_or_else(|| panic!("spin button for {label}"));
    !spin.accesskit_node().is_disabled()
}

fn label_texts(h: &Harness<'static, State>) -> Vec<String> {
    h.get_all_by_role(Role::Label)
        .filter_map(|n| n.accesskit_node().value())
        .collect()
}

#[test]
fn milling_setup_disables_xy_wcs_tilt_and_points_to_part_alignment() {
    let h = page(with_stock());
    for label in ["X origin", "Y origin", "Z origin", "Turn about Z (yaw)"] {
        assert!(spin_live(&h, label), "{label} stays live on a milling setup");
    }
    for label in ["Tilt about X (roll)", "Tilt about Y (pitch)"] {
        assert!(!spin_live(&h, label), "{label} must be disabled on a milling setup");
    }
    for label in ["Turn Z+", "Turn Z-", "Level"] {
        assert!(live(&h, label), "{label} stays live on a milling setup");
    }
    for label in ["Turn X+", "Turn X-", "Turn Y+", "Turn Y-"] {
        assert!(!live(&h, label), "{label} must be disabled on a milling setup");
    }
    let texts = label_texts(&h);
    assert!(
        texts.iter().any(|t| t.contains("Part alignment") && t.contains("Setup page")),
        "expected Part alignment on Setup page guidance, got: {texts:?}"
    );
    assert!(
        !texts.iter().any(|t| t.contains("Setups page")),
        "must never say 'Setups page': {texts:?}"
    );

    let mut tilted = with_stock();
    tilted.pending.push_back(CommandKind::SetWcs {
        pos: [0.0, 0.0, 0.0],
        roll_deg: 15.0,
        pitch_deg: 0.0,
        yaw_deg: 0.0,
    });
    tilted.drain_actions();
    tilted.sync_setup_ui();
    let mut h_tilted = page(tilted);
    let tilted_texts = label_texts(&h_tilted);
    assert!(
        tilted_texts.iter().any(|t| t.contains("tilted") && t.contains("Level")),
        "expected tilted-WCS warning naming Level, got: {tilted_texts:?}"
    );
    h_tilted.get_by_label("Level").click();
    h_tilted.run();
    let loc = location(h_tilted.state(), "G54");
    assert!((loc.rot[0]).abs() < 1e-9 && (loc.rot[1]).abs() < 1e-9, "Level clears tilt: {:?}", loc.rot);
}

#[test]
fn non_mill_setup_keeps_xy_wcs_tilt_and_turns_live() {
    let mut st = with_stock();
    let lathe = camcraft_app::machine::Machine {
        kind: Some("lathe".into()),
        ..Default::default()
    };
    let load = camcraft_app::commands::LoadMachine::new(&st.world, "lathe.mch".into(), Some(lathe));
    st.history.execute(&st.world, load.expect("valid lathe"));
    st.drain_actions();
    st.sync_setup_ui();

    let mut h = page(st);
    for label in [
        "Tilt about X (roll)",
        "Tilt about Y (pitch)",
        "Turn about Z (yaw)",
    ] {
        assert!(spin_live(&h, label), "{label} stays live on non-mill setups");
    }
    for label in ["Turn X+", "Turn X-", "Turn Y+", "Turn Y-", "Turn Z+", "Turn Z-"] {
        assert!(live(&h, label), "{label} stays live on non-mill setups");
    }
    h.get_by_label("Turn X+").click();
    h.run();
    let loc = location(h.state(), "G54");
    assert!(loc.rot[0].abs() > 0.1 || loc.rot[1].abs() > 0.1, "Turn X+ tilts non-mill WCS: {:?}", loc.rot);
}

#[test]
fn each_disabled_quarter_turn_states_why() {
    // #5494: on a milling setup the X and Y turns are disabled; each says
    // why in its accessible description (the hover text says the same).
    let h = page(with_stock());
    for label in ["Turn X+", "Turn X-", "Turn Y+", "Turn Y-"] {
        let node = h.get_by_label(label).accesskit_node();
        assert!(node.is_disabled(), "{label} is disabled on a milling setup");
        let why = node.description().unwrap_or_default();
        assert!(why.contains("Part alignment") && why.contains("Setup page"), "{label}: {why:?}");
    }
    for label in ["Turn Z+", "Turn Z-"] {
        let why = h.get_by_label(label).accesskit_node().description();
        assert!(why.is_none(), "{label} is live and needs no reason: {why:?}");
    }
}

/// #6302: each Z level option writes its own level (0 bottom, 1 middle,
/// 2 top), and no pick changes the other levels' meaning.
#[test]
fn each_z_level_option_writes_its_own_level() {
    let mut h = page(with_stock());
    for (label, level) in [("Top", 2_usize), ("Bottom", 0), ("Middle", 1), ("Top", 2)] {
        h.pick_choice("Z level", label);
        assert_eq!(h.state().wcs_ui.anchor_z, level, "{label}");
    }
}

/// #7665: on the page, SW at Middle and then Z level Top moves the origin
/// to the top at once, without a second click on SW.
#[test]
fn the_z_level_moves_an_origin_that_a_cell_placed() {
    let mut h = page(with_stock());
    h.pick_choice("Z level", "Middle");
    h.get_by_label("SW").click();
    h.run();
    let mid = location(h.state(), "G54").pos;
    h.pick_choice("Z level", "Top");
    h.run();
    let top = location(h.state(), "G54").pos;
    assert!(top.z > mid.z && top.x == mid.x && top.y == mid.y, "{mid:?} -> {top:?}");
}

// #6884 / NIT 1: the quarter-turn buttons' finite-angle punch, its own file
// so this one stays under the 400-line law.
#[path = "wcs_turn_refusal_tests.rs"]
mod turn_refusal;
