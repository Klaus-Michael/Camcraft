//! Where a built-in vise meets the machined stock of a later setup (#8305):
//! the box that its jaws close on and that its floor, or the parallels in
//! it, carry. The fits (`vise_fit`, `commands::accessory`) and the check of
//! a placed vise (`seat_check`) read the same figures here.
//!
//! Provenance: our own geometry over `held_stock` and the vise frame of
//! `vise`; parallels stand against the jaws and carry the part on their
//! tops, as machine-tool handbooks show it.

use crate::geometry::{Aabb, IDENTITY_Q, Point3};
use crate::held_stock::{ALL, Foot, Held, Plan, Range, TOL, boxed};
use crate::schema::Location;
use crate::vise::{ViseParams, ViseStyle};

pub(crate) fn around(c: f64, width: f64) -> Range {
    (c - 0.5 * width, c + 0.5 * width)
}

/// The upright frame at the world origin, turned by `q` quarters.
fn quarter(q: u8) -> Plan {
    let s = std::f64::consts::FRAC_1_SQRT_2;
    let rot = match q % 4 {
        0 => IDENTITY_Q,
        1 => [0.0, 0.0, s, s],
        2 => [0.0, 0.0, 1.0, 0.0],
        _ => [0.0, 0.0, -s, s],
    };
    Plan::of(&Location { pos: Point3::ZERO, rot }).unwrap_or(Plan::WORLD)
}

/// How far the jaws reach over the frame's origin: the floor, or the ledge
/// of a grip jaw.
#[must_use]
pub fn jaw_reach(p: &ViseParams) -> f64 {
    p.jaw_height - p.seat_height()
}

/// The faces of the jaws across the vise's own frame.
#[must_use]
pub fn jaws(p: &ViseParams) -> Range {
    match p.style {
        ViseStyle::Standard => (-p.opening, 0.0),
        ViseStyle::SelfCentering(_) => (-0.5 * p.opening, 0.5 * p.opening),
    }
}

/// `p` closed on the faces `on` across its frame at `at`, and where that
/// frame then stands: its fixed jaw, or its middle, goes to them.
#[must_use]
pub fn closed_on(p: &ViseParams, plan: &Plan, at: &Location, on: Range) -> (ViseParams, Location) {
    let shift = match p.style {
        ViseStyle::Standard => on.1,
        ViseStyle::SelfCentering(_) => 0.5 * (on.0 + on.1),
    };
    let (x, y) = plan.world(0.0, shift);
    (p.with_opening(on.1 - on.0), Location { pos: Point3::new(x, y, at.pos.z), rot: at.rot })
}

/// Two parallels against the faces of the jaws.
#[derive(Clone, Copy, Debug)]
pub struct Rails {
    pub thickness: f64,
    pub length: f64,
    /// Their middle along the jaws.
    pub along: f64,
}

impl Rails {
    pub(crate) fn feet(self, jaws: Range) -> [(Range, Range); 2] {
        let along = around(self.along, self.length);
        [(along, (jaws.0, jaws.0 + self.thickness)), (along, (jaws.1 - self.thickness, jaws.1))]
    }

    /// The lowest Z that the pair touches first.
    #[must_use]
    pub fn lowest(self, h: &Held, plan: &Plan, jaws: Range) -> Option<f64> {
        self.feet(jaws).iter().filter_map(|f| h.heights(plan, *f)).map(|r| r.0).reduce(f64::min)
    }

    /// The Z at which the part lies flat on both parallels, or why not.
    ///
    /// # Errors
    /// It does not reach over both, stands at two heights, or tips.
    pub fn seat(self, h: &Held, plan: &Plan, jaws: Range, also: &[(Plan, Foot)]) -> Result<f64, String> {
        let feet = self.feet(jaws);
        let [Some(a), Some(b)] = feet.map(|f| h.heights(plan, f).map(|r| r.0)) else {
            return Err(format!("what '{}' leaves does not reach over both parallels", h.from));
        };
        if (a - b).abs() > TOL {
            return Err(format!(
                "what '{}' leaves is not flat over the parallels: Z {a:.3} mm over one and Z {b:.3} mm over the other",
                h.from
            ));
        }
        flat(h, a.min(b), feet.map(|f| (*plan, f)).into_iter().chain(also.iter().copied()).collect())
    }
}

/// `seat`, when the part lies flat there on `feet`.
pub(crate) fn flat(h: &Held, seat: f64, feet: Vec<(Plan, Foot)>) -> Result<f64, String> {
    if h.steady(seat, &feet) {
        return Ok(seat);
    }
    Err(format!(
        "what '{}' leaves does not lie flat: at its lowest face (Z {seat:.3} mm) its weight is not over what touches the vise, so the part tips",
        h.from
    ))
}

/// The Z at which the part lies flat on the floor of vise `p`, between its
/// jaws at `on`, or why not. `also`: the floors of other vises that it lies
/// on at the same time.
///
/// # Errors
/// Nothing of it is over the floor, or it tips.
pub fn floor_seat(h: &Held, p: &ViseParams, plan: &Plan, along: f64, on: Range, also: &[(Plan, Foot)]) -> Result<f64, String> {
    let foot = (around(along, p.width), on);
    let seat = h.heights(plan, foot).map(|r| r.0).ok_or_else(|| nothing(h))?;
    flat(h, seat, std::iter::once((*plan, foot)).chain(also.iter().copied()).collect())
}

fn nothing(h: &Held) -> String {
    format!("nothing of what '{}' leaves stands between the jaws", h.from)
}

/// The box that vise `p` turned by `q` quarters closes on, standing under
/// the lowest face of `h` and centred on it along the jaws.
///
/// # Errors
/// Nothing stands between the jaws, or the part does not lie flat.
pub fn on_floor(h: &Held, p: &ViseParams, q: u8) -> Result<Aabb, String> {
    let (all, plan) = (h.whole()?, quarter(q));
    let along = plan.local(0.5 * (all.min.x + all.max.x), 0.5 * (all.min.y + all.max.y)).0;
    let low = h.heights(&plan, (around(along, p.width), ALL)).ok_or_else(|| nothing(h))?.0;
    let on = h.faces(&plan, (low, low + jaw_reach(p)), around(along, p.jaw_width))?.ok_or_else(|| nothing(h))?;
    let seat = floor_seat(h, p, &plan, along, on, &[])?;
    Ok(turned_box(&all, q, on, seat))
}

/// `all` with the faces `on` across a frame turned by `q`, standing at `seat`.
fn turned_box(all: &Aabb, q: u8, on: Range, seat: f64) -> Aabb {
    let (x, y) = match q % 4 {
        0 => ((all.min.x, all.max.x), on),
        1 => ((-on.1, -on.0), (all.min.y, all.max.y)),
        2 => ((all.min.x, all.max.x), (-on.1, -on.0)),
        _ => (on, (all.min.y, all.max.y)),
    };
    boxed(x, y, (seat, all.max.z))
}

/// The box, in the vise's own frame, that the jaws of vise `p` standing at
/// `pose` close on.
///
/// # Errors
/// The vise is tilted, or nothing stands between its jaws.
pub fn as_it_stands(h: &Held, p: &ViseParams, pose: &Location) -> Result<Aabb, String> {
    let plan = Plan::of(pose).ok_or("the vise is tilted: type the jaw opening")?;
    let along = around(0.0, p.jaw_width);
    let on = h.faces(&plan, (pose.pos.z, pose.pos.z + jaw_reach(p)), along)?.ok_or_else(|| nothing(h))?;
    Ok(boxed(along, on, (0.0, jaw_reach(p))))
}

/// Vise `p` at `pose` closed on what stands between its jaws once `rails`
/// lift the part so that its top is `above` mm over them, and the box that
/// then lies on the pair. The vise keeps its place along the jaws.
///
/// # Errors
/// The vise is tilted, the jaws do not reach the part, or it does not lie
/// flat on both parallels.
pub fn on_parallels(h: &Held, p: &ViseParams, pose: &Location, rails: Rails, above: f64) -> Result<(Aabb, ViseParams, Location), String> {
    let plan = Plan::of(pose).ok_or("the vise is tilted")?;
    let all = h.whole()?;
    let on = h
        .faces(&plan, (all.min.z, all.max.z - above), around(0.0, p.jaw_width))?
        .ok_or_else(|| format!("with its top {above:.3} mm over the jaws, what '{}' leaves is not between them", h.from))?;
    let seat = rails.seat(h, &plan, on, &[])?;
    let (closed, at) = closed_on(p, &plan, pose, on);
    closed.check()?;
    Ok((boxed((all.min.x, all.max.x), (all.min.y, all.max.y), (seat, all.max.z)), closed, at))
}
