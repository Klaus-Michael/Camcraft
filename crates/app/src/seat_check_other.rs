//! A placed chuck, and a fixture plate with the mod vise on it, against the
//! machined stock of their setup (#8305, `seat_check`).
//! Provenance: our own geometry over `accessory::chuck` and `modvise`.

use super::{Finding, Scene, Steel, Step};
use crate::accessory::{Accessory, chuck};
use crate::geometry::{Point3, transform_point};
use crate::held_stock::{Plan, boxed};
use crate::modvise::{JawParams, JawSide, reach};
use crate::plate::PlateDef;
use crate::schema::Location;
use crate::vise_grip::around;

const TILTED: &str = "its seat cannot be judged: it is tilted";

/// The diameter that a chuck holds.
fn grip_of(a: &Accessory) -> f64 {
    match a {
        Accessory::ThreeJawChuck(c) | Accessory::FourJawChuck(c) => c.grip_diameter,
        Accessory::ColletChuck(c) => c.collet_bore,
        _ => 0.0,
    }
}

fn gap_words(from: &str, up: f64, on: &str) -> String {
    if up > 0.0 {
        format!("the stock that '{from}' leaves starts {up:.3} mm over {on}")
    } else {
        format!("the stock that '{from}' leaves reaches {:.3} mm under {on}", -up)
    }
}

/// How far the flats of a round model can stand inside its circle, of its diameter:
/// what a chuck takes as round (`camcraft_sim::chuck`).
const FLATS: f64 = camcraft_sim::chuck::ROUND_TOL;

/// How far a jaw of chuck `a` can stand off the flats of a round model.
pub(super) fn flats_of(a: &Accessory) -> f64 {
    FLATS * grip_of(a)
}

/// How far the worst jaw of chuck `a` at `at` stands off the stock (positive) or in
/// it, with the end of the work at the height `low`. Each jaw in its own direction:
/// a square block is as wide as its jaws in X and in Y, and not between.
fn worst_jaw(s: &Scene, a: &Accessory, at: Point3, rot: [f64; 4], low: f64) -> Option<f64> {
    let (jaws, wide, deep) = match a {
        Accessory::ThreeJawChuck(c) => (3_u32, c.jaw_width, c.jaw_height - chuck::seat_over_frame(a)),
        Accessory::FourJawChuck(c) => (4, c.jaw_width, c.jaw_height - chuck::seat_over_frame(a)),
        // A collet closes all round.
        Accessory::ColletChuck(c) => (24, 1.0, c.nose_length),
        _ => return None,
    };
    let own = Plan::of(&Location { pos: at, rot })?;
    let gaps = (0..jaws).map(|k| {
        let (sin, cos) = (std::f64::consts::TAU * f64::from(k) / f64::from(jaws)).sin_cos();
        // The frame that has this jaw on its far side.
        let plan = Plan::through(own.world(0.0, 0.0), own.world(sin, -cos))?;
        let far = s.held.faces(&plan, (low, low + deep), around(0.0, wide)).ok()??.1;
        Some(0.5 * grip_of(a) - far)
    });
    gaps.collect::<Option<Vec<f64>>>()?.into_iter().max_by(|a, b| a.abs().total_cmp(&b.abs()))
}

/// The findings on chuck `c`: the height of the stock over where it sits,
/// and the grip where the section in it is round.
pub(super) fn chuck(s: &Scene, c: &Steel, a: &Accessory) -> Vec<Finding> {
    let mut f = s.hold(&c.name);
    if Plan::of(&c.at).is_none() {
        f.what = TILTED.into();
        return vec![f];
    }
    let up = s.all.min.z - (c.at.pos.z + chuck::seat_over_frame(a));
    let mut what = Vec::new();
    if up.abs() > s.held.tol {
        what.push(gap_words(&s.held.from, up, "its seat"));
        f.up = up;
    }
    let mut to = c.at;
    to.pos.z += f.up;
    let mut out = Vec::new();
    let mut closed = false;
    match chuck::box_in(a, &s.held).and_then(|b| chuck::fit_to_stock(a, &b)) {
        Ok((fit, at)) => {
            let (now, then) = (grip_of(a), grip_of(&fit));
            let off = (at.x - c.at.pos.x).hypot(at.y - c.at.pos.y);
            closed = (then - now).abs() <= s.held.tol && off <= s.held.tol;
            if (then - now).abs() > s.held.tol {
                what.push(format!("it grips {now:.3} mm and the stock in it is {then:.3} mm"));
                f.opening = Some((now, then));
            } else if off > s.held.tol {
                what.push(format!("the stock stands {off:.3} mm off its axis"));
            }
            to.pos = Point3::new(at.x, at.y, to.pos.z);
            match worst_jaw(s, &fit, to.pos, c.at.rot, s.all.min.z) {
                Some(gap) if gap.abs() <= s.held.tol => {}
                // A round stock from a model has flats between its corners.
                Some(gap) if gap > 0.0 && gap <= flats_of(&fit) => {
                    let why = format!("a jaw stands {gap:.3} mm off the stock: that is right only where the flats of its model are in the place of a round side");
                    out.push(s.unchecked(&c.name, why));
                }
                Some(gap) => {
                    closed = false;
                    what.push(format!("a jaw stands {:.3} mm {} the stock: it is not round where the jaws are", gap.abs(), if gap > 0.0 { "off" } else { "in" }));
                    f.refusal = Some("this chuck holds round stock".into());
                }
                None => {
                    closed = false;
                    what.push("a jaw does not reach the stock".into());
                    f.refusal = Some("this chuck holds round stock".into());
                }
            }
            f.steps.push(Step::Accessory(c.name.clone(), fit));
        }
        Err(why) => out.push(s.unchecked(&c.name, format!("its grip is not checked: {why}"))),
    }
    if what.is_empty() {
        return out;
    }
    f.what = what.join(", ");
    f.steps.push(Step::Move(c.name.clone(), to));
    // The word covers a gap under the part, never a jaw that does not touch it:
    // the grip is read where the jaws are now.
    let holds_it = || {
        worst_jaw(s, a, c.at.pos, c.at.rot, c.at.pos.z + chuck::seat_over_frame(a)).is_some_and(|gap| gap.abs() <= s.held.tol)
    };
    if closed && up > s.held.tol && holds_it() {
        f.hang = Some(s.hang(vec![grip_of(a), chuck::seat_over_frame(a)], &[c]));
    }
    out.extend(s.unless_said(f, c));
    out
}

/// How far the stock stands off the face of mod vise block `j` at `at`, over the
/// width of its jaw; negative when it stands in the block.
fn block_gap(s: &Scene, j: &JawParams, at: &Location) -> Option<f64> {
    let wide = around(j.centre_x(), j.jaw_width);
    let near = s.held.faces(&Plan::of(at)?, (at.pos.z, at.pos.z + j.jaw_height), wide).ok()??.0;
    Some(near - j.face_y())
}

/// The cosine from which two faces count as opposite: within about 11 degrees of
/// parallel. Faces at 120 degrees make a wedge that can push the part out.
const OPPOSITE: f64 = -0.98;

/// Do two of these unit directions point against each other?
fn opposed(dirs: &[(f64, f64)]) -> bool {
    dirs.iter().enumerate().any(|(i, &(ax, ay))| dirs[i + 1..].iter().any(|&(bx, by)| ax * bx + ay * by < OPPOSITE))
}

/// True when at least two blocks in `jaws` face opposite clamping directions
/// (local +Y rotated into world XY), so they grip the stock instead of acting
/// as two stops on one side (#8580).
pub(super) fn jaws_oppose(jaws: &[&Steel]) -> bool {
    let facing = |o: &Steel| {
        let d = transform_point(Point3::new(0.0, 1.0, 0.0), Point3::new(0.0, 0.0, 0.0), o.at.rot);
        let len = d.x.hypot(d.y);
        (len.is_finite() && len > 1e-6).then_some((d.x / len, d.y / len))
    };
    opposed(&jaws.iter().filter_map(|o| facing(o)).collect::<Vec<_>>())
}

/// The finding on plate `t` with mod vise blocks: its top under the stock,
/// and the faces of the blocks.
pub(super) fn mod_vise(s: &Scene, t: &Steel, def: &PlateDef) -> Option<Finding> {
    let jaws: Vec<(&Steel, &JawParams)> = s
        .tagged
        .iter()
        .filter(|o| o.def.plate.mount.as_ref().is_some_and(|m| m.plate == t.name))
        .filter_map(|o| o.def.mod_jaw.as_ref().map(|j| (o, j)))
        .collect();
    let mut f = s.hold(&t.name);
    if Plan::of(&t.at).is_none() {
        f.what = TILTED.into();
        return Some(f);
    }
    let top = transform_point(Point3::new(0.0, 0.0, def.top_z), t.at.pos, t.at.rot).z;
    let up = s.all.min.z - top;
    let up = if up.abs() <= s.held.tol { 0.0 } else { up };
    let mut what = Vec::new();
    if up != 0.0 {
        what.push(gap_words(&s.held.from, up, "its top"));
        f.up = up;
        let mut to = t.at;
        to.pos.z += up;
        f.steps.push(Step::Move(t.name.clone(), to));
    }
    let mut touch = true;
    let mut beside: Vec<&str> = Vec::new();
    let mut in_front: Vec<&Steel> = Vec::new();
    let tall = jaws.iter().map(|(_, j)| j.jaw_height).fold(f64::INFINITY, f64::min);
    // The blocks go up with the plate, and are judged where they then stand.
    let grip = match s.held.section((top + up, top + up + tall)) {
        Ok(Some((x, y))) => boxed(x, y, (s.all.min.z, s.all.max.z)),
        Ok(None) | Err(_) => {
            f.what = "no stock that can be read stands between its mod vise blocks".into();
            f.steps.clear();
            return Some(f);
        }
    };
    for (o, j) in &jaws {
        let mut lifted = o.at;
        lifted.pos.z += up;
        let Some(gap) = reach::face_gap(j, lifted, &grip).and_then(|_| block_gap(s, j, &lifted)) else {
            touch = false;
            beside.push(o.name.as_str());
            continue;
        };
        in_front.push(o);
        if gap.abs() <= s.held.tol {
            continue;
        }
        touch = false;
        what.push(format!("the block '{}' stands {:.3} mm {} the stock", o.name, gap.abs(), if gap > 0.0 { "off" } else { "in" }));
        if j.side == JawSide::Adjustable {
            f.steps.push(Step::Refit(o.name.clone()));
        } else {
            f.refusal = Some(format!("the fixed block '{}' keeps its hole: place the pair again", o.name));
        }
    }
    // Blocks with no opposite one are stops, not a grip (#8580). That is right on a
    // plate that carries the part; under a gap nothing holds it, so say why no
    // "Part hangs here" is offered (`holds_it`). The plate can still be seated.
    if up > 0.0 && in_front.len() >= 2 && !jaws_oppose(&in_front) {
        what.push("no two of its mod vise blocks stand on opposite sides of the stock, so they do not grip it".into());
    }
    // Of one pair, both hold the part; a second pair on the plate can be a spare.
    if let ([name], 2) = (beside.as_slice(), jaws.len()) {
        what.push(format!("the block '{name}' does not stand in front of the stock"));
        f.refusal = Some("place the pair again".into());
    }
    if what.is_empty() {
        return None;
    }
    f.what = what.join(", ");
    // The blocks must touch it where they stand now, not where they would go.
    let holds_it = || {
        jaws.iter().all(|(o, j)| block_gap(s, j, &o.at).is_some_and(|gap| gap.abs() <= s.held.tol))
            && jaws_oppose(&jaws.iter().map(|(o, _)| *o).collect::<Vec<_>>())
    };
    if touch && up > s.held.tol && holds_it() {
        let steel: Vec<&Steel> = std::iter::once(t).chain(jaws.iter().map(|(o, _)| *o)).collect();
        let key: Vec<f64> = std::iter::once(def.top_z).chain(jaws.iter().flat_map(|(_, j)| [j.jaw_height, j.face_y()])).collect();
        f.hang = Some(s.hang(key, &steel));
    }
    s.unless_said(f, t)
}

#[cfg(test)]
mod tests {
    use super::opposed;

    /// #8580: a grip needs two faces against each other, not a corner or a wedge.
    #[test]
    fn only_faces_against_each_other_are_opposed() {
        let rows: [(&[f64], bool); 9] = [
            (&[], false),
            (&[90.0], false),
            (&[90.0, 90.0], false),
            (&[0.0, 90.0], false),
            (&[0.0, 120.0, 240.0], false),
            (&[0.0, 165.0], false),
            (&[0.0, 175.0], true),
            (&[90.0, 270.0], true),
            (&[90.0, 90.0, 270.0], true),
        ];
        for (degrees, grips) in rows {
            let dirs: Vec<(f64, f64)> = degrees.iter().map(|a| (a.to_radians().cos(), a.to_radians().sin())).collect();
            assert_eq!(opposed(&dirs), grips, "{degrees:?}");
        }
    }
}
