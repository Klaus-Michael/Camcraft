//! The cached CL paths as overlay lines, built once per input and read
//! from a cache on every other frame (#2201): an 8000-move Offset path
//! was cloned and turned into lines again on each frame, which held the
//! preview far over the 10 ms frame target. An entry keys on its inputs
//! (crates/ui/AGENTS.md "Frame cost"): the path's content signature and
//! its warnings, the palette, the viewport ground, the dim and the
//! chevron arm. The chevron arm keys on each model's facet allocation
//! and pose. The display revision guards warning comparisons. The direction arrows
//! and the warning marks (#2261) are built with the lines, in the same
//! shared list, so a work turn holds one entry for each path.
//! Provenance: our own display cache over our own path display; split
//! out of `interact::toolpath_lines`. No vendor material consulted.

use std::sync::{Arc, Mutex, Weak};

use camcraft_app::cl::MoveKind;
use camcraft_app::geometry::Triangle;
use camcraft_app::model;
use camcraft_app::schema::Toolpath;
use camcraft_app::verify::Warning;
use flecs_ecs::prelude::{Entity, World};

use crate::egui_app::colorvision::Semantic;
use crate::interact::MAX_OVERLAY_VERTICES;
use crate::overlay_parts::Overlay;
use crate::path_arrows::MAX_ARROWS;
use crate::state::State;

/// Unselected operations under "Show all toolpaths" draw behind the
/// selected one.
pub(crate) const OTHERS_DIM: f32 = 0.45;

#[path = "shown_paths.rs"]
mod shown_paths;
pub(crate) use shown_paths::{has_paths, shown_paths};

/// The display inputs of one path's lines, apart from the path itself.
#[derive(Clone, Copy, PartialEq)]
struct Look {
    pal: Semantic,
    ground: egui::Color32,
    dim: u32,
    arm: u64,
}

struct LineEntry {
    entity: Entity,
    sig: u64,
    moves: usize,
    warnings: Vec<Warning>,
    // Toolpath OnSet and OnRemove move the display revision, including
    // warning replacements with an unchanged path signature.
    revision: (u64, u64),
    kinds: [bool; 3],
    look: Look,
    built: Built,
}

/// One path's cached draw data in one shared list (#2261): its lines,
/// then its direction arrows, then its warning marks. One list is one
/// work-turn entry, and a still frame copies none of it.
#[derive(Clone)]
struct Built {
    verts: Arc<Vec<[f32; 6]>>,
    /// The line vertices at the head of `verts`.
    lines: usize,
    /// The arrow vertices after the lines; the marks follow them.
    arrows: usize,
    /// For each arrow, the line vertices that draw its feed.
    arrow_at: Arc<[u32]>,
    /// False when the path outgrew the vertex budget on its own.
    whole: bool,
}

impl Built {
    fn marks(&self) -> usize {
        self.verts.len().saturating_sub(self.lines + self.arrows)
    }
}

/// The paths of one frame as shared parts, in their draw order: the
/// overlay lines, the direction arrows that the viewport fills as
/// triangles over them (#2261), and the warning marks over the arrows.
#[derive(Default)]
pub struct PathOverlay {
    pub lines: Overlay,
    pub arrows: Overlay,
    pub marks: Overlay,
}

/// The chevron arm and the model bodies it was measured over.
struct ArmEntry {
    bodies: Vec<(Weak<[Triangle]>, usize, [u64; 7])>,
    arm: f64,
}

#[derive(Default)]
struct Inner {
    shown: Option<shown_paths::Shown>,
    has_paths: Option<((u64, u64), bool)>,
    lines: Vec<LineEntry>,
    arm: Option<ArmEntry>,
    line_builds: u64,
    arm_builds: u64,
}

/// The path line cache, held on `State` through `FrameCache`.
#[derive(Default)]
pub(crate) struct PathLineCache {
    inner: Mutex<Inner>,
}

fn lock(cache: &PathLineCache) -> std::sync::MutexGuard<'_, Inner> {
    cache.inner.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

impl PathLineCache {
    /// How many path line builds ran (the counter pin).
    #[cfg(test)]
    pub(crate) fn line_builds(&self) -> u64 {
        lock(self).line_builds
    }

    /// How many chevron arm measures ran (the counter pin).
    #[cfg(test)]
    pub(crate) fn arm_builds(&self) -> u64 {
        lock(self).arm_builds
    }

    /// How many paths hold cached lines.
    #[cfg(test)]
    pub(crate) fn entries(&self) -> usize {
        lock(self).lines.len()
    }

    /// The chevron arm of the document: 1% of the solid extent, floored
    /// so a small part still reads direction. Measured again only when a
    /// model's facets or pose change, or a model comes or goes.
    fn arm(&self, world: &World) -> f64 {
        let bodies: Vec<_> = model::model_entities(world)
            .into_iter()
            .filter_map(|(_, e)| {
                let tris = model::facets_of(world, &e)?;
                let pose = crate::frame_cache::pose_bits(&model::transform_of(world, &e).unwrap_or_default());
                Some((tris, pose))
            })
            .collect();
        let mut inner = lock(self);
        if let Some(a) = &inner.arm
            && a.bodies.len() == bodies.len()
            && a.bodies.iter().zip(&bodies).all(|((w, n, p), (t, q))| {
                w.strong_count() > 0 && std::ptr::eq(w.as_ptr(), Arc::as_ptr(t)) && *n == t.len() && p == q
            })
        {
            return a.arm;
        }
        let extent = model::solid_world_aabb(world)
            .map(|b| (b.max.x - b.min.x).max(b.max.y - b.min.y).max(b.max.z - b.min.z))
            .unwrap_or(0.0);
        let arm = (extent * 0.01).max(0.6);
        inner.arm_builds = inner.arm_builds.saturating_add(1);
        inner.arm = Some(ArmEntry {
            bodies: bodies.iter().map(|(t, p)| (Arc::downgrade(t), t.len(), *p)).collect(),
            arm,
        });
        arm
    }

    /// The lines of `entity`'s cached path under `look`, built when an
    /// input changed. `None` when the operation has no path.
    fn lines_of(&self, world: &World, entity: Entity, look: Look, history: u64) -> Option<Built> {
        let revision = (history, camcraft_app::operation::display_revision(world));
        model::with_toolpath(world, &entity, |tp: &Toolpath| {
            let mut inner = lock(self);
            let hit = inner.lines.iter_mut().find(|e| {
                e.entity == entity
                    && e.sig == tp.path_sig()
                    && e.moves == tp.path.moves.len()
                    && e.look == look
                    && (e.revision == revision || e.warnings == tp.warnings)
            });
            if let Some(e) = hit {
                e.revision = revision;
                return e.built.clone();
            }
            let mut d = crate::path_lines::PathDraw::default();
            let pal = look.pal;
            let (dim, arm) = (f32::from_bits(look.dim), f64::from_bits(look.arm));
            let whole = crate::path_lines::cache_lines(&mut d, tp, &pal, dim, arm);
            let (lines, arrows) = (d.lines.len(), d.arrows.len());
            let mut verts = d.lines;
            verts.append(&mut d.arrows);
            verts.append(&mut d.marks);
            let built = Built { verts: Arc::new(verts), lines, arrows, arrow_at: d.arrow_at.into(), whole };
            inner.line_builds = inner.line_builds.saturating_add(1);
            inner.lines.retain(|e| e.entity != entity);
            inner.lines.push(LineEntry {
                entity,
                sig: tp.path_sig(),
                moves: tp.path.moves.len(),
                warnings: tp.warnings.clone(),
                revision,
                kinds: move_kinds(tp),
                look,
                built: built.clone(),
            });
            built
        })
    }

    /// Drop the entries of operations not drawn this frame, so a deleted
    /// or hidden path frees its lines (AGENTS.md: a leak is a bug).
    fn keep_only(&self, drawn: &[Entity]) {
        lock(self).lines.retain(|e| drawn.contains(&e.entity));
    }
}

/// Does the viewport draw this operation's path now? Not when its browser
/// eye hides it; the selected path always, the others under "Show all
/// toolpaths". One predicate for the lines and for the move-type key
/// (#5505), so the key never lists a kind that is not drawn.
pub(crate) fn path_shown(state: &State, name: &str, entity: &Entity) -> bool {
    !(state.hidden_paths.iter().any(|h| h == name) || state.op_hidden_by_setup(name))
        && (state.show_all_paths || state.selection.is_selected(&state.world, entity))
}

/// The move kinds of the paths the viewport draws now, in the key's order
/// (Feed, Plunge, Rapid); a kind with no move in a shown path is not in
/// the list (#5505).
#[must_use]
pub(crate) fn shown_move_kinds(state: &State) -> Vec<MoveKind> {
    let _span = crate::frame_cost::span("view/move_kinds");
    let mut seen = [false; 3];
    for &entity in shown_paths(state).iter() {
        model::with_toolpath(&state.world, &entity, |tp: &Toolpath| {
            let inner = lock(&state.frame_cache.paths);
            let kinds = inner.lines.iter()
                .find(|e| e.entity == entity && e.sig == tp.path_sig() && e.moves == tp.path.moves.len())
                .map_or_else(|| move_kinds(tp), |e| e.kinds);
            for (slot, has) in seen.iter_mut().zip(kinds) {
                *slot |= has;
            }
        });
    }
    KEY_ORDER.into_iter().filter(|k| seen[kind_slot(*k)]).collect()
}

/// The move kinds in the key's order: the cutting kinds first, then the
/// rapid, as revD.
pub(crate) const KEY_ORDER: [MoveKind; 3] = [MoveKind::Feed, MoveKind::Plunge, MoveKind::Rapid];

fn move_kinds(tp: &Toolpath) -> [bool; 3] {
    let _span = crate::frame_cost::span("view/move_kinds.build");
    let mut seen = [false; 3];
    for m in &tp.path.moves {
        seen[kind_slot(m.kind)] = true;
    }
    seen
}

fn kind_slot(k: MoveKind) -> usize {
    KEY_ORDER.iter().position(|o| *o == k).unwrap_or(0)
}

/// The cached CL paths as overlay segments: straight moves as one line in
/// their kind colour, arc moves as their chord runs. The direction
/// arrows and the warning marks are not in this list:
/// [`toolpath_overlay`] returns them. The selected operation always draws bright; other
/// operations show dimmed only under "Show all toolpaths", and never at
/// all when hidden by its browser eye. Staleness is not a display state
/// here - what is drawn is the cache itself, and the tree's STALE badge
/// is where a stale path is called out.
///
/// Public for the docs-image harness (`crates/ui/tests/docs_images.rs`):
/// tutorial pictures must carry the app's own path display - same
/// colours, same chords - never a test-local reconstitution that can
/// drift from what the viewport actually paints.
#[must_use]
pub fn toolpath_lines(state: &State) -> Vec<[f32; 6]> {
    toolpath_overlay(state).lines.flat()
}

/// The cached CL paths as overlay lines (see [`toolpath_lines`]), their
/// direction arrows (#2261: one filled arrow per stretch of feed travel,
/// in the palette's arrow colour, for `View3D::set_arrows`) and their
/// warning marks (for `View3D::set_marks`). All three are the cache's
/// shared parts: no cached vertex is copied (#2653).
#[must_use]
pub fn toolpath_overlay(state: &State) -> PathOverlay {
    let _span = crate::frame_cost::span("view/path_overlay");
    let cache = &state.frame_cache.paths;
    let mut out = PathOverlay::default();
    let arm = cache.arm(&state.world);
    // M13.4: the move kinds wear the viewer's colour-vision palette.
    let pal = crate::egui_app::colorvision::palette_of(&state.session_prefs);
    let ground = crate::egui_app::theme::current().viewport;
    // #4266: the paths are work-side steel - they ride the playhead's
    // work turn with the part, in ONE display frame, and the turned
    // lines are cached under the unturned cache's own identity (the
    // "Frame cost" law: a paused playhead reads, a scrubbed one rebuilds).
    let view = crate::work_turn::play_view(state);
    let mut drawn = Vec::new();
    for &entity in shown_paths(state).iter() {
        let selected = state.selection.is_selected(&state.world, &entity);
        let dim: f32 = if selected { 1.0 } else { OTHERS_DIM };
        let look = Look { pal: *pal, ground, dim: dim.to_bits(), arm: arm.to_bits() };
        let Some(built) = cache.lines_of(&state.world, entity, look, state.history.revision().get()) else {
            continue;
        };
        // The lines, arrows and marks ride one work turn: one entry.
        let verts = turned(state, &built.verts, view.as_ref());
        drawn.push(entity);
        // #261: warned moves wear the gouge colour (crate::path_lines).
        if !draw_path(&mut out, &built, &verts) || !built.whole {
            cache.keep_only(&drawn);
            return out;
        }
    }
    cache.keep_only(&drawn);
    // #261 part 3: and draws the moves it had built as a dashed ghost
    // (crate::refusal_ghost) - off the refusal, never off the operation.
    let used = out.lines.len() + out.marks.len();
    let mut marks = Vec::new();
    if let Some(g) = state.refusal_ghost()
        && !crate::refusal_ghost::ghost_lines(&mut marks, used, g, pal, arm)
    {
        out.lines.own(marks);
        return out;
    }
    // #261 part 2: a standing generate refusal marks the spot it names.
    if let Some(at) = state.refusal_focus() {
        crate::path_lines::refusal_mark(&mut marks, used, at, pal, arm);
    }
    out.lines.own(marks);
    out
}

/// Draw one path's shared list `verts` (its `built` counts, turned)
/// within the vertex budget that its lines and marks share. The arrows
/// draw only where their feed lines draw (#2261), and the frame's arrow
/// ceiling is logged when it drops arrows. False (logged) when the
/// budget is spent: the caller draws no further path.
fn draw_path(out: &mut PathOverlay, built: &Built, verts: &Arc<Vec<[f32; 6]>>) -> bool {
    let room = MAX_OVERLAY_VERTICES.saturating_sub(out.lines.len() + out.marks.len()) & !1;
    let fits = built.lines + built.marks() <= room;
    let used = if fits { built.lines } else { built.lines.min(room) };
    out.lines.share_range(verts, 0, used);
    let mut arrows = built.arrow_at.partition_point(|&at| at as usize <= used);
    let free = MAX_ARROWS.saturating_sub(out.arrows.len() / 2);
    if arrows > free {
        diag_warn!(
            "overlay: the paths reached the {MAX_ARROWS}-arrow display ceiling; {} direction arrows are not drawn",
            arrows - free
        );
        arrows = free;
    }
    out.arrows.share_range(verts, built.lines, built.lines + 2 * arrows);
    if fits {
        out.marks.share_range(verts, built.lines + built.arrows, verts.len());
        return true;
    }
    diag_warn!(
        "overlay: the cached paths outgrew the {MAX_OVERLAY_VERTICES}-vertex \
         display budget; the rest is truncated (the full path still posts)"
    );
    false
}

/// One path's lines under the playhead's work turn, cached under the
/// unturned cache line's own identity (#4266). No turn (no playhead
/// turn) is the cached lines themselves.
fn turned(
    state: &State,
    lines: &std::sync::Arc<Vec<[f32; 6]>>,
    view: Option<&crate::work_turn::TurnView>,
) -> std::sync::Arc<Vec<[f32; 6]>> {
    let Some(v) = view else { return std::sync::Arc::clone(lines) };
    let probe = crate::frame_cache::probe6(
        lines.first().copied().unwrap_or_default(),
        lines.last().copied().unwrap_or_default(),
    );
    let view = *v;
    state.frame_cache.turned_lines.turned(
        std::sync::Arc::as_ptr(lines) as u64,
        lines.len(),
        view.bits,
        probe,
        || {
            let mut out = lines.as_ref().clone();
            crate::work_turn::turn_lines(&mut out, Some(&view));
            out
        },
    )
}

#[cfg(test)]
#[path = "path_overlay_tests.rs"]
pub(crate) mod tests;
