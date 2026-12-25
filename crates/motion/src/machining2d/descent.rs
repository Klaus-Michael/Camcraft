//! The planar ladder's descents, one plan per motion (moved out of
//! `levels.rs` by M11.2 C so a level change can take any of them, from
//! any plane; M11.3 B/D their shapes and feeds, `approach.rs`): plunge,
//! the ramp chord (no steeper than the default angle, #5612), the
//! zig-zag ramp at a maximum angle along the level's first cut, the
//! helix at a radius and pitch, the vertical-plane arc.
//! Each is PLANNED first (so a keep-down link knows where the descent
//! starts) and POSTED second, from whatever plane the tool travels at.
//!
//! M11.3 (two user hand-tests): ONE entry per level, ending on the first
//! cut's start - a plunge dives at the pass start itself where that is
//! off the wall, a helix is placed so its orbit closes on the pass start,
//! so no second dive follows a good entry; where one cannot be avoided
//! it is named. And every descent starts just over the material (its top
//! plus the plunge height): above that the tool rapids, it never feeds
//! or spirals through air.
//!
//! Provenance: standard CNC entry motions - straight plunge, linear and
//! zig-zag ramp, helical interpolation, circular ramp - as public G-code
//! manuals and machining handbooks describe them; the certification laws
//! are this crate's (M8.1's superset law, `entry::dive_room`,
//! `entry_arc`). No vendor material consulted.

use crate::approach::{CENTER_CUT_REFUSAL, NOT_CENTER_CUTTING, RAMP_ENTRY_REFUSAL};
use crate::cl::{MoveKind, PathBuilder};
use crate::entry::{Entry3D, helix_about};
use crate::entry_arc::{ArcLead, arc_lead_swept, pts_dir, push_arc_lead, seg_dir};
use crate::geo2d::Point2;
use crate::geometry::Point3;
use crate::links::{plan_zig_legs, push_zig};
use crate::ring_zig::push_zig_ring;

use super::arcs::{ARC_FIT_TOL, Seg};
use super::levels::{Cert, Motion};

use super::descent_dive::axial_why;
use super::descent_xy::{XyArc, push_xy, with_arc};
pub(super) use super::descent_dive::{dive_link, dive_point, entry_restart, feed_down, feed_down_over, restart, substituted_dive};

/// One helix: the near-side start (the pass start where it fits there),
/// the orbit's center, the turns, the radius, the plane it starts on, and
/// an optional planar tangent arc (`center`, `ccw`) joining `start` to the
/// pass start at depth (#5872).
pub(super) struct Hel {
    pub start: Point2,
    pub center: Point2,
    pub turns: f64,
    pub r: f64,
    pub from: f64,
    pub link_arc: Option<(Point2, bool)>,
}

/// A planned descent onto the pass start `e` at plane `z`.
pub(super) enum Descent {
    /// Axial dive at `d` - the pass start itself when it stands off the
    /// wall, else the floor's room - then the dive link to `e`.
    Plunge(Point2),
    /// The ramp chord from `s` (the tool's own XY, or the point the leg
    /// limit puts on that chord) at plane `zf` down to `e`.
    Ramp(Point2, f64),
    /// The zig-zag ramp along the first cut (from `e`): `n` out-and-back
    /// legs over `pre`, descending from plane `zf`.
    Zig(Vec<Point2>, usize, f64),
    Helix(Hel),
    /// The vertical-plane arc onto `e`, from plane `zf`.
    Arc(ArcLead, f64),
    /// The asked motion was refused for the reason: the floor's axial
    /// dive stands in, said.
    Sub(&'static str),
    /// A fallback arm (M11.3): the inner descent, posted after the note
    /// that says why the asked one stood down.
    Named(Box<Descent>, String),
    /// No legal arm: the tool cannot plunge into solid and nothing else
    /// fits - the ladder refuses the operation by name.
    Refused(String),
    /// The pocket's horizontal arc entry (M11.3): the inner descent onto
    /// the arc's start, then the G17 arc onto the pass start.
    XyArc(Box<Descent>, Box<XyArc>),
    /// #3746: a start-side pass's entry in air outside the stock box,
    /// then the lead and the G17 arc onto the pass start.
    Air(Box<super::air_entry::AirLead>),
}

/// The cuts a descent leaves at the level's plane (dive links, arcs):
/// what a later keep-down link there must not cross.
pub(super) type Cuts = Vec<Vec<Point2>>;

/// What a plan reads of the level: the certified area, the plan's
/// passes, the pass being entered and its fitted walk, and the top of
/// the material at this level (the plane above, or the top of the cut
/// on the first level).
pub(super) struct Lvl<'a> {
    pub cen: &'a Cert<'a>,
    pub passes: &'a [Vec<Point2>],
    pub pass: &'a [Point2],
    pub walk: Option<&'a [Seg]>,
    pub mat_top: f64,
    pub lift_mat_top: f64,
}

/// The plane a descent starts from (M11.3): on the first level the top
/// of the cut plus the plunge height (the rest of the way down from the
/// traverse plane is a rapid, through air by the generator's contract -
/// nothing is engaged above the top of the cut); on later levels the
/// plane above, or for a ramp to depth the top of the cut again. Never
/// above the plane the tool descends from. Air by the superset law:
/// every plane above the destination holds its center area.
fn descent_from(m: &Motion, prev_z: f64, ramp: bool) -> f64 {
    let a = &m.links.approach;
    let first = prev_z >= m.clearance_z;
    if first {
        (m.top_z + a.plunge_height).min(prev_z)
    } else if ramp && a.ramp_to_depth {
        (m.top_z + a.plunge_height).min(m.clearance_z)
    } else {
        prev_z
    }
}

/// Plan `arm` onto `e = pass[0]` at `z` from `prev_z`, the tool standing
/// over `leg`, with M11.3's fallback order: a helix that fits nowhere
/// tries the angle-bounded ramp along the first cut before the plunge
/// stands in; a tool that is not centre-cutting never plunges into the
/// level's solid - it takes the helix, then the ramp, or the operation is
/// refused by name. `zig` selects the angle-bounded ramp (a level
/// transition the user set to Ramp) over the entry's single chord.
/// A proved pre-drilled hole (#1449) is taken ahead of every arm.
pub(super) fn plan(arm: Entry3D, zig: bool, l: &Lvl, leg: Point2, z: f64, prev_z: f64, m: &Motion) -> Descent {
    if let Some(d) = super::predrilled::entry(l, z, m) {
        return d;
    }
    let d = super::air_entry::plan(arm, zig, l, leg, z, prev_z, m)
        .or_else(|| with_arc(arm, zig, l, leg, z, prev_z, m))
        .unwrap_or_else(|| plan_core(arm, zig, l, leg, z, prev_z, m));
    super::predrilled::unserved(d, z, m)
}

/// [`plan`] onto the pass start itself, without the horizontal arc.
pub(super) fn plan_core(arm: Entry3D, zig: bool, l: &Lvl, leg: Point2, z: f64, prev_z: f64, m: &Motion) -> Descent {
    let d = plan_arm(arm, zig, l, leg, z, prev_z, m);
    // #5612: the default-angle ramp that fits nowhere - a helix by name,
    // else refused by name; never the steep chord or a plunge.
    if no_angle_ramp(arm, zig, m)
        && let Descent::Sub(why) = d
    {
        return match plan_arm(Entry3D::Helix, false, l, leg, z, prev_z, m) {
            h @ Descent::Helix(..) => Descent::Named(Box::new(h), format!("entry: {why} - helix entry instead")),
            _ => Descent::Refused(format!("{RAMP_ENTRY_REFUSAL} - {why}, onto Z {z:.3}")),
        };
    }
    if arm == Entry3D::Helix
        && let Descent::Sub(why) = d
        && let Some(r) = ramp_fallback(l, z, prev_z, m)
    {
        return Descent::Named(Box::new(r), format!("entry: {why} - the helix stands down to a ramp along the first cut"));
    }
    let Some(why) = axial_why(&d, l).filter(|_| !m.links.approach.center_cutting && axial_over_stock(&d, l, m)) else {
        return d;
    };
    if arm != Entry3D::Helix
        && let h @ Descent::Helix(..) = plan_arm(Entry3D::Helix, false, l, leg, z, prev_z, m)
    {
        return Descent::Named(Box::new(h), format!("{NOT_CENTER_CUTTING} ({why}) - helix entry instead"));
    }
    if let Some(r) = ramp_fallback(l, z, prev_z, m) {
        return Descent::Named(Box::new(r), format!("{NOT_CENTER_CUTTING} ({why}) - ramp along the first cut instead"));
    }
    Descent::Refused(format!("{CENTER_CUT_REFUSAL} - {why}, and no helix or ramp fits onto Z {z:.3}"))
}

fn axial_over_stock(d: &Descent, l: &Lvl, m: &Motion) -> bool {
    let at = match (d, l.pass.first().copied()) {
        (Descent::Plunge(dp), _) => Some(*dp),
        (Descent::Sub(_), Some(e)) => Some(dive_point(l, e, m).unwrap_or(e)),
        (Descent::Arc(lead, _), _) => Some(lead.start),
        (Descent::Ramp(s, _), _) => Some(*s),
        (_, e) => e,
    };
    at.is_none_or(|p| m.over_stock(p))
}

/// #5612: an entry Ramp with no angle (not a transition, ring or Bore ramp):
/// level entries and pass restarts alike ramp at 3 deg, else helix, else refuse.
pub(super) fn no_angle_ramp(arm: Entry3D, zig: bool, m: &Motion) -> bool {
    arm == Entry3D::Ramp && !zig && !m.ring_zig && !m.links.approach.ramp_zigs()
}

/// The ramp fallback: the zig-zag along the first cut at the entry's
/// ramp angle (3 deg when the entry sets none) - every point
/// on the proved cut.
pub(super) fn ramp_fallback(l: &Lvl, z: f64, prev_z: f64, m: &Motion) -> Option<Descent> {
    let a = &m.links.approach;
    let zf = descent_from(m, prev_z, true);
    plan_zig_legs(l.pass, zf - z, fallback_ramp_angle(a), a.ramp_max_len, m.zig_legs).map(|(pre, n)| Descent::Zig(pre, n, zf))
}

/// The angle (deg) of the ramp fallback: the entry's, 3 deg when it sets
/// none (#3567 plans a dead end's ramp by it too).
pub(super) fn fallback_ramp_angle(a: &crate::approach::Approach) -> f64 {
    if a.ramp_zigs() { a.ramp_angle } else { crate::links::DEFAULT_RAMP_ANGLE }
}

pub(super) fn plan_arm(arm: Entry3D, zig: bool, l: &Lvl, leg: Point2, z: f64, prev_z: f64, m: &Motion) -> Descent {
    let Some(&e) = l.pass.first() else {
        return Descent::Sub("the pass has no start");
    };
    let a = &m.links.approach;
    match arm {
        Entry3D::Ramp if zig => match plan_zig_legs(l.pass, prev_z - z, m.links.ramp_angle, a.ramp_max_len, m.zig_legs) {
            Some((pre, n)) => Descent::Zig(pre, n, prev_z),
            None => Descent::Sub("the first cut is too short to ramp at the angle"),
        },
        Entry3D::Ramp if a.ramp_zigs() => {
            // M11.3 B: the entry ramp at the user's angle, zig-zagging
            // along the first cut (every point on the cut the level law
            // proved), each leg within the leg limit.
            let zf = descent_from(m, prev_z, true);
            match plan_zig_legs(l.pass, zf - z, a.ramp_angle, a.ramp_max_len, m.zig_legs) {
                Some((pre, n)) => Descent::Zig(pre, n, zf),
                None => Descent::Sub("the first cut is too short for the entry ramp's angle and length"),
            }
        }
        // #1609: on a ring (the circular kernel) the chord from the
        // tool's XY is a steep dive or no move at all - the ring
        // returns to its own start, so a level change's chord has no
        // length. The ramp rides the ring at the ramp angle instead
        // (the entry's, 3 deg by default), as the helix's stand-
        // down does; a ring too short for it dives at the plunge feed,
        // named. #1665: the bore's chord runs from the last ring start
        // to the centre, one ring radius - the same steep dive.
        Entry3D::Ramp if m.ring_zig => ramp_fallback(l, z, prev_z, m)
            .unwrap_or(Descent::Sub("the ring is too short to ramp at the angle")),
        // #5612: with no angle set, the chord stands only where it is
        // proved and no steeper than the default angle (as #1664's bore
        // contour); else the ramp zig-zags along the first cut at it.
        // The leg limit takes the chord's last stretch: a piece of the
        // proved chord, re-proved after the lattice snap.
        Entry3D::Ramp => {
            let zf = descent_from(m, prev_z, true);
            let s = a.ramp_start(leg, e);
            let s = if l.cen.chord_ok(s, e) { s } else { leg };
            let run = (e.x - s.x).hypot(e.y - s.y);
            let gentle = run.is_finite() && zf - z <= crate::links::DEFAULT_RAMP_ANGLE.to_radians().tan() * run;
            if gentle && l.cen.chord_ok(s, e) {
                Descent::Ramp(s, zf)
            } else {
                ramp_fallback(l, z, prev_z, m).unwrap_or(Descent::Sub("the first cut is too short to ramp at the default angle"))
            }
        }
        Entry3D::Helix => {
            let from = descent_from(m, prev_z, false);
            let pitch = |r: f64| if zig { m.links.helix_pitch } else { a.entry_pitch(r) };
            match super::descent_helix::plan_helix(l, e, z, from, pitch, m) {
                Ok(h) => Descent::Helix(h),
                Err(why) => Descent::Sub(why),
            }
        }
        Entry3D::Arc => {
            // The circular ramp: the ramp's chord law on its lead chord
            // is its whole proof (see `entry_arc`).
            let rest = l.pass.get(1..).unwrap_or(&[]);
            let walk = l.walk.and_then(|w| w.first());
            let dir = walk.map_or_else(|| pts_dir(e, rest), |s| seg_dir(e, s));
            let zf = descent_from(m, prev_z, false);
            let lead = dir.ok_or("the first cut has no direction to be tangent to").and_then(|d| {
                let r = a.arc_nominal(m.arc_radius);
                arc_lead_swept(e, d, zf, z, r, a.arc_sweep_rad(), ARC_FIT_TOL, |s, q| l.cen.chord_ok(s, q))
            });
            match lead {
                Ok(lead) => Descent::Arc(lead, zf),
                Err(why) => Descent::Sub(why),
            }
        }
        // M11.3: the plunge dives at the pass start itself where that
        // stands off the wall - one entry, no link - else at the floor's
        // room (M8.1: never dwelling on a wall).
        Entry3D::Plunge => match dive_point(l, e, m) {
            Some(d) => Descent::Plunge(d),
            None => Descent::Sub(super::entry_warn::PLUNGE_NO_ROOM),
        },
    }
}

/// Where a planned descent starts in XY - the point a keep-down link
/// must reach at the level above.
pub(super) fn start(d: &Descent, l: &Lvl, leg: Point2, m: &Motion) -> Point2 {
    let e = l.pass.first().copied().unwrap_or(leg);
    match d {
        Descent::Plunge(p) => *p,
        Descent::Helix(h) => h.start,
        Descent::Ramp(s, _) => *s,
        Descent::Zig(..) => e,
        Descent::Arc(a, _) => a.start,
        Descent::Air(a) => a.plunge,
        Descent::Named(inner, _) => start(inner, l, leg, m),
        Descent::XyArc(inner, x) => start(inner, &x.lvl(l), leg, m),
        Descent::Sub(_) | Descent::Refused(_) => dive_point(l, e, m).unwrap_or(e),
    }
}

pub(super) fn helix_parts(d: &Descent) -> Option<(Point2, Point2, f64, f64, f64)> {
    match d { Descent::Helix(h) => Some((h.start, h.center, h.from, h.turns, h.r)), _ => None }
}
pub(super) fn helix_link_arc(d: &Descent) -> Option<(Point2, bool)> {
    match d { Descent::Helix(h) => h.link_arc, _ => None }
}
pub(super) fn make_helix(start: Point2, center: Point2, from: f64, turns: f64, r: f64) -> Descent {
    Descent::Helix(Hel { start, center, turns, r, from, link_arc: None })
}

/// Post a planned descent. `tz` is the plane the tool traverses at to
/// reach the descent's start (clearance, the retract plane, or - after a
/// keep-down link - the level above itself); each planned arm carries the
/// plane it descends from. Returns the planar cuts the descent ends with
/// (a dive link `d -> e`, a horizontal arc) on the level's plane: what a
/// later keep-down link there must not cross (the verifier's Crossing
/// law).
#[allow(clippy::too_many_arguments)]
pub(super) fn push(b: &mut PathBuilder, d: &Descent, l: &Lvl, z: f64, tz: f64, m: &Motion) -> Cuts {
    let Some(&e) = l.pass.first() else {
        return Vec::new();
    };
    let link = |d: Option<Point2>| -> Cuts { d.map(|d| vec![d, e]).into_iter().collect() };
    let a = &m.links.approach;
    let fd = a.descent_feed(m.feed);
    match d {
        Descent::Plunge(dp) => {
            let cur = b.at();
            if cur.x != dp.x || cur.y != dp.y {
                b.push(MoveKind::Rapid, Point3::new(dp.x, dp.y, tz), None);
            }
            super::predrilled::plunge(b, *dp, z, l.mat_top, m, a.plunge(m.plunge_feed));
            link(dive_link(b, l, *dp, e, z, m))
        }
        Descent::Ramp(s, zf) => {
            let cur = b.at();
            if cur.x != s.x || cur.y != s.y {
                // The leg limit moved the start onto the chord: over to
                // it on the plane the tool stands at (at or above the
                // chord's own start, so air by the same superset law).
                b.push(MoveKind::Rapid, Point3::new(s.x, s.y, cur.z), None);
            }
            crate::fed_retract::lift_approach(b, *zf, l.lift_mat_top, m.hop_z, a);
            b.push(MoveKind::Feed, Point3::new(e.x, e.y, z), Some(fd));
            Vec::new()
        }
        Descent::Zig(pre, n, zf) => {
            let cur = b.at();
            if cur.x != e.x || cur.y != e.y {
                b.push(MoveKind::Rapid, Point3::new(e.x, e.y, tz), None);
            }
            crate::fed_retract::lift_approach(b, *zf, l.lift_mat_top, m.hop_z, a);
            // #1558: a ring's ramp rides the ring's own arcs.
            match l.walk.and_then(<[Seg]>::first) {
                Some(Seg::Arc { center, ccw, .. }) if m.ring_zig => push_zig_ring(b, pre, *center, *ccw, *n, *zf, z, fd),
                _ => push_zig(b, pre, *n, *zf, z, fd),
            }
            Vec::new()
        }
        Descent::Helix(h) => {
            let mut chosen = (h.start, h.center, h.turns, h.r);
            let mut use_link_arc = h.link_arc;
            if m.solid_restart && !super::descent_dive::helix_is_clear(b.moves(), l, d, z, m) {
                let zig = m.links.transition == Some(Entry3D::Helix)
                    && crate::links::helix_turns(h.from - z, h.r, m.links.helix_pitch)
                        .is_some_and(|t| (t - h.turns).abs() < 1e-9);
                match super::descent_dive::find_clear_helix_raw(b.moves(), l, h.from, z, zig, m, !a.center_cutting) {
                    Some(found) => {
                        chosen = found;
                        use_link_arc = None;
                    }
                    None => return super::descent_dive::helix_cross_fallback(b, l, e, z, h.from, tz, m),
                }
            }
            let (start, center, turns, r) = chosen;
            let cur = b.at();
            if cur.x != start.x || cur.y != start.y {
                let hop = if tz < m.hop_z - 1e-9 {
                    crate::fed_retract::lift_approach(b, m.hop_z, l.lift_mat_top, m.hop_z, a);
                    m.hop_z
                } else {
                    tz
                };
                b.push(MoveKind::Rapid, Point3::new(start.x, start.y, hop), None);
            }
            if r < m.helix_radius {
                b.note_once(&format!(
                    "entry: the helix fits only under its radius - flown at {:.3} mm, within the minimum radius",
                    r
                ));
            }
            crate::fed_retract::lift_approach(b, h.from, l.lift_mat_top, m.hop_z, a);
            helix_about(b, start, center, h.from, z, turns, fd, !a.helix_cw);
            match use_link_arc {
                Some((arc_c, arc_ccw)) => {
                    super::circular::circular_flat::push_helix_link(b, start, e, arc_c, arc_ccw, z, a.lead_feed(m.feed))
                }
                None => link(dive_link(b, l, start, e, z, m)),
            }
        }
        Descent::Arc(lead, zf) => {
            push_arc_lead(b, lead, tz, *zf, fd, a.plunge(m.plunge_feed));
            Vec::new()
        }
        Descent::Sub(why) => link(substituted_dive(b, l, e, z, m, why, tz)),
        Descent::Named(inner, note) => {
            b.note_once(note);
            super::entry_warn::mark_stand_in(b, m, Some(note));
            push(b, inner, l, z, tz, m)
        }
        Descent::Refused(why) => {
            // The ladder turns this note into the operation's refusal
            // (`approach::refusal`); nothing is posted for a descent no
            // tool law allows.
            b.note_once(why);
            Vec::new()
        }
        Descent::XyArc(inner, x) => push_xy(b, inner, x, l, z, tz, m),
        Descent::Air(a) => super::air_entry::push(b, a, l, z, tz, m),
    }
}

