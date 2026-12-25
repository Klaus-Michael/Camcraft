//! What makes a vise with nothing in it a spare one (#8461, `seat_check`): other
//! steel that can hold the part without a vise, and that touches the stock itself.
//!
//! - **The kind** ([`way`]): a plate, a block, parallels or the floor of a nest
//!   carries from below; a strap clamp presses from above; a chuck and a mod vise
//!   grip. A plain soft jaw, one block of a mod vise and another vise with nothing
//!   in it hold nothing by themselves.
//! - **The contact**: a known top by its gap to the stock, all else by its own
//!   surface against the material. Never by the box round the stock: a round one
//!   does not fill the corners of it.
//! - What cannot be read does not count: then the vise is held. So on a stock whose
//!   sides are read to a grid cell, only what has its own seat check counts, because
//!   that one asks for a look at the machine.
//!
//! Provenance: our own geometry over `held_stock`; plain clamping practice.

use super::{Scene, Steel, carriers};
use crate::accessory::Accessory;
use crate::geometry::{Point3, Triangle};
use crate::model;
use crate::schema::FixtureDef;

/// How a fixture holds the part with no vise.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Way {
    /// It carries on a flat top that the document knows.
    Top,
    /// It carries from below, and only its surface says where.
    Below,
    /// It presses from above.
    Above,
    /// From any side: a chuck, or a mesh that nothing describes.
    Any,
    /// Not without a vise, or without its other half.
    Never,
}

/// The one table of what holds the part alone. A new kind must decide here.
fn way(d: &FixtureDef) -> Way {
    if d.vise.is_some() || d.mod_jaw.is_some() {
        return Way::Never; // a vise by its own rule, the blocks as a pair on their plate
    }
    if d.plate.plate.is_some() {
        return Way::Top;
    }
    match &d.accessory {
        None => Way::Any,
        Some(Accessory::Block { .. } | Accessory::Parallels { .. } | Accessory::RotarySubplate { .. }) => Way::Top,
        Some(Accessory::SoftJaw { .. }) if carriers::has_top(d) => Way::Top,
        Some(Accessory::SoftJaw { .. }) => Way::Never,
        Some(Accessory::StepBlock { .. }) => Way::Below,
        Some(Accessory::StrapClamp { .. }) => Way::Above,
        Some(Accessory::ThreeJawChuck(_) | Accessory::FourJawChuck(_) | Accessory::ColletChuck(_)) => Way::Any,
    }
}

/// Does something besides the vises hold the part?
pub(super) fn held(s: &Scene) -> bool {
    s.tagged.iter().any(|t| match way(&t.def) {
        Way::Never => false,
        Way::Top => carriers::gap_over_top(s, t).is_some_and(|(_, gap)| gap.abs() <= s.held.tol) || a_pair_grips(s, t),
        way => (s.held.exact() || is_chuck(t)) && meets(s, t, way),
    })
}

fn is_chuck(t: &Steel) -> bool {
    t.def.accessory.as_ref().is_some_and(crate::accessory::chuck::is_chuck)
}

/// Do two mod vise blocks on plate `t` touch the stock from opposite sides?
fn a_pair_grips(s: &Scene, t: &Steel) -> bool {
    if !carriers::under_the_piece(s, t) {
        return false;
    }
    let on_it = |o: &&Steel| o.def.mod_jaw.is_some() && o.def.plate.mount.as_ref().is_some_and(|m| m.plate == t.name);
    let touching: Vec<&Steel> = s.tagged.iter().filter(on_it).filter(|o| meets(s, o, Way::Any)).collect();
    super::other::jaws_oppose(&touching)
}

/// Do plain soft jaws stand at the stock, with no vise round them?
pub(super) fn soft_jaws_at_it(s: &Scene) -> bool {
    s.tagged.iter().any(|t| matches!(t.def.accessory, Some(Accessory::SoftJaw { .. })) && meets(s, t, Way::Any))
}

/// The points on a surface are this far apart, mm. A contact that is narrower in both
/// directions can be missed: then the steel does not count.
const PITCH: f64 = 0.5;
/// The points and the exact reads that one fixture gets.
const POINTS: usize = 4_000_000;
const READS: usize = 20_000;

/// Does the surface of `t` touch the material, in the direction of `way`?
fn meets(s: &Scene, t: &Steel, way: Way) -> bool {
    // A jaw of a chuck can stand off the flats of a round model.
    let flats = match &t.def.accessory {
        Some(a) if is_chuck(t) => super::other::flats_of(a),
        _ => 0.0,
    };
    let near = (2.0 * s.held.tol).max(flats);
    let facets = model::find_by_name(s.world, &t.name).and_then(|e| model::world_facets(s.world, &e));
    let (mut points, mut reads) = (POINTS, READS);
    facets.is_some_and(|all| all.iter().any(|f| facet_meets(s, f, near, way, &mut points, &mut reads)))
}

fn facet_meets(s: &Scene, t: &Triangle, near: f64, way: Way, points: &mut usize, reads: &mut usize) -> bool {
    let (lo, hi) = (s.all.min, s.all.max);
    let out = |of: fn(Point3) -> f64, lo: f64, hi: f64| {
        let (a, b, c) = (of(t.a), of(t.b), of(t.c));
        a.min(b).min(c) > hi + near || a.max(b).max(c) < lo - near
    };
    if out(|p| p.x, lo.x, hi.x) || out(|p| p.y, lo.y, hi.y) || out(|p| p.z, lo.z, hi.z) {
        return false;
    }
    // The longest side is the base: rows along it, up to the corner over it.
    let [(p, q, r), ..] = {
        let mut turns = [(t.a, t.b, t.c), (t.b, t.c, t.a), (t.c, t.a, t.b)];
        turns.sort_by(|x, y| long(sub(y.1, y.0)).total_cmp(&long(sub(x.1, x.0))));
        turns
    };
    let (u, v) = (sub(q, p), sub(r, p));
    let n = Point3::new(u.y * v.z - u.z * v.y, u.z * v.x - u.x * v.z, u.x * v.y - u.y * v.x);
    let (area, base) = (long(n), long(u));
    if !(area > 1e-12 && base > 1e-9 && area.is_finite()) {
        return false;
    }
    let n = Point3::new(n.x / area * near, n.y / area * near, n.z / area * near);
    // The way from the steel to the stock: either side of the facet, so that the turn
    // of its corners plays no part.
    let ways: Vec<Point3> = [n, Point3::new(-n.x, -n.y, -n.z)]
        .into_iter()
        .filter(|m| match way {
            Way::Below => m.z > 0.5 * near,
            Way::Above => m.z < -0.5 * near,
            _ => true,
        })
        .collect();
    if ways.is_empty() {
        return false;
    }
    let count = |size: f64| (size / PITCH).ceil().clamp(1.0, 4096.0) as usize;
    let mid = |i: usize, n: usize| (i as f64 + 0.5) / n as f64;
    let rows = count(area / base);
    for j in 0..rows {
        let (a, b) = (mix(p, r, mid(j, rows)), mix(q, r, mid(j, rows)));
        let steps = count(long(sub(b, a)));
        for i in 0..steps {
            if *points == 0 || *reads == 0 {
                return false;
            }
            *points -= 1;
            let c = mix(a, b, mid(i, steps));
            if ways.iter().any(|m| s.held.stands_at(Point3::new(c.x + m.x, c.y + m.y, c.z + m.z), reads)) {
                return true;
            }
        }
    }
    false
}

fn sub(a: Point3, b: Point3) -> Point3 {
    Point3::new(a.x - b.x, a.y - b.y, a.z - b.z)
}

fn long(v: Point3) -> f64 {
    (v.x * v.x + v.y * v.y + v.z * v.z).sqrt()
}

fn mix(a: Point3, b: Point3, f: f64) -> Point3 {
    Point3::new(a.x + f * (b.x - a.x), a.y + f * (b.y - a.y), a.z + f * (b.z - a.z))
}
