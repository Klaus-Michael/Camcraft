//! The contour's bore-side entry arms (moved out of `contour_entry.rs`
//! by M11.3, which gives them the approach parameters - ramp angle and
//! leg, ramp to depth, helix radius range / pitch / sense, arc radius and
//! sweep, plunge height and feeds - and the one-entry law: a plunge or
//! helix that fits ends ON the lead-in's start, and every descent starts
//! just over the material).
//!
//! Provenance: standard CNC entry motions (plunge, linear and zig-zag
//! ramp, helical interpolation, circular ramp) per public G-code manuals
//! and machining handbooks; the legality is the pocket ladders' own
//! (M8.1's superset law, `entry::dive_room`, `entry_arc`). No vendor
//! material consulted.

use crate::approach::{CENTER_CUT_REFUSAL, NOT_CENTER_CUTTING};
use crate::cl::{Move, MoveKind, PathBuilder, lattice};
use crate::entry::{Entry3D, disc_clears, dive_room, helix_about};
use crate::geo2d::Point2;
use crate::geometry::Point3;
use crate::links::helix_turns;

use super::arc_cross::seg_crosses_prior;
use super::arcs::{ARC_FIT_TOL, Seg};
use super::contour_bore_chord::{ChordColumn, chord_within_step};
use super::contour_entry::{Engage, OpenedArc, bore_arc_entry, flatten, seg_dist};
use super::contour_wall_ramp::zig_segs_onto;
use super::contour_pass_floor::opened_dive;
use super::descent::{Lvl, dive_link};
use super::descent_dive::{dive_point, substituted_dive_at};
use super::descent_pass_room::{along_pass, links_to};
use super::slots::chord_clears;
use super::start_plane::{lifted_from, lifted_or_fed, lifted_ramp_top};

/// One bore-side descent's level facts.
pub(super) struct BoreStep {
    pub arm: Entry3D,
    /// A transition helix's Z per turn (0: the entry's law).
    pub pitch: f64,
    pub e2: Point2,
    pub z: f64,
    pub prev_z: f64,
    /// The plane the tool traverses at.
    pub tz: f64,
    /// Is this the path's first engagement (its descent starts over the
    /// top of the cut)?
    pub first: bool,
    /// Did an earlier descent of the same arm open this column down to
    /// `prev_z` (#2004)? Else the core stands at the top of the cut there.
    pub opened: bool,
    /// #3678 / #8444: uncut floor over a lower level's dive.
    pub uncut: Option<f64>,
    /// #8267: ring level index for unopened `Arc` transition pre-stepping.
    pub rzi: usize,
}

/// The bore side (`Side::Inside`, untabbed): the eroded region states
/// the bounded air exactly, so every arm certifies against it with the
/// pocket ladders' own machinery. At clearance, the entry's own arm and
/// a zero plunge height this posts the pre-M11.3 descent.
pub(super) fn bore_entry(
    b: &mut PathBuilder,
    eng: &Engage,
    s: &BoreStep,
    lead: &[Seg],
    walk: &[Seg],
    arc_opened: &mut Option<OpenedArc>,
) -> Option<Point2> {
    let Engage { p, center, cert, plan, m, .. } = *eng;
    let a = &p.links.approach;
    let BoreStep { arm, e2, z, prev_z, tz, .. } = *s;
    // The material's top over this level: the plane above, or the top
    // of the cut on the first engagement; descents start that high plus
    // the plunge height (above it: rapid).
    // #2004: a transition whose column no earlier descent opened meets the
    // core at the top of the cut - the bore side's rings sweep only their
    // band - so it starts over the top, never at the plane above.
    // #1559: on the first engagement and in an unopened column, the top is
    // the carried stock's where the application stated one (`entry_top`;
    // the top of the cut otherwise, as before).
    let fresh = !s.first && !s.opened && prev_z < p.clearance_z && tz > prev_z;
    let mat_top = if s.first || prev_z >= p.clearance_z {
        p.entry_top().min(prev_z)
    } else if fresh {
        p.entry_top().max(prev_z)
    } else {
        prev_z
    };
    // #6138: an opened column's lower level lifted to `tz` first, so its
    // ramp, arc and helix start the plunge height over the floor above
    // (capped at `tz`), never on that floor - the start plane the pocket
    // ladder and the wall ramp take (`start_plane`).
    let lower = !(s.first || prev_z >= p.clearance_z || fresh);
    let from = if lower {
        lifted_from(prev_z, tz, a.plunge_height)
    } else {
        (mat_top + a.plunge_height).min(if fresh { tz } else { prev_z })
    };
    let ramp_zf = match (a.ramp_to_depth, lower) {
        (true, true) => lifted_ramp_top(p.entry_top(), a.plunge_height, prev_z, tz),
        (true, false) => (p.entry_top() + a.plunge_height).min(prev_z),
        (false, _) => from,
    };
    // The level's first cut, as the pocket ladders read theirs: the
    // lead-in and the ring from the lead-in's start - where an entry that
    // cannot close on the start lands a little along it and links back
    // on the cut's own line (M11.3 owed: one descent per level, never the
    // floor's room and a second dive while the ring has room).
    let path = flatten(e2, &[lead, walk].concat());
    let lvl = Lvl { cen: cert, passes: plan, pass: &path, walk: None, mat_top, lift_mat_top: mat_top };
    let fd = a.descent_feed(p.feed);
    let pf = a.plunge(p.plunge_feed);
    let cur = b.at();
    let leg = Point2::new(cur.x, cur.y);
    // A lower level's arm from its start plane, or the shared stand-in
    // where it crosses an earlier move or no longer fits; elsewhere the arm
    // as it is. `None`: nothing fits.
    type Go<'g> = &'g dyn Fn(&mut PathBuilder, Point2, f64) -> Option<(Point2, Option<Point2>)>;
    let lifted = |b: &mut PathBuilder, zf: f64, go: Go| {
        if lower { lifted_or_fed(b, leg, tz, from, zf, prev_z, pf, go) } else { go(b, leg, zf).map(|(_, r)| r) }
    };
    // #2301: the material's top over an axial dive at `d` (the plane
    // above only where that column was opened, else the uncut core's).
    let top_at = |b: &PathBuilder, d: Point2| {
        if s.first || prev_z >= p.clearance_z { mat_top } else { column_top(b.moves(), &path, d, prev_z, p.entry_top()) }
    };
    let sub = |b: &mut PathBuilder, why: &str| {
        if !a.center_cutting {
            b.note_once(&format!("{CENTER_CUT_REFUSAL} - {why}, on the bore side at ({:.3}, {:.3})", e2.x, e2.y));
        }
        // #8368: a lower level dives only where the level above opened the column.
        let at = dive_point(&lvl, e2, m);
        let above = (!(s.first || prev_z >= p.clearance_z)).then_some(prev_z);
        let d = opened_dive(b, at.unwrap_or(e2), e2, z, above, p.tool_diameter * 0.5);
        let at = if d == at.unwrap_or(e2) { at } else { Some(d) };
        let at_d = Lvl { mat_top: top_at(b, d), ..lvl };
        substituted_dive_at(b, &at_d, e2, z, m, why, tz, at)
    };
    if !a.center_cutting && arm == Entry3D::Plunge {
        b.note_once(&format!("{NOT_CENTER_CUTTING} - the bore side's plunge entry"));
        return sub(b, "the plunge arm");
    }
    match arm {
        Entry3D::Plunge => match super::contour_step::bore_plunge(b, eng, s, &lvl, leg, mat_top, pf) {
            Ok(link) => link,
            Err(why) => sub(b, why),
        },
        Entry3D::Ramp if a.ramp_zigs() => {
            // M11.3 B: zig-zag at the angle along the lead-in and the
            // ring - every point on a path the room law proved.
            let go = |b: &mut PathBuilder, leg: Point2, zf: f64| {
                zig_segs_onto(b, e2, lead, walk, leg, tz, zf, z, a.ramp_angle, a.ramp_max_len, p.tolerance, fd).then_some((e2, None))
            };
            match lifted(b, ramp_zf, &go) {
                Some(link) => link,
                None => sub(b, "the lead-in and ring are too short for the entry ramp's angle and length"),
            }
        }
        Entry3D::Ramp => {
            // One chord test covers the whole interpolated descent (M8.1's
            // superset law at its simplest - a planar contour's single
            // center); the leg limit takes the chord's last stretch.
            // #1664: the chord stands only where it is no steeper than the
            // entry ramp angle (3 deg by default). On a closed
            // ring the leg IS the ring's start, so the chord has no run:
            // the ramp zig-zags along the lead-in and the ring at the
            // angle instead, and where they are too short the dive is
            // named and flown at the plunge feed - never a straight-down
            // feed at the cutting feed.
            let angle = if !s.first && p.links.transition == Some(Entry3D::Ramp) {
                level_angle(p.links.ramp_angle)
            } else {
                crate::links::DEFAULT_RAMP_ANGLE
            };
            if !chord_clears(center, leg, e2) {
                return sub(b, "the ramp's chord is blocked");
            }
            let st = a.ramp_start(leg, e2);
            let st = if chord_clears(center, st, e2) { st } else { leg };
            // #8398: the chord also stands only where it meets no more
            // stock than the level's own step: on a lower level the core
            // off the path stands at the top of the cut, so a chord across
            // it is a full-depth feed, never a ramp.
            let thin = |b: &PathBuilder, zf: f64| {
                // `top_at` at each read, with the path and the plunges near the chord taken once.
                let col = (!(s.first || prev_z >= p.clearance_z)).then(|| ChordColumn::new(b.moves(), &path, st, e2, prev_z, p.entry_top()));
                chord_within_step(st, e2, zf, z, mat_top - z, p.tool_diameter, |q| col.as_ref().map_or(mat_top, |c| c.top(q)))
            };
            let go = |b: &mut PathBuilder, leg: Point2, zf: f64| {
                if within_angle(st, e2, zf - z, angle) && thin(b, zf) {
                    let cz = b.at().z;
                    if st.x != leg.x || st.y != leg.y {
                        b.push(MoveKind::Rapid, Point3::new(st.x, st.y, cz), None);
                    }
                    b.push(MoveKind::Rapid, Point3::new(st.x, st.y, zf), None);
                    b.push(MoveKind::Feed, Point3::new(e2.x, e2.y, z), Some(fd));
                    Some((st, None))
                } else {
                    zig_segs_onto(b, e2, lead, walk, leg, tz, zf, z, angle, a.ramp_max_len, p.tolerance, fd).then_some((e2, None))
                }
            };
            match lifted(b, ramp_zf, &go) {
                Some(link) => link,
                None => sub(b, "the lead-in and ring are too short to ramp at the angle"),
            }
        }
        Entry3D::Arc => {
            // The circular ramp onto the lead-in's own first move,
            // certified by the ramp's chord law (see `entry_arc`).
            let first = lead.first().or(walk.first());
            let err = std::cell::Cell::new("the arc entry does not fit");
            let next_open = std::cell::Cell::new(None);
            let go = |b: &mut PathBuilder, _: Point2, zf: f64| {
                bore_arc_entry(b, p, center, *arc_opened, e2, z, prev_z, tz, zf, mat_top, s.first, s.rzi, first)
                    .map(|opened| {
                        next_open.set(Some(opened));
                        (opened.start, None)
                    })
                    .map_err(|e| err.set(e))
                    .ok()
            };
            match lifted(b, from, &go) {
                Some(link) => {
                    *arc_opened = next_open.get();
                    link
                }
                None => sub(b, err.get()),
            }
        }
        Entry3D::Helix => {
            // M11.3: the orbit placed to close ON the lead-in's start
            // where a center a radius off it has the room, else on the
            // first cut a little along it (linked back to the start on the
            // cut's own line), else on an earlier band's orbit (#7158), else
            // the floor's widest room with a link; radii down to the minimum.
            // #7587: a later band first goes down in a column an earlier
            // band opened at this level, and feeds out to its pass start.
            let n0 = b.moves_len();
            let opened = super::contour_band_column::opened_column_entry(b, eng, s, &lvl);
            if b.moves_len() > n0 {
                return opened;
            }
            let pitch_of = |r: f64| if s.pitch > 0.0 { s.pitch } else { a.entry_pitch(r) };
            let along: Vec<Point2> = along_pass(&lvl, m).into_iter().filter(|&q| links_to(&lvl, q, e2)).collect();
            let go = |b: &mut PathBuilder, leg: Point2, from: f64| helix_onto(b, eng, s, &lvl, &along, &pitch_of, leg, from);
            match lifted(b, from, &go) {
                Some(link) => link,
                None => {
                    let turns_ok = a.helix_radii(p.helix_radius).into_iter().any(|r| helix_turns(from - z, r, pitch_of(r)).is_some());
                    sub(b, if turns_ok { "the widened disc fits nowhere at this level" } else { "the helix pitch asks too many turns" })
                }
            }
        }
    }
}

/// The bore side's helix from `from` (M11.3): the orbit placed to close
/// ON the lead-in's start where a center a radius off it has the room, else
/// on the first cut a little along it, else on an earlier band's orbit that
/// still fits (#7158), else the floor's widest room with a link; radii down
/// to the minimum. A site that crosses a feed of an earlier band is passed
/// over ([`orbit_crosses`]). `None` (nothing posted) where none fits.
///
/// The site never depends on the level's own Z: a lower level starts at the
/// plane above (`BoreStep::opened`), which is open only under the orbit that
/// the level above flew. So each level of a band must take the same site.
#[allow(clippy::too_many_arguments)]
fn helix_onto(
    b: &mut PathBuilder,
    eng: &Engage,
    s: &BoreStep,
    lvl: &Lvl,
    along: &[Point2],
    pitch_of: &dyn Fn(f64) -> f64,
    leg: Point2,
    from: f64,
) -> Option<(Point2, Option<Point2>)> {
    let Engage { p, center, m, prior, .. } = *eng;
    let a = &p.links.approach;
    let BoreStep { e2, z, tz, .. } = *s;
    let fd = a.descent_feed(p.feed);
    for r in a.helix_radii(p.helix_radius) {
        let Some(t) = helix_turns(from - z, r, pitch_of(r)) else {
            continue;
        };
        let at_e = std::iter::once(e2).chain(along.iter().copied()).flat_map(|q| {
            (0..8).filter_map(move |k| {
                let (sn, cs) = (f64::from(k) * std::f64::consts::FRAC_PI_4).sin_cos();
                let c = Point2::new(lattice(q.x + r * cs), lattice(q.y + r * sn));
                disc_clears(center, c, r + 1e-3).then_some((q, c))
            })
        });
        // #7158: an earlier band's own orbit, where it still fits: the
        // same circle descends through the column that band cleared.
        let earlier = earlier_orbits(prior, r).into_iter().filter(|&(_, c)| disc_clears(center, c, r + 1e-3));
        let room = std::iter::once_with(|| {
            dive_room(center, r + 1e-3).map(|c| {
                let d = Point2::new(c.x - r, c.y);
                (d, Point2::new(lattice(d.x + r), lattice(d.y)))
            })
        })
        .flatten();
        // The first site whose helix crosses no feed of an earlier band;
        // where every site does, the first one (the verifier names it).
        // Judged over the band's full depth, so each level answers the same.
        let top = (p.entry_top() + a.plunge_height.max(0.0)).min(p.clearance_z);
        let crosses = |&(d, c): &(Point2, Point2)| orbit_crosses(d, c, top, p.bottom_z, prior);
        let mut sites = at_e.chain(earlier).chain(room).peekable();
        let first = sites.peek().copied();
        let placed = if prior.is_empty() { first } else { sites.find(|s| !crosses(s)).or(first) };
        if let Some((d, c)) = placed {
            if leg.x != d.x || leg.y != d.y {
                b.push(MoveKind::Rapid, Point3::new(d.x, d.y, tz), None);
            }
            if r < p.helix_radius {
                b.note_once(&format!("entry: the helix fits only under its radius - flown at {r:.3} mm, within the minimum radius"));
            }
            b.push(MoveKind::Rapid, Point3::new(d.x, d.y, from), None);
            helix_about(b, d, c, from, z, t, fd, !a.helix_cw);
            return Some((d, dive_link(b, lvl, d, e2, z, m)));
        }
    }
    None
}

/// Does the circle about `c` through `d` cross a feed of `prior` at any
/// depth from `top` down to `bottom` (#7158)? Each chord is held over the
/// whole range, not over the turn that cuts it: the answer is the same for
/// each level of the band, and it never misses a crossing of one of them.
fn orbit_crosses(d: Point2, c: Point2, top: f64, bottom: f64, prior: &[Move]) -> bool {
    let mut orbit = PathBuilder::new(Point3::new(d.x, d.y, top));
    helix_about(&mut orbit, d, c, top, bottom, 1.0, 1.0, true);
    orbit.moves().iter().flat_map(|m| m.chords(ARC_FIT_TOL)).any(|(a0, a1)| seg_crosses_prior(a0, a1, top, bottom, prior))
}

/// The helix orbits of `prior` of radius `r` (#7158): `(start, center)`
/// of each descending arc, in move order, each start once. An orbit
/// flown again on its own circle and in its own sense crosses none of it.
fn earlier_orbits(prior: &[Move], r: f64) -> Vec<(Point2, Point2)> {
    let mut out: Vec<(Point2, Point2)> = Vec::new();
    for mv in prior {
        let Some(arc) = mv.arc.as_ref().filter(|_| mv.kind == MoveKind::Feed && mv.to.z < mv.from.z) else {
            continue;
        };
        let (d, c) = (Point2::new(mv.from.x, mv.from.y), Point2::new(arc.center.x, arc.center.y));
        if (dist(d, c) - r).abs() <= 1e-6 && !out.iter().any(|&(e, f)| e == d && f == c) {
            out.push((d, c));
        }
    }
    out
}

/// The material's top over an axial dive at `d` on a later level
/// (#2301). The bore side cuts only its ring and never the core inside
/// it, so the plane above `prev_z` is the top only where the column at
/// `d` was opened: `d` on the level's path (the lead-in and the ring,
/// cut on every level above), or an earlier plunge at `d` down to the
/// plane above. Elsewhere the dive's footprint meets the core, which
/// stands at the top of the material `top` (carried stock included).
pub(super) fn column_top(done: &[Move], path: &[Point2], d: Point2, prev_z: f64, top: f64) -> f64 {
    let on_path = (path.len() == 1 && dist(path[0], d) <= ON_PATH)
        || path.windows(2).any(|w| seg_dist(w[0], w[1], d) <= ON_PATH);
    let dived = done.iter().any(|mv| {
        mv.kind == MoveKind::Plunge && mv.to.x == d.x && mv.to.y == d.y && mv.to.z <= prev_z + 1e-9
    });
    if on_path || dived { prev_z } else { top.max(prev_z) }
}

/// How far off the path a dive still counts as on it (mm): a sliver
/// this thin is far under verify's footprint tolerance.
pub(super) const ON_PATH: f64 = 1e-4;

pub(super) fn dist(a: Point2, b: Point2) -> f64 {
    (a.x - b.x).hypot(a.y - b.y)
}

/// The level ramp's angle (degrees): the links' own where it is a real
/// descent angle, else the default (a file that never set it).
pub(super) fn level_angle(deg: f64) -> f64 {
    if deg.is_finite() && deg > 0.0 && deg < 90.0 { deg } else { crate::links::DEFAULT_RAMP_ANGLE }
}

/// Does the chord `st -> e` drop `dz` no steeper than `deg` degrees? A
/// chord with no run never does (it is a plunge, #1664).
fn within_angle(st: Point2, e: Point2, dz: f64, deg: f64) -> bool {
    let run = (e.x - st.x).hypot(e.y - st.y);
    run > 0.0 && run.is_finite() && dz <= deg.to_radians().tan() * run
}
