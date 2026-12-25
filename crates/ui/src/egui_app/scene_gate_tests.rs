//! #5933 pins of the upload gate: an orbit or still frame walks no vertex
//! of the scene and uploads nothing; each input that changes the drawn
//! paths (a new path, hide and show, the selection, show all, the
//! colour-vision palette, the theme) is one walk per half whose identity
//! moved and, when the content changed, one upload of that half, and the
//! next frame is still again. On every frame each half of the gate's
//! answer equals its own content digest. Since #7688 an input can move
//! both halves: hiding or (de)selecting the shown operation also takes its
//! cut-region fill - a document part - in and out of the scene.
//! #6582: a model part's source faces are held and counted.
//! #7688: a pan and a zoom walk and upload the overlay alone - the ground
//! grid is drawn from the camera, the document is not.
//! Gate map: ui::egui_app::scene_gate, ui::overlay_parts, ui::egui_app::world.
//! Provenance: our own frame-cost tests over our own scene gate.

use camcraft_app::commands::ImportModel;
use camcraft_app::commands::color_vision::color_vision_set;
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::model;
use camcraft_app::schema::{ColorVision, Toolpath};

use super::{Changed, SceneGate};
use crate::egui_app::theme::{Tokens, set_current};
use crate::egui_app::world;
use crate::state::{CommandKind, State};

const OP: &str = "Contour1";

/// A gate and the content digests of the last frame's two halves, to check
/// its answer against (#7688).
#[derive(Default)]
struct Frames {
    gate: SceneGate,
    document: Option<u64>,
    overlay: Option<u64>,
}

impl Frames {
    /// One frame: collect, gate. What the frame uploads.
    fn frame(&mut self, state: &State) -> Changed {
        let scene = world::collect(state);
        let (doc, ovl) = (scene.digest_document(), scene.digest_overlay());
        let changed = self.gate.changed(&scene);
        assert_eq!(changed.document, self.document != Some(doc), "the document's gate agrees with its digest");
        assert_eq!(changed.overlay, self.overlay != Some(ovl), "the overlay's gate agrees with its digest");
        self.document = Some(doc);
        self.overlay = Some(ovl);
        changed
    }

    /// The walks of each half so far: one for each identity that moved, so
    /// a half whose identity moved but whose content did not is counted.
    fn walks(&self) -> (u64, u64) {
        (self.gate.document_walks(), self.gate.overlay_walks())
    }
}

/// The seed document: its Contour generated, all paths shown.
fn seeded() -> State {
    let mut state = State::new();
    world::seed(&mut state);
    state.show_all_paths = true;
    let e = model::find_by_name(&state.world, OP).expect("seed op");
    assert!(model::toolpath_of(&state.world, &e).is_some_and(|tp| !tp.path.moves.is_empty()), "the seed path generates");
    assert!(!world::collect(&state).overlay.is_empty(), "the path draws");
    state
}

fn select(state: &mut State, name: Option<&str>) {
    state.pending.push_back(CommandKind::Select(name.map(str::to_owned)));
    state.drain_actions();
}

#[test]
fn two_collects_of_a_still_document_have_one_identity() {
    let state = seeded();
    let a = super::identity(&world::collect(&state));
    let b = super::identity(&world::collect(&state));
    assert!(a.same(&b), "they differ in: {}", a.diff(&b));
}

#[test]
fn orbit_frames_walk_no_vertex_and_upload_nothing() {
    let mut state = seeded();
    let mut f = Frames::default();
    assert!(f.frame(&state).any(), "the first frame uploads");
    let walks = f.gate.walks();
    for _ in 0..6 {
        state.cam.orbit(5.0, 2.0);
        assert!(!f.frame(&state).any(), "an orbit frame uploads nothing");
    }
    assert!(!f.frame(&state).any(), "a still frame uploads nothing");
    assert_eq!(f.gate.walks(), walks, "no orbit or still frame walks the scene's vertices");
}

/// One camera move the pan/zoom pin applies between frames: the name the
/// assertion prints, and the move itself.
type CamMove = (&'static str, fn(&mut State));

/// #7688: the ground grid is drawn from the camera target and distance, so
/// a pan and a zoom frame move it - and the overlay alone is uploaded. The
/// document (the parts, their shade) does not move with the camera, so its
/// vertex buffers are left alone: `set_document` is what runs
/// `feature_edges` over every triangle of every part.
#[test]
fn a_pan_or_a_zoom_uploads_the_overlay_alone() {
    // The step is a 1-2-5 decade of `dist / 10` (`nice_step`), so a small
    // zoom leaves the grid bit-identical and would pin nothing: these moves
    // cross a bucket at the seed's distance, as a fast wheel does. That a
    // zoom frame can also legitimately upload nothing - the step is
    // quantized, and `dist` is clamped at 100 000 - is why
    // `tests/orbit_frame_cost.rs::pan_and_zoom_frames_upload_no_document`
    // pins the overlay between one upload and N, and the document at zero.
    let moves: [CamMove; 2] =
        [("pan", |st| st.cam.pan(4.0, 1.5)), ("zoom", |st| st.cam.zoom(-10.0))];
    for (what, move_cam) in moves {
        let mut state = seeded();
        let mut f = Frames::default();
        assert!(f.frame(&state).any(), "{what}: the first frame uploads");
        let (doc, ovl) = (f.gate.document_walks(), f.gate.overlay_walks());
        for _ in 0..4 {
            move_cam(&mut state);
            let changed = f.frame(&state);
            assert!(!changed.document, "{what}: a camera move uploads no document buffer");
            assert!(changed.overlay, "{what}: the grid moved, so the overlay is uploaded");
        }
        assert_eq!(f.gate.document_walks(), doc, "{what}: no document walk - no facet is ever walked");
        assert_eq!(f.gate.overlay_walks(), ovl + 4, "{what}: one overlay walk per frame, and no more");
    }
}

/// The other half of #7688: the split must not freeze the picture. A still
/// frame uploads nothing while the grid it last uploaded is still drawn,
/// and a change to a document part still uploads the document.
#[test]
fn a_still_frame_keeps_the_grid_and_a_part_change_still_uploads() {
    let mut state = seeded();
    let mut f = Frames::default();
    assert!(f.frame(&state).document, "the first frame uploads the document");
    assert!(!f.frame(&state).any(), "a still frame uploads nothing");
    let grid = crate::interact::ground_grid_lines(&state);
    assert!(!grid.is_empty(), "the grid is shown");
    assert!(world::collect(&state).overlay.flat().starts_with(&grid), "and it is still the scene's first overlay part");
    // A new model is a new document part, so the document uploads again.
    state.history.execute(&state.world, ImportModel::from_mesh("Pin", cube(Point3::ZERO, Point3::new(5.0, 5.0, 5.0))));
    let changed = f.frame(&state);
    assert!(changed.document, "a changed document part still uploads");
    assert!(!f.frame(&state).any(), "and the next frame is still");
}

#[test]
fn each_changed_input_uploads_once() {
    let mut state = seeded();
    let mut f = Frames::default();
    assert!(f.frame(&state).any());
    let (mut doc, mut ovl) = f.walks();
    // `uploads`: the halves the frame uploads; `None` when only the content
    // digest decides (checked in `Frames::frame` on every frame). `walks`:
    // the halves whose identity moved - one entry each, once per moved
    // half, whether or not its content then uploads.
    let mut step = |state: &mut State,
                    what: &str,
                    change: &dyn Fn(&mut State),
                    uploads: Option<(bool, bool)>,
                    walks: (u64, u64)| {
        change(state);
        let changed = f.frame(state);
        if let Some((want_doc, want_ovl)) = uploads {
            assert_eq!(
                (changed.document, changed.overlay),
                (want_doc, want_ovl),
                "{what}: what the changed frame uploads"
            );
        }
        assert_eq!(f.walks(), (doc + walks.0, ovl + walks.1), "{what}: the halves whose identity moved");
        state.cam.orbit(3.0, 1.0);
        assert!(!f.frame(state).any(), "{what}: the next frame is still");
        assert_eq!(f.walks(), (doc + walks.0, ovl + walks.1), "{what}: no walk after it");
        (doc, ovl) = (doc + walks.0, ovl + walks.1);
    };
    step(&mut state, "a new path", &|st: &mut State| {
        let e = model::find_by_name(&st.world, OP).expect("op");
        let tp = model::toolpath_of(&st.world, &e).expect("path");
        let mut path = tp.path.clone();
        path.moves.truncate(path.moves.len() / 2);
        e.entity_view(&st.world).set(Toolpath::new(path, tp.warnings.clone()));
    }, Some((false, true)), (0, 1));
    // #7688: hiding, showing or (de)selecting the seed's Contour also shows
    // or hides its cut-region fill, and that fill is a DOCUMENT part
    // (`region_plane::shown_regions` lists the shown, selected operations).
    // Under one identity that was one walk; now the path is the overlay's
    // and the fill is the document's, so both halves move and upload.
    step(&mut state, "hidden", &|st: &mut State| st.hidden_paths.push(OP.to_owned()), Some((true, true)), (1, 1));
    step(&mut state, "shown again", &|st: &mut State| st.hidden_paths.clear(), Some((true, true)), (1, 1));
    // The seed opens with its Contour selected.
    step(&mut state, "selection cleared", &|st: &mut State| select(st, None), Some((true, true)), (1, 1));
    step(&mut state, "selected", &|st: &mut State| select(st, Some(OP)), Some((true, true)), (1, 1));
    step(&mut state, "selection cleared again", &|st: &mut State| select(st, None), Some((true, true)), (1, 1));
    // These three are the overlay's alone: the selection and the hidden set
    // do not move, so the fill comes and goes with neither of them.
    step(&mut state, "show all off", &|st: &mut State| st.show_all_paths = false, Some((false, true)), (0, 1));
    step(&mut state, "show all on", &|st: &mut State| st.show_all_paths = true, Some((false, true)), (0, 1));
    step(&mut state, "palette", &|st: &mut State| {
        color_vision_set(&mut st.session_prefs, ColorVision::Tritan);
    }, Some((false, true)), (0, 1));
    // The theme's ground is a key of the path lines: they are built
    // again, and the gate checks them by their content. The document's
    // floats take no theme, so only the overlay's identity moves.
    step(&mut state, "theme", &|_: &mut State| set_current(&Tokens::LIGHT), None, (0, 1));
    set_current(&Tokens::DARK);
}

#[test]
fn a_fresh_copy_of_the_same_scene_uploads_nothing() {
    let state = seeded();
    let mut gate = SceneGate::default();
    assert!(gate.changed(&world::collect(&state)).any());
    let (doc, ovl) = (gate.document_walks(), gate.overlay_walks());
    let mut copy = world::collect(&state);
    copy.sources.clear();
    assert!(!gate.changed(&copy).any(), "the same content, held by no cache, uploads nothing");
    assert_eq!(gate.document_walks(), doc + 1, "a new identity is walked once");
    assert_eq!(gate.overlay_walks(), ovl, "the overlay's lists are the caches' own, so it is not walked");
    assert!(!gate.changed(&world::collect(&state)).any(), "and back to the cached lists");
    assert_eq!(gate.document_walks(), doc + 2, "another identity, another walk");
}

/// The gate holds what it saw: the scene's shared lists stay alive, so
/// their addresses cannot come back with other content.
#[test]
fn the_gate_holds_the_lists_it_saw() {
    let state = seeded();
    let mut gate = SceneGate::default();
    let scene = world::collect(&state);
    let (at, src) = scene.sources.first().cloned().expect("the seed's block has a cached vertex list");
    assert_eq!(scene.parts.get(at).map(|p| p.verts.len()), Some(src.len()));
    let before = std::sync::Arc::strong_count(&src);
    assert!(gate.changed(&scene).any());
    drop(scene);
    assert!(std::sync::Arc::strong_count(&src) >= before, "the gate keeps the list alive");
}

/// The gate holds a part by its source when the first, the last and the
/// length match. That is sound only while `collect_parts` pushes a plain
/// clone of the source: every held part equals its source in full.
#[test]
fn each_held_part_equals_its_source_in_full() {
    let mut state = seeded();
    for name in [None, Some(OP)] {
        select(&mut state, name);
        let scene = world::collect(&state);
        assert!(!scene.sources.is_empty(), "the seed has cached vertex lists");
        for (at, src) in &scene.sources {
            let part = scene.parts.get(*at).expect("a source names a part");
            assert_eq!(part.verts.as_slice(), src.as_slice(), "part {at} is a full copy of its source");
        }
    }
}

/// A part that is not held (its source dropped) is fed by its floats, so
/// an edit of a middle vertex changes the identity and uploads.
#[test]
fn a_mid_vertex_edit_of_an_unheld_part_uploads() {
    let state = seeded();
    let mut gate = SceneGate::default();
    let mut scene = world::collect(&state);
    scene.sources.clear();
    assert!(gate.changed(&scene).any());
    let (part, mid) = scene
        .parts
        .iter_mut()
        .find(|p| p.verts.len() >= 3)
        .map(|p| { let m = p.verts.len() / 2; (p, m) })
        .expect("a part with a middle vertex");
    part.verts[mid][0] += 1.0;
    assert!(gate.changed(&scene).any(), "the middle vertex is seen");
}

/// #6582: a model part's source faces are held, not walked: two collects of
/// a still STEP document keep one identity, another record allocation is
/// another identity of the same content, and a scene whose part lost its
/// source faces is another scene.
#[test]
fn a_part_s_source_faces_are_held_and_counted() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/models/filleted_block.step");
    let mut state = State::new();
    let cmd = camcraft_app::commands::ImportModel::new(&path).expect("imports");
    state.history.execute(&state.world, cmd);
    let a = super::identity(&world::collect(&state));
    let b = super::identity(&world::collect(&state));
    assert!(a.same(&b), "they differ in: {}", a.diff(&b));
    let mut bare = world::collect(&state);
    assert!(bare.parts.iter().any(|p| p.source.is_some()), "the model part carries its source faces");
    let with = bare.digest();
    let mut copied = world::collect(&state);
    for p in &mut copied.parts {
        p.source = p.source.as_ref().map(|s| camcraft_app::pick::SourcePartition::of_ranges(s.ranges()));
    }
    assert!(!a.same(&super::identity(&copied)), "another record allocation is another identity");
    assert_eq!(copied.digest(), with, "with the same content");
    bare.parts.iter_mut().for_each(|p| p.source = None);
    assert!(!a.same(&super::identity(&bare)), "a part without its source faces is another scene");
    assert_ne!(bare.digest(), with, "and another content");
}
