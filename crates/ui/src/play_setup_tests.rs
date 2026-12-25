//! A playback of a job with two setups shows each operation on the part as its
//! own setup holds it (`play_setup`): in the middle of each setup, at the border
//! in both directions, after a jump, and with the simulation closed again.
//! Gate map: covers ui::play_setup, ui::egui_app::world, ui::region_plane, ui::interact_heights.
//! Provenance: our own tests over our own scene.

use camcraft_app::commands::{AddTool, AlignPartToSetup, CreateOperation, CreateSetup, GenerateOperation, ImportModel, SetOperationSetup, SetStock};
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::schema::Location;
use camcraft_app::setup;
use camcraft_app::sim::{OpStarts, Script};
use camcraft_app::stock::StockShape;

use crate::state::{Sim, State};

/// A plate of 100 x 60 x 20 with a step of 30 x 60 x 20 on it, a Face in Setup1
/// and one in Setup2, where the part is turned over.
pub(crate) fn turned_job() -> State {
    turned_job_to(41.0)
}

/// [`turned_job`] with the Face of Setup1 at `cut`: the top of the part is 40.
fn turned_job_to(cut: f64) -> State {
    let mut state = State::new();
    let w = &state.world;
    let h = &mut state.history;
    let mut mesh = cube(Point3::new(0.0, 0.0, 0.0), Point3::new(100.0, 60.0, 20.0));
    let step = cube(Point3::new(0.0, 0.0, 20.0), Point3::new(30.0, 60.0, 40.0));
    mesh.facets = mesh.facets.iter().chain(step.facets.iter()).cloned().collect();
    h.execute(w, ImportModel::from_mesh("part", mesh));
    h.execute(w, CreateSetup::new(w, None, None).expect("Setup1"));
    let at = Location { pos: Point3::new(50.0, 30.0, -2.0), ..Location::default() };
    h.execute(w, SetStock::new(w, StockShape::Box { dx: 104.0, dy: 64.0, dz: 44.0 }, at).expect("stock"));
    h.execute(w, CreateSetup::new(w, None, Some("Setup1")).expect("Setup2"));
    h.execute(w, AlignPartToSetup::angles(w, "Setup2", [180.0, 0.0, 0.0]).expect("turned over"));
    let tool = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == "EM-1000-4FL").expect("tool").1;
    h.execute(w, AddTool::new(w, "EM", tool).expect("tool"));
    for (name, of, cut) in [("Face1", "Setup1", cut), ("Face2", "Setup2", 41.0)] {
        let face = OpParams::Face {
            floor_stock: 0.0,
            holes: Default::default(),
            blend_turns: false,
            blend_radius: None,
            tilt: None,
            stepover: 6.0,
            clearance_z: Height::fixed(60.0),
            cut_z: Height::fixed(cut),
            top_z: None,
            stepdown: None,
            feed: 1200.0,
            plunge_feed: 300.0,
            climb: true,
            picks: Default::default(),
        };
        h.execute(w, CreateOperation::new(w, name, "EM", SrcRef::Stock, face).expect("face"));
        if let Ok(go) = SetOperationSetup::new(w, name, Some(of)) {
            h.execute(w, go);
        }
        h.execute(w, GenerateOperation::new(w, name).expect("generate"));
    }
    setup::set_active(w, Some("Setup2".to_owned()));
    state.doc_version += 1;
    state
}

fn play(state: &mut State, t: f64) -> std::sync::Arc<Script> {
    state.sim = Some(Sim { t, playing: false, speed: 1.0 });
    crate::egui_app::shell::cached_script(state)
}

/// How wide the top of the drawn part is in X: 30 with the step up (Setup1),
/// 100 with the plate up (Setup2).
fn top(state: &State) -> f32 {
    let scene = crate::egui_app::world::collect(state);
    let part = scene.parts.iter().find(|p| !p.stock && !p.fill).expect("the part");
    let high = part.verts.iter().map(|v| v[2]).fold(f32::MIN, f32::max);
    let xs: Vec<f32> = part.verts.iter().filter(|v| v[2] > high - 1e-3).map(|v| v[0]).collect();
    xs.iter().copied().fold(f32::MIN, f32::max) - xs.iter().copied().fold(f32::MAX, f32::min)
}

fn near(got: f32, want: f32, what: &str) {
    assert!((got - want).abs() < 1e-2, "{what}: {got} for {want}");
}

#[test]
fn the_view_shows_the_part_as_the_playing_setup_holds_it() {
    let mut state = turned_job();
    near(top(&state), 100.0, "no simulation: the active Setup2, turned over");
    let sc = play(&mut state, 0.0);
    let starts = OpStarts::of(&sc);
    let border = starts.as_slice().iter().find(|(op, _)| sc.ops[*op] == "Face2").expect("Face2 plays").1;
    assert!(border > 0.0 && border < sc.total);
    let (steps, docs, user) = (state.history.done_len(), state.doc_version, setup::stored_active(&state.world));
    let (one, two) = (border * 0.5, (border + sc.total) * 0.5);
    // The start, the middle of each setup, the border both ways, a jump back, the end.
    let walk = [
        (0.0, "Setup1", 30.0),
        (one, "Setup1", 30.0),
        (border - 1e-6, "Setup1", 30.0),
        (border + 1e-6, "Setup2", 100.0),
        (two, "Setup2", 100.0),
        (border - 1e-6, "Setup1", 30.0),
        (sc.total, "Setup2", 100.0),
        (one, "Setup1", 30.0),
    ];
    for (t, of, width) in walk {
        play(&mut state, t);
        assert_eq!(super::playing(&state).map(|(_, s)| s).as_deref(), Some(of), "at {t}");
        near(top(&state), width, of);
        assert_eq!(setup::stored_active(&state.world), user, "the user's active setup stands");
    }
    assert_eq!((state.history.done_len(), state.doc_version), (steps, docs), "no undo step, no change");
    state.sim = None;
    near(top(&state), 100.0, "closed: the active setup again");
    setup::set_active(&state.world, Some("Setup1".to_owned()));
    state.doc_version += 1;
    near(top(&state), 30.0, "and a new active setup is followed");
}

/// The stock, the work zero and the paths come from the playing setup too, and
/// a document that never chose an active setup keeps that.
#[test]
fn everything_in_the_view_follows_and_the_cursor_is_put_back() {
    let mut state = turned_job();
    let sc = play(&mut state, 0.0);
    let last = sc.total;
    let drawn = |state: &State| {
        super::seen(state, || (state.op_hidden_by_setup("Face1"), state.op_hidden_by_setup("Face2"), setup::active(&state.world)))
    };
    assert_eq!(drawn(&state), (false, true, Some("Setup1".to_owned())));
    play(&mut state, last);
    assert_eq!(drawn(&state), (true, false, Some("Setup2".to_owned())));
    setup::set_active(&state.world, None);
    let inside = super::seen_mut(&mut state, |state| setup::active(&state.world));
    assert_eq!((inside.as_deref(), setup::stored_active(&state.world)), (Some("Setup2"), None));
}

/// With Face2 selected, its region and its height planes stand in the view while
/// Setup2 plays, and not on the block of Setup1.
#[test]
fn the_region_of_the_selected_operation_stays_in_its_setup() {
    let mut state = turned_job();
    state.pending.push_back(crate::state::CommandKind::Select(Some("Face2".into())));
    state.drain_actions();
    state.sync_ops_ui();
    let end = play(&mut state, 0.0).total;
    let drawn = |state: &State| super::seen(state, || (crate::interact::shown_regions(state).len(), !crate::interact::height_planes(state).is_empty()));
    assert_eq!(drawn(&state), (0, false), "Setup1 plays");
    play(&mut state, end);
    assert_eq!(drawn(&state), (1, true), "Setup2 plays");
}

/// One setup: nothing changes, the simulation cuts its stock as before.
#[test]
fn a_job_with_one_setup_has_no_playing_setup() {
    let mut state = State::new();
    crate::egui_app::world::seed(&mut state);
    state.drain_actions();
    play(&mut state, 0.0);
    assert_eq!(super::playing(&state), None);
}

/// The picture stood in the frame of the active setup, the results never did:
/// the program verdict and the fixture findings of the turned job are the same
/// with each setup active, and a gouge and a struck clamp of Setup1 are found
/// in both cases.
#[test]
fn the_results_do_not_read_the_active_setup() {
    use camcraft_app::commands::{ImportFixture, SetSetupStockSource};
    let read = |state: &State| {
        let of = |active: &str| {
            setup::set_active(&state.world, Some(active.to_owned()));
            let sim = camcraft_app::stock_sim::simulate_document(&state.world).expect("a verdict");
            let fixtures = camcraft_app::posting::fixture_findings(&state.world).expect("the fixture walk");
            let hits: Vec<String> = fixtures.hits.iter().map(|(op, w)| format!("{op}: {w:?}")).collect();
            // `dev` is not compared as a number: a cell with no verdict is NaN.
            let cells: Vec<u64> = sim.dev.dev.iter().map(|d| d.to_bits()).collect();
            let facts = format!(
                "gouge {} {} {} at {:?}, rest {} {} {} at {:?}, off part {:?}, unjudged {:?}",
                sim.dev.gouge_cells, sim.dev.gouge_volume, sim.dev.max_gouge, sim.dev.max_gouge_at, sim.dev.rest_cells, sim.dev.rest_volume,
                sim.dev.max_rest, sim.dev.max_rest_at, sim.off_part, fixtures.unjudged
            );
            (facts, cells, hits, sim.dev.gouge_cells)
        };
        let (one, two) = (of("Setup1"), of("Setup2"));
        assert_eq!(one, two, "the same results with Setup1 and with Setup2 active");
        one
    };
    use camcraft_app::setup_stock::StockSource::{FromPrevious, Own};
    for source in [FromPrevious, Own] {
        for (cut, gouges) in [(41.0, false), (37.0, true)] {
            let mut state = turned_job_to(cut);
            // A part that is turned over takes what Setup1 leaves by itself.
            assert_eq!(camcraft_app::setup_stock::effective(&state.world, "Setup2"), Some(FromPrevious));
            if source == Own {
                let own = SetSetupStockSource::new(&state.world, "Setup2", Own).expect("its own block");
                state.history.execute(&state.world, own);
                state.history.execute(&state.world, GenerateOperation::new(&state.world, "Face2").expect("Face2 again"));
            }
            let (facts, _, hits, gouged) = read(&state);
            assert_eq!(gouged > 0, gouges, "Setup1 cuts to {cut}, Setup2 on {source:?}: {facts}");
            assert!(hits.is_empty(), "no clamp yet: {hits:?}");
            // A clamp of Setup1 in the way of Face1; Setup2 does not have it.
            let clamp = ImportModel::from_mesh("Clamp", cube(Point3::new(45.0, 25.0, 38.0), Point3::new(55.0, 35.0, 55.0)));
            state.history.execute(&state.world, ImportFixture::new(&state.world, clamp, Some("Setup1")).expect("a clamp"));
            let (_, _, hits, _) = read(&state);
            assert!(!hits.is_empty() && hits.iter().all(|h| h.starts_with("Face1: ")), "only Setup1 strikes it: {hits:?}");
        }
    }
}

/// While the view shows another setup than the active one, it changes nothing:
/// a drag of the part would be read in the shown frame and land in the active
/// one, which here is turned over, so the part would go the other way.
#[test]
fn the_view_of_another_setup_takes_no_pick_and_no_drag() {
    let mut state = turned_job();
    state.pending.push_back(crate::state::CommandKind::Select(Some("part".into())));
    state.drain_actions();
    state.move_handles = true;
    let end = play(&mut state, 0.0).total;
    let drag = || crate::move_drag::BodyDrag { name: "part".into(), group: None, axis: 2, origin: [0.0; 3], start_t: 0.0, raw_delta: 5.0, delta: 5.0 };
    let look = |state: &mut State| {
        state.body_drag = Some(drag());
        super::seen_mut(state, |state| {
            crate::move_drag::release(state);
            super::pick_at(state, [1.0, 1.0], Default::default());
            crate::move_drag::one_part(state).is_some()
        })
    };
    assert!(!look(&mut state), "no handles while Setup1 plays");
    assert!(state.pending.is_empty(), "no move and no selection is queued");
    assert!(state.status.contains("the simulation shows Setup1"), "{}", *state.status);
    // Setup2 is active: while it plays, and with the simulation closed, all works as before.
    play(&mut state, end);
    assert!(look(&mut state) && !state.pending.is_empty(), "Setup2 plays");
    state.pending.clear();
    play(&mut state, 0.0);
    look(&mut state);
    state.sim = None;
    assert!(look(&mut state) && !state.pending.is_empty(), "closed");
}

/// The verdict is in the frame of the last setup: its sheet, rings and buttons
/// stand in the view while that setup plays, and not on the part of Setup1.
#[test]
fn the_verdict_stands_in_the_setup_that_the_program_ends_in() {
    let mut state = turned_job();
    state.program_sim = Some(camcraft_app::stock_sim::simulate_document(&state.world).expect("a verdict"));
    assert!(super::verdict(&state).is_some(), "no simulation");
    let end = play(&mut state, 0.0).total;
    assert!(super::verdict(&state).is_none(), "Setup1 plays");
    assert!(crate::play_precalc::stock_drawn_uncut(&state), "and its raw block is drawn");
    play(&mut state, end);
    assert!(super::verdict(&state).is_some(), "Setup2 plays");
}
