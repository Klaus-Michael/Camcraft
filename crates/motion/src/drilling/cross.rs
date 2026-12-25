//! Radial (cross) drilling on the turned solid (M5.2 F2): the live
//! tooling's cycle, plunged from a turret station along X or Y
//! toward the spindle axis. The moves state their tool pose through
//! `cl`'s existing axis machinery (the multiaxis contour law), so
//! verification reads the path's own truth - and the truth is a
//! horizontal chain the vertical height field cannot judge: the
//! kernel's caller verifies it in `Mode::Radial`, whose doctrine
//! (stands (a),(b),(c),(c3) down to the construction law, reads
//! (d)'s rapids as a solid against the raw stock - #79 - and keeps
//! the fixture laws) is stated where the mode lives. There is no
//! canned `Cycle` record for a radial hole yet: the chain is the
//! single truth until the post learns G8x-style radial vocabulary.
//! A value that the chain cannot state (a dwell) is refused (#4756).
//!
//! Provenance: cycle semantics (drill, chip-break peck, deep full-
//! retract march, through-hole exit allowance) follow the public
//! RS-274 / ISO 6983 vocabulary, shared with `cycle.rs`; the
//! traverse law - every rapid between holes running OUTSIDE the
//! stock's radius by at least the cutter's own rim, and a station
//! change inflating the hop plane so the chord's closest approach
//! (never merely the endpoints) clears the bar - is ours, from the
//! law that a bar's face is curved and a chord over it dives into
//! steel; stage G's opposite-station travel - retract axially,
//! index, swing above the bar's end face - follows the same law
//! pushed to the one pair of stations no hop radius can save.

use super::cross_travel::{along, detour, plunge_axis, rapid, start_d, traverse_s};
use super::cylinder::coord;
use super::hole::{auto_kind, peck_step, through_tip_run, BreakThroughFrom, CrossHole, CycleChoice, CHIP_BREAK, SPOT_DEPTH};

use crate::cl::{lattice, CycleKind, MoveKind, PathBuilder, Toolpath};
use crate::geometry::Point3;
use crate::machining2d::GenError;
use crate::tools::Tool;

/// Everything the radial generator needs. The heights are
/// STANDOFFS above the mouth (a curved face has no one Z plane to
/// name), except `stock_r`: the stock's own maximum radial extent,
/// which is what makes a traverse safe between holes that open at
/// different places on the cylinder.
pub struct CrossParams<'a> {
    /// Radial clearance above the stock: where the tool stands
    /// between holes and at the path's ends.
    pub clearance_d: f64,
    /// Feed entry: this far out along the plunge axis from the
    /// hole's own mouth.
    pub r_d: f64,
    /// Retract plane between holes (a standoff); `None` retracts
    /// to the clearance plane.
    pub hop_d: Option<f64>,
    /// Depth override: an absolute coordinate plane on the plunge
    /// axis (the `bottom_z` mirror); `None` uses each hole's floor
    /// (plus the exit allowance past a through hole's far wall).
    pub bottom_d: Option<f64>,
    pub cycle: CycleChoice,
    /// Depth per peck; `<= 0` lets the Auto law pick.
    pub peck: f64,
    /// Seconds at the bottom. The radial chain cannot state a dwell
    /// (no `Cycle` record, no dwell move), so a value above 0 is
    /// refused by name (#4756).
    pub dwell: f64,
    pub feed: f64,
    pub plunge_feed: f64,
    /// Max radial extent of the stock (bar radius for a centered
    /// turned body; the mesh's max of x,y over vertices).
    pub stock_r: f64,
    /// The stock's Z top (the mesh's max of z over vertices). Known,
    /// it lets opposite stations travel by the axial DETOUR (M5.2
    /// G): lift on one station's column, swing above the end face,
    /// descend on the other's. Unknown (`None`), a 180° pair refuses
    /// as it did in F2 - no detour can be proven clear of a bar
    /// whose height is a guess.
    pub stock_z_max: Option<f64>,
    pub tool: &'a Tool,
    pub holes: &'a [CrossHole],
    /// How far past a through hole's far wall the break-through runs, and
    /// the point of the drill that it is measured from: the mill kernel's
    /// rule ([`through_tip_run`], #4757).
    pub through_clear: f64,
    pub break_through_from: BreakThroughFrom,
}

/// Machine a list of cross-drilled holes: one pose-tagged chain,
/// every rapid running clear of the stock's radius, every cut
/// along the hole's own axis. Nonsense in, `GenError` out; a
/// silent wrong answer never leaves this function (Prime
/// Directive - a radial path that cannot be proven clear refuses
/// by name instead).
pub fn cross_drill(p: &CrossParams) -> Result<Toolpath, GenError> {
    cross_drill_inner(p, true)
}

/// [`cross_drill`] for callers that already moved each hole's mouth to
/// a non-cylindrical or stepped stock mesh and prove every rapid clear
/// against that mesh afterwards (`cross_spindle` + `cross_stock`).
pub fn cross_drill_with_mesh_entry(p: &CrossParams) -> Result<Toolpath, GenError> {
    cross_drill_inner(p, false)
}

fn check_entry_rapid(h: &CrossHole, entry: Point3, stock_r: f64, d: f64) -> Result<(), GenError> {
    let a = plunge_axis(h.dir).unwrap_or(2);
    let dcomp = coord(h.dir, a);
    let oc = coord(h.origin, a);
    let side = if oc < 0.0 {
        -1.0
    } else if oc > 0.0 {
        1.0
    } else {
        -dcomp.signum()
    };
    let along_c = coord(entry, a);
    let perp_c = coord(entry, 1 - a);
    let edge_r = along_c.hypot((perp_c.abs() - 0.5 * d).max(0.0));
    if !edge_r.is_finite() || side * along_c <= 0.0 || edge_r < stock_r - 1e-6 {
        return Err(GenError::invalid_at(
            format!(
                "cross hole at ({}, {}, {}): feed-entry rapid reaches radius {edge_r:.3}, \
                 inside stock radius {stock_r} - raise r_d or clearance",
                h.origin.x, h.origin.y, h.origin.z
            ),
            h.origin,
        ));
    }
    Ok(())
}

fn cross_drill_inner(p: &CrossParams, check_entry_clear: bool) -> Result<Toolpath, GenError> {
    let d = p.tool.diameter;
    if !(d.is_finite() && d > 0.0)
        || !p.clearance_d.is_finite()
        || p.clearance_d < 0.0
        || !p.r_d.is_finite()
        || p.r_d <= 0.0
        || p.hop_d.is_some_and(|z| !z.is_finite())
        || p.bottom_d.is_some_and(|z| !z.is_finite())
        || !p.stock_r.is_finite()
        || p.stock_r <= 0.0
    {
        return Err(GenError::Invalid("cross-drill tool or heights not usable".into()));
    }
    if p.holes.is_empty() {
        return Err(GenError::Empty("no cross holes to drill".into()));
    }
    if !p.holes.iter().all(|h| h.is_usable()) {
        return Err(GenError::Invalid("malformed cross hole list".into()));
    }
    for h in p.holes {
        let at = |msg: String| GenError::invalid_at(msg, h.origin); // #677: marks the mouth
        match plunge_axis(h.dir) {
            None => {
                return Err(at(format!(
                    "cross hole at ({}, {}, {}) plunges along ({}, {}, {}): only axis-aligned live tooling (M5.2 v1)",
                    h.origin.x, h.origin.y, h.origin.z, h.dir.x, h.dir.y, h.dir.z
                )));
            }
            Some(2) => {
                return Err(at(format!(
                    "cross hole at ({}, {}, {}) plunges along Z: this cycle plunges radially - the mill-side drill owns Z",
                    h.origin.x, h.origin.y, h.origin.z
                )));
            }
            _ => {}
        }
    }
    if !(p.peck.is_finite() && p.feed.is_finite() && p.plunge_feed.is_finite() && p.dwell.is_finite() && p.dwell >= 0.0) {
        return Err(GenError::Invalid("cycle parameters not usable".into()));
    }
    if p.dwell > 0.0 {
        return Err(GenError::Invalid(format!(
            "a radial (cross) hole cannot dwell: its chain has no cycle record and no dwell move to post the {} s dwell from - set the dwell to 0",
            p.dwell
        )));
    }
    if !(p.through_clear.is_finite() && p.through_clear >= 0.0) {
        return Err(GenError::Invalid("the through-hole break-through must be zero or positive".into()));
    }
    if p.stock_z_max.is_some_and(|z| !z.is_finite()) {
        return Err(GenError::Invalid("cross-drill stock Z top not usable".into()));
    }
    if matches!(p.cycle, CycleChoice::Tap | CycleChoice::FloatingTap | CycleChoice::ChipBreakTap | CycleChoice::Bore | CycleChoice::BackBore | CycleChoice::Ream | CycleChoice::FineBore { .. } | CycleChoice::SpotTo { .. }) {
        return Err(GenError::Invalid(
            "radial tapping, boring, reaming and spotting to a diameter are not this cycle's word (M5.2 v1)".into(),
        ));
    }

    // Snap once; every move reads these numbers.
    let hs: Vec<CrossHole> = p
        .holes
        .iter()
        .map(|h| CrossHole {
            origin: Point3::new(lattice(h.origin.x), lattice(h.origin.y), lattice(h.origin.z)),
            dir: h.dir,
            radius: lattice(h.radius),
            entry_d: 0.0,
            floor_d: lattice(h.floor_d),
            through: h.through,
        })
        .collect();

    // #4757: the mill kernel's through rule - the stated clearance, and
    // the drill point when it is measured from the full diameter.
    let tip_run = if hs.iter().any(|h| h.through) {
        through_tip_run(p.tool, p.cycle, p.through_clear, p.break_through_from)?
    } else {
        0.0
    };

    // Absolute standoffs on the plunge coordinates: the traverse
    // planes sit OUTSIDE the stock's radius BY AT LEAST THE TOOL
    // RADIUS - a station's hop point is clear only if the cutter's
    // own rim, trailing the tip toward the station, misses the
    // bar's face too - and a station CHANGE inflates that plane
    // further (see `traverse_s`), so no chord between two hop
    // points can dive into the bar's face.
    let margin = p.r_d.max(0.5 * d + 0.1);
    let end_s = p.stock_r + p.clearance_d.max(margin);
    let hop_s = p.stock_r + p.hop_d.unwrap_or(p.clearance_d).max(margin);
    let mut b = PathBuilder::new(along(&hs[0], start_d(&hs[0], end_s)));
    for (i, h) in hs.iter().enumerate() {
        if i > 0 {
            // The travel rapid rides the OLD station's pose: the
            // tool swings to the new station after it arrives -
            // except on the detour, where the index happens above
            // the bar's end face (stage G).
            match traverse_s(&hs[i - 1], h, hop_s) {
                Some(s) => rapid(&mut b, along(h, start_d(h, s))),
                None => {
                    let z_top = p.stock_z_max.map(|z| z + p.clearance_d.max(margin));
                    let Some(z_top) = z_top else {
                        return Err(GenError::Invalid(format!(
                            "cross holes {} and {} stand on opposite stations: a straight traverse would cross the spindle, and the stock Z top is unknown so the over-the-end-face detour cannot be proven clear (M5.2 G)",
                            i - 1,
                            i
                        )));
                    };
                    detour(&mut b, &hs[i - 1], h, hop_s, z_top);
                }
            }
        }
        // The pose tag states the tool's axis from tip toward
        // shank (the CL law `moves.rs` records) - the live tool
        // plunges ALONG `dir`, so its shank stands BEHIND the tip,
        // on the negated side. The station hop's rapids ride the
        // previous hole's pose, so this sign is what makes the
        // traverse leave the way the tool came in.
        b.set_axis(Some([-h.dir.x, -h.dir.y, -h.dir.z]));
        let entry = along(h, p.r_d);
        if check_entry_clear {
            check_entry_rapid(h, entry, p.stock_r, d)?;
        }
        rapid(&mut b, entry);
        let floor_bottom = h.floor_d - if h.through { tip_run } else { 0.0 };
        // In d-space the entry plane is d = 0 (the mouth; `r_d` is
        // only where the rapids stop outside), so the dimple law
        // reads -SPOT_DEPTH, and a bottom at or above 0 cuts air.
        let bottom = match p.bottom_d {
            Some(s) => start_d(h, s),
            None if super::spots(p.cycle, p.tool.kind) => (-SPOT_DEPTH).max(h.floor_d),
            None => floor_bottom,
        };
        if !bottom.is_finite() || bottom >= 0.0 {
            return Err(GenError::invalid_at(
                format!("cross hole at ({}, {}, {}) bottoms at {bottom}, above its entry", h.origin.x, h.origin.y, h.origin.z),
                h.origin,
            ));
        }
        // #2443: the depth in material - from the raw stock's surface over
        // the mouth (`stock_r` along the column), never past the R standoff:
        // the air outside the stock is not depth, the stock over the part is.
        let depth = start_d(h, p.stock_r).clamp(0.0, p.r_d) - bottom;
        let kind = match p.cycle {
            CycleChoice::Auto => auto_kind(p.tool.kind, depth, d),
            CycleChoice::Spot => CycleKind::Spot,
            CycleChoice::Drill => CycleKind::Drill,
            CycleChoice::Peck => CycleKind::Peck,
            CycleChoice::Deep => CycleKind::Deep,
            _ => unreachable!("rejected by the v1 cycle door above"),
        };
        if matches!(kind, CycleKind::Tap | CycleKind::FloatingTap | CycleKind::Bore | CycleKind::BackBore | CycleKind::Ream | CycleKind::FineBore) {
            return Err(GenError::Invalid(format!(
                "a {:?} cycle is not radial-capable (M5.2 v1)",
                kind
            )));
        }
        super::spot_cone::cone_refusal(p.tool, kind, depth, h.origin)?;
        super::cycle::refuse_solid_cycle(p.tool, kind, h.origin)?;
        super::pilot::refuse_on_cross(p.tool, h.origin)?;
        match kind {
            CycleKind::Spot | CycleKind::Drill => {
                b.push(MoveKind::Plunge, along(h, bottom), Some(p.plunge_feed));
                rapid(&mut b, along(h, p.r_d));
            }
            CycleKind::Peck | CycleKind::Deep => {
                let step = peck_step(p.peck, kind, d);
                // The pecks run from the R standoff: the budget reads the full travel.
                let travel = p.r_d - bottom;
                if !(step.is_finite() && step > 0.0 && travel.is_finite()) || travel / step > 4096.0 {
                    return Err(GenError::Invalid("peck plan unusable".into()));
                }
                let mut t = (p.r_d - step).max(bottom);
                loop {
                    b.push(MoveKind::Plunge, along(h, t), Some(p.plunge_feed));
                    if t <= bottom {
                        break;
                    }
                    let up = if kind == CycleKind::Peck {
                        (t + CHIP_BREAK).min(p.r_d)
                    } else {
                        p.r_d
                    };
                    rapid(&mut b, along(h, up));
                    let next = (t - step).max(bottom);
                    if next >= t {
                        return Err(GenError::Invalid("peck plan unusable: a peck makes no progress".into()));
                    }
                    t = next;
                }
                rapid(&mut b, along(h, p.r_d));
            }
            _ => {}
        }
        if i + 1 < hs.len() {
            // Lift to the (station-pair inflated) hop plane before
            // the turret indexes to the next hole. An opposite pair
            // has no inflation factor - stand on the plain plane;
            // the next round's traverse branch takes the axial
            // detour, or refuses if the bar's Z top is unknown.
            let s = traverse_s(h, &hs[i + 1], hop_s).unwrap_or(hop_s);
            rapid(&mut b, along(h, start_d(h, s)));
        }
    }
    let last = hs[hs.len() - 1];
    rapid(&mut b, along(&last, start_d(&last, end_s)));
    let t = b.finish();
    if !t.is_chained() || !t.all_finite() {
        return Err(GenError::Invalid("cross-drill chain self-check failed".into()));
    }
    Ok(t)
}

