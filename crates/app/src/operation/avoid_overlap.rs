//! [`super::avoid_overlap_issue`] asked about many single picks (#7693):
//! the protected faces are resolved one time, and each pick is tested
//! against that set. Select all asks this question for each candidate, and
//! the plain call resolves each protected item again for each ask.
//!
//! Provenance: our own "Do not touch" law (#2055); no vendor material
//! consulted.

use std::collections::HashSet;
use std::sync::Arc;

use super::*;
use crate::geometry::feature::{FaceId, Features};

/// The faces that `sel` covers: a face itself, or each strip of a smooth
/// wall. Empty for a pick that is no face, and for a wall that the model no
/// longer holds.
pub(super) fn faces_of(features: Option<&Arc<Features>>, sel: &FeatureSel) -> HashSet<FaceId> {
    match (sel, features) {
        (FeatureSel::Face(id), _) => HashSet::from([*id]),
        (FeatureSel::Patch(id), Some(features)) => model::patches(features)
            .iter()
            .find(|p| p.id == *id)
            .map(|p| p.faces.iter().copied().collect())
            .unwrap_or_default(),
        _ => HashSet::new(),
    }
}

/// The features of the named body.
pub(super) fn features_named(world: &World, entity: &str) -> Option<Arc<Features>> {
    model::find_by_name(world, entity).and_then(|e| model::features_of(world, &e))
}

/// One operation's "Do not touch" list, resolved for a run of single picks.
pub struct ProtectedPicks {
    area: AreaControls,
    /// An Include boundary already overlaps the list: the build refuses
    /// each selection, whatever it holds.
    always: bool,
    /// The protected faces of each body.
    faces: HashMap<String, HashSet<FaceId>>,
}

impl ProtectedPicks {
    #[must_use]
    pub fn new(world: &World, area: &AreaControls) -> Self {
        let picks = &area.do_not_touch.picks;
        let mut bodies: HashMap<&str, Option<Arc<Features>>> = HashMap::new();
        let mut faces: HashMap<String, HashSet<FaceId>> = HashMap::new();
        for p in picks {
            let features = bodies.entry(p.entity.as_str()).or_insert_with(|| features_named(world, &p.entity));
            faces.entry(p.entity.clone()).or_default().extend(faces_of(features.as_ref(), &p.feature));
        }
        Self {
            always: avoid_overlap_issue(world, picks, None, area).is_some(),
            area: area.clone(),
            faces,
        }
    }

    /// Would [`super::avoid_overlap_issue`] refuse a selection of `g` alone?
    /// `features` are the features of the body that `g` names.
    #[must_use]
    pub fn refuses(&self, features: Option<&Arc<Features>>, g: &GeoSel) -> bool {
        self.always
            || self.area.do_not_touch.picks.contains(g)
            || self.faces.get(&g.entity).is_some_and(|f| !f.is_empty() && !f.is_disjoint(&faces_of(features, &g.feature)))
    }
}
