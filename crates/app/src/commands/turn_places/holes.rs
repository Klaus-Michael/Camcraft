//! #8412: Establish identity before moving a hole, even on a symmetric plate.
//! Provenance: CamCraft's source recognition and operation review holds.

use flecs_ecs::prelude::World;

use super::bodies;
use super::{Location, OpParams, Operation, Point2, Point3, transform_point, vertical};
use crate::drilling::{CrossHole, Hole};
use crate::{model, operation, setup, setup_align};

/// Persist with the other operation review notes. A new turn with no
/// provable match is a refusal, not an operator-confirmable migration.
pub const REPICK: &str = "the places were given before the part was turned: pick them again";
pub const CHECK: &str = "an older version saved this file, and it did not turn the saved places with the part: check the places or pick them again";

pub(crate) fn held(notes: &[String]) -> bool {
    notes.iter().any(|s| s == REPICK)
}

pub(crate) fn generation_refusal(world: &World, name: &str) -> Option<String> {
    let e = model::find_by_name(world, name)?;
    held(&model::operation_meta_of(world, &e).needs_review).then(|| REPICK.to_owned())
}

fn list(params: &OpParams) -> &[Hole] {
    match params {
        OpParams::Drill { holes, .. } | OpParams::Bore { holes, .. } | OpParams::Thread { holes, .. } => holes,
        _ => &[],
    }
}

fn directed(params: &OpParams) -> &[CrossHole] {
    if let OpParams::Drill { cross, .. } = params { cross } else { &[] }
}

fn on_axis(a: &CrossHole, b: &CrossHole) -> bool {
    let (u, v) = (a.origin, b.origin);
    (u.x - v.x).hypot(u.y - v.y).hypot(u.z - v.z) <= 1e-6
        && (a.dir.x - b.dir.x).hypot(a.dir.y - b.dir.y).hypot(a.dir.z - b.dir.z) <= 1e-9
}

#[derive(Clone, Default)]
pub(super) struct Recognised(pub(super) Vec<Hole>, pub(super) Vec<CrossHole>);

impl Recognised {
    pub(super) fn of(world: &World, op: &Operation) -> Self {
        let setup = op.setup.as_deref();
        let cross = if directed(&op.params).is_empty() { Vec::new() } else {
            operation::cross_holes_of(world, setup, &op.src).unwrap_or_default()
        };
        if list(&op.params).is_empty() {
            return Self(Vec::new(), cross);
        }
        let found = if matches!(op.params, OpParams::Thread { external: true, .. }) {
            operation::bosses_of(world, setup, &op.src)
        } else {
            operation::holes_of(world, setup, &op.src)
        };
        // Failure to establish the identity of a place cannot grant a turn.
        let mut places = found.unwrap_or_default();
        if matches!(op.params, OpParams::Bore { .. }) && places.iter().any(|h| h.stepped)
            && let Ok(rings) = operation::counterbores_of(world, setup, &op.src)
        {
            // A picked mouth can retain the mesh centre of the wider ring
            // while its narrow hole was refined from a cylindrical face.
            for c in rings.into_iter().filter(|c| c.at_mouth) {
                if !places.iter().any(|h| (h.xy.x - c.xy.x).hypot(h.xy.y - c.xy.y) <= 1e-6) {
                    places.push(Hole { xy: c.xy, radius: c.radius, entry_z: c.entry_z, floor_z: c.floor_z, through: false, stepped: false });
                }
            }
        }
        Self(places, cross)
    }

    fn at(&self, h: &Hole) -> Option<&Hole> {
        // A Bore on the counterbore ring shares the bore's centre, not
        // its radius. Never substitute another ring or a different depth.
        let mut matches = self.0.iter().filter(|m| (m.xy.x - h.xy.x).hypot(m.xy.y - h.xy.y) <= 1e-6);
        let one = matches.next()?;
        matches.next().is_none().then_some(one)
    }

    fn matches(&self, params: &OpParams) -> bool {
        directed(params).iter().all(|h| self.1.iter().any(|m| on_axis(m, h))) && list(params).iter().all(|h| self.at(h).is_some())
    }

    pub(super) fn carry(&self, params: &mut OpParams, delta: Location) -> bool {
        let mut ok = true;
        if let OpParams::Drill { cross, .. } = params {
            for h in cross {
                let dir = crate::geometry::quat_rotate_point(delta.rot, h.dir);
                let origin = transform_point(h.origin, delta.pos, delta.rot);
                let next = CrossHole { origin, dir, ..*h };
                // A turret can still plunge along X or Y. A reverse-Z hole
                // cannot acquire a new approach just by changing the setup.
                if h.dir.z.abs() < 1e-10 && dir.z.abs() < 1e-10 && dir.x.abs().min(dir.y.abs()) < 1e-10
                    && next.is_usable() && self.1.iter().any(|m| on_axis(m, h))
                {
                    *h = next;
                } else {
                    ok = false;
                }
            }
        }
        let boss = matches!(params, OpParams::Thread { external: true, .. });
        let (OpParams::Drill { holes, .. } | OpParams::Bore { holes, .. } | OpParams::Thread { holes, .. }) = params else {
            return true;
        };
        let Some(flip) = vertical(delta) else { return holes.is_empty() && ok };
        for h in holes {
            let Some(source) = self.at(h) else {
                ok = false;
                continue;
            };
            // A through bore can be approached from either end. A blind
            // floor or a counterbore cannot become an entry by swapping Z.
            if flip && (boss || !source.through || !h.through || source.stepped || h.stepped) {
                ok = false;
                continue;
            }
            let point = |z| transform_point(Point3::new(source.xy.x, source.xy.y, z), delta.pos, delta.rot);
            let (top, bottom) = (point(h.entry_z), point(h.floor_z));
            let next = Hole {
                xy: Point2::new(top.x, top.y),
                entry_z: if flip { bottom.z } else { top.z },
                floor_z: if flip { top.z } else { bottom.z },
                ..*h
            };
            if next.is_usable() {
                *h = next;
            } else {
                ok = false;
            }
        }
        ok
    }
}

pub(super) fn stated(params: &OpParams) -> bool {
    !list(params).is_empty() || !directed(params).is_empty()
}

/// #8412: what a save states of an operation in a turned setup: its places
/// followed each turn, or the user checked them. An older version drops the
/// key at its next save, so a turn in that version is found again.
pub(crate) fn follows(world: &World, op: &Operation, notes: &[String]) -> bool {
    (in_turned_setup(world, op) || !on_moved_part(world, op).is_empty())
        && !notes.iter().any(|s| s == CHECK || s == REPICK)
}

fn in_turned_setup(world: &World, op: &Operation) -> bool {
    setup_align::alignment(world, op.setup.as_deref()).is_some() && super::stores_places(&op.params)
}

/// The bodies that can be the part of an operation with holes, when one of
/// them does not lie as it was imported (#8605): an older version moved it and
/// left the holes behind.
fn on_moved_part(world: &World, op: &Operation) -> Vec<String> {
    // The holes of a DXF profile are on the profile, which rides the stock.
    if !stated(&op.params) || !super::source_profiles(world, &op.src).is_empty() {
        return Vec::new();
    }
    let names = bodies::can_cut(world, op);
    let moved = |n: &String| {
        let e = model::find_by_name(world, n).filter(|e| model::is_model(world, e));
        e.and_then(|e| model::transform_of(world, &e)).is_some_and(|at| at != Location::default())
    };
    if names.iter().any(moved) { names } else { Vec::new() }
}

/// A hole of a different size or height at the same centre is not the hole that
/// the operation drilled.
fn same_hole(a: &Hole, b: &Hole) -> bool {
    [(a.radius, b.radius), (a.entry_z, b.entry_z), (a.floor_z, b.floor_z)].iter().all(|(a, b)| (a - b).abs() <= 1e-6)
}

/// Whether each hole of the operation is on a hole of that part. A file says
/// nothing of a move that an older version made, and this shows it.
fn on_its_holes(world: &World, op: &Operation) -> bool {
    let parts = on_moved_part(world, op);
    parts.is_empty() || parts.into_iter().any(|part| {
        let of_part = Operation { src: crate::operation::SrcRef::Entity(part), ..op.clone() };
        let found = Recognised::of(world, &of_part);
        found.matches(&op.params) && list(&op.params).iter().all(|h| found.at(h).is_some_and(|m| same_hole(m, h)))
    })
}

/// No previous alignment survives in an older file, and a list can name a
/// different hole of the same size after a turn. So each operation of a
/// turned setup that stores places, and does not state that they follow,
/// waits for one review. Runs after all the models and setups have loaded.
pub(crate) fn check_loaded(world: &World, followed: &std::collections::HashSet<String>) {
    let mut left_behind = std::collections::HashSet::new();
    for (name, e) in setup::operation_order(world) {
        let Some(op) = model::operation_of(world, &e) else { continue };
        let mut meta = model::operation_meta_of(world, &e);
        if followed.contains(&name) || !follows(world, &op, &meta.needs_review) {
            continue;
        }
        let off = !on_its_holes(world, &op);
        if off || in_turned_setup(world, &op) {
            meta.needs_review.insert(0, CHECK.to_owned());
            e.entity_view(world).set(meta);
        }
        if off {
            left_behind.insert(name);
        }
    }
    super::pattern::check_loaded(world, followed, &left_behind);
}

/// Only a replacement list, including clearing the list, can repair a
/// hard refusal. A feed edit or confirmation must never repair it.
#[derive(Default)]
pub(crate) struct Review(Option<Vec<String>>);

impl Review {
    pub(crate) fn edit(world: &World, name: &str, prev: &Operation, next: &Operation) -> Self {
        let (old, new) = (list(&prev.params), list(&next.params));
        if old == new && directed(&prev.params) == directed(&next.params) {
            return Self::default();
        }
        let Some(e) = model::find_by_name(world, name) else { return Self::default() };
        let notes = model::operation_meta_of(world, &e).needs_review;
        if !notes.iter().any(|s| s == REPICK || s == CHECK) {
            return Self::default();
        }
        // Reordering a list or editing a depth does not pick places again.
        // This matters if a turn brought other holes under the old XY.
        let found = Recognised::of(world, next);
        if !found.matches(&next.params) {
            return Self::default();
        }
        if held(&notes) && found.matches(&prev.params)
            && (new.iter().any(|n| old.iter().any(|o| o.xy == n.xy))
                || directed(&next.params).iter().any(|n| directed(&prev.params).iter().any(|o| on_axis(n, o))))
        {
            return Self::default();
        }
        Self(Some(notes))
    }

    pub(crate) fn write(&self, world: &World, e: &flecs_ecs::prelude::Entity, forward: bool) {
        if let Some(notes) = &self.0 {
            let mut meta = model::operation_meta_of(world, e);
            meta.needs_review.clone_from(notes);
            if forward {
                meta.needs_review.retain(|s| s != CHECK && s != REPICK);
            }
            e.entity_view(world).set(meta);
        }
    }
}
