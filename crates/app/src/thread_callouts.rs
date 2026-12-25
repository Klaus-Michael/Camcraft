//! Thread callouts (#6374, slice S6a): a modeled thread that the user
//! replaced with a bore at the tap-drill size, and the model as it was
//! before the first replacement. One rule gives the geometry: the facets are
//! `plug(original, all callouts)`. Each replace and each restore starts from
//! the original, never from facets that already hold a bore, so threads that
//! share an end face need no special case, and with no callout left the
//! facets are the original bit for bit.
//!
//! Provenance: our own record over `camcraft_geometry::thread_plug` and the
//! thread tables of `camcraft_tools` (ISO 2306 and the inch tap drills). No
//! HSMWorks material consulted.

use std::ops::Range;
use std::sync::Arc;

use camcraft_geometry::brep_faces::BrepFaces;
use camcraft_geometry::thread_plug::{self, PLUG_DEFAULT_CHORD_MM, PlugOptions};
use camcraft_geometry::thread_scan::ranges_of;
use camcraft_tools::thread_table::{Fit, ThreadSpec, label, tap_drill};
// The one place of the thread callouts that names the ECS crate; the other modules of the
// feature take the two types from here (the boundary ratchet counts the lines that name it).
pub(crate) use flecs_ecs::prelude::{Entity, World};

use crate::geometry::{Mesh, Triangle};
use crate::model;
use crate::modeled_threads::{self, ModeledThread, ThreadRecord};

/// One replaced thread: the find it came from, the thread that stands there
/// now and the diameter of the bore that was built for it.
#[derive(Debug, Clone, PartialEq)]
pub struct ThreadCallout {
    pub id: u32,
    pub spec: ThreadSpec,
    pub tap_drill_mm: f64,
}

impl ThreadCallout {
    /// "M8x1.25".
    #[must_use]
    pub fn label(&self) -> String {
        label(&self.spec)
    }
}

/// The model before its first replacement.
#[derive(Debug, Clone)]
pub struct Original {
    pub facets: Arc<[Triangle]>,
    /// The closed solids of the facets; empty for one solid.
    pub solids: Vec<Range<usize>>,
    /// The B-rep face table, when the model had one.
    pub brep_faces: Option<Arc<BrepFaces>>,
    /// The thread record: its facet ranges are indices into `facets`.
    pub record: Arc<ThreadRecord>,
    /// The chord that a bore polygon is made with (the chord of the import).
    pub chord_mm: f64,
}

/// The replaced threads of one model, sorted by id, over its original.
#[derive(Debug, Clone)]
pub struct Replaced {
    pub original: Arc<Original>,
    pub callouts: Vec<ThreadCallout>,
}

impl Replaced {
    #[must_use]
    pub fn callout(&self, id: u32) -> Option<&ThreadCallout> {
        self.callouts.iter().find(|c| c.id == id)
    }

    /// Whether each callout is the thread that the original gives for its find.
    /// A callout is never taken from a file on its own word: the bore of an
    /// M8x1.25 fits the left-hand thread too.
    fn stated_by_original(&self) -> bool {
        const SAME: f64 = 1e-9;
        self.callouts.iter().all(|c| {
            self.original.callout(c.id).is_ok_and(|o| {
                let near = |a: f64, b: f64| (a - b).abs() <= SAME;
                o.spec.hand == c.spec.hand
                    && near(o.spec.major_mm, c.spec.major_mm)
                    && near(o.spec.pitch_mm, c.spec.pitch_mm)
                    && near(o.tap_drill_mm, c.tap_drill_mm)
            })
        })
    }

    /// The geometry of the callouts, when the original gives these callouts and
    /// `facets` are that geometry.
    pub(crate) fn proved_by(&self, facets: &[Triangle]) -> Option<Built> {
        let built = self.original.build(&self.callouts).ok().filter(|_| self.stated_by_original())?;
        same_facets(&built.mesh.facets, facets).then_some(built)
    }
}

/// What a set of callouts makes of an original.
#[derive(Debug, Clone)]
pub struct Built {
    pub mesh: Mesh,
    pub brep_faces: Option<Arc<BrepFaces>>,
    /// The finds with their facet ranges on `mesh`.
    pub record: Arc<ThreadRecord>,
}

impl Original {
    /// The model `entity` as it stands, with its current and complete record.
    pub fn of(world: &World, entity: &Entity, record: Arc<ThreadRecord>) -> Result<Self, String> {
        let facets = model::facets_of(world, entity).ok_or("the model has no facets")?;
        let brep_faces = crate::brep_faces::of(world, entity);
        let chord_mm = brep_faces
            .as_ref()
            .map(|t| t.chord_mm)
            .or_else(|| crate::model_fidelity::chord_of(world, entity))
            .unwrap_or(PLUG_DEFAULT_CHORD_MM);
        Ok(Original { facets, solids: crate::mesh_solids::of(world, entity), brep_faces, record, chord_mm })
    }

    /// The callout of find `id` with the thread that the tables gave it.
    /// Refused by name: an id that is not in the record, a thread that is not
    /// `ready` (partial, cut, blind, left-hand, no certain size), and a size
    /// with no tap drill.
    pub fn callout(&self, id: u32) -> Result<ThreadCallout, String> {
        let thread = self.record.threads.iter().find(|t| t.id == id).ok_or_else(|| format!("the model has no modeled thread {id}"))?;
        callout_of(thread, true, self.record.not_checked()).map_err(|why| format!("modeled thread {id} ({}) cannot be replaced: {why}", thread.label))
    }

    /// The geometry of `callouts` over this original. No callout gives the
    /// original itself. Each solid is plugged alone, so the facets of a solid
    /// stay together. The face table is dropped while a bore stands: its
    /// faces and edges describe the modeled thread. All or nothing.
    pub fn build(&self, callouts: &[ThreadCallout]) -> Result<Built, String> {
        if callouts.is_empty() {
            let mesh = if self.solids.len() > 1 {
                Mesh::from_solids(self.facets.to_vec(), self.solids.clone()).map_err(|e| e.to_string())?
            } else {
                Mesh::from_shared(Arc::clone(&self.facets))
            };
            return Ok(Built { mesh, brep_faces: self.brep_faces.clone(), record: Arc::clone(&self.record) });
        }
        let whole = std::slice::from_ref(&(0..self.facets.len())).to_vec();
        let solids = if self.solids.len() > 1 { self.solids.clone() } else { whole };
        let mut per_solid: Vec<Vec<thread_plug::PlugThread>> = vec![Vec::new(); solids.len()];
        for c in callouts {
            let find = self.record.threads.iter().find(|t| t.id == c.id).ok_or_else(|| format!("the model has no modeled thread {}", c.id))?;
            let named = |why: String| format!("modeled thread {} ({}) cannot be replaced: {why}", c.id, c.label());
            let at = solids
                .iter()
                .position(|s| find.found.thread_facets.iter().chain(&find.found.end_facets).all(|r| s.start <= r.start && r.end <= s.end))
                .ok_or_else(|| named("its facets are not in one solid".to_owned()))?;
            let plug = thread_plug::from_found(c.id, &find.found, c.tap_drill_mm / 2.0, solids[at].start).map_err(|e| named(hint(&e)))?;
            per_solid[at].push(plug);
        }
        let opts = PlugOptions { chord_mm: self.chord_mm, ..PlugOptions::default() };
        let mut facets: Vec<Triangle> = Vec::with_capacity(self.facets.len());
        let mut map: Vec<Option<usize>> = Vec::with_capacity(self.facets.len());
        let mut ranges = Vec::with_capacity(solids.len());
        let mut fresh = Vec::with_capacity(solids.len());
        for (solid, threads) in solids.iter().zip(&per_solid) {
            let input = self.facets.get(solid.clone()).ok_or("the solids do not fit the facets")?;
            let base = facets.len();
            let plugged = thread_plug::plug(input, threads, opts).map_err(|e| {
                let label = e.thread.and_then(|id| callouts.iter().find(|c| c.id == id)).map(|c| format!(" ({})", c.label())).unwrap_or_default();
                let id = e.thread.map(|id| format!(" {id}")).unwrap_or_default();
                format!("modeled thread{id}{label} cannot be replaced: {}", hint(&e))
            })?;
            map.extend(plugged.map.iter().map(|m| m.map(|i| base + i)));
            fresh.push(base + plugged.map.iter().flatten().count());
            facets.extend(plugged.facets);
            ranges.push(base..facets.len());
        }
        // The plug checked each solid alone: no bore goes through another solid.
        for ((solid, threads), start) in ranges.iter().zip(&per_solid).zip(fresh) {
            let others = facets[..solid.start].iter().chain(&facets[solid.end..]);
            if let Some(c) = thread_plug::crossing(threads, &facets[start..solid.end], others).and_then(|id| callouts.iter().find(|c| c.id == id)) {
                return Err(format!("modeled thread {} ({}) cannot be replaced: {}", c.id, c.label(), thread_plug::PlugCause::PostCrossing));
            }
        }
        let mesh = if ranges.len() > 1 { Mesh::from_solids(facets, ranges).map_err(|e| e.to_string())? } else { Mesh::from_facets(facets) };
        Ok(Built { mesh, brep_faces: None, record: Arc::new(moved(&self.record, &map)) })
    }
}

/// The callout that a find gets, or why it gets none: the one rule that the
/// replacement and the readouts share.
pub fn callout_of(thread: &ModeledThread, ranges_valid: bool, incomplete: Option<&str>) -> Result<ThreadCallout, String> {
    let (state, cause) = thread.state_cause(ranges_valid, incomplete);
    match &thread.fit {
        Fit::Recognized(spec) if state == "ready" => Ok(ThreadCallout { id: thread.id, spec: *spec, tap_drill_mm: tap_drill(spec).map_err(|why| why.to_string())? }),
        _ => Err(cause),
    }
}

/// Why a find that has a callout still cannot be replaced: the record has no
/// thread profile (an older record: scan again), or the model is a fixture.
/// The replacement and the readouts share it.
#[must_use]
pub fn replace_blocker(thread: &ModeledThread, ranges_valid: bool, incomplete: Option<&str>, fixture: bool) -> Option<String> {
    let f = &thread.found;
    if let Err(why) = callout_of(thread, ranges_valid, incomplete) {
        Some(why)
    } else if fixture {
        Some("a fixture keeps its modeled threads: only a part model can have them replaced".to_owned())
    } else if f.pitch_mm.is_none() || f.root_width_mm.is_none() || f.crest_width_mm.is_none() {
        Some("its thread profile is not in the record; run detect_threads, then try again".to_owned())
    } else {
        None
    }
}

fn hint(e: &thread_plug::PlugError) -> String {
    match e.cause {
        thread_plug::PlugCause::ProfileUnread => "its thread profile is not in the record; run detect_threads, then try again".to_owned(),
        _ => e.cause.to_string(),
    }
}

/// `record` with each facet range moved by `map` (a facet that is gone
/// leaves the range). The ids and the measurements stay.
fn moved(record: &ThreadRecord, map: &[Option<usize>]) -> ThreadRecord {
    let mut out = record.clone();
    for t in &mut out.threads {
        for ranges in [&mut t.found.thread_facets, &mut t.found.end_facets] {
            let kept: Vec<usize> = ranges.iter().cloned().flatten().filter_map(|i| map.get(i).copied().flatten()).collect();
            *ranges = ranges_of(&kept);
        }
    }
    out
}

/// The largest distance (mm) between two builds of one bore: the round-off of
/// another machine's sine, far under any machining tolerance.
const SAME_MM: f64 = 1e-6;

/// Whether two facet lists are the same geometry, facet by facet.
#[must_use]
fn same_facets(a: &[Triangle], b: &[Triangle]) -> bool {
    let near = |p: crate::geometry::Point3, q: crate::geometry::Point3| (p.x - q.x).abs() <= SAME_MM && (p.y - q.y).abs() <= SAME_MM && (p.z - q.z).abs() <= SAME_MM;
    a.len() == b.len() && a.iter().zip(b).all(|(s, t)| near(s.a, t.a) && near(s.b, t.b) && near(s.c, t.c))
}

/// The callouts of `entity` that stand on its facets now. A record that
/// other facets made stale gives none: [`problems`] blocks the post for it.
#[must_use]
pub fn of(world: &World, entity: &Entity) -> Option<Arc<Replaced>> {
    match modeled_threads::read(world, entity) {
        modeled_threads::Read::Record { ranges_valid: true, replaced, .. } => replaced,
        _ => None,
    }
}

/// Why `entity` cannot become a fixture: a collision check reads the mesh of
/// a fixture, and the bore of a replaced thread is wider than its crests.
#[must_use]
pub fn fixture_problem(world: &World, entity: &Entity) -> Option<&'static str> {
    modeled_threads::raw(world, entity)
        .is_some_and(|r| r.replaced.is_some())
        .then_some("has replaced threads: restore them before you use it as a fixture, because collisions are checked against the shape of its file")
}

/// The post clause: a model whose callouts do not stand on its facets. The
/// callout then says a thread that the geometry may not hold.
#[must_use]
pub fn problems(world: &World) -> Vec<String> {
    let stale = |e: &Entity| modeled_threads::raw(world, e).is_some_and(|r| r.replaced.is_some()) && of(world, e).is_none();
    model::named_entities(world)
        .into_iter()
        .filter(|(_, e)| stale(e))
        .map(|(name, _)| format!("model '{name}': its thread callouts do not match its facets or its modeled threads; restore the threads, or import the file again"))
        .collect()
}
