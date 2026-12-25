//! The planar ladder's level and pass links (M11.2 D): lift to
//! clearance, lift to the retract plane, or keep down - the keep-down
//! feed proved inside the certified area, crossing no planned pass and no
//! dive link already cut at that plane, within the stay-down limit; every
//! lift it falls back to tallied and named. Provenance: the link
//! strategies of published CAM practice (`links.rs`); the proof is the
//! plan law M8.1 wrote for dive links. No vendor material consulted.

use crate::approach::CENTER_CUT_REFUSAL;
use crate::cl::{MoveKind, PathBuilder};
use crate::entry::Entry3D;
use crate::geo2d::{Point2, Region};
use crate::geometry::Point3;
use crate::links::{CLEARANCE_PLANE, Link, LinkTally, NOT_PROVED};

use super::arcs::Seg;
use super::descent::{Cuts, Descent, Lvl, entry_restart, feed_down, plan, push, restart, start};
use super::descent_dive::moves_clear;
use super::link_proofs::{feed_meets_a_ring, link_proof, through_cut, RING_CROSSING};
use super::start_plane::{feed_to_floor, lifted_from, push_held, rapids_under};
use crate::plunge_law;
use super::levels::{Cert, Motion};
use super::slots::chord_clears;

/// One pass's place in the ladder, as a descent onto it reads it.
pub(super) struct LevelWalk<'a> {
    pub passes: &'a [Vec<Point2>],
    pub pass: &'a [Point2],
    pub walk: Option<&'a [Seg]>,
    pub z: f64,
    pub prev_z: f64,
    /// The material's top at this level (M11.3 B's plunge height).
    pub mat_top: f64,
    /// Material top of the level being left when lifting out of a cut (#4719).
    pub lift_mat_top: f64,
    /// Previous level's cutter-center region when per-level keep-outs vary
    /// with height (#2055); `None` shares `cert`.
    pub prev_center: Option<&'a Region>,
}

/// What the links remember across one ladder: the lifts to name, and the
/// dive link cut at the level last entered - a planar feed a keep-down
/// link on that plane must not cross (until the next level begins, it is
/// the level the tool stands on).
#[derive(Clone, Default)]
pub(super) struct LinkState {
    pub tally: LinkTally,
    level: Vec<Vec<Point2>>,
    /// A fed lift the level just left held back (#6797): fed first if the next level link lifts.
    pub feed_up: Option<(f64, f64)>,
}

impl LinkState {
    /// A new level was entered; `cuts` are its descent's planar cuts
    /// (the dive link, the horizontal arc).
    pub(super) fn begin_level(&mut self, cuts: Cuts) {
        self.level = cuts;
    }
}

/// A descent onto `lv.pass[0]` at `lv.z`, traversing at `tz`: the
/// planned arm where a certified area exists, the climb-and-dive (rapid
/// over the start, plunge) where none does - the slot/trace shape no arm
/// can change without proofs. Returns the descent's planar cuts.
pub(super) fn descend(
    b: &mut PathBuilder,
    arm: Entry3D,
    zig: bool,
    cert: Option<&Cert<'_>>,
    lv: &LevelWalk,
    tz: f64,
    m: &Motion,
) -> Cuts {
    let cur = b.at();
    let leg = Point2::new(cur.x, cur.y);
    match cert {
        Some(cen) => {
            let l = Lvl { cen, passes: lv.passes, pass: lv.pass, walk: lv.walk, mat_top: lv.mat_top, lift_mat_top: lv.lift_mat_top };
            push_lifted(b, arm, zig, &l, leg, lv, tz, m)
        }
        None => {
            let Some(e) = lv.pass.first() else {
                return Vec::new();
            };
            if super::predrilled::only(m) {
                // #1449: nothing certified, so no hole can be proved to
                // serve this start - "pre-drilled only" refuses it.
                b.note_once(&super::predrilled::only_restart(*e, lv.z));
            }
            if !m.links.approach.center_cutting && m.over_stock(*e) {
                // Nothing certified, so no helix or ramp can stand in: a
                // tool that may not plunge into solid refuses the op.
                b.note_once(&format!(
                    "{CENTER_CUT_REFUSAL} - the dive at the pass start ({:.3}, {:.3}) has no certified room for a helix or ramp",
                    e.x, e.y
                ));
            }
            // #5784: a centre-cutting tool's dive here stands in for the
            // selected helix, ramp or arc: named and warned, not a note only.
            super::entry_warn::no_room_dive(b, m, arm, *e, lv.z, lv.mat_top);
            b.push(MoveKind::Rapid, Point3::new(e.x, e.y, tz), None);
            feed_down(b, *e, lv.z, lv.mat_top, m, m.links.approach.plunge(m.plunge_feed));
            Vec::new()
        }
    }
}

/// Plan and post a lower level's descent from [`lifted_from`] after a lift
/// to `tz` (#6138). The band between the floor above and the plunge height
/// over it is cut air, but an arm that runs through it can cross an earlier
/// entry of a different shape there (the verifier's Crossing law), or no
/// longer fit where the arm from the floor did. Then the arm starts on the
/// floor above as before, and the band over its start is fed straight down
/// at the plunge feed, named: never a rapid to the floor.
#[allow(clippy::too_many_arguments)]
fn push_lifted(b: &mut PathBuilder, arm: Entry3D, zig: bool, l: &Lvl, leg: Point2, lv: &LevelWalk, tz: f64, m: &Motion) -> Cuts {
    let from = lifted_from(lv.prev_z, tz, m.links.approach.plunge_height);
    let d = plan(arm, zig, l, leg, lv.z, from, m);
    if from <= lv.prev_z {
        return push(b, &d, l, lv.z, tz, m);
    }
    let clear = moves_clear(b, &d, l, lv.z, tz, m);
    if clear && stand_down(&d) == StandDown::None {
        return push(b, &d, l, lv.z, tz, m);
    }
    // Only where the lift made the crossing or a worse stand-in (a ramp to
    // depth, say, starts over the top on both plans): the floor plan where
    // it is clear, and where the lifted one crosses or the floor one stands
    // down less. A short ramp along the first cut that fits from the
    // floor but not from the plunge height over it stays a ramp: the lift
    // never turns it into an axial dive into the uncut stock of the level.
    let d0 = plan(arm, zig, l, leg, lv.z, lv.prev_z, m);
    if (clear && stand_down(&d0) >= stand_down(&d)) || !moves_clear(b, &d0, l, lv.z, tz, m) {
        return push(b, &d, l, lv.z, tz, m);
    }
    let n0 = b.moves_len();
    let mut fed = b.clone();
    feed_to_floor(&mut fed, start(&d0, l, leg, m), tz, from, lv.prev_z, m.links.approach.plunge(m.plunge_feed));
    let cuts = push(&mut fed, &d0, l, lv.z, lv.prev_z, m);
    if rapids_under(&fed, n0, from) {
        // The floor plan re-routed (a helix that crosses, say) and would
        // rapid down to the floor again: the lifted plan stands, and the
        // verifier names any crossing it makes.
        return push(b, &d, l, lv.z, tz, m);
    }
    *b = fed;
    cuts
}

/// How far the asked arm stood down, least first: not at all, to a named
/// fallback arm, to an axial dive into the stock (a substituted dive, or a
/// named plunge into material), or to a refusal.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum StandDown {
    None,
    Fallback,
    Dive,
    Refused,
}

/// The [`StandDown`] of a planned descent.
fn stand_down(d: &Descent) -> StandDown {
    match d {
        Descent::Refused(_) => StandDown::Refused,
        Descent::Sub(_) => StandDown::Dive,
        Descent::Named(inner, _) => match **inner {
            Descent::Plunge(_) => StandDown::Dive,
            _ => stand_down(inner).max(StandDown::Fallback),
        },
        Descent::XyArc(inner, _) => stand_down(inner),
        _ => StandDown::None,
    }
}

/// The level change, by the user's level link.
pub(super) fn level_link(
    b: &mut PathBuilder,
    arm: Entry3D,
    zig: bool,
    cert: Option<&Cert<'_>>,
    lv: &LevelWalk,
    m: &Motion,
    st: &mut LinkState,
) {
    let cur = b.at();
    let at = Point2::new(cur.x, cur.y);
    let up = st.feed_up.take();
    let lift = |b: &mut PathBuilder, to: f64| {
        crate::fed_retract::feed_up(b, up, to);
        crate::fed_retract::lift_approach(b, to, lv.lift_mat_top, m.hop_z, &m.links.approach);
    };
    let dove = match (m.links.level, cert) {
        (Link::Clearance | Link::Auto, _) => {
            lift(b, m.clearance_z);
            descend(b, arm, zig, cert, lv, m.clearance_z, m)
        }
        (Link::Retract, _) => {
            lift(b, m.hop_z);
            descend(b, arm, zig, cert, lv, m.hop_z, m)
        }
        (Link::KeepDown, Some(cen)) => {
            // Stay on the level just cut: the descent's start is reached
            // at that plane by a feed proved like every planar link -
            // inside the certified area (one region at every plane),
            // crossing none of that level's cuts, within the limit.
            // #7576 (review): a ring plan's link is proved a second time
            // by the ring law - the feed meets no ring circle of the
            // level except at its own endpoints, at each turn of the
            // work frame - before it stays down (#3756).
            let l = Lvl { cen, passes: lv.passes, pass: lv.pass, walk: lv.walk, mat_top: lv.mat_top, lift_mat_top: lv.lift_mat_top };
            let d = plan(arm, zig, &l, at, lv.z, lv.prev_z, m);
            let s = start(&d, &l, at, m);
            match link_proof(cen, &[lv.passes, &st.level], at, s, &m.links)
                .and_then(|()| {
                    if lv.prev_center.is_none_or(|pc| chord_clears(pc, at, s)) {
                        Ok(())
                    } else {
                        Err(NOT_PROVED)
                    }
                })
                .and_then(|()| match m.ring_links.as_ref().and_then(|rl| rl.circular.as_ref()) {
                    Some(disk) if feed_meets_a_ring(at, s, disk) => Err(RING_CROSSING),
                    _ => Ok(()),
                }) {
                Ok(()) => {
                    b.push(MoveKind::Feed, Point3::new(s.x, s.y, lv.prev_z), Some(m.feed));
                    push_held(b, up, &d, &l, lv.z, lv.prev_z, m)
                }
                Err(why) => {
                    st.tally.lift(why, at, lv.prev_z);
                    lift(b, m.hop_z);
                    // #6138: the stay-down plan started on the floor; after
                    // the lift it starts at the plunge height over it.
                    push_lifted(b, arm, zig, &l, at, lv, m.hop_z, m)
                }
            }
        }
        (Link::KeepDown, None) => {
            // Nothing certified to prove a link against: lift, named.
            st.tally.lift(NOT_PROVED, at, lv.prev_z);
            lift(b, m.hop_z);
            descend(b, arm, zig, None, lv, m.hop_z, m)
        }
    };
    st.begin_level(dove);
}

/// The move between two passes of one level, by the pass link.
pub(super) fn pass_link(b: &mut PathBuilder, lv: &LevelWalk, m: &Motion, cert: Option<&Cert<'_>>, st: &mut LinkState) {
    let (passes, z, mat_top) = (lv.passes, lv.z, lv.mat_top);
    let Some(&e) = lv.pass.first() else {
        return;
    };
    let cur = b.at();
    let at = Point2::new(cur.x, cur.y);
    // #3747: round a part the rings link in the plane, whatever the pass
    // link: a lift needs a named reason (`ring_links`). #3824: the link
    // tries the edge of the area too, before it lifts.
    let proof = match (&m.ring_links, m.links.pass) {
        (Some(rl), _) if rl.circular.is_some() => {
            Some(super::circular::circular_flat::ring_link(b, rl, m, cert, passes, &st.level, e, z))
        }
        (Some(rl), _) => Some(super::ring_links::link(b, rl, m, cert, &[passes, &st.level], e, z)),
        (None, Link::KeepDown) => Some(
            cert.map_or(Err(NOT_PROVED), |c| link_proof(c, &[passes, &st.level], at, e, &m.links))
                .and_then(|()| if !m.cleared_links || through_cut(b, at, e, z, m.tool_r()) { Ok(()) } else { Err(NOT_PROVED) })
                .map(|()| {
                    b.push(MoveKind::Feed, Point3::new(e.x, e.y, z), Some(m.feed));
                    vec![at, e]
                }),
        ),
        (None, _) => None,
    };
    let plane = match (proof, m.links.pass) {
        (Some(Ok(walk)), _) => {
            st.level.push(walk);
            return;
        }
        // #3822: a failed ring link lifts to the plane the user chose for
        // the pass link: Clearance to the clearance height, else retract.
        (Some(Err(why)), Link::Clearance) => {
            st.tally.lift_to(why, CLEARANCE_PLANE, at, z);
            m.clearance_z
        }
        (Some(Err(why)), _) => {
            st.tally.lift(why, at, z);
            m.hop_z
        }
        (None, Link::Clearance) => m.clearance_z,
        (None, _) => m.hop_z,
    };
    // The climb-and-dive every planar ladder has posted between passes:
    // the floor its neighbours already cleared, crossed in air.
    crate::fed_retract::lift_approach(b, plane, lv.lift_mat_top, m.hop_z, &m.links.approach);
    // M11.3 (the centre-cutting law between passes): a tool that may not
    // plunge into solid enters a pass start its neighbours have not
    // cleared like a level - the helix onto it, else the ramp along the
    // pass - or the op is refused by name (`plunge_law`).
    // #2265: a centre-cutting tool whose user asked for a helix, ramp or
    // arc entry enters a solid pass start (a second piece of the area, a
    // ring its neighbours have not cleared) by that entry too; where it
    // cannot, the stand-in is named with the site, the level and why.
    // #1449: under "pre-drilled only" no descent into material is a
    // plunge, helix or ramp of the pass link - the operation is refused by
    // name (`approach::refusal` reads the note), and nothing is posted here.
    // The proof is the full cutter disc, not the core law: a column whose
    // core is cleared can still have its rim over stock (#5477 review).
    if super::predrilled::only(m) && plunge_law::disc_into_solid(b, e, z, mat_top, m.tool_r()) {
        b.note_once(&super::predrilled::only_restart(e, z));
        return;
    }
    let cc = m.links.approach.center_cutting;
    let asked = !cc || (m.solid_restart && m.entry != Entry3D::Plunge);
    let in_stock = m.over_stock(e) && plunge_law::into_solid(b, e, z, mat_top, m.tool_r());
    if asked
        && in_stock
        && let Some(cen) = cert
    {
        let l = Lvl { cen, passes, pass: lv.pass, walk: lv.walk, mat_top, lift_mat_top: lv.lift_mat_top };
        let from = (mat_top + m.links.approach.plunge_height).min(plane);
        let d = if cc { entry_restart(b, &l, at, z, from, plane, m) } else { restart(b, &l, at, z, from, plane, m) };
        st.level.extend(push(b, &d, &l, z, plane, m));
        return;
    }
    // #3884: a start-side pass start in material that the feed below
    // plunges into is named, never silent.
    if cc && m.solid_restart && m.cleared_links && in_stock {
        super::entry_warn::plunge_into_stock(b, m, e, z);
    }
    // #1665: a pass that starts where the last one ended (the bore's ring
    // after its radial sweep) is entered by a plunge back down the column
    // the tool just cut. Where the user asked for a ramp or helix entry,
    // that plunge is named, never silent.
    if m.entry != Entry3D::Plunge && at.x == e.x && at.y == e.y {
        b.note_once(&format!(
            "entry: the pass at ({:.3}, {:.3}) starts where the last pass ended - the pass link lifts and \
             plunges back down the column just cut, at the plunge feed",
            e.x, e.y
        ));
    }
    // Flat Circular uses both the arc-walk and ring-link laws. Keep its
    // axial fallback explicit: another helix in this band can cross the
    // level's entry (#3109). #5581: where that plunge enters a column no
    // cut has cleared, it is a stand-in entry into uncut stock, and the op
    // warns (`entry_warn::entry_warnings`), not a note only.
    if m.ring_zig && m.ring_links.is_some() && m.entry != Entry3D::Plunge {
        let solid = in_stock;
        b.note(format!(
            "entry: lifted Circular ring link at ({:.3}, {:.3}), Z {z:.3} - used Plunge in place of {:?}{}",
            e.x,
            e.y,
            m.entry,
            if solid { " - plunged into material at the plunge feed" } else { "" },
        ));
        if solid {
            b.note_once(super::entry_warn::ENTRY_STAND_IN_NOTE);
        }
    } else if cert.is_none() && !m.cleared_links {
        // #5784: no certified area to plan an entry in. A tool that may not
        // plunge into solid refuses the op by name; a centre-cutting tool's
        // dive stands in for the selected entry, named and warned.
        if !cc && in_stock {
            b.note_once(&format!(
                "{CENTER_CUT_REFUSAL} - the dive at the pass start ({:.3}, {:.3}) has no certified room for a helix or ramp",
                e.x, e.y
            ));
        }
        super::entry_warn::no_room_dive(b, m, m.entry, e, z, mat_top);
    }
    b.push(MoveKind::Rapid, Point3::new(e.x, e.y, plane), None);
    feed_down(b, e, z, mat_top, m, m.plunge_feed);
}

#[cfg(test)]
#[path = "ladder_links_tests.rs"]
mod tests;
