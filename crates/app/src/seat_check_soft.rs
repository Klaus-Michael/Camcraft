//! A vise that grips through soft jaws (#8305, `seat_check`): the part meets
//! the faces of the soft jaws, not those of the vise, and in a nest it sits
//! on the nest's floor.
//!
//! The height is judged as for a plain vise, and so is each side: at the face
//! of its soft jaw, at the wall of the nest in it, or, with no soft jaw on
//! that side, at the vise's own jaw. In a nest a part has the play that the
//! nest was cut with. Steel in the part is `fixture_carried`'s to refuse.
//!
//! Provenance: our own geometry over `accessory::nest` and the vise frame;
//! soft jaws bored to the part are plain shop practice.

use super::shims::{self, Shim};
use super::{Finding, Scene, Steel, Step, carriers};
use crate::accessory::Accessory;
use crate::accessory::nest::{Nest, NestShape};
use crate::held_stock::{Plan, Range, TOL};
use crate::vise::ViseParams;
use crate::vise_grip::{self, around};

/// A soft jaw between the jaws of a vise.
pub(super) struct Soft<'a> {
    steel: &'a Steel,
    width: f64,
    height: f64,
    thickness: f64,
    nest: Option<&'a Nest>,
    /// On the side of the vise frame's +y.
    fixed_side: bool,
}

/// The soft jaws between the jaws of vise `v`, which stands on `plan`.
pub(super) fn in_the_jaws<'a>(s: &'a Scene, v: &Steel, p: &ViseParams, plan: &Plan) -> Vec<Soft<'a>> {
    let (lo, hi) = vise_grip::jaws(p);
    s.tagged
        .iter()
        .filter_map(|o| {
            let Some(Accessory::SoftJaw { width, height, thickness, spec }) = &o.def.accessory else { return None };
            // Its frame is at its clamping face, its body behind it.
            let b = o.solid?;
            let (along, across) = plan.local(0.5 * (b.min.x + b.max.x), 0.5 * (b.min.y + b.max.y));
            let inside = across > lo && across < hi && along.abs() < 0.5 * (p.width + width);
            let level = o.at.pos.z < v.at.pos.z + p.jaw_height && o.at.pos.z + height > v.at.pos.z;
            (inside && level).then_some(Soft {
                steel: o,
                width: *width,
                height: *height,
                thickness: *thickness,
                nest: spec.nest.as_ref(),
                fixed_side: across > 0.5 * (lo + hi),
            })
        })
        .collect()
}

/// The finding on vise `v`, whose part is between the soft jaws `soft`.
pub(super) fn judge(s: &Scene, v: &Steel, p: &ViseParams, plan: &Plan, shims: &[Shim], soft: &[Soft]) -> Option<Finding> {
    let mut f = s.hold(&v.name);
    let mut jaws = vise_grip::jaws(p);
    for j in soft {
        if j.fixed_side { jaws.1 -= j.thickness } else { jaws.0 += j.thickness }
    }
    // What carries: the highest nest floor, else the parallels or the floor.
    let nests: Vec<(f64, f64)> = soft.iter().filter_map(|j| carriers::gap_over_top(s, j.steel)).collect();
    let up = if let Some((_, gap)) = nests.iter().copied().max_by(|a, b| a.0.total_cmp(&b.0)) {
        gap
    } else {
        let on_top = shims::highest(shims);
        let low = if on_top.is_empty() {
            s.held.heights(plan, (around(0.0, p.width), jaws)).map(|r| r.0)
        } else {
            shims::lowest(&s.held, &on_top, plan, jaws)
        };
        low.unwrap_or(s.all.min.z) - v.at.pos.z - on_top.first().map_or(0.0, |t| t.height)
    };
    let up = if up.abs() > s.held.tol { up } else { 0.0 };
    let mut what = Vec::new();
    if up != 0.0 {
        let on = if nests.is_empty() { "where it lies in the vise" } else { "the nest of its soft jaws" };
        what.push(if up > 0.0 {
            format!("the stock that '{}' leaves starts {up:.3} mm over {on}", s.held.from)
        } else {
            format!("the stock that '{}' leaves reaches {:.3} mm under {on}", s.held.from, -up)
        });
    }
    for t in shims.iter().filter(|t| t.over.abs() > TOL) {
        what.push(t.off_the_floor());
        f.refusal = Some(format!("set the {} on its floor", t.word()));
    }
    let mut touch = true;
    // Each side of the grip, with the vise `up` higher than it stands.
    let sides = |up: f64| {
        let mut sides: Vec<(String, Result<f64, String>)> = Vec::new();
        for j in soft {
            let z: Range = (j.steel.at.pos.z + up, j.steel.at.pos.z + up + j.height);
            let gap = match j.nest {
                Some(n) => in_the_nest(s, j, n, z.1),
                None => s.held.faces(plan, z, around(0.0, j.width)).map(|on| side_gap(jaws, on, j.fixed_side)),
            };
            sides.push((format!("soft jaw '{}'", j.steel.name), gap));
        }
        for fixed in [true, false] {
            if !soft.iter().any(|j| j.fixed_side == fixed) {
                let floor = v.at.pos.z + up;
                let on = s.held.faces(plan, (floor, floor + vise_grip::jaw_reach(p)), around(0.0, p.jaw_width));
                sides.push(("jaw with no soft jaw on it".into(), on.map(|on| side_gap(jaws, on, fixed))));
            }
        }
        sides
    };
    for (name, gap) in sides(up) {
        let gap = match gap {
            Ok(gap) => gap,
            Err(why) => {
                what.push(format!("the grip of the {name} cannot be judged: {why}"));
                touch = false;
                continue;
            }
        };
        if gap.abs() <= s.held.tol {
            continue;
        }
        touch = false;
        what.push(if gap.is_finite() {
            format!("the {name} stands {:.3} mm {} the stock", gap.abs(), if gap > 0.0 { "off" } else { "in" })
        } else {
            format!("the {name} does not reach the stock")
        });
        f.refusal = Some("the soft jaws do not touch the part: place them and the vise again".into());
    }
    if what.is_empty() {
        // Plain jaws on an edge of the stock, as the jaws of the vise itself.
        let edge = soft.iter().filter(|j| j.nest.is_none()).find_map(|j| {
            let (z, wide) = ((j.steel.at.pos.z, j.steel.at.pos.z + j.height), around(0.0, j.width));
            super::vise_seat::on_an_edge(s, plan, z, wide, s.held.faces(plan, z, wide).ok()??)
        });
        return edge.and_then(|what| super::unless_seen(s.unchecked(&v.name, what), s.word.as_ref(), v));
    }
    f.what = what.join(", ");
    f.up = up;
    let steel: Vec<&Steel> = std::iter::once(v).chain(soft.iter().map(|j| j.steel)).chain(shims.iter().map(|t| t.steel)).collect();
    if up != 0.0 {
        for t in &steel {
            let mut to = t.at;
            to.pos.z += up;
            f.steps.push(Step::Move(t.name.clone(), to));
        }
    }
    // They must touch it where they stand now, not where they would go.
    let holds_it = || sides(0.0).iter().all(|(_, gap)| gap.as_ref().is_ok_and(|gap| gap.abs() <= s.held.tol));
    if up > s.held.tol && touch && f.refusal.is_none() && holds_it() {
        let key = [jaws.0, jaws.1, p.opening, p.jaw_height].into_iter();
        f.hang = Some(s.hang(key.chain(soft.iter().flat_map(|j| [j.width, j.height, j.thickness])).collect(), &steel));
    }
    s.unless_said(f, v)
}

/// How far the jaw on one side stands off the faces `on`.
fn side_gap(jaws: Range, on: Option<Range>, fixed: bool) -> f64 {
    on.map_or(f64::INFINITY, |on| if fixed { jaws.1 - on.1 } else { on.0 - jaws.0 })
}

/// How far soft jaw `j` must close before the wall of its nest meets the part,
/// past the play that the nest was cut with; 0 when it meets it. `top`: the
/// height of the jaw's top.
fn in_the_nest(s: &Scene, j: &Soft, n: &Nest, top: f64) -> Result<f64, String> {
    let own = Plan::of(&j.steel.at).ok_or("it is tilted")?;
    let faces = s.held.outline(&own, (top - n.depth, top), around(0.0, j.width))?;
    let near = faces.iter().filter_map(|(x, face)| {
        let wall = wall_at(&n.shape, *x).unwrap_or(0.0).max(0.0);
        // Past the back of the jaw the nest is open: no wall there.
        (wall < j.thickness).then_some(wall - face)
    });
    let gap = near.fold(f64::INFINITY, f64::min);
    // The part can lie against the wall of the other jaw: twice the clearance.
    Ok(if gap <= 2.0 * n.clearance + s.held.tol { 0.0 } else { gap })
}

/// The wall of a nest at `x` along its jaw, furthest into the jaw.
fn wall_at(shape: &NestShape, x: f64) -> Option<f64> {
    match shape {
        NestShape::Circle { diameter, centre } => {
            let half = 0.25 * diameter * diameter - (x - centre[0]).powi(2);
            (half >= 0.0).then(|| centre[1] + half.sqrt())
        }
        NestShape::Outline { loops } => {
            let edges = loops.iter().flat_map(|l| l.iter().zip(l.iter().cycle().skip(1)));
            let cross = edges.filter(|(a, b)| (a[0] - x) * (b[0] - x) <= 0.0 && a[0] != b[0]);
            cross.map(|(a, b)| a[1] + (b[1] - a[1]) * (x - a[0]) / (b[0] - a[0])).reduce(f64::max)
        }
    }
}
