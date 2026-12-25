//! #8179: the experimental mark of a V2 path. With DEBUGGING V2 PATHS on,
//! a 2D Contour that V2 plans shows "experimental" in the status strip
//! (while it is the selected operation) and on its row of the operation
//! list ("V2" in the place of the state word, "experimental" in the row's
//! tooltip); with it off, no row and no strip shows it; a project saved with a
//! V2 path shows it again after it is opened: the strip at once, the row when
//! V2 is on (with V2 off the path is stale, #8181). The mark reads the app's one
//! test (`planner_choice::is_v2_path`), the same that holds the post.
//! Provenance: our own tests; the job is the square pocket of
//! `crates/app/tests/view_prefs/planner_compare_square.rs` (#7776).
//!
//! Gate map (#8179): covers ui::egui_app (browser_tree, panes::status_chips)
//! and app::operation (planner_choice::is_v2_path, post_hold).

use super::*;
use crate::egui_app::browser_kit::count_on_row;
use crate::egui_app::browser_tree::{EXPERIMENTAL_SUFFIX, Leaf, V2_ROW_MARK};
use crate::egui_app::panes::status_chips;
use crate::egui_app::settings_planner::set_debug_v2_paths;
use crate::state::UiTarget;
use camcraft_app::commands::{AddTool, CreateOperation, ImportModel, SetStock};
use camcraft_app::geometry::feature::FaceKind;
use camcraft_app::geometry::{Mesh, Point3, Triangle};
use camcraft_app::machining2d::{Lead, Side};
use camcraft_app::operation::planner_choice::planner_env_override;
use camcraft_app::operation::{self, FeatureSel, GeoSel, Height, OpStatus, OpType, SrcRef};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;

const ROUGH: &str = "Op0";
const OP: &str = "Op1";
const TOOL: &str = "EM-0600-4FL";
const FLOOR: f64 = 3.0;
const MARK: &str = status_chips::EXPERIMENTAL;

/// A 40x40x8 block with one blind 24x24 square pocket down to [`FLOOR`].
fn square_block() -> Mesh {
    let sq = |s: f64, i: usize, z: f64| {
        let (x, y) = [(-s, -s), (s, -s), (s, s), (-s, s)][i % 4];
        Point3::new(x, y, z)
    };
    let (inner, outer) = (|i, z| sq(12.0, i, z), |i, z| sq(20.0, i, z));
    let mut f = Vec::new();
    for k in 0..4usize {
        let j = k + 1;
        let mut quad = |a: Point3, b: Point3, c: Point3, d: Point3| {
            f.push(Triangle::new(a, b, c));
            f.push(Triangle::new(a, c, d));
        };
        quad(inner(j, 8.0), inner(k, 8.0), outer(k, 8.0), outer(j, 8.0));
        quad(inner(k, 8.0), inner(j, 8.0), inner(j, FLOOR), inner(k, FLOOR));
        quad(outer(j, 8.0), outer(k, 8.0), outer(k, 0.0), outer(j, 0.0));
        f.push(Triangle::new(Point3::new(0.0, 0.0, FLOOR), inner(k, FLOOR), inner(j, FLOOR)));
        f.push(Triangle::new(Point3::new(0.0, 0.0, 0.0), outer(j, 0.0), outer(k, 0.0)));
    }
    Mesh::from_facets(f)
}

/// The square pocket roughed by a 2D Pocket ([`ROUGH`], the old planner)
/// and an inside 2D Contour ([`OP`]) of the same tool, not generated yet.
fn square_job() -> Harness<'static, ShellUi> {
    assert_eq!(planner_env_override(), None, "CAMCRAFT_PLANNER is set: unset it to run this pin");
    let mut h = Harness::builder().with_size(Vec2::new(1280.0, 720.0)).build_ui_state(frame, ShellUi::blank());
    let st = &mut h.state_mut().state;
    st.gen_jobs.background = false;
    let tool = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog");
    st.history.execute(&st.world, AddTool::new(&st.world, TOOL, tool).expect("tool"));
    st.history.execute(&st.world, ImportModel::from_mesh("part", square_block()));
    let at = Location { pos: Point3::new(-20.0, -20.0, 0.0), ..Location::default() };
    st.history.execute(&st.world, SetStock::new(&st.world, StockShape::Box { dx: 40.0, dy: 40.0, dz: 8.0 }, at).expect("stock"));
    let part = model::find_by_name(&st.world, "part").expect("part");
    let floor = model::features_of(&st.world, &part)
        .expect("features")
        .faces
        .iter()
        .find(|fa| matches!(fa.kind, FaceKind::Planar) && fa.normal[2] > 0.5 && (fa.offset - FLOOR).abs() < 1e-6)
        .map(|fa| fa.id)
        .expect("the floor face");
    let src = SrcRef::Selection(vec![GeoSel { entity: "part".into(), feature: FeatureSel::Face(floor) }]);
    let mut p = operation::seed_params(OpType::Pocket.ordinal());
    if let OpParams::Pocket { clearance_z, retract_z, top_z, bottom_z, stepdown, stock_to_leave, stepover, climb, .. } = &mut p {
        (*clearance_z, *top_z, *bottom_z) = (Height::fixed(20.0), Height::fixed(8.0), Height::fixed(FLOOR));
        *retract_z = Some(Height::fixed(10.0));
        (*stepdown, *stock_to_leave, *stepover) = (5.0, 0.2, 2.0);
        *climb = false; // conventional, which V2 refuses (#7795): its v1 path stays current beside a V2 Contour
    }
    st.history.execute(&st.world, CreateOperation::new(&st.world, ROUGH, TOOL, src.clone(), p).expect("rough"));
    let mut p = operation::seed_params(OpType::Contour.ordinal());
    if let OpParams::Contour { clearance_z, retract_z, top_z, bottom_z, stepdown, side, lead, .. } = &mut p {
        (*clearance_z, *retract_z) = (Height::fixed(20.0), Height::fixed(10.0));
        (*top_z, *bottom_z, *stepdown) = (Height::fixed(8.0), Height::fixed(FLOOR), 5.0);
        (*side, *lead) = (Side::Inside, Lead::Arc { radius: 3.0 });
    }
    st.history.execute(&st.world, CreateOperation::new(&st.world, OP, TOOL, src, p).expect("contour"));
    generate(st, ROUGH);
    h
}

/// Generate `name` through the shell's own door; it must make a path.
fn generate(st: &mut State, name: &str) {
    st.generate_now_or_queue(name.into());
    let e = model::find_by_name(&st.world, name).expect("op");
    assert_eq!(operation::status_of(&st.world, &e), OpStatus::Ok, "{name}: {:?}", st.feedback);
}

/// The row of `name` in the operation list: its suffix (the tooltip's
/// text) and the word that stands in the place of the state word.
fn row_marks(st: &State, name: &str) -> (String, Option<&'static str>) {
    let (rows, leaves) = panes::browser_rows(st);
    let ix = leaves.iter().position(|l| *l == Leaf::Op(name.into())).expect("the op row");
    (rows[ix].suffix.clone(), rows[ix].mark)
}

/// Make `name` the selected operation and draw.
fn select(h: &mut Harness<'static, ShellUi>, name: &str) {
    h.state_mut().state.ui_target = UiTarget::Operation(name.into());
    h.run_steps(2);
}

/// What the last frame painted: (V2 row marks, status strip chips).
fn painted_marks(h: &Harness<'static, ShellUi>) -> (usize, usize) {
    let texts = super::structural::painted(h);
    let count = |word: &str| texts.iter().filter(|(t, _)| t == word).count();
    (count(V2_ROW_MARK), count(MARK))
}

fn assert_marked(h: &mut Harness<'static, ShellUi>, why: &str) {
    let (suffix, mark) = row_marks(&h.state().state, OP);
    assert!(suffix.starts_with(EXPERIMENTAL_SUFFIX.trim_start()), "{why}: {suffix}");
    assert_eq!(mark, Some(V2_ROW_MARK), "{why}: the mark stands on the row");
    let (suffix, mark) = row_marks(&h.state().state, ROUGH);
    assert!(!suffix.contains(MARK) && mark.is_none(), "{why}: the old planner's row has no mark: {suffix}");
    select(h, OP);
    assert_eq!(status_chips::experimental(&h.state().state), Some(MARK), "{why}");
    assert_eq!(painted_marks(h), (1, 1), "{why}: the V2 row and the status strip's chip");
    select(h, ROUGH);
    assert_eq!(status_chips::experimental(&h.state().state), None, "{why}: an old-planner op selected");
    assert_eq!(painted_marks(h), (1, 0), "{why}: the V2 row only, no chip");
}

#[test]
fn a_v2_contour_shows_the_experimental_mark_in_the_status_strip_and_the_operation_list() {
    let mut h = square_job();
    let st = &mut h.state_mut().state;
    set_debug_v2_paths(st, true);
    generate(st, OP);
    assert_marked(&mut h, "V2 on");
    // The post hold does not change: the V2 path holds it as one review line.
    let st = &h.state().state;
    let e = model::find_by_name(&st.world, OP).expect("op");
    assert_eq!(operation::post_hold(&st.world, &e).review, 1, "the V2 path holds the post");
}

#[test]
fn with_v2_off_no_operation_shows_the_experimental_mark() {
    let mut h = square_job();
    let st = &mut h.state_mut().state;
    assert!(!st.debug_v2_paths, "off is the default");
    generate(st, OP);
    for name in [ROUGH, OP] {
        let (suffix, mark) = row_marks(&h.state().state, name);
        assert!(!suffix.contains(MARK) && mark.is_none(), "{name}: {suffix}");
        select(&mut h, name);
        assert_eq!(status_chips::experimental(&h.state().state), None, "{name}");
        assert_eq!(painted_marks(&h), (0, 0), "{name}: no mark with V2 off");
    }
}

#[test]
fn a_stale_v2_row_shows_stale_not_the_v2_mark() {
    let mut h = square_job();
    let st = &mut h.state_mut().state;
    set_debug_v2_paths(st, true);
    generate(st, OP);
    // An edit leaves the V2 path on record, older than its inputs.
    let e = model::find_by_name(&st.world, OP).expect("op");
    let mut p = model::operation_of(&st.world, &e).expect("op").params;
    if let OpParams::Contour { stepdown, .. } = &mut p {
        *stepdown = 4.0;
    }
    st.pending.push_back(CommandKind::EditOperationParams { name: OP.into(), params: p });
    st.drain_actions();
    assert_eq!(operation::status_of(&st.world, &e), OpStatus::Stale);
    let (rows, leaves) = panes::browser_rows(st);
    let row = &rows[leaves.iter().position(|l| *l == Leaf::Op(OP.into())).expect("the op row")];
    assert_eq!(row.mark, Some(V2_ROW_MARK), "the path on record is still V2");
    assert_eq!(count_on_row(row), "stale", "the state word wins over the mark");
    select(&mut h, ROUGH);
    let texts = super::structural::painted(&h);
    assert!(texts.iter().any(|(t, _)| t == "stale"), "the stale word is drawn");
    assert_eq!(painted_marks(&h), (0, 0), "no V2 mark over the stale word, no chip");
}

/// A temp folder that is removed when the test ends, also on a failure.
struct TempDir(std::path::PathBuf);

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn a_project_saved_with_a_v2_path_shows_the_mark_after_it_is_opened() {
    let mut h = square_job();
    let st = &mut h.state_mut().state;
    set_debug_v2_paths(st, true);
    generate(st, OP);
    let dir = TempDir(std::env::temp_dir().join(format!("camcraft-v2-mark-{}", std::process::id())));
    std::fs::create_dir_all(&dir.0).expect("temp dir");
    let file = dir.0.join("v2.cc");
    std::fs::write(&file, camcraft_app::project::save_text(&st.world).expect("project text")).expect("write");
    // A new shell, V2 off: the mark reads the path on record, not the choice.
    let mut h = Harness::builder().with_size(Vec2::new(1280.0, 720.0)).build_ui_state(frame, ShellUi::blank());
    let st = &mut h.state_mut().state;
    st.discard_confirmed = true;
    st.pending.push_back(CommandKind::OpenProjectFile(file.clone()));
    st.drain_actions();
    assert_eq!(st.project_path.as_deref(), Some(file.as_path()), "{}", st.status);
    assert!(!st.debug_v2_paths);
    // The stamp digests the planner choice (#8181): under V2 off the V2 path
    // is Stale, and the state word wins over the mark on the row.
    let e = model::find_by_name(&st.world, OP).expect("op");
    assert_eq!(operation::status_of(&st.world, &e), OpStatus::Stale, "a V2 path opened with V2 off");
    let (rows, leaves) = panes::browser_rows(st);
    let row = &rows[leaves.iter().position(|l| *l == Leaf::Op(OP.into())).expect("the op row")];
    assert_eq!(row.mark, Some(V2_ROW_MARK), "the path on record is still V2");
    assert_eq!(count_on_row(row), "stale", "the state word wins over the mark");
    select(&mut h, OP);
    let texts = super::structural::painted(&h);
    assert!(texts.iter().any(|(t, _)| t == "stale"), "the stale word is drawn");
    assert_eq!(painted_marks(&h), (0, 1), "V2 off: the status strip's chip, no V2 mark over the stale word");
    // With V2 on again the path on record is current, and the row shows the mark.
    let st = &mut h.state_mut().state;
    set_debug_v2_paths(st, true);
    assert_eq!(operation::status_of(&st.world, &e), OpStatus::Ok, "the same path with V2 on");
    assert_marked(&mut h, "reopened, V2 on");
}
