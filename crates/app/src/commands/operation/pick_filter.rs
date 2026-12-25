//! The per-pick accept test behind Select all (#7693): the verdict of a
//! [`SetOperationGeometry`] build of one pick, without the build.
//!
//! Provenance: our own domain model; each rule is a call of the function
//! that the build calls.

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::mem::{Discriminant, discriminant};
use std::sync::Arc;

use flecs_ecs::prelude::World;

use super::SetOperationGeometry;
use crate::geometry::feature::{self, FaceId, Features, SourceSides};
use crate::geometry::sketch_data::SketchData;
use crate::model;
use crate::operation::{FeatureSel, GeoSel, OpParams, PickDoor, ProtectedPicks};
use crate::schema::Location;

thread_local! {
    /// Accept tests [`PickFilter::accepts`] ran on this thread - the #7693
    /// pin (Select all runs at most one per candidate, never one command
    /// build per pick).
    static ACCEPTS: Cell<u64> = const { Cell::new(0) };
}

/// The per-pick accept test Select-all narrows with when an operation
/// refuses the whole set (#7693). It gives the verdict of a command build of
/// that one pick, from one resolve per named entity:
/// - the feature-kind door's question ([`crate::operation::feature_kind_refusal`]):
///   can this kind of operation use this type of feature;
/// - [`valid_pick`]'s question: does this entity still hold that feature;
/// - the pick door's question ([`crate::operation::PickDoor`]), for a face,
///   a smooth wall and an edge chain, through the ring test of the build and
///   in the setup's frame;
/// - the "Do not touch" question ([`crate::operation::ProtectedPicks`]).
///
/// A part of thousands of faces costs one pass: no `Operation` clone, no
/// name lookup and no gate walk per pick. The one command that the narrowed
/// list is queued as still judges the whole selection.
pub struct PickFilter {
    /// The operation's parameters, which the feature-kind door reads.
    params: OpParams,
    /// That door's answer per type of feature, asked on first use. Its rule
    /// is about the type, never about which face it is, and its refusal text
    /// costs a name lookup: one ask per pick would be one lookup per pick.
    kinds: RefCell<HashMap<Discriminant<FeatureSel>, bool>>,
    /// How the operation's pick door judges a pick, when it judges one.
    door: Option<PickDoor>,
    /// The setup whose frame the door's question is asked in.
    setup: Option<String>,
    /// The "Do not touch" list, resolved once; `None` when it is empty.
    protected: Option<ProtectedPicks>,
    /// One entry per named entity, resolved on first use.
    entities: RefCell<HashMap<String, Arc<Pickable>>>,
}

/// What one named entity offers a pick.
enum Pickable {
    /// Gone, a work offset, or carrying nothing to pick from: a command
    /// build refuses every pick of it, and so does the filter.
    Nothing,
    Sketch(Arc<SketchData>),
    Solid {
        features: Arc<Features>,
        /// The source sides the build resolves an edge chain with (#6930).
        sides: Option<Arc<[SourceSides]>>,
        /// The body's pose in the operation's setup.
        loc: Location,
        /// The faces the model holds and the operation's pick door takes.
        faces: Arc<HashSet<FaceId>>,
    },
}

impl SetOperationGeometry {
    /// The accept test for the next pick list of `name`, or `None` when no
    /// command built for that operation could succeed - the name does not
    /// resolve, is not an operation, or its parameters refuse feature
    /// picks at all. `None` means "narrow to nothing", exactly as a
    /// per-pick command build would answer.
    #[must_use]
    pub fn pick_filter(world: &World, name: &str) -> Option<PickFilter> {
        let entity = model::find_by_name(world, name)?;
        let prev = model::operation_of(world, &entity)?;
        if prev.params.face_floor_stock_refusal().is_some() {
            return None;
        }
        // A probe is seeded from ONE pick (`operation::probe_from_picks`),
        // so no narrowed list can answer its door: the press says so
        // instead of queueing a set the command refuses. A part that
        // offers exactly one candidate never reaches the filter - its
        // whole set is the one pick, and the caller's whole-set build
        // already took it.
        if matches!(&prev.params, OpParams::Probe { .. }) {
            return None;
        }
        let door = crate::operation::pick_door(&prev.params);
        let protected = (!prev.area.do_not_touch.is_empty()).then(|| ProtectedPicks::new(world, &prev.area));
        Some(PickFilter {
            params: prev.params,
            kinds: RefCell::new(HashMap::new()),
            door,
            setup: prev.setup,
            protected,
            entities: RefCell::new(HashMap::new()),
        })
    }

    /// How many accept tests ran on this thread (#7693 pin: Select all is
    /// one per candidate at most).
    #[must_use]
    pub fn accepts_calls() -> u64 {
        ACCEPTS.with(Cell::get)
    }
}

impl PickFilter {
    /// The verdict of a command build of `g` alone, read from the entity
    /// resolves this filter keeps.
    #[must_use]
    pub fn accepts(&self, world: &World, g: &GeoSel) -> bool {
        ACCEPTS.with(|n| n.set(n.get().saturating_add(1)));
        if g.entity.is_empty() || !self.kind_takes(world, g) {
            return false;
        }
        let pickable = self.entity(world, &g.entity);
        let (holds, features) = match &*pickable {
            Pickable::Nothing => (false, None),
            Pickable::Sketch(data) => {
                let holds = match &g.feature {
                    FeatureSel::SketchChain(id) => data.chains().find(*id).is_some(),
                    FeatureSel::SketchLayer(layer) => data.layers().iter().any(|l| l == layer),
                    _ => false,
                };
                (holds, None)
            }
            Pickable::Solid { features, sides, loc, faces } => {
                let holds = match &g.feature {
                    FeatureSel::Face(id) => faces.contains(id),
                    FeatureSel::Chain(id) => model::resolve_chain_in(features, sides.as_ref(), *id).is_some(),
                    FeatureSel::Patch(id) => model::patches(features).iter().any(|p| p.id == *id),
                    FeatureSel::Vertex(id) => feature::resolve_vertex(features, *id).is_some(),
                    FeatureSel::SketchChain(_) | FeatureSel::SketchLayer(_) => false,
                };
                let taken = holds && self.door.is_none_or(|door| door.takes(features, sides.as_ref(), loc, &g.feature));
                (taken, Some(features))
            }
        };
        holds && !self.protected.as_ref().is_some_and(|p| p.refuses(features, g))
    }

    /// Whether the operation's kind can use this type of feature: the
    /// build's own door (#7627), asked once per type.
    fn kind_takes(&self, world: &World, g: &GeoSel) -> bool {
        *self.kinds.borrow_mut().entry(discriminant(&g.feature)).or_insert_with(|| {
            crate::operation::feature_kind_refusal(world, &self.params, std::slice::from_ref(g)).is_none()
        })
    }

    /// The entity's entry, resolved once.
    fn entity(&self, world: &World, name: &str) -> Arc<Pickable> {
        if let Some(hit) = self.entities.borrow().get(name) {
            return Arc::clone(hit);
        }
        let pickable = Arc::new(pickable_of(world, name, self.door, self.setup.as_deref()));
        self.entities.borrow_mut().insert(name.to_owned(), Arc::clone(&pickable));
        pickable
    }
}

/// What `name` offers a pick, read once: the same doors [`valid_pick`]
/// walks, without the per-pick world lookups. `door` narrows the faces in
/// the same pass. It judges them where the body stands in `setup`, as the
/// build's routing walk does: in the model's own frame the filter and the
/// build disagreed on a turned part (#7693 review).
fn pickable_of(world: &World, name: &str, door: Option<PickDoor>, setup: Option<&str>) -> Pickable {
    let Some(entity) = model::find_by_name(world, name) else {
        return Pickable::Nothing;
    };
    if model::is_wcs(world, &entity) {
        return Pickable::Nothing;
    }
    if let Some(sketch) = crate::sketch::sketch_of(world, &entity) {
        return Pickable::Sketch(sketch.data);
    }
    let Some(features) = model::features_of(world, &entity) else {
        return Pickable::Nothing;
    };
    let loc = crate::setup_align::pose_in(world, &entity, setup).unwrap_or_default();
    let faces = match door {
        Some(door) => {
            Arc::new(features.faces.iter().filter(|f| door.takes_face(&features, &loc, f)).map(|f| f.id).collect())
        }
        None => model::face_ids(&features),
    };
    let sides = crate::pick::chain_sides(world, &entity, &features);
    Pickable::Solid { features, sides, loc, faces }
}
