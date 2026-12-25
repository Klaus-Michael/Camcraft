//! The dip of a leaning flat or bull-nose cutter into the part (#8197):
//! how deep a point of the CUTTER stands in the PART. The posed sweep
//! (#7520, #8168) reads the converse, how deep a point of the part stands
//! in the cutter. The two agree where the cutter is smooth at the contact.
//! At a sharp rim they do not: a square rim that leans by `t` and dips `d`
//! under a flat face holds no part point deeper than
//! `d sin 45 / cos(45 - t)`, so a dip of up to `sqrt(2)` times the
//! allowance read clean.
//!
//! The read: the point of a convex cutter deepest under the plane of a
//! facet is its support point against the facet's outward normal, and the
//! support of a straight sweep is the support at one of its two ends. A
//! support point that stands inside the part, with no facet nearer than
//! `deep`, is a cut deeper than `deep`: the distance to the surface is
//! measured, not inferred, so the read never convicts a shallower cut. On
//! a flat face it is exact. Where the deepest point of the cutter is
//! equally near to two faces that meet in a convex edge, the support
//! points can read a little less than its depth; the core reading of
//! [`super::posed_gouge`] stands beside this one and is not replaced.
//!
//! Provenance: support mappings of convex solids of revolution and the
//! point-triangle distance (Ericson, "Real-Time Collision Detection",
//! 2005, 5.1 and 9.5.4); our own composition. No vendor source.

use super::probe::{Atom, Frame, Prof};
use super::solid_index::SolidIndex;
use crate::geometry::{Point3, Triangle};
use crate::stock_sim::dist_seg_tri;

/// Rounding room on the depth, mm: a dip of the allowance itself is clean.
const EPS: f64 = 1e-9;
/// A facet is asked only about a support point that stands within this many
/// times its depth of the facet: farther off, another facet is the near one.
const NEAR: f64 = 2.0;

/// The point of `atom` farthest along `(out, up)`, a unit direction in its
/// meridian half plane (`out >= 0`), as `(radius, height)`. `None` for a
/// profile that is not a flat band or a bull-nose corner.
fn support(atom: &Atom, out: f64, up: f64) -> Option<(f64, f64)> {
    match atom.prof {
        Prof::Flat(r) => Some((r, if up > 0.0 { atom.z1 } else { atom.z0 })),
        Prof::Bull { flat, cr } => {
            // The corner's own point against the direction, kept under the
            // atom's top: a flute that ends inside its corner ends there.
            let z = (atom.z0 + cr + cr * up).clamp(atom.z0, atom.z1.max(atom.z0));
            Some((if out > 0.0 { atom.rho(z) } else { flat }, z))
        }
        _ => None,
    }
}

/// The outward unit normal of `t`; `None` for a facet with no area.
fn normal(t: &Triangle) -> Option<[f64; 3]> {
    let e = |p: Point3| [p.x - t.a.x, p.y - t.a.y, p.z - t.a.z];
    let (b, c) = (e(t.b), e(t.c));
    let n = [b[1] * c[2] - b[2] * c[1], b[2] * c[0] - b[0] * c[2], b[0] * c[1] - b[1] * c[0]];
    let l = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
    (l.is_finite() && l > 0.0).then(|| [n[0] / l, n[1] / l, n[2] / l])
}

fn plus(p: Point3, q: Point3) -> Point3 {
    Point3::new(p.x + q.x, p.y + q.y, p.z + q.z)
}

/// The point of the stack at `fr`, swept along the local move `d`, that
/// stands farthest against the world direction `n`.
fn deepest(fr: &Frame, d: [f64; 3], atoms: &[Atom], n: [f64; 3]) -> Option<Point3> {
    // The direction in the tool frame: the frame's axes are unit vectors.
    let tip = fr.up(0.0);
    let w = fr.local(Point3::new(tip.x - n[0], tip.y - n[1], tip.z - n[2]));
    let out = w[0].hypot(w[1]);
    let (cx, cy) = if out > 0.0 { (w[0] / out, w[1] / out) } else { (1.0, 0.0) };
    let (r, z) = atoms
        .iter()
        .filter_map(|a| support(a, out, w[2]))
        .max_by(|a, b| (a.0 * out + a.1 * w[2]).total_cmp(&(b.0 * out + b.1 * w[2])))?;
    let along = d[0] * w[0] + d[1] * w[1] + d[2] * w[2] > 0.0;
    let s = if along { d } else { [0.0; 3] };
    Some(plus(tip, fr.end([cx * r + s[0], cy * r + s[1], z + s[2]])))
}

/// Does a point of the cutter `atoms`, swept from `fr`'s tip along the
/// local move `d`, stand deeper than `deep` inside the part?
pub(super) fn dips(model: &mut SolidIndex, fr: &Frame, d: [f64; 3], atoms: &[Atom], deep: f64) -> bool {
    let deep = deep + EPS;
    let len = atoms.iter().map(|a| a.z1).fold(0.0, f64::max);
    let r = atoms.iter().map(Atom::rho_max).fold(0.0, f64::max);
    let (p0, p1, e) = (fr.up(0.0), fr.up(len), fr.end(d));
    let ends = [p0, p1, plus(p0, e), plus(p1, e)].map(|p| [p.x, p.y, p.z]);
    let lo: [f64; 3] = std::array::from_fn(|k| ends.iter().map(|p| p[k]).fold(f64::INFINITY, f64::min) - r);
    let hi: [f64; 3] = std::array::from_fn(|k| ends.iter().map(|p| p[k]).fold(f64::NEG_INFINITY, f64::max) + r);
    let mut last: Option<Point3> = None;
    for f in model.near(lo, hi) {
        let Some(t) = model.facet(f) else { continue };
        let Some(n) = normal(t) else { continue };
        let Some(q) = deepest(fr, d, atoms, n) else { continue };
        let under = (t.a.x - q.x) * n[0] + (t.a.y - q.y) * n[1] + (t.a.z - q.z) * n[2];
        // The facets of one flat face share their support point.
        if under.is_nan() || under <= deep || last == Some(q) || dist_seg_tri(q, q, t) > NEAR * under {
            continue;
        }
        last = Some(q);
        let around = model.near([q.x - deep, q.y - deep, q.z - deep], [q.x + deep, q.y + deep, q.z + deep]);
        let clear = around.iter().filter_map(|&g| model.facet(g)).all(|g| dist_seg_tri(q, q, g) > deep);
        if clear && model.inside(q) {
            return true;
        }
    }
    false
}

#[cfg(test)]
#[path = "posed_dip_tests.rs"]
mod tests;
