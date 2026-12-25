//! #8529: a whole ring beside a "Do not touch" item that starts at a new
//! place. An item lower than the first level takes the room of the lead-in
//! from one level on, so that level's ring starts where the levels above
//! left stock standing. The entry then goes down one stepdown at a time
//! there; the plane above is read as open only where the posted cuts prove
//! it (`contour_avoid_stock`).
//!
//! The bore side's helix goes down beside the ring, in the core. The item
//! can move that place also while the lead-in and the ring stay on their
//! cuts, so the orbit is proved apart: a level above landed on its plane
//! with the same orbit, or the orbit is stepped down first.
//! Provenance: our own stepdown law of #8397 on a closed ring; the input
//! of issue #8529. No vendor material consulted.

use crate::cl::{Move, MoveKind, PathBuilder};
use crate::entry::Entry3D;
use crate::geo2d::Point2;
use crate::links::Link;

use super::arcs::{Seg, push_segs};
use super::contour_avoid_piece::AvoidSink;
use super::contour_avoid_stock::stock_planes;
use super::contour_comp;
use super::contour_entry::{Engage, OpenedArc, flatten, say};
use super::contour_step::{Said, Step, engage_level};
use super::face::GenError;
use super::ring::dist;

/// One level's ring as it was fitted: the lead-in from `e2`, the walk
/// along `poly` and the lead-out.
#[derive(Clone, Copy)]
pub(super) struct RingCut<'a> {
    pub e2: Point2,
    pub poly: &'a [Point2],
    pub lead: &'a [Seg],
    pub walk: &'a [Seg],
    pub out: &'a [Seg],
    pub z: f64,
    /// The plane of the level above.
    pub above: f64,
    /// Where the dive at `e2` stops: the level, or the lead height over it.
    pub lead_top: f64,
    pub arm: Entry3D,
    /// Does `e2` stand in the bore side's entry room?
    pub inside: bool,
}

/// The plane that the ring's start was stepped down to, and the plane of
/// the traverse to it.
#[derive(Clone, Copy)]
pub(super) struct Stepped {
    pub prev_z: f64,
    pub plane: f64,
}

/// Cut the lead-in and the lead-out of `c` one stepdown at a time where
/// the levels above left stock under them (the walk as well, where it is
/// not opened or does not close). `None`, and nothing posted, where the
/// level is within one stepdown of the opened stock already.
pub(super) fn step_to_start(
    b: &mut PathBuilder,
    eng: &Engage,
    c: &RingCut,
    hop_z: f64,
    sink: &mut AvoidSink,
    arc: &mut Option<OpenedArc>,
) -> Result<Option<Stepped>, GenError> {
    let p = eng.p;
    let (Some(&start), Some(&end)) = (c.poly.first(), c.poly.last()) else {
        return Ok(None);
    };
    let (lead, walk, out) = (flatten(c.e2, c.lead), flatten(start, c.walk), flatten(end, c.out));
    sink.opened.read(b.moves());
    let (top, tool_r) = (p.entry_top(), p.tool_diameter * 0.5);
    let planes_to = |paths: &[&[Point2]], z: f64| stock_planes(&sink.opened, top, p.stepdown, tool_r, paths, z);
    let walk_shut = planes_to(&[&walk], c.z).len() > 1;
    // The lead height keeps the start of each level's lead-in that much
    // higher, thus the lead-in is judged from there.
    if !walk_shut && planes_to(&[&out], c.z).len() <= 1 && planes_to(&[&lead], c.lead_top).len() <= 1 {
        return Ok(None);
    }
    let orbit = new_orbit(b, eng, c);
    let paths: Vec<&[Point2]> = [&lead, &walk, &out].into_iter().chain(&orbit).map(Vec::as_slice).collect();
    let mut planes = planes_to(&paths, c.z);
    planes.pop();
    if planes.is_empty() {
        return Ok(None);
    }
    if contour_comp::wanted(p) {
        return Err(contour_comp::refused_as(
            p,
            format!(
                "the ring at Z {:.3} starts at ({:.3}, {:.3}) beside a protected 'Do not touch' item, over stock that no level above cut",
                c.z, c.e2.x, c.e2.y
            ),
        )
        .with_ghost_moves(b.moves()));
    }
    say(
        &mut sink.lead_notes,
        format!(
            "entry: the ring at Z {:.3} starts at ({:.3}, {:.3}) beside 'Do not touch', where the levels above left stock - its start is cut one stepdown at a time",
            c.z, c.e2.x, c.e2.y
        ),
    );
    let cut = if walk_shut || dist(start, end) > 1e-6 { Cut::Ring } else { Cut::Leads };
    Ok(step_down(b, eng, c, &planes, cut, hop_z, sink, arc))
}

/// Cut the helix of `c` (its orbit and its link to the lead-in) one
/// stepdown at a time where no level above flew that orbit. `None`, and
/// nothing posted, where the column is open to the level above. The ring
/// itself is proved before this ([`step_to_start`]). The passes stand
/// before the lead-in, as the helix does, so a compensated span is whole.
pub(super) fn step_to_orbit(
    b: &mut PathBuilder,
    eng: &Engage,
    c: &RingCut,
    hop_z: f64,
    sink: &mut AvoidSink,
    arc: &mut Option<OpenedArc>,
) -> Option<Stepped> {
    let p = eng.p;
    let orbit = new_orbit(b, eng, c);
    if orbit.is_empty() {
        return None;
    }
    sink.opened.read(b.moves());
    let paths: Vec<&[Point2]> = orbit.iter().map(Vec::as_slice).collect();
    let mut planes = stock_planes(&sink.opened, p.entry_top(), p.stepdown, p.tool_diameter * 0.5, &paths, c.z);
    planes.pop();
    if planes.is_empty() {
        return None;
    }
    say(
        &mut sink.lead_notes,
        format!(
            "entry: the helix onto Z {:.3} at ({:.3}, {:.3}) goes down at a new place beside 'Do not touch', where no level above cut - it is cut one stepdown at a time",
            c.z, c.e2.x, c.e2.y
        ),
    );
    step_down(b, eng, c, &planes, Cut::Descent, hop_z, sink, arc)
}

/// The cuts of the bore side's helix onto `c`, each a polyline of tool
/// centers, or none where a level above landed on its plane with the same
/// orbit (or where the entry is not that helix). The descent is read from
/// the engagement itself, flown on a copy of the path.
fn new_orbit(b: &PathBuilder, eng: &Engage, c: &RingCut) -> Vec<Vec<Point2>> {
    if !c.inside || c.arm != Entry3D::Helix {
        return Vec::new();
    }
    let step = Step {
        arm: c.arm,
        e2: c.e2,
        z: c.z,
        prev_z: c.above,
        first: false,
        opened: true,
        inside: true,
        tabbed: false,
        lead_top: c.lead_top,
        uncut: None,
        rzi: 1,
        traverse: None,
    };
    let mut trial = b.clone();
    engage_level(&mut trial, eng, &step, c.lead, c.walk, &mut Said::default(), &mut None);
    let flown = trial.moves().get(b.moves_len()..).unwrap_or_default();
    let turn = |m: &Move| m.arc.as_ref().filter(|_| m.kind == MoveKind::Feed && m.to.z < m.from.z).map(|a| (a.center.x, a.center.y));
    // The last turn of an orbit lands on its start, at the level's plane.
    let Some((last, center)) = flown.iter().rev().find_map(|m| turn(m).map(|q| (m, q))) else {
        return Vec::new();
    };
    let same = |m: &Move| {
        turn(m) == Some(center) && m.to.x == last.to.x && m.to.y == last.to.y && m.to.z <= c.above + 1e-9
    };
    if b.moves().iter().any(same) {
        return Vec::new();
    }
    let mut out: Vec<Vec<Point2>> = Vec::new();
    let mut cutting = false;
    for m in flown {
        let feeds = m.kind != MoveKind::Rapid;
        if feeds && !cutting {
            out.push(vec![Point2::new(m.from.x, m.from.y)]);
        }
        cutting = feeds;
        if let Some(path) = out.last_mut().filter(|_| feeds) {
            path.extend(m.segments3(0.005).into_iter().map(|(_, q)| Point2::new(q.x, q.y)));
        }
    }
    out
}

/// What each extra pass cuts after its descent.
#[derive(Clone, Copy, PartialEq)]
enum Cut {
    /// Nothing: the descent alone was not opened.
    Descent,
    /// The lead-in and the lead-out.
    Leads,
    /// The two leads and the walk between them.
    Ring,
}

/// Enter `c` at each of `planes`, from the top of the material down.
#[allow(clippy::too_many_arguments)]
fn step_down(
    b: &mut PathBuilder,
    eng: &Engage,
    c: &RingCut,
    planes: &[f64],
    cut: Cut,
    hop_z: f64,
    sink: &mut AvoidSink,
    arc: &mut Option<OpenedArc>,
) -> Option<Stepped> {
    let p = eng.p;
    let plane = if p.links.level == Link::Retract && !sink.first_entry { hop_z } else { p.clearance_z };
    let mut prev = None;
    for &z in planes {
        let step = Step {
            arm: c.arm,
            e2: c.e2,
            z,
            prev_z: prev.unwrap_or(p.clearance_z),
            first: sink.first_entry,
            opened: prev.is_some() && c.arm != Entry3D::Arc,
            inside: c.inside,
            tabbed: false,
            lead_top: z,
            uncut: None,
            rzi: usize::from(prev.is_some()),
            traverse: Some(plane),
        };
        engage_level(b, eng, &step, c.lead, c.walk, &mut sink.said, arc);
        sink.first_entry = false;
        if cut != Cut::Descent {
            push_segs(b, c.lead, z, p.links.approach.lead_feed(p.feed));
            if cut == Cut::Ring {
                push_segs(b, c.walk, z, p.feed);
            }
            push_segs(b, c.out, z, p.feed);
        }
        prev = Some(z);
    }
    prev.map(|prev_z| Stepped { prev_z, plane })
}
