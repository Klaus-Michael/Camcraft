//! The B-rep face table of an imported STEP model (#6594): for every facet
//! of the mesh, the B-rep face it came from, with that face's exact surface
//! (plane, cylinder, cone, spline or other) and the exact curve of each of
//! its edges (line or circle arc) with the edge's tolerance. Plain data,
//! held beside the mesh: nothing here reads a file, the kernel or the
//! world, so it builds for the browser too. The mesher and the triangles
//! are not changed by it; a table that does not tile its facets is never
//! kept (`app::brep_faces`).
//! Provenance: our own design (#6594). The face of each facet is the
//! machining mesh's `tri_face`; surfaces and curves are read from the STEP
//! reader's B-rep record by `camcraft_kernel::brep_view`, from the public
//! ISO 10303-42 definitions. No HSMWorks material consulted.

use std::ops::Range;

use crate::face_ranges::{self, FacetRange};

/// What a body of the table is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BodyKind {
    /// A closed solid whose every face has facets.
    Solid,
    /// A sheet (a surface model): open shells.
    Sheet,
    /// A solid whose mesh leaves some faces out (it meshes open).
    Partial,
}

/// One body of the file: its facets, faces and edges in the table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BodySpan {
    pub kind: BodyKind,
    /// The facets of the mesh that this body made.
    pub facets: Range<usize>,
    /// Its faces: ids into [`BrepFaces::faces`].
    pub faces: Range<usize>,
    /// Its edges: ids into [`BrepFaces::edges`].
    pub edges: Range<usize>,
}

/// The exact surface of a face (from `camcraft_kernel::brep_view::FaceKind`).
#[derive(Debug, Clone, PartialEq)]
pub enum FaceSurface {
    /// A point on the plane and its normal (any length, not zero).
    Plane { origin: [f64; 3], normal: [f64; 3] },
    /// A point on the axis, the axis direction, the radius.
    Cylinder { origin: [f64; 3], axis: [f64; 3], radius: f64 },
    /// `radius(v) = radius_at_origin + v tan(half_angle)`, `v` from `origin`
    /// along `axis`.
    Cone { origin: [f64; 3], axis: [f64; 3], radius_at_origin: f64, half_angle: f64 },
    /// A B-spline face.
    Spline,
    /// Any other surface (sphere, torus, a revolution).
    Other,
}

/// One face of the table. Ids are table-wide: each body's local face and
/// edge numbers are moved by that body's offset.
#[derive(Debug, Clone, PartialEq)]
pub struct BrepFace {
    pub surface: FaceSurface,
    /// The shell that lists the face uses its natural normal.
    pub forward: bool,
    /// The edges of its loops, sorted, without repeats.
    pub edges: Vec<u32>,
    /// The body (an index into [`BrepFaces::bodies`]).
    pub body: u32,
}

/// The exact curve of an edge, bounded by its vertices (from
/// `camcraft_kernel::brep_view::EdgeKind`).
#[derive(Debug, Clone, PartialEq)]
pub enum EdgeCurve {
    /// The straight segment between the edge's ends.
    Line { a: [f64; 3], b: [f64; 3] },
    /// `center + radius (cos t x + sin t y)`, `y = axis x x`, for t from
    /// `start` to `start + sweep` radians; a closed edge has `sweep = 2 pi`.
    Circle { center: [f64; 3], axis: [f64; 3], x: [f64; 3], radius: f64, start: f64, sweep: f64 },
    /// Any other curve.
    Other,
    /// A line or circle that could not be read with confidence: never used
    /// as exact.
    Unread,
}

/// One edge of the table.
#[derive(Debug, Clone, PartialEq)]
pub struct BrepEdge {
    pub curve: EdgeCurve,
    /// The faces that use the edge, sorted, without repeats.
    pub faces: Vec<u32>,
    /// One face uses the edge twice (a seam): never a crease.
    pub seam: bool,
    /// The edge's tolerance as the file states it (mm). Not a measured gap.
    pub tolerance: f64,
    /// The gap (mm) of `curve` to the surfaces of the edge's faces that the
    /// import proved, at most (`camcraft_kernel::step_edge_gap::measured_edge_gaps`).
    /// `None`: not measured; no ride is proved on the edge.
    pub gap_mm: Option<f64>,
    /// The points of the edge's two vertices.
    pub ends: [[f64; 3]; 2],
}

/// The B-rep faces and edges behind a STEP mesh, and the facets each face
/// became. `ranges[i].face` is a table-wide face id; the ranges run in facet
/// order and one face can have several of them.
#[derive(Debug, Clone, PartialEq)]
pub struct BrepFaces {
    pub ranges: Vec<FacetRange>,
    pub faces: Vec<BrepFace>,
    pub edges: Vec<BrepEdge>,
    pub bodies: Vec<BodySpan>,
    /// The chord tolerance the mesh was made at (mm).
    pub chord_mm: f64,
}

impl BrepFaces {
    /// True when the ranges cover `0..facet_count` once, in order, and every
    /// id the table holds is inside it: the faces of the ranges, the edges of
    /// each face, the faces of each edge, and the body of each face. A table
    /// is only kept beside a mesh it tiles.
    #[must_use]
    pub fn tiles(&self, facet_count: usize) -> bool {
        let (nf, ne, nb) = (self.faces.len(), self.edges.len(), self.bodies.len());
        let below = |id: &u32, n: usize| usize::try_from(*id).is_ok_and(|i| i < n);
        face_ranges::tiles(&self.ranges, facet_count, nf)
            && self.faces.iter().all(|f| f.edges.iter().all(|e| below(e, ne)) && below(&f.body, nb))
            && self.edges.iter().all(|e| e.faces.iter().all(|f| below(f, nf)))
    }

    /// A digest of everything an exact ride reads from the table: the facet
    /// ranges, each edge's curve, faces, gap and vertices, and the chord. Not
    /// a stored value: it only says "another table" to an operation's stamp.
    #[must_use]
    pub fn digest(&self) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut h = std::hash::DefaultHasher::new();
        let mut num = |v: f64| h.write_u64(v.to_bits());
        num(self.chord_mm);
        for e in &self.edges {
            let kind = match &e.curve {
                EdgeCurve::Line { a, b } => {
                    a.iter().chain(b).for_each(|v| num(*v));
                    1.0
                }
                EdgeCurve::Circle { center, axis, x, radius, start, sweep } => {
                    center.iter().chain(axis).chain(x).chain([radius, start, sweep]).for_each(|v| num(*v));
                    2.0
                }
                EdgeCurve::Other => 3.0,
                EdgeCurve::Unread => 4.0,
            };
            num(kind);
            num(if e.seam { 1.0 } else { 0.0 });
            num(e.tolerance);
            num(e.gap_mm.unwrap_or(-1.0));
            e.ends.iter().flatten().for_each(|v| num(*v));
        }
        for e in &self.edges {
            e.faces.hash(&mut h);
        }
        for r in &self.ranges {
            (r.start, r.end, r.face).hash(&mut h);
        }
        h.finish()
    }

    /// The face of facet `facet`. Trust it only for a table that
    /// [`tiles`](Self::tiles) the facets it is held beside.
    #[must_use]
    pub fn face_of(&self, facet: usize) -> Option<u32> {
        face_ranges::face_of(&self.ranges, facet)
    }

    /// The face with table-wide id `id`.
    #[must_use]
    pub fn face(&self, id: u32) -> Option<&BrepFace> {
        self.faces.get(usize::try_from(id).ok()?)
    }

    /// The edge with table-wide id `id`.
    #[must_use]
    pub fn edge(&self, id: u32) -> Option<&BrepEdge> {
        self.edges.get(usize::try_from(id).ok()?)
    }

    /// The edges that faces `a` and `b` share. For `a == b` the seams of
    /// that face. Empty when either id is unknown.
    #[must_use]
    pub fn faces_between(&self, a: u32, b: u32) -> Vec<u32> {
        let Some(face) = self.face(a) else {
            return Vec::new();
        };
        face.edges
            .iter()
            .copied()
            .filter(|&id| {
                self.edge(id)
                    .is_some_and(|e| e.faces.binary_search(&b).is_ok() && (a != b || e.seam))
            })
            .collect()
    }
}
