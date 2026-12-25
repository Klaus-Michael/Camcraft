//! The Measure tool's readings (#5176): what one picked feature measures -
//! a flat face's height, area and normal, a cylinder wall's diameter, axis
//! and depth, an edge's length or a round edge's circle, a point - and what
//! two picks measure between them: dX, dY, dZ, the straight distance and,
//! for two parallel flat faces, the gap between their planes. Read only:
//! nothing here writes the world or the History.
//!
//! Readings are taken in the frame the viewport draws and picks in (the
//! active setup's table frame, `setup_align::view_pose`), then shown in the
//! setup's WCS (the default, the frame the program is written in) or in
//! that world frame. With no work offset placed, the WCS reading falls
//! back to world and says so. Each reading carries the mesh tolerance a
//! record states for its body - or says that none is stated.
//!
//! Provenance: our own design from the issue's list. The circle of a
//! cylinder wall is the algebraic least-squares circle fit (Kasa 1976,
//! textbook); the gap of two parallel planes is the distance between them
//! along their normal (elementary vector geometry). No vendor material.

#[path = "measure_text.rs"]
mod text;
pub use text::{frame_notes, frame_word, lines, pair_lines, tolerance_line};
#[path = "measure_fit.rs"]
mod fit;
use fit::fit_circle;

use flecs_ecs::prelude::{Entity, World};

use super::align::{cross, norm, scale, sub};
use super::feature_arc::{ARC_ABS_TOL, ARC_REL_TOL};
use crate::geometry::{Point3, feature, quat_conjugate, quat_rotate_point, transform_point};
use crate::model;
use crate::operation::{FeatureSel, GeoSel};
use crate::schema::Location;
use crate::{setup, setup_align};

/// What a WCS reading says when no work offset is placed.
pub const NO_WCS: &str = "no work offset is placed - WCS readings equal world";

/// Two flat faces are parallel when their unit normals agree this closely.
pub const PARALLEL_TOL: f64 = 1e-9;

/// The frame a reading is shown in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Frame {
    /// The active setup's work coordinate system (the default).
    #[default]
    Wcs,
    /// The frame the viewport draws in: the active setup's table.
    World,
}

/// How far the body's mesh may stand off the true surface.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Tolerance {
    /// A recorded bound, mm.
    Mm(f64),
    /// No record states one: the mesh is read as given.
    AsGiven,
    /// The body's fidelity is not known (a pre-v59 project).
    Unknown,
}

impl Tolerance {
    /// The weaker of two: unknown, then as given, then the larger number.
    #[must_use]
    pub fn weaker(self, other: Tolerance) -> Tolerance {
        match (self, other) {
            (Tolerance::Unknown, _) | (_, Tolerance::Unknown) => Tolerance::Unknown,
            (Tolerance::AsGiven, _) | (_, Tolerance::AsGiven) => Tolerance::AsGiven,
            (Tolerance::Mm(a), Tolerance::Mm(b)) => Tolerance::Mm(a.max(b)),
        }
    }
}

/// What one pick measures. Points and vectors are in the frame the
/// [`Measured`] was mapped to.
#[derive(Clone, Debug, PartialEq)]
pub enum Reading {
    /// A flat face: its area-weighted centroid, unit normal (outward when
    /// the body's winding tells it), area and vertices.
    Plane { centroid: [f64; 3], normal: [f64; 3], outward: bool, area: f64, pts: Vec<[f64; 3]> },
    /// A cylinder wall: the midpoint of its axis, the unit axis, diameter,
    /// length along the axis and area.
    Wall { centre: [f64; 3], axis: [f64; 3], diameter: f64, depth: f64, area: f64 },
    /// A curved face that is not one cylinder: its centroid, area, vertices.
    Surface { centroid: [f64; 3], area: f64, pts: Vec<[f64; 3]> },
    /// A round edge (a full circle or an arc).
    Circle { centre: [f64; 3], axis: [f64; 3], diameter: f64, closed: bool },
    /// Any other edge: its ends and its length along the edge.
    Edge { start: [f64; 3], end: [f64; 3], length: f64, closed: bool },
    /// A feature point.
    Point { at: [f64; 3] },
}

/// One pick's reading and the words that go with it.
#[derive(Clone, Debug, PartialEq)]
pub struct Measured {
    pub pick: GeoSel,
    /// The pick's name, as the other pick rows say it.
    pub label: String,
    pub reading: Reading,
    pub tolerance: Tolerance,
    pub frame: Frame,
}

impl Measured {
    /// The point a distance to this pick is measured from.
    #[must_use]
    pub fn anchor(&self) -> [f64; 3] {
        match &self.reading {
            Reading::Plane { centroid, .. } | Reading::Surface { centroid, .. } => *centroid,
            Reading::Wall { centre, .. } | Reading::Circle { centre, .. } => *centre,
            Reading::Edge { start, end, closed: false, .. } => {
                scale([start[0] + end[0], start[1] + end[1], start[2] + end[2]], 0.5)
            }
            Reading::Edge { start, .. } => *start,
            Reading::Point { at } => *at,
        }
    }

    /// The lowest and highest Z of a face's vertices; `None` for others.
    #[must_use]
    pub fn z_range(&self) -> Option<(f64, f64)> {
        let (Reading::Plane { pts, .. } | Reading::Surface { pts, .. }) = &self.reading else { return None };
        let lo = pts.iter().map(|p| p[2]).fold(f64::INFINITY, f64::min);
        let hi = pts.iter().map(|p| p[2]).fold(f64::NEG_INFINITY, f64::max);
        (lo.is_finite() && hi.is_finite()).then_some((lo, hi))
    }
}

/// What two picks measure between them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pair {
    /// Second anchor less first.
    pub delta: [f64; 3],
    pub distance: f64,
    /// The plane-to-plane gap of two parallel flat faces.
    pub gap: Option<f64>,
    pub tolerance: Tolerance,
}

/// The active setup's WCS placement, `None` when no work offset is placed.
#[must_use]
pub fn wcs_of(world: &World) -> Option<Location> {
    let active = setup::active(world);
    setup::wcs_entity(world, active.as_deref()).and_then(|e| model::transform_of(world, &e))
}

/// Does the active setup hold a part alignment (so a part's world reading
/// includes it, and `list_features`' document frame does not)?
#[must_use]
pub fn part_aligned(world: &World) -> bool {
    setup_align::alignment(world, setup::active(world).as_deref()).is_some()
}

fn gone(label: &str) -> String {
    format!("{label} is no longer in the model - pick it again")
}

fn finite(v: [f64; 3]) -> bool {
    v.iter().all(|c| c.is_finite())
}

fn at(loc: &Location, p: [f64; 3]) -> [f64; 3] {
    let w = transform_point(Point3::new(p[0], p[1], p[2]), loc.pos, loc.rot);
    [w.x, w.y, w.z]
}

fn turn(rot: [f64; 4], v: [f64; 3]) -> [f64; 3] {
    let w = quat_rotate_point(rot, Point3::new(v[0], v[1], v[2]));
    [w.x, w.y, w.z]
}

fn unit(v: [f64; 3]) -> Option<[f64; 3]> {
    let l = norm(v);
    (l.is_finite() && l > 0.0).then(|| scale(v, 1.0 / l))
}

/// The tolerance a body's records state (#864, #1056): a recorded chord;
/// the importer's cap for a STEP model it meshed itself; else none stated.
fn tolerance_of(world: &World, e: &Entity) -> Tolerance {
    match crate::model_fidelity::chord_of(world, e) {
        Some(c) if crate::model_fidelity::is_unknown(c) => Tolerance::Unknown,
        Some(c) if c.is_finite() => Tolerance::Mm(c),
        Some(_) => Tolerance::Unknown,
        None if crate::step_source::of(world, e).is_some() => Tolerance::Mm(crate::geometry::import::step::CHORD_CAP),
        None => Tolerance::AsGiven,
    }
}

/// One pick's reading in the viewport's world frame. Refused by name when
/// the body or the feature is gone, or a value is not finite.
pub fn read(world: &World, g: &GeoSel) -> Result<Measured, String> {
    let label = super::geo_label(world, g);
    let e = model::find_by_name(world, &g.entity).ok_or_else(|| gone(&label))?;
    let features = model::features_of(world, &e).ok_or_else(|| gone(&label))?;
    let tris = model::facets_of(world, &e).ok_or_else(|| gone(&label))?;
    let loc = setup_align::view_pose(world, &e).unwrap_or_default();
    let facets_of = |faces: &[&feature::Face]| -> (Vec<usize>, Vec<[f64; 3]>, f64) {
        let mut idx = Vec::new();
        let mut pts = Vec::new();
        let mut area = 0.0;
        for f in faces {
            area += f.area;
            for &i in &f.facets {
                idx.push(i as usize);
                if let Some(t) = tris.get(i as usize) {
                    for p in [t.a, t.b, t.c] {
                        pts.push(at(&loc, [p.x, p.y, p.z]));
                    }
                }
            }
        }
        (idx, pts, area)
    };
    let reading = match &g.feature {
        FeatureSel::Face(fid) => {
            let f = features.faces.iter().find(|f| f.id == *fid).ok_or_else(|| gone(&label))?;
            let (idx, pts, area) = facets_of(&[f]);
            let c = super::facets_centroid(&tris, idx).ok_or_else(|| format!("{label} has no area"))?;
            let centroid = at(&loc, c);
            if f.kind == feature::FaceKind::Planar {
                let (normal, outward) = match super::align::outward_normal(world, g, setup_align::view_pose) {
                    Ok(Some(n)) => (n, true),
                    // An open or inside-out body: the plane, side unknown.
                    _ => (unit(turn(loc.rot, f.normal)).ok_or_else(|| format!("{label} has no usable plane"))?, false),
                };
                Reading::Plane { centroid, normal, outward, area, pts }
            } else {
                Reading::Surface { centroid, area, pts }
            }
        }
        FeatureSel::Patch(pid) => {
            let all = model::patches(&features);
            let p = all.iter().find(|p| p.id == *pid).ok_or_else(|| gone(&label))?;
            let faces: Vec<&feature::Face> =
                features.faces.iter().filter(|f| p.faces.binary_search(&f.id).is_ok()).collect();
            let (idx, pts, area) = facets_of(&faces);
            match wall(world, &e, g, &pts) {
                Some((centre, axis, diameter, depth)) => Reading::Wall { centre, axis, diameter, depth, area },
                None => {
                    let c = super::facets_centroid(&tris, idx).ok_or_else(|| format!("{label} has no area"))?;
                    Reading::Surface { centroid: at(&loc, c), area, pts }
                }
            }
        }
        FeatureSel::Chain(id) => match super::circle_centre_in(world, g, setup_align::view_pose) {
            Ok(c) => Reading::Circle { centre: c.centre, axis: c.axis, diameter: c.diameter(), closed: c.closed },
            Err(super::CircleRefusal::Gone(_) | super::CircleRefusal::NotAnEdge(_)) => return Err(gone(&label)),
            Err(_) => {
                let c = super::resolve_chain_of(world, &e, &features, *id).ok_or_else(|| gone(&label))?;
                let pts: Vec<[f64; 3]> = feature::chain_points(&features, &c).into_iter().map(|p| at(&loc, p)).collect();
                let mut length: f64 = pts.windows(2).map(|w| norm(sub(w[1], w[0]))).sum();
                if c.closed && let (Some(a), Some(b)) = (pts.first(), pts.last()) {
                    length += norm(sub(*a, *b));
                }
                let (Some(&start), Some(&end)) = (pts.first(), pts.last()) else { return Err(gone(&label)) };
                Reading::Edge { start, end, length, closed: c.closed }
            }
        },
        FeatureSel::Vertex(_) => Reading::Point { at: super::align::vertex_with_pose(world, g, setup_align::view_pose)? },
        FeatureSel::SketchChain(_) | FeatureSel::SketchLayer(_) => {
            return Err(format!("{label} is a DXF profile - measure a model, a fixture or the stock"));
        }
    };
    let m = Measured { pick: g.clone(), label, reading, tolerance: tolerance_of(world, &e), frame: Frame::World };
    check_finite(&m)?;
    Ok(m)
}

/// A curved weld read as one cylinder: (axis midpoint, unit axis, diameter,
/// depth), or `None` when it is no single cylinder within the circle
/// pick's own tolerance (`ARC_ABS_TOL`, `ARC_REL_TOL`).
fn wall(world: &World, e: &Entity, g: &GeoSel, pts: &[[f64; 3]]) -> Option<([f64; 3], [f64; 3], f64, f64)> {
    // `axis_through` turns by the placement, then by `rot`: the setup's
    // part alignment for a part, nothing for a fixture or the stock.
    let rot = if setup_align::is_part(world, e) {
        setup_align::alignment(world, setup::active(world).as_deref()).map_or(crate::geometry::IDENTITY_Q, |a| a.rot)
    } else {
        crate::geometry::IDENTITY_Q
    };
    let axis = unit(super::cylinder::axis_through(world, rot, g).ok()?)?;
    // A frame square to the axis, from the world axis least along it.
    let fill = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]
        .into_iter()
        .min_by(|a, b| dot(*a, axis).abs().total_cmp(&dot(*b, axis).abs()))?;
    let u = unit(cross(axis, fill))?;
    let v = cross(axis, u);
    let first = *pts.first()?;
    let flat: Vec<[f64; 2]> = pts
        .iter()
        .map(|p| {
            let r = sub(*p, first);
            [dot(r, u), dot(r, v)]
        })
        .collect();
    let (c, r) = fit_circle(&flat)?;
    let worst = flat.iter().map(|q| ((q[0] - c[0]).hypot(q[1] - c[1]) - r).abs()).fold(0.0, f64::max);
    if worst.is_nan() || worst > ARC_ABS_TOL.max(ARC_REL_TOL * r) {
        return None;
    }
    let along: Vec<f64> = pts.iter().map(|p| dot(sub(*p, first), axis)).collect();
    let lo = along.iter().copied().fold(f64::INFINITY, f64::min);
    let hi = along.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let mid = 0.5 * (lo + hi);
    let centre = [0, 1, 2].map(|k| first[k] + c[0] * u[k] + c[1] * v[k] + mid * axis[k]);
    let out = (centre, axis, 2.0 * r, hi - lo);
    (finite(centre) && out.2.is_finite() && out.3.is_finite()).then_some(out)
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn check_finite(m: &Measured) -> Result<(), String> {
    let ok = match &m.reading {
        Reading::Plane { centroid, normal, area, .. } => finite(*centroid) && finite(*normal) && area.is_finite(),
        Reading::Wall { centre, axis, diameter, depth, area } => {
            finite(*centre) && finite(*axis) && diameter.is_finite() && depth.is_finite() && area.is_finite()
        }
        Reading::Surface { centroid, area, .. } => finite(*centroid) && area.is_finite(),
        Reading::Circle { centre, axis, diameter, .. } => finite(*centre) && finite(*axis) && diameter.is_finite(),
        Reading::Edge { start, end, length, .. } => finite(*start) && finite(*end) && length.is_finite(),
        Reading::Point { at } => finite(*at),
    };
    if ok { Ok(()) } else { Err(format!("{} does not give a finite reading - pick it again", m.label)) }
}

/// `m` (read in world) shown in `frame`: through the inverse of the WCS
/// placement for [`Frame::Wcs`] - world as is when no WCS is placed.
#[must_use]
pub fn in_frame(world: &World, frame: Frame, m: &Measured) -> Measured {
    let mut out = m.clone();
    out.frame = frame;
    let Some(w) = wcs_of(world).filter(|_| frame == Frame::Wcs && m.frame == Frame::World) else { return out };
    let inv = setup_align::inverse(w);
    let p = |q: &mut [f64; 3]| *q = at(&inv, *q);
    let d = |q: &mut [f64; 3]| *q = turn(quat_conjugate(w.rot), *q);
    match &mut out.reading {
        Reading::Plane { centroid, normal, pts, .. } => {
            p(centroid);
            d(normal);
            pts.iter_mut().for_each(p);
        }
        Reading::Wall { centre, axis, .. } | Reading::Circle { centre, axis, .. } => {
            p(centre);
            d(axis);
        }
        Reading::Surface { centroid, pts, .. } => {
            p(centroid);
            pts.iter_mut().for_each(p);
        }
        Reading::Edge { start, end, .. } => {
            p(start);
            p(end);
        }
        Reading::Point { at } => p(at),
    }
    out
}

/// What two picks (in one frame) measure between them.
#[must_use]
pub fn pair(a: &Measured, b: &Measured) -> Pair {
    let delta = sub(b.anchor(), a.anchor());
    let gap = match (&a.reading, &b.reading) {
        (Reading::Plane { normal: n1, .. }, Reading::Plane { normal: n2, .. }) if dot(*n1, *n2).abs() >= 1.0 - PARALLEL_TOL => {
            Some(dot(delta, *n1).abs())
        }
        _ => None,
    };
    Pair { delta, distance: norm(delta), gap, tolerance: a.tolerance.weaker(b.tolerance) }
}
