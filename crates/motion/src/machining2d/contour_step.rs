//! A contour level's first engagement (moved out of `contour.rs` by
//! M11.2 C): the level link's lift - clearance or the retract plane -
//! and the descent by the entry (first engagement) or the user's
//! transition (every later level): the bore side's certified arms, the
//! tabbed bore's axial dive, the wall side's graze.
//!
//! Provenance: standard multi-depth profile entries of published CAM
//! practice (lead-in from air, plunge/ramp/helix where bounded air
//! certifies them); the certification laws are `levels.rs`'s (M8.1/M8.2).
//! No vendor material consulted.

use crate::cl::{MoveKind, PathBuilder};
use crate::entry::Entry3D;
use crate::geo2d::Point2;
use crate::geometry::Point3;
use crate::links::Link;

use super::arcs::Seg;
use crate::approach::CENTER_CUT_REFUSAL;

use super::contour_bore::{BoreStep, bore_entry};
use super::contour_entry::{Engage, OpenedArc};
use super::contour_params::{ContourParams, Lead};
use super::contour_peck;
use super::contour_wall_ramp::wall_ramp;
use super::descent::feed_down_over;

/// What one level's engagement reads beyond the shared [`Engage`].
pub(super) struct Step {
    /// The motion: the entry on the path's first engagement, the user's
    /// transition after it.
    pub arm: Entry3D,
    pub e2: Point2,
    pub z: f64,
    /// The plane the descent starts from (clearance on the first level).
    pub prev_z: f64,
    pub first: bool,
    /// Did an earlier descent of the same arm open this descent's column
    /// down to `prev_z` (#2004)? The bore side's rings do not clear the
    /// core, so the first transition of a new arm meets material from the
    /// top of the cut down to `prev_z` there.
    pub opened: bool,
    pub inside: bool,
    pub tabbed: bool,
    /// Where an axial dive at the lead-in's start stops: the cut plane,
    /// or the vertical lead-in's height over it (M11.3 C) - the lead then
    /// descends along itself.
    pub lead_top: f64,
    /// A ring after another one at the same level: the plane of the
    /// traverse (the pass link's). The tool stands at the end of the
    /// earlier ring, so it lifts there, crosses to the lead-in and starts
    /// the descent from it.
    pub traverse: Option<f64>,
    /// #3678: the floor with no cut under the disc on a level below the
    /// ring's first (`contour_peck::uncut_floor`); the dive pecks where it
    /// would go more than one stepdown below the floor under the disc.
    pub uncut: Option<f64>,
    /// #8267: ring level index for unopened `Arc` transition pre-stepping.
    pub rzi: usize,
}

/// Did earlier cuts open `room` down to `prev_z`, and either leave `room`
/// on `e2`, avoid a straight feed across to `e2`, or already cut that link
/// down to `prev_z`?
fn plunge_room_open(
    moves: &[crate::cl::Move],
    cen: &super::levels::Cert,
    passes: &[Vec<Point2>],
    room: Point2,
    e2: Point2,
    prev_z: f64,
    tool_r: f64,
) -> bool {
    const EPS: f64 = 1e-6;
    if super::contour_peck::disc_floor(moves, room, tool_r, f64::INFINITY) > prev_z + EPS {
        return false;
    }
    if (room.x == e2.x && room.y == e2.y)
        || !(cen.chord_ok(room, e2) && !crate::entry::chord_hits_plan(room, e2, passes))
    {
        return true;
    }
    moves.iter().any(|mv| {
        mv.kind == MoveKind::Feed
            && mv.arc.is_none()
            && mv.from.z.max(mv.to.z) <= prev_z + EPS
            && ((mv.from.x == room.x && mv.from.y == room.y && mv.to.x == e2.x && mv.to.y == e2.y)
                || (mv.from.x == e2.x && mv.from.y == e2.y && mv.to.x == room.x && mv.to.y == room.y))
    })
}

/// The bore side's `Entry3D::Plunge` arm (#8444): the pass start off the
/// wall, else the floor's room (M8.2). On a lower level whose room was not
/// opened down to `prev_z` (after a Ramp, Helix or Arc entry), diving in
/// the room would plunge and feed across uncut core: dive at `e2` instead
/// (already cut at `prev_z`, or pecked by `contour_peck::dive`).
#[allow(clippy::too_many_arguments)]
pub(super) fn bore_plunge(
    b: &mut PathBuilder,
    eng: &Engage,
    s: &BoreStep,
    lvl: &super::descent::Lvl,
    leg: Point2,
    mat_top: f64,
    pf: f64,
) -> Result<Option<Point2>, &'static str> {
    let Engage { p, center, cert, plan, m, .. } = *eng;
    let BoreStep { e2, z, prev_z, tz, .. } = *s;
    let at_e = crate::entry::disc_clears(center, e2, (p.tool_diameter * 0.05).max(0.01));
    let target = if at_e {
        Some(e2)
    } else if let Some(room) = crate::entry::dive_room(center, 0.0) {
        if s.first || prev_z >= p.clearance_z || plunge_room_open(b.moves(), cert, plan, room, e2, prev_z, m.tool_r()) {
            Some(room)
        } else {
            Some(e2)
        }
    } else {
        None
    };
    let Some(d) = target else {
        return Err(super::entry_warn::PLUNGE_NO_ROOM);
    };
    if leg.x != d.x || leg.y != d.y {
        b.push(MoveKind::Rapid, Point3::new(d.x, d.y, tz), None);
    }
    if s.first || prev_z >= p.clearance_z {
        super::descent::feed_down(b, d, z, mat_top, m, pf);
    } else {
        let floor = super::contour_peck::disc_floor(b.moves(), d, m.tool_r(), f64::INFINITY).min(p.entry_top());
        contour_peck::dive(b, p, d, z, s.uncut, m.hop_z, pf, |b, first_z| {
            super::descent::feed_down(b, d, first_z, floor, m, pf);
        });
    }
    Ok(super::descent::dive_link(b, lvl, d, e2, z, m))
}

/// [`Step::opened`] for the descent of level `rzi` by `arm` (#2004): an
/// earlier descent of the same arm opened the column down to `prev_z`.
/// The arc entry never does (#5077): each level's arc starts where its
/// own drop puts it, and the arc above passed that start shallower than
/// `prev_z`, so the descent starts over the material's top.
pub(super) fn column_opened(rzi: usize, arm: Entry3D, entry: Entry3D) -> bool {
    arm != Entry3D::Arc && (rzi >= 2 || (rzi == 1 && arm == entry))
}

/// Where the dive of a ring's level at `z` stops ([`Step::lead_top`]): the
/// vertical lead-in's height over the cut plane, from which the lead-in
/// descends along itself (M11.3 C).
///
/// #8367: that descent leaves a ridge under the lead-in, and only a dive on
/// the next level down (`below`, the ring's next plane) steps over it again.
/// An arc, a ramp or a helix lands on the cut plane at the lead-in's start:
/// its flat lead-in cut the ridge and a full stepdown in one move, or its
/// rapid met the ridge. Above such a level the height stands down, by name:
/// the dive goes to the plane and the lead-in is flat. A tabbed level below
/// is always entered by a dive, so the height rides above it.
pub(super) fn lead_top(p: &ContourParams, lead: &[Seg], z: f64, below: Option<&f64>, tabbed: impl Fn(f64) -> bool, inside: bool, notes: &mut Vec<String>) -> f64 {
    let height = p.links.approach.lead_height;
    if height <= 0.0 || lead.is_empty() {
        return z;
    }
    let next = p.links.arm(p.entry);
    if inside || next == Entry3D::Plunge || below.is_none_or(|&zb| tabbed(zb)) {
        return z + height;
    }
    super::contour_entry::say(
        notes,
        format!("lead: the vertical lead-in height stands down above a level entered by the {} - it would leave a ridge under that level's lead-in", word(next)),
    );
    z
}

/// Structural refusals, each said once per path.
#[derive(Default)]
pub(super) struct Said {
    refused: bool,
    /// The helix stood down to the wall-side ramp (said once, apart from
    /// the graze refusal: a later tabbed level can still graze).
    helixed: bool,
    tabbed: bool,
}

/// The arm's name in a note.
fn word(arm: Entry3D) -> &'static str {
    match arm {
        Entry3D::Ramp => "ramp",
        Entry3D::Helix => "helix",
        Entry3D::Arc => "arc",
        Entry3D::Plunge => "plunge",
    }
}

/// Lift by the level link (never on the first entry - the tool already
/// stands at clearance) and descend onto `(e2, z)`.
pub(super) fn engage_level(
    b: &mut PathBuilder,
    eng: &Engage,
    s: &Step,
    lead: &[Seg],
    walk: &[Seg],
    said: &mut Said,
    arc_opened: &mut Option<OpenedArc>,
) -> Option<Point2> {
    let p = eng.p;
    // The level link's plane. Keep down reaches here only where the
    // stay-down descent could not be planned (a new ring, a tab, a ring
    // too short): retract and re-enter, as before the option.
    let raw_tz = match (s.first, p.links.level, s.traverse) {
        (_, _, Some(plane)) => plane,
        (true, _, _) => p.clearance_z,
        (false, Link::Retract, _) => eng.m.hop_z,
        (false, _, _) => p.clearance_z,
    };
    let tz = p.carried_hop(raw_tz);
    let cur = b.at();
    if !s.first {
        b.push(MoveKind::Rapid, Point3::new(cur.x, cur.y, tz), None);
    }
    let (e2, z) = (s.e2, s.z);
    if s.traverse.is_some() && (cur.x != e2.x || cur.y != e2.y) {
        b.push(MoveKind::Rapid, Point3::new(e2.x, e2.y, tz), None);
    }
    if s.inside && s.tabbed {
        // M8.2 C: the arm stands down where a tab is material. dive_room
        // and chord_clears certify against the eroded region - the FULL-
        // depth air - but a standing tab is material INSIDE that region
        // at this level: a helix orbit or a ramp chord certified here
        // could run straight through the tab it was told to leave.
        // Tabbed levels therefore take the clearance traverse and the
        // axial dive at the lead-in; the tab gets its cleanup at the
        // level above, where it is air.
        if s.arm != Entry3D::Plunge && !said.tabbed {
            b.note(
                "entry: no arm stands where a tab is material no \
                 certification can see - axial dive at the lead-in on \
                 tabbed levels",
            );
            said.tabbed = true;
        }
        let cur = b.at();
        b.push(MoveKind::Rapid, Point3::new(e2.x, e2.y, cur.z), None);
        graze(b, eng, e2, s.lead_top, s.arm, s.uncut);
        None
    } else if s.inside {
        // The bore side: the eroded region states the bounded air
        // exactly, so every arm certifies against it with the pocket
        // ladders' own machinery - the dive stands in the floor's room,
        // never dwells on the finished wall. A transition's helix pitch
        // rides along; the first entry keeps the entry's own law.
        let pitch = if s.first { 0.0 } else { p.links.helix_pitch };
        let bs = BoreStep {
            arm: s.arm,
            pitch,
            e2,
            z,
            prev_z: s.prev_z,
            tz,
            first: s.first,
            opened: s.opened,
            uncut: s.uncut,
            rzi: s.rzi,
        };
        bore_entry(b, eng, &bs, lead, walk, arc_opened)
    } else {
        // The wall side (explicit Outside, and every direct Auto): the
        // grown region holds the part's own interior, so a dive_room or a
        // chord on it would certify descents THROUGH the body (M8.1's
        // rule). A ramp needs neither: it zig-zags along the lead-in and
        // the ring, the path the level cuts at full depth anyway
        // (contour_wall_ramp). A helix has no bounded air here and stands
        // down to that ramp, named once. Where the ramp cannot stand (a
        // tabbed level, a path too short for the angle) the graze this
        // generator has always posted does, named once.
        if matches!(s.arm, Entry3D::Ramp | Entry3D::Helix) {
            if !s.tabbed && wall_ramp(b, eng, s, tz, lead, walk) {
                if s.arm == Entry3D::Helix && !said.helixed {
                    b.note("entry: the helix needs bounded air only a bore (Side::Inside) has - ramp along the lead-in and the ring instead");
                    said.helixed = true;
                }
                return None;
            }
            if !said.refused {
                b.note(format!(
                    "entry: the {} cannot stand on the wall side here ({}) - grazing dive at the lead-in",
                    word(s.arm),
                    if s.tabbed { "a standing tab is material the path cannot see" } else { "the lead-in and ring are too short for the ramp angle" }
                ));
                said.refused = true;
            }
        }
        let cur = b.at();
        b.push(MoveKind::Rapid, Point3::new(e2.x, e2.y, cur.z), None);
        graze(b, eng, e2, s.lead_top, s.arm, s.uncut);
        None
    }
}

/// The axial dive at the lead-in's start (tabbed bore levels, the wall
/// side): rapid to the plunge height over the top of the cut - air by the
/// generator's contract, nothing is engaged above it (M11.3) - then feed.
/// A tool that is not centre-cutting may not plunge here (the stock
/// beside the wall is not proved cleared): the operation is refused by
/// name. Below a ring's first level the dive pecks where it would go more
/// than one stepdown below the floor under the disc (#3678).
fn graze(b: &mut PathBuilder, eng: &Engage, e2: Point2, z: f64, arm: Entry3D, uncut: Option<f64>) {
    let p = eng.p;
    let a = &p.links.approach;
    let over = p.over_stock(e2);
    if !a.center_cutting && over {
        b.note_once(&format!(
            "{CENTER_CUT_REFUSAL} - the dive at the lead-in ({:.3}, {:.3}) is into material no helix or ramp can be proved beside; {}",
            e2.x,
            e2.y,
            graze_hint(arm, p.lead == Lead::None)
        ));
    }
    let feed = a.plunge(p.plunge_feed);
    contour_peck::dive(b, p, e2, z, uncut, eng.m.hop_z, feed, |b, d| {
        feed_down_over(b, e2, d, p.entry_top(), eng.m, feed, over)
    });
}

/// What the user can change to lift the refusal. The Arc entry is already
/// chosen when it reaches this dive, so it never says "pick the Arc entry"
/// (#3247): with no lead-in the arc stands down, so the lead-in is the
/// thing to set.
fn graze_hint(arm: Entry3D, no_lead_in: bool) -> &'static str {
    match (arm, no_lead_in) {
        (Entry3D::Arc, true) => {
            "the Arc entry does not run when the lead-in is None; set a Linear or Arc lead-in, or use a centre-cutting tool"
        }
        (Entry3D::Arc, false) => "the Arc entry found no room here (see the entry note); use a centre-cutting tool",
        _ => "pick the Arc entry or a centre-cutting tool",
    }
}
