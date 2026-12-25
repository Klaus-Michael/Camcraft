//! The pick door asked about ONE pick (#7693): would a selection of that
//! pick alone be refused by [`super::selection_refusal`] as "projects to a
//! line from above" or "is not horizontal"? Select all narrows a refused
//! whole set with this question, so it must give the answer of the build.
//! Thus each kind of pick that bounds a ring - a face, a smooth wall and a
//! closed edge chain - goes through the routing walk's own ring test
//! (`push_loop`, `push_patch_ring`) in the setup's frame. No rule about a
//! ring is written a second time here.
//!
//! Provenance: our own selection law; no vendor material consulted.

use std::sync::Arc;

use super::*;
use crate::geometry::feature::{Face, Features, SourceSides};
use crate::schema::Location;

/// How an operation's pick door judges a pick, or `None` from
/// [`pick_door`] when the door judges no area and takes any pick that the
/// model holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PickDoor {
    /// The pocket family: each closed ring bounds area seen from above.
    BoundsArea,
    /// 2D Face: a picked face is a near-horizontal floor, within
    /// `FACE_TILT_MAX_DEG`. This door asks nothing about other picks.
    NearHorizontal,
}

/// The rule that `params`' pick door judges by, `None` for the kinds that
/// judge none. Select all asks this once per press.
#[must_use]
pub fn pick_door(params: &OpParams) -> Option<PickDoor> {
    if matches!(params, OpParams::Face { .. }) {
        Some(PickDoor::NearHorizontal)
    } else if picks::pocket_family(params) {
        Some(PickDoor::BoundsArea)
    } else {
        None
    }
}

impl PickDoor {
    /// Would the door take `face`, on a body that stands at `loc` in the
    /// setup?
    #[must_use]
    pub fn takes_face(self, features: &Features, loc: &Location, face: &Face) -> bool {
        match self {
            PickDoor::NearHorizontal => !too_steep(face, loc),
            PickDoor::BoundsArea => {
                let closed = face.loops.iter().filter(|l| !matches!(l.kind, LoopKind::Open));
                let (mut loops, mut rims) = (Vec::new(), Vec::new());
                takes_rings(closed.map(|l| push_loop("", ring_points(features, &l.verts, loc, None), &mut loops, &mut rims)))
            }
        }
    }

    /// Would the door take the smooth wall or the edge chain `sel`? An open
    /// chain, a vertex and a sketch pick are not this door's to refuse:
    /// generation names them. A face has its own question,
    /// [`Self::takes_face`]. `sides` are the source sides of the body
    /// (`pick::chain_sides`): the build resolves a chain with them (#6930).
    #[must_use]
    pub fn takes(self, features: &Arc<Features>, sides: Option<&Arc<[SourceSides]>>, loc: &Location, sel: &FeatureSel) -> bool {
        if self == PickDoor::NearHorizontal {
            return true;
        }
        let (mut loops, mut rims) = (Vec::new(), Vec::new());
        match sel {
            FeatureSel::Patch(id) => {
                let Some(rings) = model::patch_rings(features, *id) else { return false };
                takes_rings(rings.iter().filter(|r| r.closed).map(|r| {
                    push_patch_ring("", (features, *id), ring_points(features, &r.verts, loc, None), &mut loops, &mut rims)
                }))
            }
            FeatureSel::Chain(id) => match model::resolve_chain_in(features, sides, *id) {
                None => false,
                Some(c) if !c.closed => true,
                Some(c) => {
                    let pts = chain_xy(features, &c, loc, None);
                    takes_rings(std::iter::once(push_loop("", pts, &mut loops, &mut rims)))
                }
            },
            FeatureSel::Face(_) | FeatureSel::Vertex(_) | FeatureSel::SketchChain(_) | FeatureSel::SketchLayer(_) => true,
        }
    }
}

/// The door's verdict on a ring walk: the first refusal ends the walk, as
/// it does in the build, and only the "line from above" refusal is the
/// door's. Each other one is generation's to make.
fn takes_rings(mut rings: impl Iterator<Item = Result<(), GenError>>) -> bool {
    match rings.find_map(Result::err) {
        Some(GenError::Invalid(msg) | GenError::Ghosted { msg, .. }) => !msg.contains(LINE_FROM_ABOVE),
        _ => true,
    }
}

/// A picked face that a facing pass refuses as not horizontal: its model
/// normal turned by the body's pose in the setup.
pub(super) fn too_steep(face: &Face, loc: &Location) -> bool {
    let n = transform_point(Point3::new(face.normal[0], face.normal[1], face.normal[2]), Point3::ZERO, loc.rot);
    n.z.abs() < selection::FACE_TILT_MAX_DEG.to_radians().cos()
}

/// The boundary ring `verts` of a body that stands at `loc`, in the plane
/// the selection walk projects to.
pub(super) fn ring_points(features: &Features, verts: &[u32], loc: &Location, frame: Option<&crate::cl::TiltedFrame>) -> Vec<Point2> {
    verts
        .iter()
        .filter_map(|&vi| features.verts.get(vi as usize))
        .map(|p| selection::plane_xy(transform_point(Point3::new(p[0], p[1], p[2]), loc.pos, loc.rot), frame))
        .collect()
}

/// [`ring_points`] for an edge chain.
pub(super) fn chain_xy(features: &Features, chain: &feature::Chain, loc: &Location, frame: Option<&crate::cl::TiltedFrame>) -> Vec<Point2> {
    chain_pts_xy(&feature::chain_points(features, chain), loc, frame)
}

/// [`ring_points`] for resolved chain points (e.g. exact B-rep points or mesh points).
pub(super) fn chain_pts_xy(pts: &[[f64; 3]], loc: &Location, frame: Option<&crate::cl::TiltedFrame>) -> Vec<Point2> {
    pts.iter()
        .map(|p| selection::plane_xy(transform_point(Point3::new(p[0], p[1], p[2]), loc.pos, loc.rot), frame))
        .collect()
}
