//! A nest cut into a soft jaw (#1511, part 3): the pocket a jaw is bored
//! or milled with so a part that has no flat land for plain jaws (a round
//! part, a contoured second side) sits in it. The nest is a shape in the
//! jaw's own frame - a circle of a diameter about a centre, or outline
//! loops (typed, or read from a part with [`outline_from_part`]) - grown
//! by a radial `clearance` and cut `depth` down from the jaw's top.
//!
//! The jaw's mesh carries the pocket, so every law that reads a fixture's
//! mesh (the sampled interpenetration check, the carried-workholding law,
//! the simulation's fixture hits) sees the nest as empty space: a part in
//! the nest is contact, a jaw that still overlaps the part outside it is
//! a hit. The jaw-cutting setup (the jaw pair as stock) is a later slice.
//!
//! ## The laws here
//!
//! - **Never less steel than the real jaw** (`mesh`'s accessory rule). A
//!   circle is drawn as a polygon whose corners lie on the circle and
//!   whose flats stand at most [`NEST_SAG`] inside it; an outline's
//!   clearance is a round offset whose chords stand inside the arc. A
//!   part of the nest's size then meets the wall within the carried law's
//!   0.01 mm contact tolerance and the 0.05 mm interpenetration depth:
//!   contact, not a hit.
//! - **A nest that cuts nothing is refused by name.** A nest that misses
//!   the jaw (a centre typed in the wrong frame) or that leaves no jaw
//!   top standing (it would hold nothing) is refused, never drawn.
//! - **Two shells that touch.** Below the nest floor the jaw is one box;
//!   from the floor to the top it is the jaw's outline less the nest,
//!   extruded. The two closed shells touch at the floor plane and never
//!   overlap (`mesh`'s accessory rule).
//!
//! Units: millimetres. Frame (`accessory`'s soft jaw): x along the jaw,
//! centred; y from the clamping face (y = 0) into the jaw; z up from the
//! underside.
//!
//! Provenance: a bored soft jaw is plain shop practice; the region
//! booleans and offsets are `geo2d` (the clipper2 bridge), the section
//! of a part is `geometry::slice`; the extrusion is our own code.

use flecs_ecs::prelude::World;
use serde::{Deserialize, Serialize};

use super::MAX_DIM;
use super::mesh::cuboid;
use crate::geo2d::{Loop, Point2, Region};
use crate::geometry::{Point3, Triangle, quat_conjugate, quat_rotate_point, slice};
use crate::model;
use crate::schema::Location;
use crate::setup_align;

/// How far (mm) a circle nest's polygon flats may stand inside the
/// circle: half the carried law's contact tolerance, so the wall touches.
pub const NEST_SAG: f64 = 0.005;
/// The most points an outline nest may carry (all loops together).
pub const MAX_NEST_POINTS: usize = 10_000;
/// The fewest and most sides a circle nest is drawn with.
const MIN_SIDES: usize = 16;
const MAX_SIDES: usize = 4096;
/// Under this area (mm^2) a region is no region: quantization dust.
const MIN_AREA: f64 = 1e-6;

/// A pocket cut down from a soft jaw's top.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Nest {
    pub shape: NestShape,
    /// From the jaw's top down to the nest floor, mm (at most the jaw's
    /// height: a nest the full height is cut through).
    pub depth: f64,
    /// The radial gap the nest is grown by over its shape, mm (0: the
    /// part touches the nest wall).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub clearance: f64,
}

/// What the nest is cut to, in the jaw's frame (mm).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NestShape {
    /// A bore: a circle of `diameter` about `centre` [x, y].
    Circle { diameter: f64, centre: [f64; 2] },
    /// Closed loops of [x, y] points (a loop inside another is a hole).
    Outline { loops: Vec<Vec<[f64; 2]>> },
}

fn is_zero(v: &f64) -> bool {
    *v == 0.0
}

/// A finite length over zero and at most `MAX_DIM`, or why not.
fn length(what: &str, label: &str, v: f64) -> Result<(), String> {
    if !v.is_finite() {
        return Err(format!("{what} {label} must be a finite length (got {v})"));
    }
    if v <= 0.0 {
        return Err(format!("{what} {label} must be more than zero (got {v} mm)"));
    }
    if v > MAX_DIM {
        return Err(format!("{what} {label} {v:.3} mm is over {MAX_DIM} mm"));
    }
    Ok(())
}

/// A finite coordinate within `MAX_DIM` of the frame's origin, or why not.
fn coordinate(what: &str, label: &str, p: [f64; 2]) -> Result<(), String> {
    if p.iter().all(|v| v.is_finite() && v.abs() <= MAX_DIM) {
        Ok(())
    } else {
        Err(format!("{what} {label} [{}, {}] must be finite and within {MAX_DIM} mm of the jaw's frame", p[0], p[1]))
    }
}

/// A nest depth over zero and at most the jaw's `height`, or why not.
pub fn check_depth(what: &str, depth: f64, height: f64) -> Result<(), String> {
    length(what, "nest depth", depth)?;
    if depth > height {
        return Err(format!("{what} nest depth {depth:.3} mm is more than the jaw height {height:.3} mm"));
    }
    Ok(())
}

/// The sides a circle of radius `r` is drawn with so its flats stand at
/// most [`NEST_SAG`] inside it.
fn sides(r: f64) -> usize {
    let half = ((r - NEST_SAG) / r).clamp(-1.0, 1.0).acos();
    let n = (std::f64::consts::PI / half).ceil();
    if n.is_finite() { (n as usize).clamp(MIN_SIDES, MAX_SIDES) } else { MAX_SIDES }
}

impl Nest {
    /// The nest law on a soft jaw `width` x `height` x `thickness`: a
    /// depth over zero and at most the height; a clearance of zero or
    /// more; a circle's diameter a length and its centre finite; an
    /// outline of at most [`MAX_NEST_POINTS`] finite points in loops that
    /// do not cross themselves; and a nest that cuts the jaw but leaves
    /// some of its top. Refusals name the jaw (`what`) and the figure.
    pub fn check(&self, what: &str, width: f64, height: f64, thickness: f64) -> Result<(), String> {
        check_depth(what, self.depth, height)?;
        if !self.clearance.is_finite() || self.clearance < 0.0 || self.clearance > MAX_DIM {
            return Err(format!("{what} nest clearance must be zero or a finite length up to {MAX_DIM} mm (got {})", self.clearance));
        }
        match &self.shape {
            NestShape::Circle { diameter, centre } => {
                length(what, "nest diameter", *diameter)?;
                coordinate(what, "nest centre", *centre)?;
            }
            NestShape::Outline { loops } => {
                let count: usize = loops.iter().map(Vec::len).sum();
                if loops.is_empty() || count > MAX_NEST_POINTS {
                    return Err(format!("{what} nest outline must have 1 to {MAX_NEST_POINTS} points in all (got {count})"));
                }
                for p in loops.iter().flatten() {
                    coordinate(what, "nest outline point", *p)?;
                }
            }
        }
        self.top(what, width, thickness).map(|_| ())
    }

    /// The nest's region in the jaw's frame, grown by the clearance.
    fn region(&self, what: &str) -> Result<Region, String> {
        match &self.shape {
            NestShape::Circle { diameter, centre } => {
                let bad = |e| format!("{what} nest bore: {e}");
                let r = 0.5 * diameter + self.clearance;
                let n = sides(r);
                let step = std::f64::consts::TAU / n as f64;
                let pts = (0..n)
                    .map(|k| {
                        let a = step * k as f64;
                        Point2::new(centre[0] + r * a.cos(), centre[1] + r * a.sin())
                    })
                    .collect();
                Region::new(vec![Loop::new(pts).map_err(bad)?]).map_err(bad)
            }
            NestShape::Outline { loops } => {
                let bad = |e| format!("{what} nest outline: {e}");
                let loops = loops
                    .iter()
                    .map(|l| Loop::new(l.iter().map(|p| Point2::new(p[0], p[1])).collect()))
                    .collect::<Result<Vec<_>, _>>()
                    .map_err(bad)?;
                let region = Region::new(loops).map_err(bad)?;
                if region.area() <= MIN_AREA {
                    return Err(format!("{what} nest outline encloses no area"));
                }
                if self.clearance > 0.0 { region.offset(self.clearance).map_err(bad) } else { Ok(region) }
            }
        }
    }

    /// The jaw's top less the nest: what stands from the nest floor up.
    fn top(&self, what: &str, width: f64, thickness: f64) -> Result<Region, String> {
        let bad = |e| format!("{what} nest: {e}");
        let hw = 0.5 * width;
        let corners = [(-hw, 0.0), (hw, 0.0), (hw, thickness), (-hw, thickness)];
        let jaw = Region::new(vec![Loop::new(corners.iter().map(|c| Point2::new(c.0, c.1)).collect()).map_err(bad)?])
            .map_err(bad)?;
        let nest = self.region(what)?;
        if jaw.intersect(&nest).map_err(bad)?.area() <= MIN_AREA {
            return Err(format!(
                "{what} nest does not reach the jaw: the jaw spans x {:.3} to {hw:.3}, y 0 to {thickness:.3} mm in its own frame (x along the jaw, y from the clamping face into it)",
                -hw
            ));
        }
        let left = jaw.difference(&nest).map_err(bad)?;
        if left.area() <= MIN_AREA {
            return Err(format!("{what} nest takes the whole jaw top: nothing is left to hold the part"));
        }
        Ok(left)
    }

    /// The jaw's closed shells with this nest cut in (the nest assumed
    /// checked with [`check`](Self::check)).
    pub fn jaw_solid(&self, width: f64, height: f64, thickness: f64) -> Result<Vec<Triangle>, String> {
        let what = "Soft jaw";
        let floor = height - self.depth;
        let left = self.top(what, width, thickness)?;
        let mut tris = if floor > 0.0 {
            cuboid(Point3::new(-0.5 * width, 0.0, 0.0), Point3::new(0.5 * width, thickness, floor))
        } else {
            Vec::new()
        };
        tris.extend(extrude(&left, floor.max(0.0), height).map_err(|e| format!("{what} nest: {e}"))?);
        Ok(tris)
    }
}

/// The closed, outward prism of `region` over z in `z0..z1`. A normalized
/// region keeps its material on the left of every loop (outer loops
/// counter-clockwise, holes clockwise), so each edge's wall faces right.
fn extrude(region: &Region, z0: f64, z1: f64) -> Result<Vec<Triangle>, String> {
    let caps = region.triangles().map_err(|e| e.to_string())?;
    let at = |p: Point2, z: f64| Point3::new(p.x, p.y, z);
    let mut tris = Vec::with_capacity(2 * caps.len() + 2 * region.loops().iter().map(|l| l.points().len()).sum::<usize>());
    for [a, b, c] in caps {
        let ccw = (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x) >= 0.0;
        let (b, c) = if ccw { (b, c) } else { (c, b) };
        tris.push(Triangle::new(at(a, z1), at(b, z1), at(c, z1)));
        tris.push(Triangle::new(at(a, z0), at(c, z0), at(b, z0)));
    }
    for l in region.loops() {
        let pts = l.points();
        for (i, &a) in pts.iter().enumerate() {
            let b = pts[(i + 1) % pts.len()];
            tris.push(Triangle::new(at(a, z0), at(b, z0), at(b, z1)));
            tris.push(Triangle::new(at(a, z0), at(b, z1), at(a, z1)));
        }
    }
    Ok(tris)
}

/// The part of a triangle at or below the plane `top` (Sutherland-Hodgman
/// against one half-space), fanned back into triangles of its winding.
fn clip_below(t: &Triangle, top: f64) -> Vec<Triangle> {
    let v = [t.a, t.b, t.c];
    let mut poly: Vec<Point3> = Vec::with_capacity(4);
    for i in 0..3 {
        let (p, q) = (v[i], v[(i + 1) % 3]);
        let (pin, qin) = (p.z <= top, q.z <= top);
        if pin {
            poly.push(p);
        }
        if pin != qin {
            let s = (top - p.z) / (q.z - p.z);
            poly.push(Point3::new(p.x + (q.x - p.x) * s, p.y + (q.y - p.y) * s, top));
        }
    }
    (1..poly.len().saturating_sub(1)).map(|k| Triangle::new(poly[0], poly[k], poly[k + 1])).collect()
}

/// The outline of part `part`, as setup `setup` holds it, in the frame of
/// a soft jaw standing at `at` (setup furniture, like every fixture): all
/// of the part's material between the nest floor (`height - depth`) and
/// the jaw's top, seen from above - the section at the floor with the
/// shadow of every face that looks down inside that band. Refused by
/// name: no such part, a fixture or the stock named, a part that cannot
/// be sectioned, or one with no material in the band.
pub fn outline_from_part(
    world: &World,
    part: &str,
    setup: Option<&str>,
    at: Location,
    height: f64,
    depth: f64,
) -> Result<NestShape, String> {
    check_depth("Soft jaw", depth, height)?;
    let entity = model::find_by_name(world, part).ok_or_else(|| format!("no part '{part}' to cut the nest from"))?;
    if !setup_align::is_part(world, &entity) {
        return Err(format!("'{part}' is not a part: a nest is cut from a part"));
    }
    let tris = setup_align::facets_in(world, &entity, setup).ok_or_else(|| format!("part '{part}' has no mesh"))?;
    let inv = quat_conjugate(at.rot);
    let local = |p: Point3| quat_rotate_point(inv, p - at.pos);
    let tris: Vec<Triangle> = tris.iter().map(|t| Triangle::new(local(t.a), local(t.b), local(t.c))).collect();
    let floor = height - depth;
    let bad = |e: &dyn std::fmt::Display| format!("part '{part}' cannot be sectioned for the nest: {e}");
    let section = slice::material_above(&tris, floor).map_err(|e| bad(&e))?;
    let lower: Vec<Triangle> = tris.iter().flat_map(|t| clip_below(t, height)).collect();
    let shadow = slice::shadow_above(&lower, floor).map_err(|e| bad(&e))?;
    let all = if shadow.is_empty() { section } else { section.union(&shadow).map_err(|e| bad(&e))? };
    if all.area() <= MIN_AREA {
        return Err(format!(
            "part '{part}' has no material between the nest floor Z {floor:.3} and the jaw top Z {height:.3} (in the jaw's frame)"
        ));
    }
    let loops = all.loops().iter().map(|l| l.points().iter().map(|p| [p.x, p.y]).collect()).collect();
    Ok(NestShape::Outline { loops })
}
