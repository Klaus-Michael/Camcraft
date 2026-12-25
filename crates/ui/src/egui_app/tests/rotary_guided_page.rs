//! #6463, the property panel: the Rotary Guided page. The Passes tab
//! draws the stated axis group, the stepover, cusp height and lateral
//! shift rows and the axial window group, and says in words that the
//! guides steer and do not bound the area; the window arms, applies and
//! undoes; on the Geometry tab two guides picked on a twisted bar read
//! as Guide 1 and Guide 2, and the op generates; a stated lead shows
//! the lead and lag rows. Asserted structurally per crates/ui/AGENTS.md:
//! labels, roles, painted text. No pixels; the one renderer is the
//! opt-in evidence generator for the PR's screenshots.
//! Provenance: our own page law and fixture; no vendor material.

use super::*;
use crate::operations::quick_params;
use camcraft_app::commands::{AddTool, CreateOperation, ImportModel, LoadMachine, SetStock};
use camcraft_app::geometry::{Mesh, Point3, Triangle, feature, quat_from_axis_angle};
use camcraft_app::operation::{FeatureSel, GeoSel, OpParams, OpType, SrcRef};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use egui::accesskit::Role;

use super::super::dialog_tests::page;

const TAU: f64 = std::f64::consts::TAU;
/// The bar's half length and hexagon corner radius.
const HALF_L: f64 = 16.0;
const CORNER_R: f64 = 6.0;

/// The bar's twist: left hand on one half, right hand on the other.
fn phi(s: f64) -> f64 {
    0.08 * s * s / (2.0 * HALF_L)
}

/// A hexagonal bar laid on X whose section turns by `phi` along it, so
/// its corner creases are helical feature chains; wound outward.
fn twisted_bar() -> Vec<Triangle> {
    let n = 64usize;
    let s_of = |i: usize| -HALF_L + 2.0 * HALF_L * i as f64 / n as f64;
    let p = |i: usize, j: usize| {
        let th = phi(s_of(i)) + TAU * (j % 6) as f64 / 6.0;
        Point3::new(s_of(i), CORNER_R * th.cos(), CORNER_R * th.sin())
    };
    let mut f = Vec::new();
    for i in 0..n {
        for j in 0..6 {
            f.push(Triangle::new(p(i, j), p(i, j + 1), p(i + 1, j + 1)));
            f.push(Triangle::new(p(i, j), p(i + 1, j + 1), p(i + 1, j)));
        }
    }
    let (lo, hi) = (Point3::new(-HALF_L, 0.0, 0.0), Point3::new(HALF_L, 0.0, 0.0));
    for j in 0..6 {
        f.push(Triangle::new(lo, p(0, j + 1), p(0, j)));
        f.push(Triangle::new(hi, p(n, j), p(n, j + 1)));
    }
    f
}

/// The microARC mill, a d12.4 bar stock laid on X, the twisted bar, the
/// BN-0600 ball and one seeded Rotary Guided "Op", its Passes tab open.
pub(super) fn opened_guided() -> State {
    let mut state = State::new();
    let w = &state.world;
    state.history.execute(w, LoadMachine::builtin(w, "Tormach 770MX + microARC 4").expect("machine"));
    let loc = Location { pos: Point3::new(-HALF_L, 0.0, 0.0), rot: quat_from_axis_angle(1, std::f64::consts::FRAC_PI_2) };
    let stock = SetStock::new(w, StockShape::Cylinder { diameter: 12.4, height: 2.0 * HALF_L }, loc).expect("stock");
    state.history.execute(w, stock);
    let ball = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == "BN-0600").map(|(_, t)| t).expect("ball");
    state.history.execute(w, AddTool::new(w, "BN-0600", ball).expect("tool"));
    state.history.execute(w, ImportModel::from_mesh("bar", Mesh::from_facets(twisted_bar())));
    let params = quick_params(OpType::RotaryGuided as usize);
    let op = CreateOperation::new(w, "Op", "BN-0600", SrcRef::Stock, params).expect("operation");
    state.history.execute(w, op);
    state.pending.push_back(CommandKind::Select(Some("Op".into())));
    state.drain_actions();
    state.ui_target = UiTarget::Operation("Op".into());
    state.sync_ops_ui();
    state.op_tab = super::super::op_tabs::SEC_PASSES;
    state
}

/// The chains of the bar's corner `k`: every feature chain whose points
/// all stand on that corner's helix.
fn corner(state: &State, k: usize) -> Vec<GeoSel> {
    let bar = model::find_by_name(&state.world, "bar").expect("bar");
    let f = model::features_of(&state.world, &bar).expect("features");
    let on = |q: &[f64; 3]| {
        let d = (q[2].atan2(q[1]) - phi(q[0]) - TAU * k as f64 / 6.0).rem_euclid(TAU);
        d.min(TAU - d) < 1e-6 && (q[1].hypot(q[2]) - CORNER_R).abs() < 1e-6
    };
    feature::chains(&f)
        .into_iter()
        .filter(|c| {
            let pts = feature::chain_points(&f, c);
            pts.len() >= 2 && pts.iter().all(on)
        })
        .map(|c| GeoSel { entity: "bar".into(), feature: FeatureSel::Chain(c.id) })
        .collect()
}

pub(super) fn painted_texts(h: &Harness<'static, State>) -> Vec<String> {
    fn walk(shape: &egui::Shape, out: &mut Vec<String>) {
        match shape {
            egui::Shape::Text(t) => out.push(t.galley.text().to_owned()),
            egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    for s in &h.output().shapes {
        walk(&s.shape, &mut out);
    }
    out
}

fn window_of(params: &OpParams) -> Option<[f64; 2]> {
    match params {
        OpParams::RotaryGuided { axial_window, .. } => *axial_window,
        _ => panic!("not a Rotary Guided"),
    }
}

fn live(state: &State) -> OpParams {
    let e = model::find_by_name(&state.world, "Op").expect("the op");
    model::operation_of(&state.world, &e).expect("op").params
}

#[test]
fn the_guided_passes_tab_draws_its_rows_and_says_the_guides_steer() {
    let mut h = page(opened_guided());
    h.run();
    for label in ["Stated rotation axis", super::super::off_tip::ROW, "Stepover", "Cusp height", "Axial window"] {
        h.get_by_role_and_label(Role::Label, label);
    }
    // The pose is radial on this kind: no lead or side tilt rows to set,
    // and the seed's shift is 0, so the choice reads Off (#8249).
    assert!(h.query_by_label("Tool lead angle").is_none(), "no lead row");
    assert!(h.query_by_label("Lateral shift").is_none(), "Off: no shift row");
    assert!(h.query_by_label("Link style").is_none(), "Lift links only");
    h.ctx.style_mut_of(h.ctx.theme(), |s| s.interaction.tooltip_delay = 0.0);
    h.hover_at(h.get_by_role_and_label(Role::Label, "Cusp height").rect().center());
    h.run_steps(2);
    let texts = painted_texts(&h);
    assert!(
        texts.iter().any(|t| t.contains("the guides steer, they do not bound")),
        "the steering hint is painted; painted: {texts:?}"
    );
}

#[test]
fn the_axial_window_arms_applies_and_undoes() {
    let mut h = page(opened_guided());
    h.run();
    assert_eq!(window_of(&h.state().op_ui.params), None, "the seed has no window");
    let row = h.get_by_role_and_label(Role::Label, "Axial window").rect();
    let toggle = h
        .query_all_by(|n| n.role() == Role::CheckBox)
        .find(|n| (n.rect().center().y - row.center().y).abs() < row.height())
        .expect("the window group's checkbox");
    toggle.click();
    h.run_steps(2);
    assert_eq!(window_of(&h.state().op_ui.params), Some([-10.0, 10.0]), "arming seeds the window");
    h.get_by_role_and_label(Role::Label, "From");
    h.get_by_role_and_label(Role::Label, "To");
    assert_eq!(window_of(&live(h.state())), None, "a staged arm must not write the document");
    h.get_by_label("Apply").click();
    h.run();
    h.state_mut().drain_actions();
    assert_eq!(window_of(&live(h.state())), Some([-10.0, 10.0]), "Apply commits the window");
    let st = h.state_mut();
    assert!(st.history.undo(&st.world), "Apply adds one undoable command");
    assert_eq!(window_of(&live(h.state())), None, "one undo restores the whole bar");
}

/// The page with corners 0 and 3 picked as the viewport picks them
/// (each chain appended to the op), its Geometry tab open.
fn two_guides_on_geo() -> State {
    let mut state = opened_guided();
    let (a, b) = (corner(&state, 0), corner(&state, 3));
    assert!(!a.is_empty() && !b.is_empty(), "corners 0 and 3 stand as chains");
    for pick in a.into_iter().chain(b) {
        crate::interact::queue_feature_pick(&mut state, pick, true);
        state.drain_actions();
    }
    state.sync_ops_ui();
    state.op_tab = super::super::op_tabs::SEC_GEO;
    state
}

#[test]
fn two_picked_guides_read_as_guide_1_and_2_and_the_op_generates() {
    let mut h = page(two_guides_on_geo());
    h.run();
    let texts = painted_texts(&h);
    for want in ["Guide 1 ·", "Guide 2 ·"] {
        assert!(texts.iter().any(|t| t.starts_with(want)), "{want} is painted: {texts:?}");
    }
    let st = h.state_mut();
    assert!(matches!(live(st), OpParams::RotaryGuided { .. }));
    st.pending.push_back(CommandKind::GenerateOperation("Op".into()));
    st.settle();
    let e = model::find_by_name(&st.world, "Op").expect("the op");
    let tp = model::toolpath_of(&st.world, &e).unwrap_or_else(|| {
        let why: Vec<String> = crate::egui_app::issues_card::rows::collect(st).into_iter().map(|r| r.cause).collect();
        panic!("the op generated: {why:?}")
    });
    assert!(tp.path.moves.len() > 100, "the guided passes: {} moves", tp.path.moves.len());
    assert!(
        tp.path.notes.iter().any(|n| n.contains("join into 2 guides")),
        "the two picks are two guides: {:?}",
        tp.path.notes
    );
}

/// The chains of the bar's two end loops (the hexagon rims at
/// x = +-HALF_L, in pieces): the picks Rotary Flow takes as its band's
/// sides.
fn end_loops(state: &State) -> Vec<GeoSel> {
    let bar = model::find_by_name(&state.world, "bar").expect("bar");
    let f = model::features_of(&state.world, &bar).expect("features");
    feature::chains(&f)
        .into_iter()
        .filter(|c| {
            let pts = feature::chain_points(&f, c);
            pts.len() >= 2 && pts.iter().all(|q| (q[0].abs() - HALF_L).abs() < 1e-6)
        })
        .map(|c| GeoSel { entity: "bar".into(), feature: FeatureSel::Chain(c.id) })
        .collect()
}

/// #7308: the user's case - the two end loops picked for Rotary
/// Flow, moved to Rotary Guided, its Geometry tab open.
fn end_loops_on_geo() -> State {
    let mut state = opened_guided();
    let loops = end_loops(&state);
    // Each hexagon rim stands as six pieces (the corner creases split
    // it); the user Ctrl+clicks them all, as for Rotary Flow.
    assert_eq!(loops.len(), 12, "the bar's two end loops, six pieces each");
    for pick in loops {
        crate::interact::queue_feature_pick(&mut state, pick, true);
        state.drain_actions();
    }
    state.sync_ops_ui();
    state.op_tab = super::super::op_tabs::SEC_GEO;
    state
}

/// #7308: the Geometry tab says what a guide pick is before the pick,
/// in view, and its hover gives the whole rule: along the part, not an
/// end loop (Rotary Flow's pick), pieces join, a tangent seam needs the
/// model imported again. Mutation: without `pick_row` in the Selection
/// group, the line is not there.
#[test]
fn the_guided_geometry_tab_says_what_a_guide_pick_is() {
    use super::super::rotary_guided_page::{PICK_LINE, pick_tip};
    let mut h = page(end_loops_on_geo());
    h.run();
    let line = h.get_by_role_and_label(Role::Label, PICK_LINE).rect();
    let select = h.get_by_label("Click selects:").rect();
    assert!(line.bottom() <= select.top() + 1.0, "the line comes first in the Selection group");
    for want in ["run along the part", "direction the passes go", "not an end loop or rim", "Rotary Flow takes those"] {
        assert!(PICK_LINE.contains(want), "{want}");
    }
    h.ctx.style_mut_of(h.ctx.theme(), |s| s.interaction.tooltip_delay = 0.0);
    h.hover_at(line.center());
    h.run_steps(2);
    let texts = painted_texts(&h).join("\n");
    let tip = pick_tip();
    for want in [
        "runs one way along the rotation axis, in the direction the passes travel",
        "Rotary Guided refuses it by name",
        "Rotary Flow takes those",
        "join into one guide",
        &format!("{} adds a piece", crate::shortcut_keys::chord("click")),
        "B-rep face table",
        "import the model again",
    ] {
        assert!(tip.contains(want), "the tip says {want:?}: {tip}");
        assert!(texts.contains(want), "the tip is painted on hover ({want:?}): {texts}");
    }
}

/// #7308: the line is Rotary Guided's own. Another kind's Geometry tab
/// (the dialog fixture's Face op) does not show it.
#[test]
fn another_kind_s_geometry_tab_has_no_guide_pick_line() {
    let mut state = super::super::dialog_tests::opened(super::super::dialog_tests::face());
    state.op_tab = super::super::op_tabs::SEC_GEO;
    let mut h = page(state);
    h.run();
    h.get_by_label("Click selects:");
    assert!(h.query_by_label_contains("Pick the guides").is_none(), "no guide line off Rotary Guided");
}

/// #6462 review: a lead or lag stated by the project (refused at
/// generate) shows its rows, so the desktop can set it back to 0.
#[test]
fn a_stated_lead_shows_the_lead_and_lag_rows() {
    let mut state = opened_guided();
    if let OpParams::RotaryGuided { lead_deg, .. } = &mut state.op_ui.params {
        *lead_deg = 5.0;
    }
    let mut h = page(state);
    h.run();
    h.get_by_role_and_label(Role::Label, "Tool lead angle");
    h.get_by_role_and_label(Role::Label, "Side tilt angle");
}

/// #6463 evidence for the PR body: the properties panel on the Geometry
/// tab with two guides picked, and on the Passes tab, as PNGs named
/// `<tag>-geometry.png` and `<tag>-passes.png`. Run on #6577's head
/// for "before" (the file copied there) and here for "after".
#[test]
#[ignore = "evidence generator: opt-in with CAMCRAFT_6463_SHOTS_OUT"]
fn render_rotary_guided_evidence_6463() {
    let _gpu = crate::headless_gpu::gpu_guard(); // #3605: the kittest renderer makes devices
    let Some(out) = std::env::var_os("CAMCRAFT_6463_SHOTS_OUT").map(std::path::PathBuf::from) else { return };
    let tag = std::env::var("CAMCRAFT_6463_SHOTS_TAG").unwrap_or_else(|_| "after".into());
    let _ = std::fs::create_dir_all(&out);
    for (state, name) in [(two_guides_on_geo(), "geometry"), (opened_guided(), "passes")] {
        let mut h = Harness::builder()
            .with_size(Vec2::new(620.0, 900.0))
            .build_ui_state(|ui, st: &mut State| super::super::pages::properties(ui, st, &super::super::theme::current()), state);
        h.run_steps(4);
        h.render().expect("render").save(out.join(format!("{tag}-{name}.png"))).expect("save image");
    }
}

/// #7308 evidence for the PR body: the whole window with the two end
/// loops picked on Rotary Guided's Geometry tab, dark and light, as
/// `<tag>_<theme>_geometry.png`; when the pick line is there, also with
/// its hover tip open (`<tag>_<theme>_tip.png`). Run on main for
/// "before" (the file copied there) and here for "after". Opt-in: writes
/// PNGs only when `CAMCRAFT_7308_SHOTS_OUT` names a folder.
#[test]
#[ignore = "evidence generator: opt-in with CAMCRAFT_7308_SHOTS_OUT"]
fn render_guided_pick_line_evidence_7308() {
    let _gpu = crate::headless_gpu::gpu_guard(); // #3605: the kittest renderer makes devices
    let Some(out) = std::env::var_os("CAMCRAFT_7308_SHOTS_OUT").map(std::path::PathBuf::from) else { return };
    let tag = std::env::var("CAMCRAFT_7308_SHOTS_TAG").unwrap_or_else(|_| "after".into());
    let _ = std::fs::create_dir_all(&out);
    for theme in ["dark", "light"] {
        let mut sh = ShellUi::blank();
        sh.state = end_loops_on_geo();
        let mut h = Harness::builder().with_size(Vec2::new(1366.0, 768.0)).build_ui_state(frame, sh);
        theme_set(&mut h.state_mut().state.session_prefs, &ThemeRef::Named(theme.to_owned()));
        crate::actions::target(&mut h.state_mut().state, UiTarget::Operation("Op".into()));
        h.state_mut().state.op_tab = super::super::op_tabs::SEC_GEO;
        h.run_steps(6);
        h.render().expect("render").save(out.join(format!("{tag}_{theme}_geometry.png"))).expect("save image");
        let line = h.query_by_label_contains("Pick the guides").map(|n| n.rect().center());
        if let Some(at) = line {
            h.ctx.style_mut_of(h.ctx.theme(), |s| s.interaction.tooltip_delay = 0.0);
            h.hover_at(at);
            h.run_steps(3);
            h.render().expect("render").save(out.join(format!("{tag}_{theme}_tip.png"))).expect("save image");
        }
    }
}
