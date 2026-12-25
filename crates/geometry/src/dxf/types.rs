//! Provenance: DXF reader state for Autodesk's published DXF entity definitions.
pub(super) use crate::drawing::{
    Drawing as Document, Entity2D as Primitive, ImportLimits as Limits,
    LayeredEntity as LayeredPrimitive, TextAnnotation,
};

#[derive(Clone, Debug, PartialEq, thiserror::Error)]
#[error("DXF {0}")]
pub struct DxfError(pub String);

pub(super) fn error(context: &str, message: &str) -> DxfError {
    DxfError(format!("{context}: {message}"))
}

/// The [`ImportSummary::skipped`](crate::drawing::ImportSummary::skipped) key that counts polyline
/// segments between two equal vertices (#5610). The reader skips each one: a repeated vertex adds
/// no geometry.
pub const ZERO_LENGTH_SEGMENT: &str = "zero-length polyline segment";

pub(super) struct State {
    pub doc: Document,
    pub limits: Limits,
    /// Curve evaluations left for this drawing's SPLINE and ELLIPSE fits.
    pub curve_work: usize,
    /// The INSERT references read so far; expanded at EOF, when every BLOCK is known.
    pub inserts: Vec<super::insert::InsertRef>,
    /// Set while a block body is read: a SPLINE or ELLIPSE keeps its definition in `curves`,
    /// and is fitted only after its INSERT placement, in world units.
    pub defer_curves: bool,
    pub curves: Vec<super::insert_curve::LayeredCurve>,
}

impl State {
    pub fn entity(&mut self, kind: &str) -> Result<(), DxfError> {
        if self.doc.summary.entities >= self.limits.max_entities {
            return Err(error(kind, "entity count exceeds limit"));
        }
        self.doc.summary.entities += 1;
        Ok(())
    }

    pub fn vertex(&mut self, kind: &str) -> Result<(), DxfError> {
        if self.doc.summary.vertices >= self.limits.max_vertices {
            return Err(error(kind, "vertex count exceeds limit"));
        }
        self.doc.summary.vertices += 1;
        Ok(())
    }

    pub fn elevation(&mut self, kind: &str, z: f64) -> Result<(), DxfError> {
        if self.doc.elevation.is_some_and(|old| old != z) {
            return Err(error(kind, "varying Z heights are not planar"));
        }
        self.doc.elevation = Some(z);
        Ok(())
    }

    pub fn push(&mut self, layer: &str, primitive: Primitive) {
        self.doc.primitives.push(LayeredPrimitive {
            layer: layer.into(),
            primitive,
        });
    }
}
