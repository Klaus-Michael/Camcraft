//! #5933: orbit frames with many operations' toolpaths on show. Fifteen
//! generated paths of about 1 100 moves each (about 16 500 moves, the
//! size of the report's job) and a large model mesh beside fig8. Each
//! measured frame turns the camera, then runs the shell's frame order:
//! the queue, the scene and its upload gate, the UI pass. Debug asserts
//! counts, never times; the times print (`--nocapture`, release for real
//! numbers).
//! #7688: the same frames with a pan and with a zoom - the scene's two
//! identities mean a camera move uploads the overlay (the ground grid is
//! drawn from the camera) and never the document, whose upload is what
//! walks every triangle for its edges.
//! Gate map: ui::egui_app, ui::path_overlay, ui::overlay_parts.
//! Provenance: our own frame-cost law over our own shell; no vendor
//! material consulted.

use std::time::{Duration, Instant};

use camcraft_app::commands::ImportModel;
use camcraft_app::geometry::{Mesh, Point3, Triangle};
use camcraft_app::operation::OpType;
use camcraft_app::schema::Toolpath;

use super::frame_cost_probe::{create, fig8, run};
use super::*;
use crate::frame_cost::{self, Cost};

/// Operations of the report's job.
const OPS: usize = 15;
/// Moves per operation: 15 x 1 100 = 16 500, the report's "about 16 000".
const MOVES: usize = 1_100;
/// Frames measured per camera motion, after the warm-up frames.
const N: u32 = 8;
/// Grid cells per side of the large model: 2 x 300 x 300 = 180 000
/// triangles, a dense imported part.
const CELLS: usize = 300;

/// A wavy plate of `CELLS` x `CELLS` quads beside the seed, a mesh the
/// size a many-face STEP import tessellates to.
fn plate() -> Vec<Triangle> {
    let p = |i: usize, j: usize| {
        let (x, y) = (i as f64 * 0.5, j as f64 * 0.5);
        Point3::new(-250.0 + x, y, 5.0 + (x * 0.3).sin() + (y * 0.2).cos())
    };
    let mut t = Vec::with_capacity(2 * CELLS * CELLS);
    for i in 0..CELLS {
        for j in 0..CELLS {
            t.push(Triangle::new(p(i, j), p(i + 1, j), p(i + 1, j + 1)));
            t.push(Triangle::new(p(i, j), p(i + 1, j + 1), p(i, j + 1)));
        }
    }
    t
}

pub(super) fn op_name(i: usize) -> String {
    format!("Orbit face {i}")
}

/// The large plate beside fig8.
pub(super) fn add_plate(h: &mut Harness<'static, ShellUi>) {
    run(h, |st| {
        st.history.execute(&st.world, ImportModel::from_mesh("plate", Mesh::from_facets(plate())));
    });
}

/// Fifteen generated Face paths, each repeated layer by layer to
/// [`MOVES`] moves, all shown, nothing selected.
pub(super) fn add_ops(h: &mut Harness<'static, ShellUi>) {
    for i in 0..OPS {
        let name = op_name(i);
        create(h, &name, OpType::Face, Vec::new());
        run(h, |st| st.pending.push_back(CommandKind::GenerateOperation(name.clone())));
        let st = &h.state().state;
        let e = model::find_by_name(&st.world, &name).expect("op");
        let tp = model::toolpath_of(&st.world, &e).unwrap_or_else(|| panic!("{name} generates: {}", st.status));
        assert!(!tp.path.moves.is_empty(), "{name} has moves");
        let mut path = tp.path.clone();
        let layer = path.moves.clone();
        while path.moves.len() < MOVES {
            path.moves.extend_from_slice(&layer);
        }
        path.moves.truncate(MOVES);
        e.entity_view(&st.world).set(Toolpath::new(path, tp.warnings.clone()));
    }
    run(h, |st| {
        st.show_all_paths = true;
        st.pending.push_back(CommandKind::Select(None));
    });
}

/// What N frames of one camera motion cost.
pub(super) struct Motion {
    pub costs: Vec<Cost>,
    /// `commands`, `scene` (collect + upload gate + the old gate's
    /// digest), `ui` wall time.
    pub phases: [Duration; 3],
    /// Path line builds over the N frames.
    pub line_builds: u64,
    /// Frames whose document half of the gate said "changed" (#7688): the
    /// uploads that run `feature_edges` over every triangle.
    pub doc_uploads: u32,
    /// Frames whose overlay half said "changed": the lines, the grid among
    /// them, and the arrows and the marks.
    pub ovl_uploads: u32,
    /// Content walks of each half over the N measured frames, one for each
    /// changed identity - never the warm-up frame's. The document's is the
    /// walk the pan cost in the report.
    pub doc_walks: u64,
    pub ovl_walks: u64,
    /// Feature digests (facet walks of the geometry signature) and body
    /// bound walks over the N frames.
    pub digests: u64,
    pub bound_walks: u64,
}

/// Warm up, then measure N frames that each call `each` with the frame's
/// index first.
pub(super) fn motion(h: &mut Harness<'static, ShellUi>, mut each: impl FnMut(&mut State, u32)) -> Motion {
    h.run_steps(3);
    let mut gate = crate::egui_app::scene_gate::SceneGate::default();
    let warm = world::collect(&h.state().state);
    let _ = gate.changed(&warm);
    drop(warm);
    // The warm-up frame walks both halves - a fresh gate has seen nothing -
    // so the walks these frames are judged by are the delta from here.
    let (doc_walks0, ovl_walks0) = (gate.document_walks(), gate.overlay_walks());
    let before = h.state().state.frame_cache.paths.line_builds();
    let (digests0, bounds0) = (model::feature_digests(), h.state().state.frame_cache.extents.walks());
    let mut phases = [Duration::ZERO; 3];
    let (mut doc_uploads, mut ovl_uploads) = (0, 0);
    let ((), costs) = frame_cost::record(|| {
        for i in 0..N {
            let t0 = Instant::now();
            each(&mut h.state_mut().state, i);
            h.state_mut().state.drain_actions();
            let t1 = Instant::now();
            let scene = frame_cost::time("scene/collect", || world::collect(&h.state().state));
            let changed = frame_cost::time("scene/gate", || gate.changed(&scene));
            doc_uploads += u32::from(changed.document);
            ovl_uploads += u32::from(changed.overlay);
            // The gate before #5933: the content digest on every frame.
            frame_cost::time("old gate: scene/digest", || std::hint::black_box(scene.digest()));
            frame_cost::time("scene/drop", || drop(scene));
            let t2 = Instant::now();
            h.step();
            let t3 = Instant::now();
            for (k, d) in [t1 - t0, t2 - t1, t3 - t2].into_iter().enumerate() {
                phases[k] += d;
            }
        }
    });
    let line_builds = h.state().state.frame_cache.paths.line_builds() - before;
    let digests = model::feature_digests() - digests0;
    let bound_walks = h.state().state.frame_cache.extents.walks() - bounds0;
    Motion {
        costs,
        phases,
        line_builds,
        doc_uploads,
        ovl_uploads,
        doc_walks: gate.document_walks() - doc_walks0,
        ovl_walks: gate.overlay_walks() - ovl_walks0,
        digests,
        bound_walks,
    }
}

/// The #5933 motion: a small turn each frame.
pub(super) fn orbit(h: &mut Harness<'static, ShellUi>) -> Motion {
    motion(h, |st, _| st.cam.orbit(4.0, 1.5))
}

fn ms(d: Duration) -> f64 {
    d.as_secs_f64() * 1000.0 / f64::from(N)
}

pub(super) fn report(what: &str, o: &Motion) {
    println!(
        "== {what}: commands {:.2} ms, scene {:.2} ms, ui {:.2} ms per frame; {} line builds, {} document uploads, {} overlay uploads, {} document digests, {} overlay digests, {} feature digests, {} bound walks per {N} frames",
        ms(o.phases[0]),
        ms(o.phases[1]),
        ms(o.phases[2]),
        o.line_builds,
        o.doc_uploads,
        o.ovl_uploads,
        o.doc_walks,
        o.ovl_walks,
        o.digests,
        o.bound_walks
    );
    let mut costs = o.costs.clone();
    costs.sort_by_key(|c| std::cmp::Reverse(c.total));
    for c in costs.iter().take(24) {
        println!("   {:<40} {:>9.3} ms  {:>5.1}x", c.name, ms(c.total), f64::from(c.count) / f64::from(N));
    }
}

/// #5933: an orbit frame builds no path line and uploads nothing, with
/// fifteen paths shown on a large part. The times print.
#[test]
fn orbit_frames_with_many_paths_name_their_costs() {
    let mut h = fig8();
    run(&mut h, |st| st.pending.push_back(CommandKind::Select(None)));
    let bare = orbit(&mut h);
    report("fig8 and the seed, orbit", &bare);
    add_plate(&mut h);
    let plate = orbit(&mut h);
    report("+ the large plate, orbit", &plate);
    probe_calls(&h.state().state);
    add_ops(&mut h);
    let shown = orbit(&mut h);
    report("+ 15 paths shown, orbit", &shown);
    run(&mut h, |st| st.show_all_paths = false);
    let hidden = orbit(&mut h);
    report("paths hidden, orbit", &hidden);
    for (what, o) in [("bare", &bare), ("plate", &plate), ("shown", &shown), ("hidden", &hidden)] {
        assert_eq!(o.line_builds, 0, "{what}: an orbit frame builds no path line");
        assert_eq!(o.doc_uploads, 0, "{what}: an orbit frame uploads no document buffer");
        assert_eq!(o.ovl_uploads, 0, "{what}: an orbit frame uploads no overlay line");
        assert_eq!(o.doc_walks, 0, "{what}: an orbit frame walks no document");
        assert_eq!(o.bound_walks, 0, "{what}: an orbit frame walks no body's triangles");
    }
}

/// #7688: pan and zoom frames rebuild no document buffer, and never walk
/// the document's identity at all - that is the law this pin exists for,
/// and it is pinned at zero, not at "fewer than before".
///
/// The overlay is the positive half: the ground grid is centred on the
/// camera target and stepped by the distance, so a camera move must keep
/// uploading it, or the fix froze the drawn grid. But its count is NOT N by
/// construction, so it is not pinned as if it were: the step is
/// `nice_step(cam.dist / 10)` (`interact::ground_grid_lines`), quantized to
/// the 1-2-5 decades, so a zoom that doubles the distance does not always
/// cross a bucket - the grid is then bit-identical and legitimately
/// uploads nothing - and `cam.dist` is clamped at 100 000, past which the
/// grid is frozen whatever the wheel does. A pan is different in kind: it
/// shifts the target the grid is centred on, so the grid's vertices move on
/// every frame and N uploads there is a law.
#[test]
fn pan_and_zoom_frames_upload_no_document() {
    let mut h = fig8();
    run(&mut h, |st| st.pending.push_back(CommandKind::Select(None)));
    add_plate(&mut h);
    let pan = motion(&mut h, |st, _| st.cam.pan(4.0, 1.5));
    report("the large plate, pan", &pan);
    let zoom = motion(&mut h, |st, _| st.cam.zoom(-10.0));
    report("the large plate, zoom", &zoom);
    for (what, o) in [("pan", &pan), ("zoom", &zoom)] {
        assert_eq!(o.doc_uploads, 0, "{what}: no document buffer is uploaded");
        assert_eq!(o.doc_walks, 0, "{what}: the document's identity is not walked at all");
        assert_eq!(o.line_builds, 0, "{what}: no path line is built");
        assert!(
            o.ovl_uploads > 0 && o.ovl_uploads <= N,
            "{what}: the camera moved, so the grid moved and the overlay is uploaded - at least \
             once, and never more than once a frame; got {}",
            o.ovl_uploads
        );
        assert_eq!(o.ovl_walks, u64::from(o.ovl_uploads), "{what}: one overlay walk per upload, and no more");
    }
    // A pan moves the target the grid is centred on, so the grid's vertices
    // move on every frame: that count is a law, and it is pinned as one.
    assert_eq!(pan.ovl_uploads, N, "pan: the grid is centred on the target, so it moves every frame");
}

/// The other half of #7688, on real frames: a still frame uploads nothing
/// while the grid the last upload drew is still the scene's first overlay
/// part, and a document part that changes still uploads the document.
#[test]
fn a_still_frame_keeps_the_grid_and_a_part_change_still_uploads() {
    let mut h = fig8();
    run(&mut h, |st| st.pending.push_back(CommandKind::Select(None)));
    let still = motion(&mut h, |_, _| {});
    report("the seed, still", &still);
    assert_eq!((still.doc_uploads, still.ovl_uploads), (0, 0), "a still frame uploads nothing");
    // The grid is still drawn: the overlay the gate passed over holds it,
    // first, exactly as `interact::ground_grid_lines` builds it.
    let grid = crate::interact::ground_grid_lines(&h.state().state);
    assert!(!grid.is_empty(), "the Display menu's Grid switch is on");
    assert!(
        world::collect(&h.state().state).overlay.flat().starts_with(&grid),
        "a still frame still draws the grid, at the front of the overlay"
    );
    // The fig8 body is a document part: selecting it flips the part's
    // selection flag, so the document's buffers are uploaded again.
    let part = motion(&mut h, |st, i| {
        if i == 0 {
            st.pending.push_back(CommandKind::Select(Some("fig8".to_owned())));
        }
    });
    report("fig8 selected", &part);
    assert_eq!(part.doc_uploads, 1, "a changed document part still uploads the document");
}

/// Single calls the UI pass makes per operation, timed beside the plate.
fn probe_calls(st: &State) {
    const K: u32 = 50;
    let op = model::find_by_name(&st.world, "Contour1").expect("seed op");
    let plate = model::find_by_name(&st.world, "plate").expect("plate");
    let t = Instant::now();
    for _ in 0..K {
        std::hint::black_box(camcraft_app::operation::status_of(&st.world, &op));
    }
    let status = t.elapsed();
    let d0 = model::feature_digests();
    let t = Instant::now();
    for _ in 0..K {
        std::hint::black_box(model::geometry_signature(&st.world, &plate));
    }
    let sig = t.elapsed();
    println!(
        "== single calls: status_of {:.3} ms, geometry_signature(plate) {:.3} ms ({} feature digests in {K} calls)",
        status.as_secs_f64() * 1000.0 / f64::from(K),
        sig.as_secs_f64() * 1000.0 / f64::from(K),
        model::feature_digests() - d0
    );
}
