//! What lifts the part between the jaws of a vise (#8305, `seat_check`): a pair
//! of parallels, or a block under it. The part lies on the highest ones.
//! Provenance: our own geometry over `vise_grip`; a block in place of parallels
//! is plain shop practice.

use super::{Scene, Steel};
use crate::accessory::Accessory;
use crate::held_stock::{Foot, Held, Plan, Range, TOL};
use crate::vise::ViseParams;
use crate::vise_grip::{self, Rails, around};

/// Parallels or a block between the jaws of a vise.
pub(super) struct Shim<'a> {
    pub(super) steel: &'a Steel,
    pub(super) height: f64,
    /// How far it stands over the vise floor.
    pub(super) over: f64,
    pub(super) kind: Kind,
}

pub(super) enum Kind {
    /// `along`: do they run along the jaws?
    Bars { rails: Rails, spacing: f64, along: bool },
    Block { plan: Plan, foot: Foot },
}

impl Shim<'_> {
    /// Where the part lies on it, with the jaws of the vise on `plan` at `on`.
    fn feet(&self, plan: &Plan, on: Range) -> Vec<(Plan, Foot)> {
        match &self.kind {
            Kind::Bars { rails, .. } => rails.feet(on).iter().map(|f| (*plan, *f)).collect(),
            Kind::Block { plan, foot } => vec![(*plan, *foot)],
        }
    }

    /// Bars that run across the jaws.
    pub(super) fn across(&self) -> bool {
        matches!(self.kind, Kind::Bars { along: false, .. })
    }

    /// "the block 'B' is 2.000 mm off its floor"
    pub(super) fn off_the_floor(&self) -> String {
        let are = if matches!(self.kind, Kind::Bars { .. }) { "are" } else { "is" };
        format!("the {} '{}' {are} {:.3} mm off its floor", self.word(), self.steel.name, self.over.abs())
    }

    pub(super) fn word(&self) -> &'static str {
        if matches!(self.kind, Kind::Bars { .. }) { "parallels" } else { "block" }
    }

    /// Its sizes, for the word that the part hangs.
    pub(super) fn sizes(&self) -> [f64; 4] {
        match &self.kind {
            Kind::Bars { rails, spacing, .. } => [self.height, *spacing, rails.thickness, rails.length],
            Kind::Block { foot, .. } => [self.height, 0.0, foot.1.1 - foot.1.0, foot.0.1 - foot.0.0],
        }
    }
}

/// The parallels between the jaws of the vise `v` that stands on `plan`, and
/// the blocks there with the part over them.
pub(super) fn between<'a>(s: &'a Scene, v: &Steel, p: &ViseParams, plan: &Plan) -> Vec<Shim<'a>> {
    let jaws = vise_grip::jaws(p);
    s.tagged
        .iter()
        .filter_map(|o| {
            let own = Plan::of(&o.at);
            let (height, length, kind) = match *o.def.accessory.as_ref()? {
                Accessory::Parallels { height, thickness, length, spacing } => {
                    let rails = Rails { thickness, length, along: plan.local(o.at.pos.x, o.at.pos.y).0 };
                    (height, length, Kind::Bars { rails, spacing, along: own.is_some_and(|q| q.parallel_to(plan)) })
                }
                Accessory::Block { length, width, height } => {
                    let (plan, foot) = (own?, (around(0.0, length), around(0.0, width)));
                    s.held.heights(&plan, foot)?;
                    (height, length, Kind::Block { plan, foot })
                }
                _ => return None,
            };
            let (along, across) = plan.local(o.at.pos.x, o.at.pos.y);
            let inside = across > jaws.0 && across < jaws.1 && along.abs() < 0.5 * (p.width + length);
            let over = o.at.pos.z - v.at.pos.z;
            // Under the vise, or over the part, they are not in it.
            let level = over > -p.base_height && over < p.jaw_height + (s.all.max.z - s.all.min.z);
            (inside && level).then_some(Shim { steel: o, height, over, kind })
        })
        .collect()
}

/// The highest ones: the part lies on these.
pub(super) fn highest<'s, 'a>(all: &'s [Shim<'a>]) -> Vec<&'s Shim<'a>> {
    let top = all.iter().map(|t| t.height).fold(0.0, f64::max);
    all.iter().filter(|t| top - t.height <= TOL).collect()
}

/// The lowest Z of the part over `on_top`, with the jaws at `on`.
pub(super) fn lowest(h: &Held, on_top: &[&Shim], plan: &Plan, on: Range) -> Option<f64> {
    on_top.iter().flat_map(|t| t.feet(plan, on)).filter_map(|(q, f)| h.heights(&q, f)).map(|r| r.0).reduce(f64::min)
}

/// Does the part lie flat on `on_top`, and on `also` at the same time?
///
/// # Errors
/// It does not reach over both parallels, or it tips.
pub(super) fn seat(h: &Held, on_top: &[&Shim], plan: &Plan, on: Range, also: &[(Plan, Foot)]) -> Result<f64, String> {
    if on_top.iter().any(|t| t.across()) {
        return Err("the parallels do not run along the jaws: place them again".into());
    }
    let feet = |skip: usize| on_top.iter().enumerate().filter(move |(k, _)| *k != skip).flat_map(|(_, t)| t.feet(plan, on));
    for (k, t) in on_top.iter().enumerate() {
        if let Kind::Bars { rails, .. } = &t.kind {
            let more: Vec<(Plan, Foot)> = feet(k).chain(also.iter().copied()).collect();
            return rails.seat(h, plan, on, &more);
        }
    }
    let low = lowest(h, on_top, plan, on).ok_or("nothing of the part stands over the block")?;
    vise_grip::flat(h, low, feet(usize::MAX).chain(also.iter().copied()).collect())
}
