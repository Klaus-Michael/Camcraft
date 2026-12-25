//! The kept answers of the picks' Z span (#6629): one per exact input,
//! the picks, each picked body's facet allocation (a `Weak`, compared by
//! pointer), its length and the bits of its pose.
//!
//! Memory: a `Weak` keeps the allocation of a dropped mesh (its triangles
//! are inline in it) until the entry goes. So the store is one for the
//! process, like the setup bounds memo (`setup_align_memo`): each lookup,
//! on any thread, drops every answer that names a released mesh, and so
//! do a new document (`world::new_world`) and a closed or replaced one
//! (`world::forget_closed_document`), also when the thread that kept the
//! answer is idle. Each thread keeps at most [`CAP`] answers of its own.
//! Provenance: our own memo over our own selection height code.

use std::sync::{Arc, Mutex, PoisonError, Weak};

use flecs_ecs::prelude::World;

use crate::geometry::Triangle;
use crate::model;
use crate::operation::GeoSel;
use crate::schema::Location;

/// The answers one thread keeps.
const CAP: usize = 16;

pub(super) type Body = (String, Weak<[Triangle]>, usize, [u64; 7]);

/// One kept answer: the picks' Z span, or (#6367) the picked flat faces of
/// a finish-plane proposal - per face (Z, min X, min Y, max X, max Y) in
/// setup coordinates, or the refusal.
#[derive(Clone)]
pub(super) enum Kept {
    Span((f64, f64)),
    Flats(Result<Arc<[[f64; 5]]>, String>),
}

struct Entry {
    thread: std::thread::ThreadId,
    items: Vec<GeoSel>,
    bodies: Vec<Body>,
    kept: Kept,
}

static MEMO: Mutex<Vec<Entry>> = Mutex::new(Vec::new());

fn lock() -> std::sync::MutexGuard<'static, Vec<Entry>> {
    MEMO.lock().unwrap_or_else(PoisonError::into_inner)
}

fn live(e: &Entry) -> bool {
    e.bodies.iter().all(|(_, w, ..)| w.strong_count() > 0)
}

fn pose_bits(loc: Location) -> [u64; 7] {
    let [a, b, c, d] = loc.rot.map(f64::to_bits);
    [loc.pos.x.to_bits(), loc.pos.y.to_bits(), loc.pos.z.to_bits(), a, b, c, d]
}

/// The bodies the picks name, once each, in pick order; `None` when a
/// picked entity or its mesh is gone (the fresh walk names the refusal).
pub(super) fn bodies_of(world: &World, setup: Option<&str>, items: &[GeoSel]) -> Option<Vec<Body>> {
    let mut keys: Vec<Body> = Vec::new();
    for g in items {
        if keys.iter().any(|(n, ..)| n == &g.entity) {
            continue;
        }
        let entity = model::find_by_name(world, &g.entity)?;
        let tris = model::facets_of(world, &entity)?;
        let loc = crate::setup_align::pose_in(world, &entity, setup).unwrap_or_default();
        keys.push((g.entity.clone(), Arc::downgrade(&tris), tris.len(), pose_bits(loc)));
    }
    Some(keys)
}

fn same(a: &[Body], b: &[Body]) -> bool {
    a.len() == b.len()
        && a.iter().zip(b).all(|((na, wa, la, pa), (nb, wb, lb, pb))| {
            na == nb && la == lb && pa == pb && Weak::ptr_eq(wa, wb)
        })
}

/// This thread's kept span for exactly these inputs.
pub(super) fn find(items: &[GeoSel], bodies: &[Body]) -> Option<(f64, f64)> {
    match find_kept(items, bodies, false)? {
        Kept::Span(span) => Some(span),
        Kept::Flats(_) => None,
    }
}

/// This thread's kept answer for exactly these inputs, of the one kind
/// (`flats`: a finish-plane answer, else a span).
pub(super) fn find_kept(items: &[GeoSel], bodies: &[Body], flats: bool) -> Option<Kept> {
    let thread = std::thread::current().id();
    let mut m = lock();
    m.retain(live);
    let kind = |k: &Kept| matches!(k, Kept::Flats(_)) == flats;
    let i = m.iter().position(|e| e.thread == thread && kind(&e.kept) && e.items == items && same(&e.bodies, bodies))?;
    // Most recently used last: the cap evicts the oldest.
    let entry = m.remove(i);
    let kept = entry.kept.clone();
    m.push(entry);
    Some(kept)
}

/// Keep `span` for these inputs on this thread.
pub(super) fn keep(items: &[GeoSel], bodies: Vec<Body>, span: (f64, f64)) {
    keep_kept(items, bodies, Kept::Span(span));
}

/// Keep `kept` for these inputs on this thread.
pub(super) fn keep_kept(items: &[GeoSel], bodies: Vec<Body>, kept: Kept) {
    let thread = std::thread::current().id();
    let mut m = lock();
    m.retain(live);
    if m.iter().filter(|e| e.thread == thread).count() >= CAP
        && let Some(i) = m.iter().position(|e| e.thread == thread)
    {
        m.remove(i);
    }
    m.push(Entry { thread, items: items.to_vec(), bodies, kept });
}

/// Drop every kept answer, of every thread, that names a released mesh,
/// so its allocation is freed.
pub(crate) fn prune() {
    lock().retain(live);
}

/// Whether a kept answer names the allocation `w` points at.
pub(crate) fn holds(w: &Weak<[Triangle]>) -> bool {
    lock().iter().any(|e| e.bodies.iter().any(|(_, v, ..)| Weak::ptr_eq(v, w)))
}
