//! The radius heights of the five rotary kinds in the viewport (#8007): each
//! draws as a cylinder about the axis that generation turns about, at the
//! radius that generation moves to, over the stock's length - and no flat
//! plane stands for it.
//!
//! Provenance: our own fixtures (`radial_view_fixture`); a cylinder about a
//! line is elementary geometry. No vendor material consulted.
//! Gate map: covers ui::radial_view, ui::radial_cylinder, ui::interact.

use camcraft_app::operation::{Height, OpParams, OpType, RadialHeight, RadialSource};

use super::*;
use crate::interact::height_planes;
use crate::radial_view_fixture::{BALL_R, Bar, KINDS, MODEL_ENDS, STOCK_ENDS, generate, open, params};

/// The three world axes, each through a point off the origin on every axis,
/// and one through the origin.
const BARS: [Bar; 4] = [
    Bar { axis: 0, at: [7.0, -11.0, 5.0] },
    Bar { axis: 1, at: [-4.0, 9.0, 13.0] },
    Bar { axis: 2, at: [21.0, 6.0, -8.0] },
    Bar { axis: 0, at: [0.0; 3] },
];
const LAID: Bar = BARS[3];

/// The radii that [`params`] states for a kind, by name.
fn stated(kind: OpType) -> Vec<(&'static str, f64)> {
    match kind {
        OpType::RotaryContour | OpType::RotaryParallel => vec![("Clearance", 16.2), ("Retract", 11.2)],
        OpType::RotaryOffset => vec![("Clearance", 16.2)],
        _ => vec![("Clearance", 25.0), ("Retract", 20.0)],
    }
}

fn named(state: &State) -> Vec<(&'static str, f64)> {
    heights(state).iter().map(|h| (h.name(), h.radius)).collect()
}

fn near(got: &[(&str, f64)], want: &[(&str, f64)]) -> bool {
    got.len() == want.len() && got.iter().zip(want).all(|(g, w)| g.0 == w.0 && (g.1 - w.1).abs() < 1e-6)
}

fn plane_names(state: &State) -> Vec<&'static str> {
    height_planes(state).iter().map(|p| p.name).collect()
}

/// Every drawn point of `state` about the bar's TRUE axis: the radii seen,
/// and the lowest and highest station.
fn drawn_reach(state: &State, bar: Bar, radii: &[f64]) -> (Vec<usize>, f64, f64) {
    let d = drawn(state);
    let (mut seen, mut lo, mut hi) = (vec![0; radii.len()], f64::INFINITY, f64::NEG_INFINITY);
    for p in d.lines.iter().map(|l| [l[0], l[1], l[2]]).chain(d.fill.iter().copied()) {
        let (s, r) = bar.read(p.map(f64::from));
        (lo, hi) = (lo.min(s), hi.max(s));
        let k = radii.iter().position(|want| (r - want).abs() < 1e-3);
        seen[k.unwrap_or_else(|| panic!("{bar:?}: {p:?} stands at {r}, not one of {radii:?}"))] += 1;
    }
    (seen, lo, hi)
}

#[test]
fn every_radius_is_a_cylinder_about_the_axis_and_its_ends_reach_past_the_stock() {
    for bar in BARS {
        for kind in KINDS {
            let state = open(bar, true, 1.0, params(kind));
            assert!(near(&named(&state), &stated(kind)), "{kind:?} {bar:?}: {:?}", named(&state));
            let radii: Vec<f64> = stated(kind).iter().map(|h| h.1).collect();
            let (seen, lo, hi) = drawn_reach(&state, bar, &radii);
            assert!(seen.iter().all(|n| *n > 0), "{kind:?} {bar:?}: each radius draws: {seen:?}");
            // The ball's radius and 2 mm past each end of the STOCK, which
            // is longer than the model.
            let pad = BALL_R + 2.0;
            assert!((lo - (STOCK_ENDS.0 - pad)).abs() < 1e-3, "{kind:?} {bar:?}: the low end stands at {lo}");
            assert!((hi - (STOCK_ENDS.1 + pad)).abs() < 1e-3, "{kind:?} {bar:?}: the high end stands at {hi}");
        }
    }
}

#[test]
fn without_stock_the_cylinders_span_the_model_and_a_stock_radius_draws_nothing() {
    let mut p = params(OpType::RotaryParallel);
    if let OpParams::RotaryParallel { retract_r, .. } = &mut p {
        *retract_r = Some(RadialHeight::of(RadialSource::ModelMaxRadius, 4.0));
    }
    // The command refuses a stock radius with no stock, so the draft alone holds it.
    let mut state = open(LAID, false, 1.0, params(OpType::RotaryFlow));
    state.op_ui.params = p;
    assert!(near(&named(&state), &[("Retract", 10.0)]), "{:?}", named(&state));
    let (_, lo, hi) = drawn_reach(&state, LAID, &[10.0]);
    assert!((lo - (MODEL_ENDS.0 - 5.0)).abs() < 1e-3 && (hi - (MODEL_ENDS.1 + 5.0)).abs() < 1e-3, "{lo}..{hi}");
}

#[test]
fn no_flat_plane_stands_for_a_radius_and_a_z_keeps_its_plane() {
    for kind in KINDS {
        let state = open(LAID, true, 1.0, params(kind));
        let z: &[&str] = if matches!(kind, OpType::RotaryFlow | OpType::RotaryGuided) { &[] } else { &["Top", "Bottom"] };
        assert_eq!(plane_names(&state), z, "{kind:?}: only a height that is a Z has a plane");
    }
    // With no radius set, the heights are Z planes as before.
    let mut state = open(LAID, true, 1.0, params(OpType::RotaryParallel));
    if let OpParams::RotaryParallel { clearance_r, retract_r, top_r, .. } = &mut state.op_ui.params {
        (*clearance_r, *retract_r) = (None, None);
        *top_r = Some(RadialHeight::of(RadialSource::Absolute, 5.5));
    }
    assert_eq!(plane_names(&state), ["Clearance", "Bottom"], "a Top radius takes the Top plane away, and no other");
    assert!(near(&named(&state), &[("Top", 5.5)]), "{:?}", named(&state));
    if let OpParams::RotaryParallel { top_r, bottom_r, .. } = &mut state.op_ui.params {
        (*top_r, *bottom_r) = (None, Some(RadialHeight::of(RadialSource::Absolute, 0.0)));
    }
    assert_eq!(plane_names(&state), ["Clearance", "Top"], "a Bottom radius takes the Bottom plane away");
    assert!(near(&named(&state), &[("Bottom", 0.0)]), "a zero radius keeps its value for the key");
    assert!(drawn(&state).fill.is_empty(), "and draws no cylinder");
}

/// The number on screen is the number the program rides: the farthest point
/// of the generated path stands on the clearance cylinder, and its links on
/// the retract one - the tip's radius, or the ball center's where the tag
/// says so.
#[test]
fn the_cylinders_are_the_ones_the_generated_path_rides() {
    for kind in KINDS {
        let bar = if matches!(kind, OpType::RotaryContour | OpType::RotaryOffset) { Bar { axis: 2, at: [0.0; 3] } } else { LAID };
        let mut p = params(kind);
        // On the standing bar the rings run between two real Zs.
        if let OpParams::RotaryContour { top_z, bottom_z, .. } | OpParams::RotaryOffset { top_z, bottom_z, .. } = &mut p {
            (*top_z, *bottom_z) = (Height::fixed(16.0), Height::fixed(-14.0));
        }
        let mut state = open(bar, true, 1.0, p);
        generate(&mut state);
        let e = camcraft_app::model::find_by_name(&state.world, "R1").expect("op");
        let path = camcraft_app::model::toolpath_of(&state.world, &e).expect("a path").path;
        let heights = heights(&state);
        let ball_center = heights[0].ball_center;
        assert_eq!(ball_center, matches!(kind, OpType::RotaryFlow | OpType::RotaryGuided), "{kind:?}");
        let radii: Vec<f64> = path
            .moves
            .iter()
            .flat_map(|m| [m.from, m.to].map(|p| (p, m.axis.unwrap_or([0.0, 0.0, 1.0]))))
            .map(|(p, a)| {
                let up = if ball_center { BALL_R } else { 0.0 };
                bar.read([p.x + a[0] * up, p.y + a[1] * up, p.z + a[2] * up]).1
            })
            .collect();
        let farthest = radii.iter().copied().fold(0.0, f64::max);
        assert!((farthest - heights[0].radius).abs() < 1e-2, "{kind:?}: the path reaches {farthest}, drawn {}", heights[0].radius);
        if let Some(hop) = heights.get(1) {
            let on = radii.iter().filter(|r| (**r - hop.radius).abs() < 1e-2).count();
            assert!(on > 1, "{kind:?}: no link rides the drawn retract radius {}", hop.radius);
        }
    }
}

/// The tip kinds with a Top and a Bottom radius stated too: every number on
/// screen is one the program keeps. The cut runs between the Top and the
/// Bottom cylinder and reaches them, no rapid stands at the Clearance Z that
/// the page lists beside the radius (31.2 here), and the page's own radius
/// readback says the same number as the drawing.
#[test]
fn the_top_and_bottom_cylinders_bound_the_cut_and_the_page_reads_the_same_radii() {
    let at = |r| Some(RadialHeight::of(RadialSource::Absolute, r));
    // (kind, stated Bottom, lowest cut tip, highest cut tip): the contour
    // keeps whole rings inside the band, the offset has no Bottom radius.
    for (kind, bottom, low, high) in [
        (OpType::RotaryContour, Some(5.2), None, None),
        (OpType::RotaryParallel, Some(4.0), Some(4.0), Some(5.6)),
        (OpType::RotaryOffset, None, None, Some(5.6)),
    ] {
        let bar = if kind == OpType::RotaryParallel { LAID } else { Bar { axis: 2, at: [0.0; 3] } };
        let mut p = params(kind);
        match &mut p {
            OpParams::RotaryContour { top_r, bottom_r, top_z, bottom_z, .. } => {
                (*top_r, *bottom_r) = (at(5.6), bottom.and_then(at));
                (*top_z, *bottom_z) = (Height::fixed(16.0), Height::fixed(-14.0));
            }
            OpParams::RotaryParallel { top_r, bottom_r, .. } => (*top_r, *bottom_r) = (at(5.6), bottom.and_then(at)),
            OpParams::RotaryOffset { top_r, top_z, bottom_z, .. } => {
                *top_r = at(5.6);
                (*top_z, *bottom_z) = (Height::fixed(16.0), Height::fixed(-14.0));
            }
            _ => unreachable!(),
        }
        let mut state = open(bar, true, 1.0, p);
        generate(&mut state);
        let drawn = named(&state);
        let drawn_at = |name: &str| drawn.iter().find(|h| h.0 == name).map(|h| h.1);
        assert_eq!(drawn_at("Top"), Some(5.6), "{kind:?}");
        assert_eq!(drawn_at("Bottom"), bottom, "{kind:?}");

        let e = camcraft_app::model::find_by_name(&state.world, "R1").expect("op");
        let path = camcraft_app::model::toolpath_of(&state.world, &e).expect("a path").path;
        let tips = |rapid: bool| {
            let of = path.moves.iter().filter(move |m| (m.kind == camcraft_app::cl::MoveKind::Rapid) == rapid);
            of.flat_map(|m| [m.from, m.to]).map(|p| bar.read([p.x, p.y, p.z]).1).collect::<Vec<f64>>()
        };
        let highest_rapid = tips(true).into_iter().fold(0.0, f64::max);
        assert!((highest_rapid - 16.2).abs() < 1e-2, "{kind:?}: the rapids reach {highest_rapid}");
        // A feed move that lifts to the links' level is no cut.
        let cuts: Vec<f64> = tips(false).into_iter().filter(|r| *r < 7.0).collect();
        let (lo, hi) = cuts.iter().fold((f64::INFINITY, 0.0_f64), |(l, h), r| (l.min(*r), h.max(*r)));
        assert!(hi <= 5.6 + 2e-2 && lo >= bottom.unwrap_or(0.0) - 2e-2, "{kind:?}: the cut runs {lo}..{hi}");
        assert!(high.is_none_or(|v: f64| (hi - v).abs() < 2e-2), "{kind:?}: the first cut stands at {hi}");
        assert!(low.is_none_or(|v: f64| (lo - v).abs() < 2e-2), "{kind:?}: the last cut stands at {lo}");

        let (setup, src) = (interact::shown_setup(&state), state.op_ui.src());
        for (slot, h) in operation::radial_fields(&state.op_ui.params).expect("radii").into_iter().enumerate() {
            let Some(h) = h else { continue };
            let echo = crate::operations::radial_echo(&state.world, setup.as_deref(), Some(&src), None, NAMES[slot], &h);
            let shown: f64 = echo.trim_start_matches("(= R ").trim_end_matches(')').parse().unwrap_or_else(|_| panic!("{echo}"));
            assert_eq!(drawn_at(NAMES[slot]).map(|r| (r * 1e3).round()), Some((shown * 1e3).round()), "{kind:?}: the page reads {echo}");
        }
    }
}

/// The links hop at the lower of the two radii, as the generators read them.
#[test]
fn a_retract_above_clearance_draws_where_the_links_hop() {
    let mut state = open(LAID, true, 1.0, params(OpType::RotaryParallel));
    if let OpParams::RotaryParallel { retract_r, .. } = &mut state.op_ui.params {
        *retract_r = Some(RadialHeight::of(RadialSource::Absolute, 40.0));
    }
    assert!(near(&named(&state), &[("Clearance", 16.2), ("Retract", 16.2)]), "{:?}", named(&state));
}

/// A bar that is no shape of revolution cuts about the stated line under
/// Rotary Parallel's own judge (#7175), so its cylinders draw there too.
#[test]
fn a_part_that_is_not_round_draws_about_the_stated_axis() {
    let mut p = params(OpType::RotaryParallel);
    if let OpParams::RotaryParallel { stated_axis, .. } = &mut p {
        *stated_axis = Some([1.0, 0.0, 0.0]);
    }
    let state = open(LAID, true, 0.6, p);
    // The page asks first, under the whole-model judge, which reads no axis
    // here: its answer must not stand in for the kind's own.
    let (setup, src) = (interact::shown_setup(&state), state.op_ui.src());
    let page = height_memo::radial_axis(&state.world, setup.as_deref(), &src, Some([1.0, 0.0, 0.0]));
    assert!(page.is_none(), "the two judges differ on this bar");
    assert!(!drawn(&state).fill.is_empty(), "the page's answer does not hide the cylinders");
    let (seen, ..) = drawn_reach(&state, LAID, &[16.2, 11.2]);
    assert!(seen.iter().all(|n| *n > 0), "{seen:?}");
}

#[test]
fn an_axis_that_cannot_be_read_a_hidden_operation_and_no_operation_draw_nothing() {
    use camcraft_app::commands::UpdateModel;
    use camcraft_app::geometry::{Point3, cube};
    for kind in KINDS {
        let mut state = open(LAID, true, 1.0, params(kind));
        assert!(!drawn(&state).fill.is_empty(), "{kind:?}: drawn at first");
        state.hidden_paths.push("R1".into());
        assert!(drawn(&state).fill.is_empty() && heights(&state).is_empty(), "{kind:?}: a hidden operation draws none");
        state.hidden_paths.clear();
        let name = std::mem::take(&mut state.op_ui.name);
        assert!(drawn(&state).fill.is_empty() && heights(&state).is_empty(), "{kind:?}: no open operation, none");
        state.op_ui.name = name;
        let block = cube(Point3::ZERO, Point3::new(2.0, 3.0, 4.0));
        state.history.execute(&state.world, UpdateModel::new(&state.world, "bar", block).expect("cube"));
        let d = drawn(&state);
        assert!(d.fill.is_empty() && d.lines.is_empty(), "{kind:?}: a block has no axis, so no cylinder");
        assert!(!plane_names(&state).contains(&"Clearance"), "{kind:?}: and no plane in its place");
    }
}

#[test]
fn the_cylinder_follows_the_draft_before_apply() {
    let mut state = open(LAID, true, 1.0, params(OpType::RotaryFlow));
    if let OpParams::RotaryFlow { clearance_z, retract_z, .. } = &mut state.op_ui.params {
        (*clearance_z, *retract_z) = (Height::fixed(31.0), None);
    }
    drawn_reach(&state, LAID, &[31.0]);
    assert_eq!(heights(&state).len(), 1, "no Retract radius, no second cylinder");
}

/// The tags name each height, say where a radius is the ball center's, and
/// stand at the cylinder's own edge.
#[test]
fn each_cylinder_has_a_name_tag_as_the_planes_do() {
    let mut state = open(LAID, true, 1.0, params(OpType::RotaryFlow));
    state.cam = crate::viewport::Camera::frame([0.0; 3], 60.0).toward([0.0, -1.0, 0.0]);
    let tags = height_labels(&state, 1.5);
    let names: Vec<_> = tags.iter().map(|t| t.2).collect();
    assert_eq!(names, ["Clearance (ball center)", "Retract (ball center)"]);
    let mvp = state.cam.mvp(1.5);
    let ends = [STOCK_ENDS.0 - 5.0, STOCK_ENDS.1 + 5.0].map(|x| interact::project_uv(&mvp, [x, 0.0, 0.0]).expect("in view")[0]);
    let right = ends[0].max(ends[1]);
    assert!(tags.iter().all(|t| (t.0[0] - right).abs() < 0.02), "the tags {tags:?} stand at the right end {right}");
    let state = open(LAID, true, 1.0, params(OpType::RotaryParallel));
    let mut names: Vec<_> = height_labels(&state, 1.5).iter().map(|t| t.2).collect();
    names.sort_unstable();
    assert_eq!(names, ["Bottom", "Clearance", "Retract", "Top"], "a plane and a cylinder each have one tag");
}

/// The scene carries the fill as a translucent part, a still frame builds no
/// shape and fits no axis, and a click takes what it took without it.
#[test]
fn the_fill_is_a_fill_part_a_still_frame_builds_nothing_and_a_click_passes_through() {
    let mut state = open(LAID, true, 1.0, params(OpType::RotaryParallel));
    let scene = crate::egui_app::world::collect(&state);
    let walls: Vec<_> = scene.parts.iter().filter(|p| p.fill && p.classes.first().is_some_and(|c| *c >= 1.0)).collect();
    assert_eq!(walls.len(), 1, "one fill part holds the walls");
    assert_eq!(walls[0].verts, *drawn(&state).fill);
    assert!(!walls[0].stock && !walls[0].selected);
    // The upload is keyed by the kept list, not by a hash of its points.
    let keyed = scene.sources.iter().any(|(i, s)| std::ptr::eq(&scene.parts[*i], walls[0]) && std::sync::Arc::ptr_eq(s, &drawn(&state).fill));
    assert!(keyed, "the walls' part names the kept list as its source");
    let (shapes, fits) = (radial_cylinder::builds(), height_memo::radial_builds());
    for _ in 0..3 {
        let again = crate::egui_app::world::collect(&state);
        assert_eq!(again.digest(), scene.digest(), "a still frame uploads nothing");
        height_labels(&state, 1.5);
    }
    assert_eq!((radial_cylinder::builds(), height_memo::radial_builds()), (shapes, fits), "a still frame builds nothing");
    // The panel's radius rows ask under their own judge: the two answers
    // stay side by side.
    let src = state.op_ui.src();
    for _ in 0..3 {
        height_memo::radial_axis(&state.world, interact::shown_setup(&state).as_deref(), &src, None);
        drawn(&state);
    }
    assert!(height_memo::radial_builds() <= fits + 1, "the page and the view do not push each other out");

    state.cam = crate::viewport::Camera::frame([0.0; 3], 40.0).toward([0.4, -1.0, 0.5]);
    (state.viewport_rect, state.viewport_hot) = (([0.0, 0.0], [900.0, 600.0]), true);
    let hover = |state: &mut State| -> Vec<Option<(String, usize)>> {
        (0..30)
            .flat_map(|i| (0..20).map(move |j| [30.0 * i as f32 + 15.0, 30.0 * j as f32 + 15.0]))
            .map(|p| {
                interact::update_hover(state, p, false);
                state.hover.as_ref().map(|h| (h.entity.clone(), h.facet))
            })
            .collect()
    };
    let with = hover(&mut state);
    assert!(with.iter().any(Option::is_some) && with.iter().any(Option::is_none), "some points hit the work, some miss");
    state.hidden_paths.push("R1".into());
    assert!(drawn(&state).fill.is_empty());
    assert_eq!(hover(&mut state), with, "the walls take no hover, so no click");
}
