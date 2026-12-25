//! The egui shell's demo document and per-frame scene collectors, graduated
//! from the M1.4.1 spike (world.rs) — the mirror of the retired app.rs's
//! private collectors, now the only collectors in the tree.
//!
//! `seed` builds what the panels and viewport show without a file dialog:
//! a 60x60x30 block, fitted stock, a 6 mm end mill from the catalog, and one
//! Contour operation picked on the block's top face - the same command walk
//! `crates/ui/tests/operations.rs` proves, through the same `State` the
//! imgui app runs. Nothing here pokes world state ad hoc: every change is a
//! `CommandKind` through `State::drain_actions`, so the egui shell exercises
//! the real validation, undo and staleness machinery (AGENTS.md: everything
//! is a command - the migration must not become an exception). Since M-d the
//! window does NOT seed at startup - it opens on a plain `State::new()`,
//! exactly like imgui's `App::new`; the ribbon's New/Model/Project/Save are
//! the real file ops (rfd dialog, shared command machinery). This seed is
//! what the frame harnesses and the headless proof call directly.
//!
//! `collect` builds the world-space `View3D` buffers: parts here (models,
//! stock, region fills - the same walk app.rs does), overlay by delegation
//! to `crate::interact` since M-e, the single law both shells draw from.
//! The gates are copied line for line, so a plane the imgui shell would
//! refuse to draw is a plane this shell does not draw either.
//! Provenance: our own code, mirrored from app.rs.

use std::sync::Arc;

use camcraft_app::commands::ImportModel;
use camcraft_app::geometry::{Point3, Triangle, cube, feature};
use camcraft_app::machining2d::{Lead, Side};
use camcraft_app::model;
use camcraft_app::operation::{FeatureSel, GeoSel, Height, HeightReference, OpParams, SrcRef};
use camcraft_app::tools::{Tool, catalog};

use crate::interact::ftoz;
use crate::shade_cache::ModelSrc;
use crate::state::{CommandKind, State, UiTarget};
use crate::viewport::GpuPart;

use super::world_verts::model_src;

#[path = "scene_fills.rs"]
mod scene_fills;

/// The shell's whole scene for one frame: what `View3D::set_document` and
/// `set_overlay` take.
pub struct Scene {
    pub parts: Vec<GpuPart>,
    /// The cached shade data of the parts (#2834), for `View3D::set_shade`.
    pub shade: crate::shade_pass::Shade,
    pub overlay: crate::overlay_parts::Overlay,
    /// The paths' direction arrows (#2261), for `View3D::set_arrows`.
    pub arrows: crate::overlay_parts::Overlay,
    /// The paths' warning marks (#261), for `View3D::set_marks`: drawn
    /// over the arrows.
    pub marks: crate::overlay_parts::Overlay,
    /// #5933: the cached vertex list each listed part was copied from, by
    /// part index, so the upload gate knows the part by its identity.
    pub(crate) sources: Vec<(usize, Arc<Vec<[f32; 3]>>)>,
}

/// Build the demo document: block, fitted stock, catalog tool, one Contour
/// op on the top face, selected and generated, with the Properties pane
/// open on it. Idempotent by construction - call once after `State::new`.
pub fn seed(state: &mut State) {
    state.history.execute(
        &state.world,
        ImportModel::from_mesh("Block", cube(Point3::ZERO, Point3::new(60.0, 60.0, 30.0))),
    );
    let Some(tool) = catalog_tool("EM-0600-4FL") else {
        *state.status = String::from("seed: catalog has no EM-0600-4FL - panels show an empty doc");
        return;
    };
    let Some(top) = top_face_pick(state, "Block") else {
        *state.status = String::from("seed: the block has no top face - panels show an empty doc");
        return;
    };
    state.pending.push_back(CommandKind::StockFit { margin: 2.0, shape: 0 });
    state.pending.push_back(CommandKind::AddTool { name: "EM-0600-4FL".into(), tool });
    // The seed's Contour bottoms out at the WCS (hand-test 4's
    // fixture law), so the WCS must exist before generate or the command is
    // refused by name. The block sits z 0..30; the offset at the world
    // origin puts Cut Z at the model bottom.
    state.pending.push_back(CommandKind::SetWcs {
        pos: [0.0, 0.0, 0.0],
        roll_deg: 0.0,
        pitch_deg: 0.0,
        yaw_deg: 0.0,
    });
    state.pending.push_back(CommandKind::CreateOperation {
        name: "Contour1".into(),
        tool: "EM-0600-4FL".into(),
        src: SrcRef::Selection(vec![top]),
        params: contour_params(),
    });
    // Generate through the command machinery, not a raw command: a refusal
    // would then land in the status strip exactly where a user would see it
    // (an ungenerated seed still shows every panel mechanism, minus the
    // green path - the honest degraded case).
    state.pending.push_back(CommandKind::GenerateOperation("Contour1".into()));
    state.pending.push_back(CommandKind::Select(Some("Contour1".into())));
    state.settle();
    state.ui_target = UiTarget::Operation("Contour1".into());
    state.sync_ops_ui();
}

fn catalog_tool(name: &str) -> Option<Tool> {
    catalog().into_iter().find(|(n, _)| *n == name).map(|(_, t)| t)
}

/// The top horizontal planar face as a pick (the test helper's law: face
/// normals are sign-canonical, so the signed offset alone tells top from
/// bottom).
fn top_face_pick(state: &State, name: &str) -> Option<GeoSel> {
    let entity = model::find_by_name(&state.world, name)?;
    let f = model::features_of(&state.world, &entity)?;
    let mut hs: Vec<_> = f
        .faces
        .iter()
        .filter(|fa| matches!(fa.kind, feature::FaceKind::Planar) && fa.normal[2].abs() > 0.9)
        .collect();
    hs.sort_by(|a, b| a.offset.total_cmp(&b.offset));
    let fa = hs.pop()?;
    Some(GeoSel { entity: name.to_string(), feature: FeatureSel::Face(fa.id) })
}

/// The seed's Contour draft - the numbers hand-test 4 exercises: clearance
/// anchored 25 mm above the stock top, retract above it, the full model
/// height stepped 5, one work-offset bottom, a straight lead-in.
fn contour_params() -> OpParams {
    OpParams::Contour { floor_stock: 0.0, tilt: None,
        stock_to_leave: 0.0,
        clearance_z: Height::of(HeightReference::TopOfStock, 25.0),
        retract_z: Height::of(HeightReference::TopOfStock, 10.0),
        top_z: Height::of(HeightReference::TopOfModel, 0.0),
        bottom_z: Height::of(HeightReference::WorkOffset, 0.0),
        stepdown: 5.0,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        side: Side::Auto,
        lead: Lead::Linear { length: 8.0 },
        tolerance: 0.01,
        tab_count: 0,
        tab_width: 5.0,
        tab_height: 1.0,
        entry: camcraft_app::machining3d::Entry3D::Plunge,
        helix_radius: 1.0,
        blend_turns: false, blend_radius: None,
        links: camcraft_app::links::Links::PLANAR,
        chain_overrides: Vec::new(),
        finish: None,
        finish_feed: None,
        picks: Default::default(),
    }
}

/// Collect parts and overlays together. The caller's gate decides what to upload.
#[must_use]
pub fn collect(state: &State) -> Scene {
    // #2235: one region build per operation for the whole scene. #8304: of the setup that plays.
    crate::play_setup::seen(state, || crate::frame_memo::scene_scope(|| {
        let (parts, bodies, sources) = crate::frame_cost::time("scene/parts", || collect_parts(state));
        let shade = crate::frame_cost::time("scene/shade", || crate::shade_cache::collect(state, &parts, &bodies));
        let (mut arrows, mut marks) = Default::default();
        let overlay =
            crate::frame_cost::time("scene/overlay", || crate::overlay_parts::scene_overlay(state, &mut arrows, &mut marks));
        Scene { parts, shade, overlay, arrows, marks, sources }
    }))
}

// ---------------------------------------------------------------- parts

/// Models (minus browser-eye-hidden), then the stock solid, then the
/// translucent cut-region fills - `App::collect_parts`'s exact law, fills
/// included so the region reads as an area, not only an outline.
type Sources = Vec<(usize, Arc<Vec<[f32; 3]>>)>;

/// With the parts: the source of each drawn model body, in part order,
/// and the cached list each model or stock part copies (#5933).
fn collect_parts(state: &State) -> (Vec<GpuPart>, Vec<ModelSrc>, Sources) {
    // #339 slice 4: the fixtures the selected op's warnings strike are
    // tinted (display only - the classes ride the vertex, nothing else).
    let models = crate::frame_cost::span("scene/parts.models");
    let struck = state.fixture_highlight();
    // #4266: the playhead's work turn - ONE display transform for every
    // work-side scene element (`crate::work_turn::play_view`). The
    // membership rule (`work_turn::turns_with_work`) keeps fixed steel
    // in the machine frame: only the part, the stock and the steel
    // that TURNS with the work ride it, the same split
    // `fixture::workholding_for` judges; the tool below opts out (it
    // poses itself, upright).
    let work_view = crate::work_turn::play_view(state);
    let mut bodies = Vec::new();
    let mut sources = Vec::new();
    let mut preparing = false;
    let mut parts: Vec<GpuPart> = model::model_entities(&state.world)
        .into_iter()
        .filter(|(name, _)| !state.hidden_in_view(name))
        .enumerate()
        .map(|(at, (name, entity))| {
            let by = crate::move_drag::preview_offset(state, &name).unwrap_or([0.0; 3]);
            let src = model_src(state, &entity, by);
            let view =
                if crate::work_turn::turns_with_work(state, &entity) { work_view.as_ref() } else { None };
            let (verts, body) = match src {
                Some(s) => {
                    let turned = turned_cached(state, &s.verts, view);
                    sources.push((at, Arc::clone(&turned)));
                    // Shadows read turned vertices, occlusion the original facets.
                    (turned.as_ref().clone(), Some(ModelSrc { view: view_bits(view), verts: turned, ..s }))
                }
                None => (Vec::new(), None),
            };
            let classes =
                if struck.contains(&name) { vec![crate::viewport::STRUCK_CLASS; verts.len()] } else { Vec::new() };
            let source = camcraft_app::pick::source_partition(&state.world, &entity); // #6582: the wire's source faces
            if let Some(body) = body {
                preparing |= state.gen_jobs.background && camcraft_app::pick::prepare_picks(&body.facets, source.as_ref());
                bodies.push(body);
            }
            GpuPart { source, verts, selected: state.selection.is_selected(&state.world, &entity), stock: false, fill: false, classes }
        })
        .collect();
    state.frame_cache.preparing_picks.store(preparing, std::sync::atomic::Ordering::Relaxed);
    drop(models);
    parts.extend(crate::frame_cost::time("scene/parts.sim_body", || sim_body_part(state)));
    let stock = crate::frame_cost::span("scene/parts.stock");
    if !state.active_stock_hidden() {
        match (crate::play_setup::verdict(state), crate::machined::mesh(state)) {
            // The machined stock's extracted mesh (M13.1 owed) takes the
            // slot when the whole-program field view has one: the closed
            // shell the program leaves, through the stock pipeline like the
            // box it replaces. Judged per facet by the eye's law (#25,
            // `machined::vertex_classes`; plain material until judged), and
            // the GPU eye, when it traces, still paints over the slot.
            (_, Some(mesh)) => parts.push(GpuPart {
                source: None,
                verts: turned_tris(state, &mesh, Some((Arc::as_ptr(&mesh) as u64, mesh.len())), work_view.as_ref()),
                selected: false,
                stock: true,
                fill: false,
                classes: crate::machined::vertex_classes(state, mesh.len()),
            }),
            // The Deviate sheet takes the stock's slot in the draw order:
            // it IS the stock's surface after the program, judged - same
            // blend law, and the solid it replaces would only veil it.
            (Some(ps), None) => parts.push(GpuPart {
                source: None,
                verts: turned_points(
                    state,
                    &ps.surface.verts,
                    Some((ps.surface.verts.as_ptr() as u64, ps.surface.verts.len())),
                    work_view.as_ref(),
                ),
                selected: false,
                stock: true,
                fill: false,
                classes: ps.surface.vcls.clone(),
            }),
            (None, None) => {
                // The drawn block is the ACTIVE setup's stock, resolved by the
                // same law the tree row and the pick use; a setup-free document
                // resolves to the legacy "Stock" name and draws exactly as before.
                let stock_name = camcraft_app::setup::stock_entity_name(
                    &state.world,
                    camcraft_app::setup::active(&state.world).as_deref(),
                );
                if let Some(entity) = model::find_by_name(&state.world, &stock_name)
                    && model::is_stock(&state.world, &entity)
                {
                    // The stock IS the operation's source material: it
                    // turns with the work. Its cached world vertices are
                    // the turn cache's source, so a still frame copies
                    // them and computes nothing again.
                    let src = model_src(state, &entity, [0.0; 3]);
                    let verts = match &src {
                        Some(s) => {
                            let turned = turned_cached(state, &s.verts, work_view.as_ref());
                            let verts = turned.as_ref().clone();
                            sources.push((parts.len(), turned));
                            verts
                        }
                        None => Vec::new(),
                    };
                    parts.push(GpuPart {
                        source: None,
                        verts,
                        selected: state.selection.is_selected(&state.world, &entity),
                        stock: true,
                        fill: false,
                        classes: Vec::new(),
                    });
                }
            }
        }
    }
    drop(stock);
    // #406: the stock a carried setup starts from, while its settings
    // page is open - a stock-slot part painted teal (`INCOMING_CLASS`),
    // apart from the setup's own Stock node.
    if let Some(mesh) = crate::incoming_view::mesh(state) {
        let id = (mesh.as_ptr() as u64, mesh.len());
        let verts = turned_tris(state, mesh, Some(id), work_view.as_ref());
        let classes = vec![crate::incoming_view::INCOMING_CLASS; verts.len()];
        parts.push(GpuPart { source: None, verts, selected: false, stock: true, fill: false, classes });
    }
    scene_fills::push(state, work_view.as_ref(), &mut parts, &mut sources);
    (parts, bodies, sources)
}

/// #371, #743: the running tool at the playhead as a revolved body -
/// the cutter and shank of the judged tool record and, above them, the
/// very band stack the fixture laws sweep (the holder cylinder, a
/// modelled body's revolved envelope, a drawn holder's bands), so what
/// is drawn is what is checked - posed by the frame's tip and axis,
/// world space. Only while the transport is up and its timeline is this
/// document's (`cached_script` refreshes it before the next frame), any
/// playhead including 0 and the end, playing or paused, the op fresh or
/// stale (display reads the cached path). A lathe-held body (#1038) is
/// drawn as modelled, posed in the holder law's turning frame; a lathe
/// insert without one yields nothing (marker only); a degenerate or
/// misfitting tool yields nothing and is logged. The mesh lives in `State::sim_tool_cache` and is
/// dropped as soon as there is no tool to draw.
pub(crate) fn sim_tool_tris(state: &State) -> Option<Vec<camcraft_app::geometry::Triangle>> {
    // A poisoned lock only means a draw panicked mid-update: the cache
    // is display data, rebuilt from the world, so it is safe to reuse.
    let mut cache = state.sim_tool_cache.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let Some((op, tip, axis, work)) = sim_tool_pose(state) else {
        cache.clear();
        return None;
    };
    // #4266: on a work-turning rotary the machine turns the WORK about
    // its axis line and the spindle stays vertical - the pose is read
    // in the machine frame, the same turn the gate's posed-steel laws
    // judge with, the machine's A at the frame (#6327). No line keeps
    // today's draw; a pose the turn cannot reach is named by the place.
    use camcraft_app::sim_machine_view::{PlayTurn, turned_tool};
    let (tip, axis) = if let Some(PlayTurn::Turned { work, angle }) = work { turned_tool(tip, &work, angle) } else { (tip, axis) };
    cache.posed(&state.world, op, tip, axis)
}

/// The operation at the playhead with its tool tip and axis, when the
/// transport is up on this document's timeline; the frame's work turn
/// (`sim_machine_view::play_turn`, #6327), if any.
type ToolPose<'a> = Option<(&'a str, [f64; 3], [f64; 3], Option<camcraft_app::sim_machine_view::PlayTurn>)>;

fn sim_tool_pose(state: &State) -> ToolPose<'_> {
    let sim = state.sim?;
    let (version, sc) = state.sim_script_cache.as_ref()?;
    if *version != state.doc_version || sc.is_empty() {
        return None;
    }
    let f = sc.at(sim.t);
    let op = sc.ops.get(f.op?)?;
    Some((op.as_str(), [f.pos.x, f.pos.y, f.pos.z], f.axis, camcraft_app::sim_machine_view::play_turn(sc, sim.t)))
}

/// The work-side vertices under the playhead's turn, cached by their
/// actual inputs (the "Frame cost" law): the source's allocation
/// (`src`'s Arc), its length, its ends and the turn's bits. `view:
/// None` (no playhead turn, or fixed steel) passes the cached source
/// through untouched.
fn turned_cached(
    state: &State,
    src: &Arc<Vec<[f32; 3]>>,
    view: Option<&crate::work_turn::TurnView>,
) -> Arc<Vec<[f32; 3]>> {
    let Some(v) = view else { return Arc::clone(src) };
    // #4266 item 3 (the "Frame cost" law): the turn's vertices are an
    // answer keyed on its actual inputs - the source's allocation, its
    // length, its ends' bit patterns and the turn's bits - built once
    // and read on every other frame, a paused playhead included. No
    // document counter is part of the key.
    let probe = crate::frame_cache::probe3(
        src.first().copied().unwrap_or_default(),
        src.last().copied().unwrap_or_default(),
    );
    let view = *v;
    state.frame_cache.turned_verts.turned(
        Arc::as_ptr(src) as u64,
        src.len(),
        view.bits,
        probe,
        || {
            let mut verts = src.as_ref().clone();
            crate::work_turn::turn_verts(&mut verts, Some(&view));
            verts
        },
    )
}

/// The vertices of a facet list (stock meshes, the incoming preview)
/// under the turn, converted and turned in one cached answer. `src`
/// names the facets' allocation; `None` (or no turn) rebuilds each
/// frame as before.
fn turned_tris(
    state: &State,
    tris: &[Triangle],
    src: Option<(u64, usize)>,
    view: Option<&crate::work_turn::TurnView>,
) -> Vec<[f32; 3]> {
    let build = || {
        let mut verts: Vec<[f32; 3]> =
            tris.iter().flat_map(|t| [t.a, t.b, t.c].map(|p| [ftoz(p.x), ftoz(p.y), ftoz(p.z)])).collect();
        crate::work_turn::turn_verts(&mut verts, view);
        verts
    };
    match (view, src) {
        (Some(v), Some((ptr, len))) => {
            let probe = crate::frame_cache::probe3(
                tris.first().map(|t| [ftoz(t.a.x), ftoz(t.a.y), ftoz(t.a.z)]).unwrap_or_default(),
                tris.last().map(|t| [ftoz(t.c.x), ftoz(t.c.y), ftoz(t.c.z)]).unwrap_or_default(),
            );
            state.frame_cache.turned_verts.turned(ptr, len, v.bits, probe, build).as_ref().clone()
        }
        _ => build(),
    }
}

/// The vertices of a point list (the Deviate sheet) under the turn.
fn turned_points(
    state: &State,
    pts: &[Point3],
    src: Option<(u64, usize)>,
    view: Option<&crate::work_turn::TurnView>,
) -> Vec<[f32; 3]> {
    let build = || {
        let mut verts: Vec<[f32; 3]> = pts.iter().map(|p| [ftoz(p.x), ftoz(p.y), ftoz(p.z)]).collect();
        crate::work_turn::turn_verts(&mut verts, view);
        verts
    };
    match (view, src) {
        (Some(v), Some((ptr, len))) => {
            let probe = crate::frame_cache::probe3(
                pts.first().map(|p| [ftoz(p.x), ftoz(p.y), ftoz(p.z)]).unwrap_or_default(),
                pts.last().map(|p| [ftoz(p.x), ftoz(p.y), ftoz(p.z)]).unwrap_or_default(),
            );
            state.frame_cache.turned_verts.turned(ptr, len, v.bits, probe, build).as_ref().clone()
        }
        _ => build(),
    }
}

/// The turn's bit pattern as the caches key it (`NO_TURN` when none).
fn view_bits(view: Option<&crate::work_turn::TurnView>) -> crate::frame_cache::TurnBits {
    view.map(|v| v.bits).unwrap_or(crate::work_turn::NO_TURN)
}

/// [`sim_tool_tris`] as a model part (depth-tested, shaded).
fn sim_body_part(state: &State) -> Option<GpuPart> {
    let tris = sim_tool_tris(state)?;
    let verts = tris.iter().flat_map(|t| [t.a, t.b, t.c].map(|p| [ftoz(p.x), ftoz(p.y), ftoz(p.z)])).collect();
    Some(GpuPart { source: None, verts, selected: false, stock: false, fill: false, classes: Vec::new() })
}
