//! The depth ladder's indexed section readings, shared by one generate's ladders, and its plane
//! work budget (#6534).
//! Provenance: horizontal-plane sections from published marching-slices material and
//! overhead clearance from textbook spatial indexing; no vendor source.

use std::collections::{HashMap, hash_map::Entry};
use std::ops::Range;

use crate::geo2d::Point2;
use crate::geometry::Triangle;
use crate::geometry::slice::material_above_of;

use super::{section_index::IndexedSection, shadow::ShadowIndex, spans::SpanIndex};

/// Work one contour generate may spend reading planes, in facet units. A tip
/// or clearance read costs one unit per facet that reaches the plane, or per
/// facet of the part where the whole part must be read. A hull-clear flank read
/// costs one eighth as much, with a minimum charge of one for either.
pub(super) const MAX_PLANE_WORK: usize = 8_000_000;
pub(super) const READ_ONLY_DIVISOR: usize = 8;

/// The charge for one plane read from `count` facets: a tip read (`full`) or a flank read.
fn plane_cost(count: usize, full: bool) -> usize {
    (if full { count } else { count / READ_ONLY_DIVISOR }).max(1)
}

#[cfg(test)]
thread_local! {
    /// The work the last owning [`Scope`] of this thread had spent when it dropped.
    pub(super) static LAST_SCOPE_WORK: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    /// Fault injection: a shadow reading at this plane fails (the section still reads).
    pub(super) static SHADOW_FAULT: std::cell::Cell<Option<f64>> = const { std::cell::Cell::new(None) };
}

/// Test hook: spend the whole shared budget of the scope this thread holds.
#[cfg(test)]
pub(super) fn exhaust_scope_for_test() {
    SHARED_WORK.with(|c| c.set(Some(MAX_PLANE_WORK)));
}

/// Flank planes sampled for a ring whose entire polyline clears the part's XY hull.
pub(super) const PROVEN_FLANK_READS: usize = 16;

thread_local! {
    /// Work spent so far by the generate that holds a [`Scope`] on this thread (`None`: no scope).
    static SHARED_WORK: std::cell::Cell<Option<usize>> = const { std::cell::Cell::new(None) };
    /// The planes the generate that holds a [`Scope`] has read, kept between its ladders.
    static SHARED_PLANES: std::cell::RefCell<Option<Store>> = const { std::cell::RefCell::new(None) };
}

/// One part's readings, handed from one ladder of a generate to the next: a whole-model
/// contour builds a ladder per depth band and per reach-up, all over the same part, and the
/// budget is charged once per plane, not once per ladder that asks for it.
struct Store {
    part: u64,
    /// The part itself, so that a hash collision can never hand these planes to another part (#7840).
    facets: Vec<Triangle>,
    bodies: Vec<Range<usize>>,
    shadow: ShadowIndex,
    spans: SpanIndex,
    cache: HashMap<u64, Result<Plane, String>>,
}

impl Store {
    /// True only for the very same mesh and body split: the hash is a fast first test, the data decides.
    fn is_part(&self, hash: u64, facets: &[Triangle], bodies: &[Range<usize>]) -> bool {
        let bits = |t: &Triangle| [t.a, t.b, t.c].map(|p| [p.x.to_bits(), p.y.to_bits(), p.z.to_bits()]);
        self.part == hash
            && self.bodies == bodies
            && self.facets.len() == facets.len()
            && self.facets.iter().zip(facets).all(|(x, y)| bits(x) == bits(y))
    }
}

#[cfg(test)]
thread_local! {
    /// Test hook: every fingerprint on this thread reads as this value (forces a hash collision).
    pub(super) static FORCED_FINGERPRINT: std::cell::Cell<Option<u64>> = const { std::cell::Cell::new(None) };
}

/// Exactly which mesh (and body split) a reading belongs to: a ladder over another part, or
/// over a part rebuilt at the same address, never takes these planes.
fn fingerprint(facets: &[Triangle], bodies: &[Range<usize>]) -> u64 {
    #[cfg(test)]
    if let Some(forced) = FORCED_FINGERPRINT.with(std::cell::Cell::get) {
        return forced;
    }
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    facets.len().hash(&mut h);
    for t in facets {
        for p in [t.a, t.b, t.c] {
            (p.x.to_bits(), p.y.to_bits(), p.z.to_bits()).hash(&mut h);
        }
    }
    for b in bodies {
        (b.start, b.end).hash(&mut h);
    }
    h.finish()
}

/// One generate's shared plane budget (#6534) and plane readings: the outermost scope of a
/// thread owns them, a nested one joins them. Dropped, the owner clears both, so the next
/// generate starts from zero and reads its own part afresh.
pub(in crate::machining2d) struct Scope(bool);

impl Scope {
    pub(in crate::machining2d) fn enter() -> Scope {
        Scope(SHARED_WORK.with(|c| {
            let fresh = c.get().is_none();
            if fresh {
                c.set(Some(0));
            }
            fresh
        }))
    }
}

impl Drop for Scope {
    fn drop(&mut self) {
        if self.0 {
            #[cfg(test)]
            LAST_SCOPE_WORK.with(|l| l.set(SHARED_WORK.with(|c| c.get()).unwrap_or(0)));
            SHARED_WORK.with(|c| c.set(None));
            SHARED_PLANES.with(|s| s.borrow_mut().take());
        }
    }
}

#[cfg(test)]
thread_local! {
    /// Fresh plane readings of this thread, for the work-bound pins.
    pub(super) static FRESH_READS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

struct Plane {
    section: IndexedSection,
    full: bool,
    /// #8524: the facet count charged for this plane (used on flank->full upgrade).
    cost_count: usize,
}

/// The section (or refusal) is cached by plane. The shared shadow index
/// validates each read and tests clearance when the hull proof is unavailable.
/// Inside a [`Scope`] the cache, shadow and span index come from, and go back
/// to, the generate's store, so no plane of the part is read (or charged) twice.
pub(super) struct Sections<'a> {
    facets: &'a [Triangle],
    bodies: &'a [Range<usize>],
    shadow: ShadowIndex,
    spans: SpanIndex,
    cache: HashMap<u64, Result<Plane, String>>,
    work: usize,
    budget: usize,
    /// The part's fingerprint when a scope holds this generate's readings.
    part: Option<u64>,
}

impl Drop for Sections<'_> {
    fn drop(&mut self) {
        let Some(part) = self.part else { return };
        if SHARED_WORK.with(|c| c.get()).is_none() {
            return; // the scope ended first: its readings end with it
        }
        let cache = std::mem::take(&mut self.cache);
        let shadow = std::mem::replace(&mut self.shadow, ShadowIndex::new(&[]));
        let spans = std::mem::replace(&mut self.spans, SpanIndex::new(&[], &[]));
        SHARED_PLANES.with(|s| match &mut *s.borrow_mut() {
            Some(store) if store.is_part(part, self.facets, self.bodies) => {
                for (z, read) in cache {
                    store.cache.entry(z).or_insert(read);
                }
            }
            slot => {
                *slot = Some(Store {
                    part,
                    facets: self.facets.to_vec(),
                    bodies: self.bodies.to_vec(),
                    shadow,
                    spans,
                    cache,
                });
            }
        });
    }
}

impl<'a> Sections<'a> {
    pub(super) fn new(facets: &'a [Triangle], bodies: &'a [Range<usize>]) -> Self {
        Self::with_budget(facets, bodies, MAX_PLANE_WORK)
    }

    pub(super) fn with_budget(facets: &'a [Triangle], bodies: &'a [Range<usize>], budget: usize) -> Self {
        if SHARED_WORK.with(|c| c.get()).is_some() {
            let part = fingerprint(facets, bodies);
            let kept = SHARED_PLANES.with(|s| {
                let mut slot = s.borrow_mut();
                if slot.as_ref().is_some_and(|store| store.is_part(part, facets, bodies)) { slot.take() } else { None }
            });
            let (shadow, spans, cache) = kept.map_or_else(
                || (ShadowIndex::new(facets), SpanIndex::new(facets, bodies), HashMap::new()),
                |k| (k.shadow, k.spans, k.cache),
            );
            return Sections { facets, bodies, shadow, spans, cache, work: 0, budget, part: Some(part) };
        }
        Sections {
            facets,
            bodies,
            shadow: ShadowIndex::new(facets),
            spans: SpanIndex::new(facets, bodies),
            cache: HashMap::new(),
            work: 0,
            budget,
            part: None,
        }
    }

    pub(super) fn read(&mut self, z: f64, full: bool) -> Result<&IndexedSection, &str> {
        let mut spend = |cost: usize, count: usize| {
            let spent = SHARED_WORK.with(|c| {
                let spent = c.get().unwrap_or(self.work).saturating_add(cost);
                if c.get().is_some() {
                    c.set(Some(spent));
                } else {
                    self.work = spent;
                }
                spent
            });
            if spent > self.budget {
                return Err(format!(
                    "the depth walk read more planes of this {count}-facet part than its work budget allows - \
                     pick the outline edges, or simplify the model"
                ));
            }
            Ok(())
        };

        let total = self.facets.len();
        let read = match self.cache.entry(z.to_bits()) {
            Entry::Vacant(entry) => entry.insert((|| {
                #[cfg(test)]
                FRESH_READS.with(|c| c.set(c.get() + 1));
                let (mut count, mut charged, mut section) = (total, 0, None);
                if let Some((f, b)) = self.spans.reaching(self.facets, z) {
                    count = f.len();
                    charged = plane_cost(count, full);
                    spend(charged, total)?;
                    section = material_above_of(&f, &b, z).ok();
                }
                // Give section errors precedence, even when a shadow also blocks the ring.
                let section = match section {
                    Some(section) => section,
                    // The facets at the plane can give a section, never refuse one: the slicer reads
                    // touching solids as their union only from complete solids (#1407, #8062). The
                    // whole part decides, and its plane is charged as such.
                    None => {
                        spend(plane_cost(total, full).saturating_sub(charged), total)?;
                        count = total;
                        material_above_of(self.facets, self.bodies, z).map_err(|e| e.to_string())?
                    }
                };
                #[cfg(test)]
                if SHADOW_FAULT.with(std::cell::Cell::get) == Some(z) {
                    return Err("injected shadow failure".into());
                }
                self.shadow.validate_plane(z)?;
                Ok(Plane { section: IndexedSection::new(section), full, cost_count: count })
            })()),
            Entry::Occupied(entry) => {
                let cached = entry.into_mut();
                if let Ok(plane) = cached
                    && full && !plane.full
                {
                    let (tip, flank) = (plane_cost(plane.cost_count, true), plane_cost(plane.cost_count, false));
                    // Upgrade the allowance for this cached read without slicing twice.
                    match spend(tip.saturating_sub(flank), total) {
                        Ok(()) => plane.full = true,
                        Err(why) => *cached = Err(why),
                    }
                }
                cached
            }
        };
        read.as_ref().map(|p| &p.section).map_err(String::as_str)
    }

    /// The ring must clear both the section and any overhanging material.
    pub(super) fn clear(&mut self, pts: &[Point2], z: f64, need: f64) -> Result<bool, String> {
        let section = self.read(z, true).map_err(str::to_string)?;
        if !need.is_finite() || pts.iter().any(|p| !(p.x.is_finite() && p.y.is_finite())) {
            return Err("shadow clearance has non-finite ring samples or clearance".into());
        }
        let section_clear = section.clear(pts, need);
        Ok(section_clear && self.shadow.clear(pts, z, need))
    }
}

/// The flank planes of one level: vertex heights strictly above the tip plane and under
/// `above`. A ring not proven clear reads the lowest `max` of them; a proven ring reads an
/// even sample of [`PROVEN_FLANK_READS`] across the whole window (ends included).
pub(super) fn flank_planes(heights: &[f64], lo: f64, above: f64, proven: bool, max: usize) -> Vec<f64> {
    let window = heights.iter().copied().filter(|&v| v > lo && v < above);
    if !proven {
        return window.take(max).collect();
    }
    let all: Vec<f64> = window.collect();
    let (n, k) = (all.len(), PROVEN_FLANK_READS);
    if n <= k {
        return all;
    }
    (0..k).map(|i| all[i * (n - 1) / (k - 1)]).collect()
}
