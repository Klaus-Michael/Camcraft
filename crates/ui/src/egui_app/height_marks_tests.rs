//! Gate map: covers ui::height_marks, ui::interact, ui::radial_view.
//! #8321: the height rectangles draw only while the Heights section is on
//! screen. In each other state one ruler of coloured arrows marks the
//! levels at a corner of the same rectangle, and the name tags stand on it.
//! Provenance: our own viewport law; no vendor material consulted.
use super::*;
use crate::egui_app::op_tabs::{SEC_GEO, SEC_HEIGHTS};
use crate::interact::{HeightPlane, collect_overlay, height_planes, project_uv};
use camcraft_app::operation::OpType;

/// The corner of the padded rectangle where the ruler stands: the stock
/// spans -20..20, and a 4 mm tool pads it by 4 mm.
const CORNER: [f32; 2] = [24.0, 24.0];

fn pocket_at(clearance: f64, top: f64, bottom: f64) -> State {
    opened(pocket(Height::fixed(clearance), Height::fixed(top), Height::fixed(bottom)))
}

/// An open 2D Contour (the page with fold groups), its Heights group folded.
fn contour() -> State {
    opened(OpParams::Contour {
        floor_stock: 0.0,
        tilt: None,
        stock_to_leave: 0.0,
        clearance_z: Height::fixed(25.0),
        retract_z: Height::fixed(15.0),
        top_z: Height::fixed(9.0),
        bottom_z: Height::fixed(5.0),
        stepdown: 2.0,
        feed: 800.0,
        plunge_feed: 200.0,
        climb: true,
        side: camcraft_app::machining2d::Side::Auto,
        lead: camcraft_app::machining2d::Lead::None,
        tolerance: 0.01,
        tab_count: 0,
        tab_width: 0.0,
        tab_height: 0.0,
        entry: camcraft_app::machining3d::Entry3D::Plunge,
        helix_radius: 1.0,
        blend_turns: false,
        blend_radius: None,
        links: camcraft_app::links::Links::PLANAR,
        chain_overrides: Vec::new(),
        finish: None,
        finish_feed: None,
        picks: Default::default(),
    })
}

fn wears(v: &[f32; 6], p: &HeightPlane) -> bool {
    (0..3).all(|k| (v[3 + k] - p.rgb[k]).abs() < 1e-6)
}

/// The levels with a rectangle in the scene: lines in the level's colour
/// that run flat at its Z for the length of the stock or more.
fn rectangles(state: &State) -> Vec<&'static str> {
    let lines = collect_overlay(state);
    let flat = |p: &HeightPlane| {
        lines.as_chunks::<2>().0.iter().any(|l| {
            let long = (l[0][0] - l[1][0]).abs().max((l[0][1] - l[1][1]).abs()) >= 40.0;
            long && l.iter().all(|v| wears(v, p) && (f64::from(v[2]) - p.z).abs() < 1e-3)
        })
    };
    height_planes(state).iter().filter(|p| flat(p)).map(|p| p.name).collect()
}

/// The levels with an arrow tip on the ruler: a vertex in the level's
/// colour at the corner, at its Z.
fn tips(state: &State) -> Vec<&'static str> {
    let lines = collect_overlay(state);
    let at = |v: &[f32; 6], p: &HeightPlane| {
        (v[0] - CORNER[0]).abs() < 1e-3 && (v[1] - CORNER[1]).abs() < 1e-3 && (f64::from(v[2]) - p.z).abs() < 1e-3
    };
    // A rectangle has two vertices at the corner; an arrow head has four
    // strokes from its tip.
    let head = |p: &HeightPlane| lines.iter().filter(|v| wears(v, p) && at(v, p)).count() >= 4;
    height_planes(state).iter().filter(|p| head(p)).map(|p| p.name).collect()
}

const CONTOUR_LEVELS: [&str; 4] = ["Clearance", "Retract", "Top", "Bottom"];

#[test]
fn a_folded_heights_group_draws_a_ruler_and_no_rectangle() {
    let mut state = contour();
    assert!(!state.section_shown(SEC_HEIGHTS), "Heights starts folded");
    assert_eq!(rectangles(&state), [""; 0], "no level rectangle beside a folded group");
    assert_eq!(tips(&state), CONTOUR_LEVELS, "each level has its arrow, in its colour, at its Z");

    let digest = |state: &State| crate::egui_app::world::collect(state).digest();
    let still = digest(&state);
    assert_eq!(digest(&state), still, "a still frame uploads nothing");
    if let OpParams::Contour { clearance_z, .. } = &mut state.op_ui.params {
        *clearance_z = Height::fixed(30.0);
    }
    assert_ne!(digest(&state), still, "the ruler follows the draft");
    assert_eq!(tips(&state), CONTOUR_LEVELS);

    let folded = digest(&state);
    // The region outline stands in for the Top rectangle, as before.
    state.op_groups.set_open(OpType::Contour, SEC_HEIGHTS, true);
    assert_ne!(digest(&state), folded, "opening the group uploads the scene again");
    assert_eq!(rectangles(&state), ["Clearance", "Retract", "Bottom"], "the open group shows the planes");
    assert_eq!(tips(&state), [""; 0], "and no ruler");
}

#[test]
fn another_tab_draws_the_ruler_and_the_heights_tab_the_rectangles() {
    let mut state = pocket_at(25.0, 9.0, 5.0);
    state.op_tab = SEC_GEO;
    assert_eq!(rectangles(&state), [""; 0], "no level rectangle on the Geometry tab");
    assert_eq!(tips(&state), ["Clearance", "Top", "Bottom"]);
    state.op_tab = SEC_HEIGHTS;
    assert_eq!(rectangles(&state), ["Clearance", "Bottom"]);
    assert_eq!(tips(&state), [""; 0]);
}

#[test]
fn a_hidden_properties_pane_draws_the_ruler() {
    let mut state = pocket_at(25.0, 9.0, 5.0);
    state.op_tab = SEC_HEIGHTS;
    state.properties_shown = false;
    assert_eq!(rectangles(&state), [""; 0], "Properties is behind another dock tab");
    assert_eq!(tips(&state), ["Clearance", "Top", "Bottom"]);
    state.properties_shown = true;
    state.panels_open.properties = false;
    assert_eq!(rectangles(&state), [""; 0], "Properties is closed");
    assert_eq!(tips(&state), ["Clearance", "Top", "Bottom"]);
}

#[test]
fn the_tags_stand_at_the_ruler_while_heights_is_folded() {
    let mut state = contour();
    // From this side the ruler's corner is at the left of the screen.
    state.cam = crate::viewport::Camera::frame([0.0, 0.0, 12.0], 60.0).toward([-1.0, 1.0, 1.0]);
    let mvp = state.cam.mvp(1.5);
    let tags = crate::radial_view::height_labels(&state, 1.5);
    assert_eq!(tags.iter().map(|t| t.2).collect::<Vec<_>>(), CONTOUR_LEVELS);
    for ((uv, _, name), plane) in tags.iter().zip(height_planes(&state)) {
        let tip = project_uv(&mvp, [f64::from(CORNER[0]), f64::from(CORNER[1]), plane.z]).expect("in view");
        assert!((0..2).all(|k| (uv[k] - tip[k]).abs() < 1e-4), "{name}: {uv:?} stands off its tip {tip:?}");
    }
}

#[test]
fn a_tilted_ruler_runs_along_the_tool_axis() {
    let mut state = asymmetric_tilted_pocket();
    state.op_tab = SEC_GEO;
    let frame = state.op_ui.params.tilt().expect("tilt").frame().expect("frame");
    let lines = collect_overlay(&state);
    for p in height_planes(&state) {
        // Local X -26..22 and Y -11..27: the padded stock of this fixture.
        let tip = crate::height_display::point(Some(&frame), 22.0, 27.0, p.z);
        let near = |v: &&[f32; 6]| {
            wears(v, &p) && [tip.x, tip.y, tip.z].iter().zip(&v[..3]).all(|(a, b)| (a - f64::from(*b)).abs() < 1e-3)
        };
        assert!(lines.iter().filter(near).count() >= 4, "{} has no arrow at {tip:?}", p.name);
    }
}

/// Levels at one Z, or a hair apart, and a lone level: finite strokes, and
/// each level keeps its tag.
#[test]
fn levels_that_meet_draw_finite_arrows() {
    for (clearance, top, bottom) in [(9.0, 9.0, 9.0), (25.0, 9.0, 9.0), (9.0 + 1e-9, 9.0, 5.0), (9.01, 9.0, 5.0)] {
        // Drafts: the create door refuses a pocket with no depth.
        let mut state = pocket_at(25.0, 9.0, 5.0);
        state.op_tab = SEC_GEO;
        if let OpParams::Pocket { clearance_z, top_z, bottom_z, .. } = &mut state.op_ui.params {
            (*clearance_z, *top_z, *bottom_z) = (Height::fixed(clearance), Height::fixed(top), Height::fixed(bottom));
        }
        let lines = collect_overlay(&state);
        assert!(lines.iter().flatten().all(|v| v.is_finite()), "{clearance} {top} {bottom}");
        assert_eq!(tips(&state).first(), Some(&"Clearance"), "the highest level always has its arrow");
        assert_eq!(crate::radial_view::height_labels(&state, 1.5).len(), 3);
    }
    let mut lone = pocket_at(25.0, 9.0, 5.0);
    lone.op_tab = SEC_GEO;
    if let OpParams::Pocket { top_z, bottom_z, .. } = &mut lone.op_ui.params {
        (*top_z, *bottom_z) = (Height::fixed(f64::NAN), Height::fixed(f64::NAN));
    }
    assert_eq!(height_planes(&lone).len(), 1, "only Clearance resolves");
    assert_eq!(tips(&lone), ["Clearance"]);
}

/// A guard, green before #8321 too: Close leaves no level on screen, even
/// while the operation is still the selected one.
#[test]
fn a_closed_operation_draws_no_rectangle_and_no_ruler() {
    let mut state = contour();
    let inks: Vec<_> = height_planes(&state).into_iter().filter(|p| p.name != "Top").collect();
    state.close_operation_editor("P1");
    assert_eq!(state.selected_operation().as_deref(), Some("P1"), "the deselect is still queued");
    for _ in 0..2 {
        assert!(height_planes(&state).is_empty());
        assert!(crate::radial_view::height_labels(&state, 1.5).is_empty());
        let lines = collect_overlay(&state);
        assert!(!lines.iter().any(|v| inks.iter().any(|p| wears(v, p))), "a closed operation still marks a level");
        state.drain_actions();
        state.sync_ops_ui();
    }
}
