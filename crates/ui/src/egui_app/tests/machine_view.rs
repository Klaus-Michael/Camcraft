//! #6868: the Browser's "Show machine" box. With a shipped 3-axis mill
//! mounted it draws the table, the slides and the spindle of the
//! generated model: the table top on the floor, the spindle nose over
//! the work origin at the top of the Z travel. During playback the nose
//! follows the tool and each body stands from it by the axis values. The
//! box is disabled, with a named reason, with no machine, with a machine
//! the generator cannot build and with a machine that is not a 3-axis
//! mill. It is view state: the same document generates, verifies and
//! posts the same bytes with the box on and off.
//! Provenance: our own tests over our own shell; no vendor material.

use super::*;
use camcraft_app::machine::model_view::{BodyKind, Problem, ONLY_THREE_AXIS};
use camcraft_app::machine::{self};
use camcraft_app::posting;
use egui_kittest::kittest::NodeT;

use crate::egui_app::world;
use crate::machine_view::{self, LABEL, MACHINE_RGB, Placed, TIP, TIP_NO_MACHINE};

/// The shipped 3-axis mill whose file states each size: X 1020, Y 570
/// and Z 510 mm each way, a spindle of 150 x 250 mm.
pub(super) const MILL: &str = "Doosan DNM 5700";

/// A 3-axis mill of these tests, so that each pinned body and each
/// pinned move stays with its tree when a shipped file is nested anew
/// (#4124): X (300 each way) and Y (200) move the table, Z (250) moves
/// the head; a spindle of 100 x 150 mm.
pub(super) const OWN_MILL: &str = r#"{
  "general": { "model": "Test mill 6868", "kind": "mill" },
  "kinematics": { "default": { "units": { "length": "mm", "angle": "degrees" }, "parts": [
    { "id": "base", "name": "table", "type": "table", "parts": [
      { "id": "x", "name": "X", "type": "linear", "travel": { "min": -300.0, "max": 300.0 }, "parts": [
        { "id": "y", "name": "Y", "type": "linear", "travel": { "min": -200.0, "max": 200.0 } } ] },
      { "id": "z", "name": "Z", "type": "linear", "travel": { "min": -250.0, "max": 250.0 }, "parts": [
        { "id": "head", "name": "head", "type": "head",
          "spindle": { "max_speed": 12000.0, "body_diameter": 100.0, "body_length": 150.0 },
          "tool_station": { "max_tool_length": 100.0, "max_tool_diameter": 20.0 } } ] } ] } ] } },
  "controller": { "synced_configuration": { "parts": {
    "X": { "coordinate": 0 }, "Y": { "coordinate": 1 }, "Z": { "coordinate": 2 } } } }
}"#;

/// Mount a shipped machine by its library name, as the document records it.
pub(super) fn mount(st: &State, name: &str) {
    let text = posting::builtin_machine_text(name).expect("the shipped machine reads");
    let m = machine::parse_mch(text).expect("the shipped machine parses");
    camcraft_app::testkit::machine(&st.world, &posting::builtin_path(name), Some(&m));
}

/// Write `text` as a machine file of this test and mount it from there.
pub(super) fn mount_text(st: &State, tag: &str, text: &str) -> std::path::PathBuf {
    let path = std::env::temp_dir().join(format!("camcraft-6868-{tag}-{}.mch", std::process::id()));
    std::fs::write(&path, text).expect("the machine file is written");
    let m = machine::parse_mch(text).expect("the machine parses");
    camcraft_app::testkit::machine(&st.world, path.to_str().expect("a path"), Some(&m));
    path
}

fn body<'a>(placed: &'a [Placed], id: &str) -> &'a Placed {
    placed.iter().find(|p| p.part_id == id).unwrap_or_else(|| panic!("the body of part {id} is drawn: {placed:?}"))
}

/// The top of the work side: the table top.
fn table_top(placed: &[Placed]) -> f64 {
    placed.iter().filter(|p| p.work_side).map(|p| p.max[2]).fold(f64::NEG_INFINITY, f64::max)
}

fn spindle_of(placed: &[Placed]) -> &Placed {
    placed.iter().find(|p| p.kind == BodyKind::Spindle).unwrap_or_else(|| panic!("a spindle is drawn: {placed:?}"))
}

/// The centre of the spindle in X and Y, and its nose in Z.
fn nose(placed: &[Placed]) -> [f64; 3] {
    let s = spindle_of(placed);
    [0.5 * (s.min[0] + s.max[0]), 0.5 * (s.min[1] + s.max[1]), s.min[2]]
}

fn near(a: [f64; 3], b: [f64; 3], why: &str) {
    assert!((0..3).all(|k| (a[k] - b[k]).abs() < 1e-6), "{why}: {a:?} vs {b:?}");
}

fn click_box(harness: &mut Harness<'static, ShellUi>) {
    if harness.query_by_label(LABEL).is_none() {
        open_view_menu(harness);
    }
    harness.get_by_label(LABEL).click();
    harness.run();
}

/// The box as the Browser shows it: disabled, with `reason` in its tooltip.
fn assert_disabled(h: &mut Harness<'static, ShellUi>, reason: &str) -> String {
    open_view_menu(h);
    assert!(h.get_by_label(LABEL).accesskit_node().is_disabled(), "the box is disabled ({reason})");
    let st = &mut h.state_mut().state;
    let (enabled, tip) = machine_view::switch(st);
    assert!(!enabled);
    assert!(tip.contains(reason), "the tooltip names the reason {reason:?}: {tip}");
    // A box left on from an earlier machine draws nothing.
    st.show_machine = true;
    assert!(machine_view::overlay_lines(st).is_empty(), "nothing is drawn");
    tip
}

#[test]
fn the_box_is_disabled_without_a_machine() {
    let mut h = shell_harness();
    camcraft_app::testkit::machine(&h.state().state.world, "", None);
    assert_eq!(machine_view::problem(&h.state().state), Some(Problem::NoMachine));
    let tip = assert_disabled(&mut h, TIP_NO_MACHINE);
    assert_eq!(tip, TIP_NO_MACHINE);
}

#[test]
fn a_shipped_three_axis_mill_draws_its_bodies_on_the_floor_and_toggling_is_view_state() {
    let mut h = shell_harness();
    mount(&h.state().state, MILL);
    let before = machine::of(&h.state().state.world);
    let undo_before = h.state().state.history.can_undo();
    open_view_menu(&mut h);
    assert!(!h.get_by_label(LABEL).accesskit_node().is_disabled());
    assert_eq!(machine_view::switch(&h.state().state), (true, TIP.to_owned()));
    for words in ["generated model", "sizes are loose", "not judged"] {
        assert!(TIP.contains(words), "the tooltip says {words:?}");
    }
    assert!(machine_view::overlay_lines(&h.state().state).is_empty(), "off by default");
    click_box(&mut h);
    let st = &h.state().state;
    assert!(st.show_machine);
    let placed = machine_view::placed(st);
    let kinds: Vec<BodyKind> = placed.iter().map(|p| p.kind).collect();
    assert_eq!(kinds.iter().filter(|k| **k == BodyKind::Block).count(), 4, "the table and the three slides: {kinds:?}");
    assert_eq!(kinds.iter().filter(|k| **k == BodyKind::Spindle).count(), 1, "the spindle, and no tool envelope: {kinds:?}");
    // The seeded stock reaches 2 mm under the work origin at the world origin.
    let floor = crate::floor::floor_z(st);
    assert_eq!(floor, -2.0);
    assert!((table_top(&placed) - floor).abs() < 1e-6, "the table top is on the floor");
    // The spindle nose is over the work origin at the top of the Z travel (1020 mm).
    let spindle = spindle_of(&placed);
    assert!((spindle.min[2] - (floor + 1020.0)).abs() < 1e-6, "the nose at the top of the Z travel: {spindle:?}");
    assert!((spindle.max[2] - (floor + 1270.0)).abs() < 1e-6, "the spindle is 250 long: {spindle:?}");
    for k in 0..2 {
        assert!((spindle.min[k] + spindle.max[k]).abs() < 1e-6, "the spindle is over the work origin: {spindle:?}");
        assert!((spindle.max[k] - spindle.min[k] - 150.0).abs() < 2.0, "the spindle is 150 across: {spindle:?}");
    }
    // The lines: 12 edges of each of four blocks, and the two rings of
    // the 32-sided cylinder with four lines along it.
    let lines = machine_view::overlay_lines(st);
    assert_eq!(lines.len(), 2 * (4 * 12 + 2 * 32 + 4), "each edge one time, two vertices each");
    assert!(lines.iter().all(|v| [v[3], v[4], v[5]] == MACHINE_RGB), "the machine ink");
    let overlay = interact::collect_overlay(st);
    assert!(lines.iter().all(|v| overlay.contains(v)), "the scene overlay draws the lines");
    assert!(st.pending.is_empty(), "a view toggle queues nothing");
    assert_eq!(st.history.can_undo(), undo_before, "no command history entry");
    assert_eq!(machine::of(&st.world), before, "the machine is untouched");
    click_box(&mut h);
    assert!(machine_view::overlay_lines(&h.state().state).is_empty(), "off again");
}

#[test]
fn the_picture_uses_the_work_origin_in_x_and_y_and_the_floor_in_z() {
    let mut st = State::new();
    world::seed(&mut st);
    st.pending.push_back(CommandKind::SetWcs { pos: [10.0, 20.0, 70.0], roll_deg: 0.0, pitch_deg: 0.0, yaw_deg: 0.0 });
    st.drain_actions();
    mount(&st, MILL);
    st.show_machine = true;
    let floor = crate::floor::floor_z(&st);
    let placed = machine_view::placed(&st);
    assert!((table_top(&placed) - floor).abs() < 1e-6, "the table top: on the floor");
    near(nose(&placed), [10.0, 20.0, floor + 1020.0], "the nose: over the work origin, the Z travel above the floor (not above the work origin's Z)");
    // The tree of these tests: the Y slide carries the work, about the work origin.
    let path = mount_text(&st, "origin", OWN_MILL);
    near(body(&machine_view::placed(&st), "y").max, [10.0 + 50.0, 20.0 + 200.0, floor], "the table: about the work origin, on the floor");
    let _ = std::fs::remove_file(path);
}

/// The placed bodies at rest and at two frames of the seed's program
/// that differ along X, Y and Z, with the tip of each frame.
type Frames = (Vec<Placed>, [([f64; 3], Vec<Placed>); 2]);

fn two_frames(st: &mut State) -> Frames {
    st.show_machine = true;
    st.sim = None;
    let rest = machine_view::placed(st);
    st.sim = Some(crate::state::Sim { t: 0.0, playing: false, speed: 1.0 });
    let sc = crate::egui_app::shell::cached_script(st);
    let total = sc.cum.last().copied().expect("the seed's Contour1 runs");
    let tip = |t: f64| crate::egui_app::shell::sim_marker_pose(&sc, t).expect("a pose on the timeline").0;
    let times: Vec<f64> = (0..=400).map(|k| total * f64::from(k) / 400.0).collect();
    let (t1, t2) = times
        .iter()
        .flat_map(|a| times.iter().map(move |b| (*a, *b)))
        .find(|(a, b)| (0..3).all(|k| (tip(*a)[k] - tip(*b)[k]).abs() > 1.0))
        .expect("two frames apart along each axis");
    let op = sc.ops.first().expect("the op of the timeline");
    let top = camcraft_app::sim_tool_body::for_operation(&st.world, op).expect("no refusal").expect("the tool's outline").top();
    assert!(top > 0.0);
    let floor = crate::floor::floor_z(st);
    let frames = [t1, t2].map(|t| {
        st.sim = Some(crate::state::Sim { t, playing: false, speed: 1.0 });
        let placed = machine_view::placed(st);
        let p = tip(t);
        near(nose(&placed), [p[0], p[1], p[2] + top], "the spindle nose is on the marker's tool axis, at the top of the drawn tool");
        assert!((table_top(&placed) - floor).abs() < 1e-6, "the table top stays on the floor");
        (p, placed)
    });
    st.sim = None;
    assert_eq!(machine_view::placed(st), rest, "without the transport the picture is at rest again");
    (rest, frames)
}

#[test]
fn two_playback_frames_move_the_head_and_the_table_bodies_by_the_axis_values() {
    let mut st = State::new();
    world::seed(&mut st);
    // A shipped mill: the spindle follows the tool, the table top stays.
    mount(&st, MILL);
    let (_, [(p1, f1), (p2, f2)]) = two_frames(&mut st);
    near([0, 1, 2].map(|k| nose(&f2)[k] - nose(&f1)[k]), [0, 1, 2].map(|k| p2[k] - p1[k]), "the spindle moves by the axis values");
    // The tree of these tests, body by body.
    let path = mount_text(&st, "frames", OWN_MILL);
    let (rest, [(p1, f1), (p2, f2)]) = two_frames(&mut st);
    let _ = std::fs::remove_file(path);
    let d = [p2[0] - p1[0], p2[1] - p1[1], p2[2] - p1[2]];
    let moved = |id: &str| {
        let (a, b) = (body(&f1, id), body(&f2, id));
        near([0, 1, 2].map(|k| b.max[k] - b.min[k]), [0, 1, 2].map(|k| a.max[k] - a.min[k]), "a body keeps its size");
        [b.min[0] - a.min[0], b.min[1] - a.min[1], b.min[2] - a.min[2]]
    };
    // The part stands still in the viewport: so does the slide that
    // carries it. Each other body moves by the axis values between it
    // and that slide.
    near(moved("head"), d, "the spindle: X, Y and Z");
    near(moved("z"), d, "the Z column carries the spindle");
    near(moved("y"), [0.0; 3], "the Y slide carries the work");
    near(body(&f1, "y").min, body(&rest, "y").min, "the table stands under the part as at rest");
    near(moved("x"), [0.0, d[1], 0.0], "the X slide: the Y slide moves on it");
    near(moved("base"), [d[0], d[1], 0.0], "the bed: X and Y move on it, Z does not");
}

/// The bodies of a known tree, each where the rule puts it at rest.
#[test]
fn the_bodies_of_a_known_tree_stand_where_the_rule_puts_them() {
    let mut st = State::new();
    world::seed(&mut st);
    let path = mount_text(&st, "rest", OWN_MILL);
    st.show_machine = true;
    let placed = machine_view::placed(&st);
    let _ = std::fs::remove_file(path);
    let drawn: Vec<(&str, BodyKind, bool)> = placed.iter().map(|p| (p.part_id.as_str(), p.kind, p.work_side)).collect();
    assert_eq!(
        drawn,
        [
            ("base", BodyKind::Block, true),
            ("x", BodyKind::Block, true),
            ("y", BodyKind::Block, true),
            ("z", BodyKind::Block, false),
            ("head", BodyKind::Spindle, false),
        ],
        "the bed, the X and Y slides, the Z column and the spindle; no tool envelope"
    );
    let f = crate::floor::floor_z(&st);
    // The Y slide carries the work: 400 long (its travel), 100 square, its top on the floor.
    near(body(&placed, "y").min, [-50.0, -200.0, f - 100.0], "the Y slide");
    near(body(&placed, "y").max, [50.0, 200.0, f], "the table top is on the floor");
    near(body(&placed, "x").min, [-300.0, -75.0, f - 250.0], "the X slide hangs under the Y slide");
    near(body(&placed, "x").max, [300.0, 75.0, f - 100.0], "the X slide");
    near(body(&placed, "base").min, [-300.0, -200.0, f - 310.0], "the bed: X travel by Y travel");
    near(body(&placed, "base").max, [300.0, 200.0, f - 250.0], "the bed hangs under the slides");
    near(nose(&placed), [0.0, 0.0, f + 500.0], "the nose: over the work origin, at the top of the Z travel");
    assert!((body(&placed, "head").max[2] - (f + 650.0)).abs() < 1e-6, "the spindle is 150 long");
    near(body(&placed, "z").min, [-62.5, -62.5, f + 650.0], "the Z column stands on the spindle");
    near(body(&placed, "z").max, [62.5, 62.5, f + 1150.0], "the Z column is as long as its travel");
}

#[test]
fn a_machine_the_generator_cannot_build_disables_the_box_with_its_reason() {
    // A head that states no spindle size: the generator's note is the reason.
    let mut h = shell_harness();
    mount(&h.state().state, "Haas VF-2");
    assert!(matches!(machine_view::problem(&h.state().state), Some(Problem::Refused(_))));
    let tip = assert_disabled(&mut h, "part head: no spindle diameter and no spindle length is stated; no body is generated for the spindle");
    assert!(tip.starts_with("The machine model cannot be built: "), "{tip}");

    // A machine file with no part tree.
    let mut h = shell_harness();
    let text = posting::default_mch_text().expect("the default machine reads");
    let path = mount_text(&h.state().state, "no-tree", &text);
    assert_disabled(&mut h, "states no part tree (kinematics.default.parts): no model is generated");
    let _ = std::fs::remove_file(path);

    // A linear part that names no letter: the refusal of the shared map.
    let mut h = shell_harness();
    let text = OWN_MILL.replace(r#""id": "y", "name": "Y""#, r#""id": "sld", "name": "saddle""#);
    let path = mount_text(&h.state().state, "no-letter", &text);
    assert_disabled(&mut h, "linear part sld names no X, Y or Z");
    let _ = std::fs::remove_file(path);

    // A mount whose file is gone: the part tree is not known.
    let mut h = shell_harness();
    let m = machine::parse_mch(posting::builtin_machine_text(MILL).expect("reads")).expect("parses");
    camcraft_app::testkit::machine(&h.state().state.world, "gone-6868.mch", Some(&m));
    assert_disabled(&mut h, "the machine file gone-6868.mch cannot be read");
}

#[test]
fn a_machine_that_is_not_a_three_axis_mill_disables_the_box_with_its_reason() {
    for (name, what) in [
        ("Doosan DNM 5700 + rotary table", "has the rotary part"),
        ("Lathe", "is a turning machine"),
        ("Mill-turn", "is a mill-turning machine"),
    ] {
        let mut h = shell_harness();
        mount(&h.state().state, name);
        assert!(matches!(machine_view::problem(&h.state().state), Some(Problem::NotThreeAxisMill(_))), "{name}");
        let tip = assert_disabled(&mut h, ONLY_THREE_AXIS);
        assert!(tip.contains(what), "{name}: the tooltip says what the machine is: {tip}");
    }
}

/// Each shipped machine has a picture that stands on the floor, or a
/// named reason; the 3-axis mills that state each size are drawn.
#[test]
fn each_shipped_machine_is_drawn_on_the_floor_or_names_its_reason() {
    let mut st = State::new();
    world::seed(&mut st);
    st.show_machine = true;
    let floor = crate::floor::floor_z(&st);
    let mut drawn = Vec::new();
    for (name, _) in posting::MACHINES {
        mount(&st, name);
        let (enabled, tip) = machine_view::switch(&st);
        let placed = machine_view::placed(&st);
        assert_eq!(enabled, !placed.is_empty(), "{name}: drawn exactly when the box is enabled");
        assert_eq!(camcraft_app::machine::model_view::of(&st.world).is_ok(), enabled, "{name}: the kept model is the document's");
        if !enabled {
            assert!(tip.contains(ONLY_THREE_AXIS) || tip.starts_with("The machine model cannot be built: "), "{name}: a named reason: {tip}");
            continue;
        }
        let top = placed.iter().filter(|p| p.work_side).map(|p| p.max[2]).fold(f64::NEG_INFINITY, f64::max);
        assert!((top - floor).abs() < 1e-6, "{name}: the table top is on the floor");
        let nose = placed.iter().find(|p| p.kind == BodyKind::Spindle).map(|p| p.min[2]).expect("a spindle");
        assert!(nose > floor, "{name}: the nose is over the table");
        assert!(placed.iter().all(|p| p.kind != BodyKind::ToolEnvelope), "{name}: no tool envelope");
        drawn.push(*name);
    }
    assert_eq!(
        drawn,
        [
            "VMC 3-axis",
            "Tormach PCNC 770",
            "Tormach PCNC 770 (Series 3)",
            "Tormach PCNC 1100 (Series I)",
            "Tormach PCNC 1100 (Series II)",
            MILL,
        ],
        "the shipped 3-axis mills that state each size"
    );
}
