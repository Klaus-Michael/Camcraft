//! The machine of the 3D playback (#2587): the model that `check` judges
//! on, posed with the tool tip at the playhead and drawn as its edges in
//! the stock's frame. It shows the machine; it judges nothing (the
//! `machine model` check does).
//! Provenance: our own mapping over `check::model` (the work position
//! plus the origin is the machine position, NISTIR 6556 G54..G59); the
//! feature edges are the textbook crease test of a triangle mesh.

use std::collections::HashMap;

use camcraft_sim::geometry::{Point3, Triangle};
use camcraft_sim::machine_model::{Body, BodyKind, BodySource, MachineModel};

use crate::check::inputs::MachineFile;
use crate::check::model::{Posable, posable};

/// The most edges that the window draws in a frame.
pub const MAX_EDGES: usize = 20_000;

/// Two faces that meet at an angle under this (radians) make no edge.
const CREASE: f64 = 1e-3;

/// A corner as an exact key: two triangles share an edge when they share
/// its two corners bit for bit, as a mesh does.
type Key = [u64; 3];

/// One edge of a mesh: a triangle and two of its corners (0, 1 or 2).
pub type MeshEdge = (usize, u8, u8);

fn key(p: Point3) -> Key {
    // +0.0 and -0.0 are one corner.
    [p.x + 0.0, p.y + 0.0, p.z + 0.0].map(f64::to_bits)
}

fn corner(t: &Triangle, i: u8) -> Point3 {
    match i {
        0 => t.a,
        1 => t.b,
        _ => t.c,
    }
}

fn normal(t: &Triangle) -> Option<[f64; 3]> {
    let (u, v) = (t.b - t.a, t.c - t.a);
    let n = [u.y * v.z - u.z * v.y, u.z * v.x - u.x * v.z, u.x * v.y - u.y * v.x];
    let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
    (len > 0.0 && len.is_finite()).then(|| n.map(|c| c / len))
}

/// The edges of a mesh that show its shape: each edge of one face only,
/// and each edge between two faces that meet at an angle. The diagonal of
/// a flat quad is not one. Each is (triangle, corner, corner), so that it
/// can be read on the same triangles posed.
#[must_use]
pub fn feature_edges(triangles: &[Triangle]) -> Vec<MeshEdge> {
    let mut seen: HashMap<(Key, Key), Vec<MeshEdge>> = HashMap::new();
    for (n, t) in triangles.iter().enumerate() {
        for (i, j) in [(0, 1), (1, 2), (2, 0)] {
            let (a, b) = (key(corner(t, i)), key(corner(t, j)));
            if a != b {
                seen.entry(if a < b { (a, b) } else { (b, a) }).or_default().push((n, i, j));
            }
        }
    }
    let mut out: Vec<MeshEdge> = seen
        .into_values()
        .filter_map(|faces| {
            let first = *faces.first()?;
            let crease = match faces.as_slice() {
                [x, y] => match (normal(&triangles[x.0]), normal(&triangles[y.0])) {
                    (Some(p), Some(q)) => (p[0] * q[0] + p[1] * q[1] + p[2] * q[2]).clamp(-1.0, 1.0).acos() > CREASE,
                    _ => true,
                },
                _ => true,
            };
            crease.then_some(first)
        })
        .collect();
    out.sort_unstable();
    out
}

/// One edge of the posed machine, in the stock's frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Edge {
    pub from: Point3,
    pub to: Point3,
    /// Whether the edge is on the spindle side (it moves with the tool).
    pub head: bool,
    /// The index of its body in the model.
    pub body: usize,
}

/// The machine of `--machine`, placed so that the stock stays still: what
/// the window poses at the playhead.
#[derive(Clone, Debug)]
pub struct Rig {
    name: String,
    model: Posable<'static>,
    /// The machine position of the stock frame's origin.
    origin: [f64; 3],
    /// The feature edges of each body that is drawn: the steel, not the
    /// room of the tool.
    edges: Vec<(usize, Vec<MeshEdge>)>,
    /// The part that carries the work: the table link of a URDF model, else
    /// the work-side part with the most parents, drawn or not. Its movement
    /// is what the picture undoes, so that the stock stands still.
    carrier: Option<usize>,
    /// The joints at the pose with the tool tip at the stock's origin.
    at_rest: Vec<(String, f64)>,
    /// The spindle nose (machine frame) with the tip at the stock's origin.
    nose: Point3,
}

/// The number of parents of `part`, at most `n`.
fn depth(model: &MachineModel, part: usize, n: usize) -> usize {
    let (mut at, mut d) = (part, 0);
    while let Some(p) = model.part_parent(at).filter(|_| d < n) {
        (at, d) = (p, d + 1);
    }
    d
}

/// The centre of the lowest corners of `bodies`: the nose of a spindle
/// that points down -Z, as on the 3-axis mills that `check` judges.
fn lowest(bodies: &[&Body]) -> Option<Point3> {
    let corners: Vec<Point3> = bodies.iter().flat_map(|b| b.triangles.iter().flat_map(|t| [t.a, t.b, t.c])).collect();
    let z = corners.iter().map(|p| p.z).fold(f64::INFINITY, f64::min);
    let low: Vec<&Point3> = corners.iter().filter(|p| p.z - z <= 1e-6).collect();
    let n = low.len() as f64;
    (n > 0.0 && z.is_finite()).then(|| low.iter().fold(Point3::ZERO, |s, p| Point3::new(s.x + p.x / n, s.y + p.y / n, z)))
}

impl Rig {
    /// The rig of machine `m` with the stock frame at machine position
    /// `origin`, or why there is none.
    ///
    /// # Errors
    /// No machine file, no machine position of the stock's work offset,
    /// no model to pose (the words of the check), no spindle body, a pose
    /// refused at the stock's origin, or more edges than [`MAX_EDGES`].
    pub fn new(m: Option<&MachineFile>, origin: Option<[f64; 3]>) -> Result<Self, String> {
        let m = m.ok_or("no machine file is given (--machine)")?;
        let origin = origin.ok_or("the machine position of the stock's work offset is not given (--wcs)")?;
        let model = posable(m)?.into_owned();
        let drawn = |b: &Body| b.kind != BodyKind::ToolEnvelope;
        let edges: Vec<(usize, Vec<MeshEdge>)> =
            model.model.bodies.iter().enumerate().filter(|(_, b)| drawn(b)).map(|(i, b)| (i, feature_edges(&b.triangles))).collect();
        let count: usize = edges.iter().map(|(_, e)| e.len()).sum();
        if count > MAX_EDGES {
            return Err(format!("{}: the model has {count} edges, more than the {MAX_EDGES} that are drawn", m.name));
        }
        if count == 0 {
            return Err(format!("{}: the model has no body to draw (see the notes of the check)", m.name));
        }
        if model.inverted() {
            return Err(format!("{}: a program axis moves its part against the program (direction -1); the picture would draw the spindle away from the tool", m.name));
        }
        let posed = model.pose(origin)?;
        let head = |b: &Body| model.head.get(b.part).copied().unwrap_or(false);
        // The spindle body of a generated model; the tool link of a URDF one.
        let tool = model.model.tool_part();
        let spindle: Vec<&Body> = posed.iter().filter(|b| b.kind == BodyKind::Spindle || (tool == Some(b.part) && head(b) && drawn(b))).collect();
        let nose = lowest(&spindle).ok_or_else(|| format!("{}: the model has no spindle body: the machine is not placed at the tool", m.name))?;
        // The table link of a URDF model, else the work-side part with the most
        // parents, among all the parts: one with no body still moves what it
        // carries, and to hold still another part would slide the table.
        let parts = model.model.part_ids().count();
        let rank = |part: usize| (model.model.table_part() == Some(part), depth(&model.model, part, parts));
        let carrier = (0..parts).filter(|part| !model.head.get(*part).copied().unwrap_or(true)).max_by_key(|part| (rank(*part), std::cmp::Reverse(*part)));
        let at_rest: Vec<(String, f64)> = model.values(origin).into_iter().map(|(k, v)| (k.to_owned(), v)).collect();
        Ok(Self { name: m.name.clone(), model, origin, edges, carrier, nose, at_rest })
    }

    /// The name of the machine file.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Where the bodies come from: a URDF file or the generated model.
    #[must_use]
    pub fn source(&self) -> BodySource {
        self.model.source
    }

    /// The edges of the machine with the tool tip at `tip`, in the stock's
    /// frame: posed at the machine position `tip + origin`, then moved so
    /// that the body that carries the work stands still and the spindle
    /// nose is at the tip when the tip is at the stock's origin.
    ///
    /// # Errors
    /// The refusal of the pose, such as a position that is not finite.
    pub fn edges_at(&self, tip: Point3) -> Result<Vec<Edge>, String> {
        let o = self.origin;
        let bodies = self.model.pose([tip.x + o[0], tip.y + o[1], tip.z + o[2]])?;
        // How far the part that carries the work has moved since the pose with
        // the tool tip at the stock's origin.
        let moved = match self.carrier {
            Some(part) => {
                let now = self.model.model.part_origin(part, &self.model.values([tip.x + o[0], tip.y + o[1], tip.z + o[2]])).map_err(|e| e.to_owned())?;
                let rest: Vec<(&str, f64)> = self.at_rest.iter().map(|(k, v)| (k.as_str(), *v)).collect();
                let rest = self.model.model.part_origin(part, &rest).map_err(|e| e.to_owned())?;
                Point3::new(now[0] - rest[0], now[1] - rest[1], now[2] - rest[2])
            }
            None => Point3::ZERO,
        };
        let (n, d) = (self.nose, moved);
        let back = |p: Point3| Point3::new(p.x - d.x - n.x, p.y - d.y - n.y, p.z - d.z - n.z);
        let mut out = Vec::new();
        for (i, edges) in &self.edges {
            let Some(body) = bodies.get(*i) else { continue };
            let head = self.model.head.get(body.part).copied().unwrap_or(false);
            for (t, a, b) in edges {
                let Some(t) = body.triangles.get(*t) else { continue };
                out.push(Edge { from: back(corner(t, *a)), to: back(corner(t, *b)), head, body: *i });
            }
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn quad(a: Point3, b: Point3, c: Point3, d: Point3) -> [Triangle; 2] {
        [Triangle::new(a, b, c), Triangle::new(a, c, d)]
    }

    #[test]
    fn a_box_has_twelve_edges_and_no_diagonal() {
        let c = |i: u8| Point3::new(f64::from(i & 1), f64::from((i >> 1) & 1), f64::from((i >> 2) & 1));
        let faces = [[0, 2, 3, 1], [4, 5, 7, 6], [0, 1, 5, 4], [2, 6, 7, 3], [0, 4, 6, 2], [1, 3, 7, 5]];
        let box_: Vec<Triangle> = faces.iter().flat_map(|q| quad(c(q[0]), c(q[1]), c(q[2]), c(q[3]))).collect();
        let edges = feature_edges(&box_);
        assert_eq!(edges.len(), 12);
        for (t, a, b) in edges {
            let d = corner(&box_[t], a) - corner(&box_[t], b);
            // An edge of a unit box runs along one axis, one long.
            assert_eq!(d.x.abs() + d.y.abs() + d.z.abs(), 1.0, "a diagonal: {d:?}");
        }
    }

    #[test]
    fn a_lone_face_keeps_its_rim_and_a_fold_keeps_its_crease() {
        let (a, b, c, d) = (Point3::new(0.0, 0.0, 0.0), Point3::new(1.0, 0.0, 0.0), Point3::new(1.0, 1.0, 0.0), Point3::new(0.0, 1.0, 0.0));
        assert_eq!(feature_edges(&quad(a, b, c, d)).len(), 4, "the rim, not the diagonal");
        let up = Point3::new(1.0, 1.0, 1.0);
        assert_eq!(feature_edges(&[Triangle::new(a, b, c), Triangle::new(a, up, b)]).len(), 5, "the fold a-b is kept");
    }
}
