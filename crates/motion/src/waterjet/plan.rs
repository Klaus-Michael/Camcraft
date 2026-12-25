//! The waterjet cut's plans (#1883): per contour, where the jet pierces
//! and what it rides - the tight-hole rule of a hole too tight for its
//! leads, a tabbed contour as led-in stretches between its gaps, an
//! open run on its stated side. A closed contour with no tabs is seated
//! in `super::seat` (#5107).
//!
//! Provenance: see the module head (`super`). Leads and rides are the
//! shared sheet kernel's ([`crate::sheet::lead`]). Our own code.

use crate::cl::{CompSide, ContourRole};
use crate::geo2d::{Loop, Point2, Region};
use crate::machining2d::GenError;
use crate::path_picks::PickRole;
use crate::sheet::corner::Detour;
use crate::sheet::lead::{clear, lead, ride, LeadAsk, LeadStyle, Piece, LEAD_TRIES};
use crate::sheet::lead_plan::ContourLeads;
use crate::sheet::nest::Contour;
use crate::sheet::open::offset;
use crate::sheet::ring::{centroid, dist, nearest, unit, walk_from};
use crate::sheet::start::{edge_lead, open_edge_door};
use crate::sheet::tabs;
use crate::sheet::Voice;

use super::seat::{leads, leans, Seat};
use super::{OpenSide, WaterjetParams};

/// One pierce and what the jet rides from it: the lit pieces, and the
/// programmed part contour under control compensation - and, for the
/// path rules (#5052), how many lit pieces are the lead-in and the
/// lead-out, the lap of the ring the cut rides, its corner loops, and
/// the part contour under one stretch of a tabbed contour.
pub(super) struct Plan {
    pub pierce: Point2,
    pub lit: Vec<Piece>,
    pub comp: Option<(CompSide, Vec<Piece>)>,
    pub n_in: usize,
    pub n_out: usize,
    pub lap: f64,
    pub detours: Vec<Detour>,
    pub under: Option<Contour>,
}

/// The length of one lap of a closed ring.
pub(super) fn lap(ring: &[Point2]) -> f64 {
    let n = ring.len();
    (0..n).map(|i| dist(ring[i], ring[(i + 1) % n])).sum()
}

fn invalid(v: Voice, why: String) -> GenError {
    v.invalid(why)
}

/// The waste side's normal for travel `t`: a hole's waste is its
/// interior, an outline's its exterior; a CCW walk has its ring's
/// interior on the left.
pub(super) fn waste(t: Point2, inner: bool, ccw: bool) -> Point2 {
    if inner == ccw { Point2::new(-t.y, t.x) } else { Point2::new(t.y, -t.x) }
}

/// Is a contour of this role cut counter-clockwise?
pub(super) fn ccw_of(role: ContourRole, p: &WaterjetParams) -> bool {
    (role == ContourRole::Inner) != p.reversed
}

/// The tight-hole rule: a hole too tight for its leads, even shortened,
/// is pierced at its centre and led in straight to its ring; the
/// lead-out is kept only where it finds room.
/// `lead_out` is the contour's own lead-out length.
pub(super) fn tight_hole(ring: &[Point2], ccw: bool, lead_out: f64, p: &WaterjetParams, forbidden: Option<&Region>, notes: &mut Vec<String>, label: &str) -> Result<Plan, String> {
    let cpt = centroid(ring);
    let cut = Loop::new(ring.to_vec()).and_then(|l| Region::new(vec![l])).map_err(|e| format!("its ring is unusable: {e}"))?;
    if !cut.contains(cpt) || !clear(forbidden, &[cpt]) {
        return Err("its centre stands outside its own cut - a centre pierce has no room either".into());
    }
    let (seg, s) = nearest(ring, cpt);
    let walk = walk_from(ring, seg, s, ccw);
    let t_out = unit(walk[walk.len() - 2], s);
    let mut lit = vec![Piece::Line(s)];
    lit.extend(ride(&walk));
    let mut quiet = Vec::new();
    let ask_out = LeadAsk { s, t: t_out, n: waste(t_out, true, ccw), len: lead_out, style: LeadStyle::Perpendicular, entry: false };
    let mut n_out = 0;
    if let Some((_, out)) = lead(ask_out, forbidden, LEAD_TRIES, &mut quiet, (p.voice.short, label)) {
        n_out = out.len();
        lit.extend(out);
    }
    notes.push(format!(
        "{}: {label} is a tight hole - pierced at its centre and led in straight, its arc leads have no room",
        p.voice.short
    ));
    if p.control_comp {
        notes.push(format!("{}: {label} (tight hole) rides the computer's kerf offset - G41/G42 needs room for its leads", p.voice.short));
    }
    if !p.finish.is_plain() {
        notes.push(format!("{}: {label} (tight hole) takes no corner loops and no overcut - its rule cuts the plain lap", p.voice.short));
    }
    Ok(Plan { pierce: cpt, lit, comp: None, n_in: 1, n_out, lap: lap(ring), detours: Vec::new(), under: None })
}

/// Plan the stretches of a tabbed contour, each led in and out.
///
/// Every stretch end stands next to a tab gap, so each lead style that
/// leans to the gap is laid square to the cut (`LeadStyle::beside_tab`,
/// the plasma rule, #4586): an arc or a tangent lead-in comes from behind
/// its start and an arc or a tangent lead-out runs on past its end -
/// into the gap - and the two kerfs under one tab can meet and cut the
/// tab free of the sheet. Square leads leave the tab's full width
/// between them. Under an edge start each stretch is led in straight
/// from off the plate on its own, or refused by name. A start or exit
/// pick on a tabbed contour is refused by name (#3983, the plasma's
/// rule): the cut has no one start, and a pick never moves a tab.
pub(super) fn tabbed(seat: &Seat<'_>, stretches: &[Vec<Point2>], notes: &mut Vec<String>) -> Result<Vec<Plan>, GenError> {
    let Seat { c, p, label, ask, .. } = *seat;
    if let Some(at) = ask.start.map(|q| q.at(PickRole::Start)).or_else(|| ask.exit.map(|q| q.at(PickRole::Exit))) {
        return Err(invalid(p.voice, format!(
            "{at}: {label} is held by tabs - each stretch between two tabs is pierced on its own, so the cut has no one start or exit; clear the point, or take the tabs off this contour"
        )));
    }
    let forbidden = seat.ground.forbidden;
    let inner = c.role == ContourRole::Inner;
    let ccw = ccw_of(c.role, p);
    let asked = (seat.leads.style_in, seat.leads.style_out);
    if (asked.0 == LeadStyle::Arc || asked.1 == LeadStyle::Arc) && (seat.leads.lead_in > 0.0 || seat.leads.lead_out > 0.0) {
        notes.push(format!(
            "{}: {label} (tabbed) is led in and out straight - an arc lead beside a tab would cut into the tab's bridge",
            p.voice.short
        ));
    }
    if !p.finish.is_plain() {
        notes.push(format!(
            "{}: {label} (tabbed) takes no corner loops and no overcut - each stretch ends beside a tab",
            p.voice.short
        ));
    }
    let l = ContourLeads { style_in: asked.0.beside_tab(), style_out: asked.1.beside_tab(), ..seat.leads };
    let plate = if p.leads.edge_start { Some(seat.plate()?) } else { None };
    let mut out = Vec::with_capacity(stretches.len());
    for (j, run) in stretches.iter().enumerate() {
        let n = run.len();
        let (s, e) = (run[0], run[n - 1]);
        let (t_in, t_out) = (unit(s, run[1]), unit(run[n - 2], e));
        let here = format!("{label} stretch {}", j + 1);
        let edge = match plate {
            Some(plate) => Some(edge_lead(s, plate, forbidden, p.kerf * 0.5).ok_or_else(|| {
                invalid(p.voice, format!(
                    "{here}: the edge start finds no clear straight path from the plate edge to the start of this stretch - each stretch between two tabs starts off the plate on its own; move the tab, take the tabs off this contour, or clear the edge start"
                ))
            })?),
            None => None,
        };
        let (pierce, lead_in, lead_out) = leads((s, t_in), (e, t_out), (inner, ccw), &l, edge, p, forbidden, (notes, &here))
            .map_err(|end| invalid(p.voice, format!("{here}: the lead-{end} beside a tab finds no room - move the tab, or shorten the lead")))?;
        let (n_in, n_out) = (lead_in.len(), lead_out.len());
        let mut lit = lead_in;
        lit.extend(ride(run));
        lit.extend(lead_out);
        // The rules read the corners of the part contour under the stretch.
        let under = Contour::run(tabs::under(&c.pts, run, ccw));
        out.push(Plan { pierce, lit, comp: None, n_in, n_out, lap: 0.0, detours: Vec::new(), under: Some(under) });
    }
    // Said, not dropped in silence (#5107): what the lead plan asked and
    // a tabbed contour does not take as asked.
    if leans(asked.0) || leans(asked.1) {
        notes.push(format!(
            "{}: {label} (tabbed) is led in and out square to the cut - its tangent or angled lead would run over a tab",
            p.voice.short
        ));
    }
    if seat.leads.corner_start {
        notes.push(format!("{}: {label} (tabbed) starts each stretch beside its tab - the corner start is not used", p.voice.short));
    }
    if plate.is_some() {
        notes.push(format!(
            "{}: {label} (tabbed) starts each of its {} stretch(es) off the plate edge - a straight lead-in from the edge, with no pierce on the plate",
            p.voice.short,
            out.len()
        ));
    }
    if p.control_comp {
        notes.push(format!("{}: {label} (tabbed) rides the computer's kerf offset - each stretch is too short a G41/G42 span to trust", p.voice.short));
    }
    Ok(out)
}

/// Plan an open run on the stated side.
/// Under an edge start the run must start off the plate already
/// (`sheet::start::open_edge_door`).
pub(super) fn open(c: &Contour, p: &WaterjetParams, plate: Option<&Region>, notes: &mut Vec<String>, label: &str) -> Result<Plan, GenError> {
    let r = p.kerf * 0.5;
    let pts = match p.open_side {
        OpenSide::Center => c.pts.clone(),
        OpenSide::Left => offset(&c.pts, r, p.cut_z, p.voice)?,
        OpenSide::Right => offset(&c.pts, -r, p.cut_z, p.voice)?,
    };
    if p.leads.edge_start {
        open_edge_door(pts.first().copied(), plate, r, label, p.voice)?;
    }
    let Some((&pierce, rest)) = pts.split_first() else {
        return Err(invalid(p.voice, format!("{label} has no length - there is nothing to cut along")));
    };
    let side = match p.open_side {
        OpenSide::Center => "on its centre line",
        OpenSide::Left => "with the kerf left of its travel",
        OpenSide::Right => "with the kerf right of its travel",
    };
    notes.push(format!("{}: {label} is an open run, cut {side} - pierced at its start, no leads, not judged by the kerf law", p.voice.short));
    let lit = rest.iter().copied().map(Piece::Line).collect();
    Ok(Plan { pierce, lit, comp: None, n_in: 0, n_out: 0, lap: 0.0, detours: Vec::new(), under: None })
}
