//! #6138 (the 2D twin of #3671): the one start plane of a lower level's
//! entry after a lift - the floor of the level above plus the plunge
//! height, never above the plane the tool came down from - and the one
//! stand-in where the arm from there crosses an earlier move or does not
//! fit: fed straight down to the floor above first, named. Used by the
//! pocket ladder, the contour's wall ramp and its bore side alike.
//! Provenance: the plunge-height rule of published CAM practice (rapid to
//! a height over the material, then feed) and the verifier's own Crossing
//! law; no vendor material consulted.

use crate::cl::{MoveKind, PathBuilder};
use crate::geo2d::Point2;
use crate::geometry::Point3;

use super::descent::{Cuts, Descent, Lvl};
use super::levels::Motion;

/// The note of the stand-in, one text for every 2D entry.
pub(super) const LIFTED_CROSS_NOTE: &str = "entry: a descent from the plunge height over the level above \
     crosses an earlier entry or does not fit - fed straight down to the level above first";

/// The plane a lower level's descent starts from after a lift to `tz`:
/// `prev_z + plunge_height`, never above `tz`. The tool that stays on the
/// floor (`tz` at or under `prev_z`) or a zero plunge height starts at
/// `prev_z`.
pub(super) fn lifted_from(prev_z: f64, tz: f64, plunge_height: f64) -> f64 {
    if tz > prev_z && plunge_height.is_finite() && plunge_height > 0.0 { (prev_z + plunge_height).min(tz) } else { prev_z }
}

/// The start of a lower level's ramp to depth after a lift to `tz`: over
/// the top of the cut by the plunge height, never above `tz` and never
/// under `prev_z`.
pub(super) fn lifted_ramp_top(top_z: f64, plunge_height: f64, prev_z: f64, tz: f64) -> f64 {
    (top_z + plunge_height).min(tz.max(prev_z)).max(prev_z)
}

/// Safe traverse plane over carried stock (`entry_top + plunge_height`,
/// capped at `clearance_z`), never below `plane` (#8810).
pub(super) fn carried_hop(entry_top: f64, plunge_height: f64, clearance_z: f64, plane: f64) -> f64 {
    if entry_top > plane {
        (entry_top + plunge_height.max(0.0)).min(clearance_z).max(plane)
    } else {
        plane
    }
}

/// [`carried_hop`] for a [`Motion`] envelope (`material_top` over `hop_z`).
pub(super) fn motion_hop(m: &Motion) -> f64 {
    match m.links.approach.material_top {
        Some(top) if top.is_finite() => carried_hop(top, m.links.approach.plunge_height, m.clearance_z, m.hop_z),
        _ => m.hop_z,
    }
}

/// Do the moves posted on `t` after `n0` cross a move of `prior`?
pub(super) fn crosses_prior(t: &PathBuilder, n0: usize, prior: &PathBuilder) -> bool {
    t.moves().get(n0..).is_none_or(|new| super::arc_cross::moves_cross_prior(new, prior.moves()))
}

/// The straight feed of the stand-in: over `at` at `tz`, a rapid down to
/// `from`, then the plunge feed down to `prev_z` (the floor above). Never
/// a rapid under `from`.
pub(super) fn feed_to_floor(b: &mut PathBuilder, at: Point2, tz: f64, from: f64, prev_z: f64, feed: f64) {
    b.note_once(LIFTED_CROSS_NOTE);
    let cur = b.at();
    if cur.x != at.x || cur.y != at.y {
        b.push(MoveKind::Rapid, Point3::new(at.x, at.y, tz), None);
    }
    b.push(MoveKind::Rapid, Point3::new(at.x, at.y, from), None);
    b.push(MoveKind::Plunge, Point3::new(at.x, at.y, prev_z), Some(feed));
}

/// #6797: post the descent `d` from the plane the tool stays on. Where the
/// descent first climbs straight up from there (a ramp to depth starts over
/// the top of the cut), the fed lift `up` that the level held back is fed
/// before that climb: a ring with no room is never left by a rapid.
pub(super) fn push_held(b: &mut PathBuilder, up: Option<(f64, f64)>, d: &Descent, l: &Lvl, z: f64, tz: f64, m: &Motion) -> Cuts {
    if up.is_some() {
        let cur = b.at();
        let mut t = b.clone();
        super::descent::push(&mut t, d, l, z, tz, m);
        let climb = t
            .moves()
            .get(b.moves_len()..)
            .unwrap_or_default()
            .iter()
            .take_while(|mv| mv.to.x == cur.x && mv.to.y == cur.y && mv.to.z > cur.z + 1e-9)
            .map(|mv| mv.to.z)
            .reduce(f64::max);
        if let Some(top) = climb {
            crate::fed_retract::feed_up(b, up, top);
        }
    }
    super::descent::push(b, d, l, z, tz, m)
}

/// Does a rapid posted on `t` after `n0` end under `from`? After the
/// stand-in's feed to the floor, no move may rapid there again.
pub(super) fn rapids_under(t: &PathBuilder, n0: usize, from: f64) -> bool {
    t.moves().get(n0..).is_some_and(|new| new.iter().any(|mv| mv.kind == MoveKind::Rapid && mv.to.z < from - 1e-9))
}

/// Post an entry arm from the lifted plane `zf` (`go(b, leg, start_z)`
/// posts it and returns `Some((the XY it descends at, its result))`, or
/// `None` with nothing posted where it does not fit). Where the lifted arm
/// fits and crosses nothing earlier, it stands. Else, where the same arm
/// from `prev_z` fits and crosses nothing, the stand-in: over its start, a
/// rapid to `from`, the plunge feed to `prev_z`, then that arm. Else the
/// lifted arm where it fits (the verifier names any crossing), else `None`.
#[allow(clippy::too_many_arguments)]
pub(super) fn lifted_or_fed<T>(
    b: &mut PathBuilder,
    leg: Point2,
    tz: f64,
    from: f64,
    zf: f64,
    prev_z: f64,
    feed: f64,
    go: impl Fn(&mut PathBuilder, Point2, f64) -> Option<(Point2, T)>,
) -> Option<T> {
    if zf <= prev_z {
        return go(b, leg, zf).map(|(_, r)| r);
    }
    let n0 = b.moves_len();
    let mut lifted = b.clone();
    let lifted_fit = go(&mut lifted, leg, zf);
    if lifted_fit.is_some() && !crosses_prior(&lifted, n0, b) {
        *b = lifted;
        return lifted_fit.map(|(_, r)| r);
    }
    let mut floor = b.clone();
    if let Some((at, _)) = go(&mut floor, leg, prev_z).filter(|_| !crosses_prior(&floor, n0, b)) {
        let mut fed = b.clone();
        feed_to_floor(&mut fed, at, tz, from, prev_z, feed);
        if let Some((_, r)) = go(&mut fed, at, prev_z).filter(|_| !rapids_under(&fed, n0, from)) {
            *b = fed;
            return Some(r);
        }
    }
    let (_, r) = lifted_fit?;
    *b = lifted;
    Some(r)
}
