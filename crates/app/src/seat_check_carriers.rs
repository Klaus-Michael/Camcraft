//! Who carries the piece of a setup (#8305, `seat_check`): [`who_carries`] is
//! the one answer, and the hold, the warnings and their texts read only it.
//!
//! - Proven: a vise, a chuck or a mod vise that has the piece, and each known
//!   top that touches it from below over its own footprint; then whatever one
//!   of these stands on.
//! - Perhaps: a mesh or a step block with steel right under the piece. The
//!   document does not know its top.
//! - Nothing else excuses a plate, a block or parallels under the piece that
//!   are too low: not a clamp, a stop or a fixture beside it. With nothing
//!   proven and nothing perhaps, the nearest one holds the post.
//!
//! A part that touches its carriers in a line only (a bar that lies) is said:
//! it needs a vise or a V-block.
//!
//! Not judged here: a gap between a carrier and what is under it, and whether
//! the part tips on the carriers that touch. Both are said ([`stack`]).
//!
//! Provenance: our own geometry; a part on parallels, blocks or a plate under
//! clamps is plain shop practice (machine-tool handbooks).

use super::{Finding, Scene, Steel, Step};
use crate::accessory::Accessory;
use crate::accessory::nest::{Nest, NestShape};
use crate::held_stock::{self, Foot, Plan, Range, TOL};
use crate::schema::FixtureDef;
use crate::vise_grip::around;

/// The kind of a warning that names lower fixtures under the part.
pub(super) const LOWER: &str = "fixture_carrier_lower";
/// The most that a carrier is lifted when less was cut off under the part, mm.
const LIFT: f64 = 10.0;

/// The top of a carrier, and where it is seen from above.
struct Top {
    z: f64,
    plan: Plan,
    feet: Vec<Foot>,
}

/// Can a fixture carry the part from below?
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Carry {
    /// Yes, on a flat top that the document knows.
    Top,
    /// Perhaps: the document does not know at what height.
    Unknown,
    /// No: it holds from the side or from above, or it is judged elsewhere.
    Never,
}

/// The one table of what can carry. A new kind of accessory must decide here.
pub(super) fn carry(d: &FixtureDef) -> Carry {
    if d.plate.plate.is_some() {
        return Carry::Top;
    }
    // A vise and its jaw blocks have their own rule (`seat_check_vise`, `seat_check_other`).
    if d.vise.is_some() || d.mod_jaw.is_some() {
        return Carry::Never;
    }
    let Some(kind) = &d.accessory else {
        return Carry::Unknown; // a mesh: an imported vise, a riser, a clamp
    };
    match kind {
        Accessory::Block { .. } | Accessory::Parallels { .. } | Accessory::RotarySubplate { .. } => Carry::Top,
        // Several tops; the part lies on one of them.
        Accessory::StepBlock { .. } => Carry::Unknown,
        // It presses on the part from above; its foot stands beside it.
        Accessory::StrapClamp { .. } => Carry::Never,
        // It grips from the side; the part can sit on the floor of a nest,
        // when the nest is not cut right through.
        Accessory::SoftJaw { height, spec, .. } => match &spec.nest {
            Some(n) if height - n.depth > TOL => Carry::Top,
            _ => Carry::Never,
        },
        // Judged as chucks.
        Accessory::ThreeJawChuck(_) | Accessory::FourJawChuck(_) | Accessory::ColletChuck(_) => Carry::Never,
    }
}

/// The top of `t`, a fixture that carries on one, when it stands upright.
fn top_of(t: &Steel) -> Option<Top> {
    let plan = Plan::of(&t.at)?;
    let z = t.at.pos.z;
    let slab = t.outline.map(|f| vec![f]);
    if let Some(plate) = &t.def.plate.plate {
        return Some(Top { z: z + plate.top_z, plan, feet: slab? });
    }
    match t.def.accessory.as_ref()? {
        Accessory::Block { length, width, height } => {
            Some(Top { z: z + height, plan, feet: vec![(around(0.0, *length), around(0.0, *width))] })
        }
        Accessory::Parallels { height, thickness, length, spacing } => {
            let bar = |side: f64| (around(0.0, *length), around(side * 0.5 * (spacing + thickness), *thickness));
            Some(Top { z: z + height, plan, feet: vec![bar(-1.0), bar(1.0)] })
        }
        Accessory::SoftJaw { width, height, thickness, spec } => {
            let nest = spec.nest.as_ref()?;
            let ((x0, x1), (y0, y1)) = nest_box(nest);
            let foot = ((x0.max(-0.5 * width), x1.min(0.5 * width)), (y0.max(0.0), y1.min(*thickness)));
            Some(Top { z: z + height - nest.depth, plan, feet: vec![foot] })
        }
        _ => Some(Top { z: t.solid?.max.z, plan, feet: slab? }),
    }
}

/// The box of a nest in its jaw's frame, its clearance included.
fn nest_box(n: &Nest) -> Foot {
    let grow = |r: Range| (r.0 - n.clearance, r.1 + n.clearance);
    let (x, y) = match &n.shape {
        NestShape::Circle { diameter, centre } => (around(centre[0], *diameter), around(centre[1], *diameter)),
        NestShape::Outline { loops } => {
            let span = |k: usize| {
                let all = loops.iter().flatten().filter_map(|p| p.get(k).copied());
                all.fold((f64::INFINITY, f64::NEG_INFINITY), |o, v| (o.0.min(v), o.1.max(v)))
            };
            (span(0), span(1))
        }
    };
    (grow(x), grow(y))
}

/// Is this a fixture whose top the document knows?
pub(super) fn has_top(d: &FixtureDef) -> bool {
    carry(d) == Carry::Top
}

/// Do two fixtures lie over each other, seen from above?
fn over(a: &Steel, b: &Steel) -> bool {
    a.footprint().zip(b.footprint()).is_some_and(|((p, f), (q, g))| held_stock::overlap((&p, f), (&q, g)))
}

/// Is the held piece over the outline of `t`, and not under it?
pub(super) fn under_the_piece(s: &Scene, t: &Steel) -> bool {
    t.solid.is_some_and(|b| b.min.z < s.all.min.z - TOL) && t.footprint().is_some_and(|(plan, foot)| s.held.heights(&plan, foot).is_some())
}

/// The lowest Z of the piece over a top; `None` when it is beside it.
fn lowest_over(s: &Scene, top: &Top) -> Option<f64> {
    top.feet.iter().filter_map(|f| s.held.heights(&top.plan, *f)).map(|r| r.0).reduce(f64::min)
}

/// The known top of `t`, and the gap from it to the piece.
pub(super) fn gap_over_top(s: &Scene, t: &Steel) -> Option<(f64, f64)> {
    let top = top_of(t).filter(|_| has_top(&t.def))?;
    lowest_over(s, &top).map(|low| (top.z, low - top.z))
}

/// How high the steel of a fixture with an unknown top reaches right under the
/// piece: in its outline, and not over its lowest face there. `None`: it has no
/// steel there. A clamp has only its toe over the part, and its foot beside it.
/// A mesh that cannot be read (it is open) can reach to the top of its box.
fn steel_under(s: &Scene, t: &Steel) -> Option<f64> {
    let b = t.solid?;
    let Some(mesh) = &t.mesh else { return Some(b.max.z) };
    let mut budget = crate::fixture_carried::MESH_VISIT_BUDGET;
    let lows = s.held.lows(((b.min.x, b.max.x), (b.min.y, b.max.y)));
    let step = lows.len().div_ceil(4096).max(1);
    let mut reach: Option<f64> = None;
    for (x, y, low) in lows.iter().step_by(step) {
        let Some(steel) = mesh.steel_on_line(*x, *y, &mut budget) else { return Some(b.max.z) };
        for z in steel.iter().map(|z| z.1).filter(|z| *z <= low + s.held.tol) {
            reach = Some(reach.map_or(z, |r| r.max(z)));
        }
    }
    reach
}

/// Who carries the piece.
struct Carriers<'a> {
    /// Shown to carry it, or to stand under one that does.
    proven: Vec<&'a Steel>,
    /// Steel under it that the document cannot judge, and how high it reaches.
    perhaps: Vec<(&'a Steel, f64)>,
    /// The known tops under it, each with its gap.
    tops: Vec<(&'a Steel, f64)>,
    /// Tilted ones, and bars that stand past the part: they carry nothing.
    tilted: Vec<&'a Steel>,
    past: Vec<&'a Steel>,
}

/// The one answer to "who carries the piece". `holders`: the vises, chucks and
/// mod vises that have it; each keeps its own rule.
fn who_carries<'a>(s: &'a Scene, holders: &[&'a Steel]) -> Carriers<'a> {
    let mut c = Carriers { proven: holders.to_vec(), perhaps: Vec::new(), tops: Vec::new(), tilted: Vec::new(), past: Vec::new() };
    let held = |t: &Steel| holders.iter().any(|h| h.name == t.name || in_vise(t, h));
    for t in s.tagged.iter().filter(|t| !held(t) && under_the_piece(s, t)) {
        match carry(&t.def) {
            Carry::Never => continue,
            Carry::Unknown => {
                c.perhaps.extend(steel_under(s, t).map(|reach| (t, reach)));
                continue;
            }
            Carry::Top => {}
        }
        let Some(top) = top_of(t) else {
            c.tilted.push(t);
            continue;
        };
        match lowest_over(s, &top) {
            Some(low) => c.tops.push((t, low - top.z)),
            None => c.past.push(t),
        }
    }
    c.proven.extend(c.tops.iter().filter(|(_, gap)| gap.abs() <= s.held.tol).map(|(t, _)| *t));
    // Steel that ends under a known top cannot have the part before that top has.
    let top = c.tops.iter().filter(|(_, gap)| *gap > s.held.tol).filter_map(|(t, _)| top_of(t)).map(|t| t.z).reduce(f64::max);
    c.perhaps.retain(|(_, reach)| top.is_none_or(|top| *reach > top + TOL));
    // Down the stack: what a proven one stands on.
    while let Some(next) = s
        .tagged
        .iter()
        .find(|b| !c.proven.iter().any(|a| a.name == b.name) && c.proven.iter().any(|a| stands_on(a, b)))
    {
        c.proven.push(next);
    }
    c
}

/// The findings on the fixtures under the piece.
pub(super) fn judge(s: &Scene, holders: &[&Steel]) -> Vec<Finding> {
    let c = who_carries(s, holders);
    let low: Vec<String> = c
        .tops
        .iter()
        .filter(|(t, gap)| *gap > s.held.tol && !c.proven.iter().any(|p| p.name == t.name))
        .map(|(t, gap)| format!("'{}' by {gap:.3} mm", t.name))
        .collect();
    if let Some(first) = c.proven.first() {
        // Steel in the stock is wrong, whatever else carries the part.
        let sunk = c.tops.iter().filter(|(_, gap)| *gap < -s.held.tol).map(|(t, gap)| {
            let mut f = s.hold(&t.name);
            f.up = *gap;
            f.what = format!("the stock that '{}' leaves reaches {:.3} mm under its top", s.held.from, -gap);
            let mut to = t.at;
            to.pos.z += gap;
            f.steps.push(Step::Move(t.name.clone(), to));
            f
        });
        let line = sunk.chain(on_a_line(s, &c, holders)).collect::<Vec<_>>();
        if low.is_empty() {
            return line;
        }
        let what = format!(
            "the part touches it, and other fixtures under the part are lower: {}. Check which one carries the part: CamCraft does not check yet if the part tips",
            low.join(", ")
        );
        return std::iter::once(lower(s, first, what)).chain(line).collect();
    }
    if let Some((first, _)) = c.perhaps.first() {
        // Each cause has its own line, on its own fixture, with its own word: an
        // imported fixture has its line already.
        let unknown = c.perhaps.iter().filter(|(t, _)| !super::is_plain(&t.def)).filter_map(|(t, _)| {
            let f = s.unchecked(&t.name, "its seat is not checked: the document does not know its top, and no other fixture touches the part".into());
            super::unless_seen(f, s.word.as_ref(), t)
        });
        let below = c.tops.iter().filter(|(_, gap)| *gap > s.held.tol).filter_map(|(t, gap)| {
            let what = format!("it is {gap:.3} mm lower than the part. '{}' can carry the part, but the document does not know its top. Check both heights", first.name);
            let word = s.word.clone().map(|mut w| {
                w.at.push(*gap);
                w
            });
            super::unless_seen(lower(s, t, what), word.as_ref(), t)
        });
        return unknown.chain(below).collect();
    }
    if let (true, true, Some(t)) = (c.tops.is_empty(), c.tilted.is_empty(), c.past.first()) {
        let mut f = s.hold(&t.name);
        f.what = format!("the stock that '{}' leaves does not lie on it, and nothing else carries it", s.held.from);
        f.refusal = Some("it stands past the part: set it under the part".into());
        f.hang = Some(s.hang(Vec::new(), &c.past));
        return super::seen::unless_held(s, f, t, holders).into_iter().collect();
    }
    let Some(&(nearest, up)) = c.tops.iter().min_by(|a, b| a.1.total_cmp(&b.1)) else {
        return c
            .tilted
            .iter()
            .map(|t| {
                let mut f = s.hold(&t.name);
                f.what = "its seat cannot be judged: it is tilted, and no other fixture carries the part".into();
                f.refusal = Some("stand it upright, or give the setup its own stock".into());
                f
            })
            .collect();
    };
    let mut f = s.hold(&nearest.name);
    f.up = up;
    f.what = if up > 0.0 {
        format!("the stock that '{}' leaves starts {up:.3} mm over its top, and nothing else carries it", s.held.from)
    } else {
        format!("the stock that '{}' leaves reaches {:.3} mm under its top", s.held.from, -up)
    };
    // More than the earlier setups cut off under the part: a fixture is missing
    // there, and no plate is lifted off its base into its place.
    if up > (s.all.min.z - s.held.raw_low).max(LIFT) + TOL {
        f.refusal = Some(format!("it stands {up:.3} mm lower, more than was cut off under the part: place it by position"));
    }
    // The stack goes up as one; what is bolted to a plate goes with the plate.
    let names: Vec<&str> = c.tops.iter().map(|(t, _)| t.name.as_str()).collect();
    for (t, _) in &c.tops {
        if t.def.plate.mount.as_ref().is_some_and(|m| names.contains(&m.plate.as_str())) {
            continue;
        }
        let mut to = t.at;
        to.pos.z += up;
        f.steps.push(Step::Move(t.name.clone(), to));
    }
    if up > s.held.tol {
        let steel: Vec<&Steel> = c.tops.iter().map(|(t, _)| *t).collect();
        f.hang = Some(s.hang(c.tops.iter().map(|(_, gap)| *gap).collect(), &steel));
    }
    super::seen::unless_held(s, f, nearest, holders).into_iter().collect()
}

/// The part touches what carries it in a line only (a bar that lies on a
/// plate): it touches, and it rolls. Said, not held.
fn on_a_line(s: &Scene, c: &Carriers, holders: &[&Steel]) -> Option<Finding> {
    if !holders.is_empty() || !c.perhaps.is_empty() {
        return None;
    }
    let touching: Vec<&Steel> = c.tops.iter().filter(|(_, gap)| gap.abs() <= s.held.tol).map(|(t, _)| *t).collect();
    let first = touching.first()?;
    let seats: Vec<f64> = touching.iter().filter_map(|t| top_of(t)).map(|t| t.z).collect();
    if !s.held.on_a_line(&seats) {
        return None;
    }
    let mut f = s.unchecked(&first.name, "the part touches it in a line only, as a round bar does: it does not carry the part alone. Hold the part in a vise or in a V-block".into());
    f.kind = "fixture_carrier_line";
    Some(f)
}

fn lower(s: &Scene, t: &Steel, what: String) -> Finding {
    let mut f = s.unchecked(&t.name, what);
    f.kind = LOWER;
    f
}

/// Is `a` between the jaws of the vise `b`, inside its box?
fn in_vise(a: &Steel, b: &Steel) -> bool {
    let (Some(p), Some(q)) = (a.solid, b.solid) else { return false };
    b.def.vise.is_some() && over(a, b) && p.min.z >= q.min.z && p.min.z < q.max.z
}

/// Does `a` stand on `b`: its underside at the top of `b`, or in a vise?
fn stands_on(a: &Steel, b: &Steel) -> bool {
    let (Some(p), Some(q)) = (a.solid, b.solid) else { return false };
    let top = if has_top(&b.def) { top_of(b).map_or(q.max.z, |t| t.z) } else { q.max.z };
    in_vise(a, b) || (over(a, b) && (p.min.z - top).abs() <= TOL)
}

/// One warning for a setup in which a vise, or a carrier under the piece,
/// stands on nothing and has another fixture below it with a gap: on the
/// machine it stands on that one, which is then higher than the checks read.
/// Said, not judged.
pub(super) fn stack(s: &Scene) -> Option<Finding> {
    let upper = s.tagged.iter().filter(|t| t.def.vise.is_some() || (has_top(&t.def) && under_the_piece(s, t)));
    let floats = |t: &&Steel| !s.tagged.iter().any(|o| o.name != t.name && stands_on(t, o));
    let (t, low, gap) = upper.filter(floats).find_map(|t| {
        let a = t.solid?;
        s.tagged
            .iter()
            .filter(|o| o.name != t.name)
            .filter_map(|o| o.solid.filter(|_| over(t, o)).map(|b| (o, a.min.z - b.max.z)))
            .filter(|(_, gap)| *gap > TOL)
            .min_by(|x, y| x.1.total_cmp(&y.1))
            .map(|(o, gap)| (t, o, gap))
    })?;
    let mut f = s.unchecked(
        &t.name,
        format!(
            "check the heights of the fixtures that stand on each other: CamCraft does not check them yet (it stands {gap:.3} mm over '{}')",
            low.name
        ),
    );
    f.kind = "fixture_stack_not_checked";
    Some(f)
}
