//! The plasma cut's moves (#670): per contour in cut order, the torch-
//! off travel at the clearance plane, the descent to the cut plane,
//! the lit lead-in, contour and lead-out (or a small hole's centre
//! lead-in and overburn), and the torch spans that say so - then the
//! kerf law over every lit move of a closed contour.
//!
//! Provenance: see the module head (`super`): Hypertherm's direction
//! rule, the LinuxCNC Plasma Primer's small-hole rule, Tormach's
//! PathPilot G41/G42 entry rule; lead arcs are plain circle geometry.
//! Our own code.

use crate::cl::{CompSide, CompSpan, ContourRole, Move, MoveKind, PathBuilder, Toolpath, TorchDwell, TorchSpan};
use crate::geo2d::{Loop, Point2, Region};
use crate::geometry::Point3;
use crate::machining2d::GenError;
use crate::path_picks::{PathPicks, PickRole};
use crate::sheet::corner::Detour;
use crate::sheet::lead_plan::ContourLeads;

use crate::sheet::laws::cover_law;
use crate::sheet::lead::{clear, push_piece, ride, Piece};
use crate::sheet::nest::Contour;
use crate::sheet::rules_apply::signal_spans;
use crate::sheet::ring::{along, centroid, dist, kerf_ring, nearest, walk_from};
use crate::sheet::start::open_edge_door;
use crate::sheet::tabs::{self, Gap};
use crate::sheet::{Lit, Voice};

use super::path_rules::{self, Planned};
use crate::sheet::picks::{assign, length, run_on, Ask};
use super::roles::build_forbidden;
use super::seat::{Ground, Seat};
use super::tabbed;
use super::{header, PlasmaParams, SMALL_HOLE_THICKNESS};

/// One contour, planned: where the torch pierces, what it rides lit,
/// the feed factor of the small-hole rule, and the programmed part
/// contour under control compensation - and, for the path rules
/// (#4583), how many lit pieces are the lead-in and the lead-out and the
/// lap of the ring the cut rides. `under` is the part contour under one
/// stretch of a tabbed contour (#4585): the rules read its corners.
pub(super) struct Plan {
    pub(super) pierce: Point2,
    pub(super) lit: Vec<Piece>,
    pub(super) small: Option<f64>,
    pub(super) comp: Option<(CompSide, Vec<Piece>)>,
    pub(super) n_in: usize,
    pub(super) n_out: usize,
    pub(super) lap: f64,
    pub(super) under: Option<Contour>,
    /// The corner loops of the ride (#4584), for the path rules.
    pub(super) detours: Vec<Detour>,
}

/// Does the small-hole rule cut `c`: a hole under the threshold
/// diameter, or under 1.5x the plate thickness across?
pub(super) fn is_small(c: &Contour, p: &PlasmaParams) -> bool {
    let eq_d = 2.0 * (c.area / std::f64::consts::PI).sqrt();
    c.role == ContourRole::Inner && (eq_d < p.small_hole_dia || eq_d < SMALL_HOLE_THICKNESS * p.thickness)
}

/// The length of one lap of a closed ring.
fn lap(ring: &[Point2]) -> f64 {
    let n = ring.len();
    (0..n).map(|i| crate::sheet::ring::dist(ring[i], ring[(i + 1) % n])).sum()
}

fn invalid(why: String) -> GenError {
    Voice::PLASMA.invalid(why)
}

/// Plan one closed contour (the kerf ring, its start, leads or the
/// small-hole rule, and the programmed contour under G41/G42). `ask` is
/// what the user's picks ask of this contour (#3334): the start lands on
/// the start pick's projection, and the cut runs on past its start to
/// the exit pick's projection. No pick keeps the automatic seam. `gaps`
/// are the tab gaps of a contour that tabs hold (#4585): it is planned
/// as one stretch between each two gaps, through the same edge-start
/// checks and the same leads - one plan for each torch strike.
fn plan_closed(
    (c, reverse): (&Contour, bool),
    p: &PlasmaParams,
    (ask, leads): (Ask, ContourLeads),
    ground: Ground,
    gaps: Option<&[Gap]>,
    notes: &mut Vec<String>,
    label: &str,
) -> Result<Vec<Plan>, GenError> {
    let r = p.kerf * 0.5;
    let forbidden = ground.forbidden;
    let ring = kerf_ring(c, r, label, Voice::PLASMA)?;
    let inner = c.role == ContourRole::Inner;
    let ccw = (inner != p.reversed) ^ reverse;
    if inner && p.leads.edge_start {
        // #4586: no straight path from the plate edge reaches a hole
        // without a cut through the part around it.
        return Err(invalid(format!(
            "{label} is a hole - an edge start cannot reach it from the plate edge without a cut through the part; cut the holes in an operation that pierces, or clear the edge start"
        )));
    }
    if let Some(gaps) = gaps {
        // #4585: each stretch enters through the seat, as a whole
        // contour does - never round the edge start or the leads.
        return tabbed::plan(&Seat { c, ring: &ring, p, leads, ask, ground, label, reverse }, gaps, notes);
    }
    if is_small(c, p) {
        // The Primer's small-hole rule: pierce near the centre, lead
        // in perpendicular, no lead-out, the overburn, the slow feed.
        let cpt = centroid(&c.pts);
        let cut = Region::new(vec![Loop::new(ring.clone())?])?;
        if !cut.contains(cpt) || !clear(forbidden, &[cpt]) {
            return Err(invalid(format!(
                "{label} is a small hole whose centre stands outside its own cut - the perpendicular lead-in from the centre has no room"
            )));
        }
        let (seg, s) = nearest(&ring, ask.start.map_or(cpt, |q| q.foot));
        if let Some(q) = ask.start {
            // The rule's lead-in is straight from the centre. To a picked
            // start it must stay inside the hole's own cut.
            let at = q.at(PickRole::Start);
            let line: Vec<Point2> =
                (0..=8).map(|i| f64::from(i) / 8.0).map(|f| Point2::new(cpt.x + (s.x - cpt.x) * f, cpt.y + (s.y - cpt.y) * f)).collect();
            if !clear(forbidden, &line) || line[..8].iter().any(|m| !cut.contains(*m)) {
                return Err(invalid(format!(
                    "{at}: the straight lead-in from the centre of {label} (a small hole) would cross the part - pick another point on the hole, or clear the start point"
                )));
            }
            notes.push(format!("plasma: {label} (small hole) is led in from its centre to the {at}"));
        }
        let walk = walk_from(&ring, seg, s, ccw);
        let mut lit = vec![Piece::Line(s)];
        lit.extend(ride(&walk));
        let tail = match ask.exit {
            None => {
                // #4768: `along` stops at the end of the walk, so an
                // overburn longer than one lap would be cut short with no
                // word. Refuse it by name instead.
                let lap: f64 = walk.windows(2).map(|w| (w[1].x - w[0].x).hypot(w[1].y - w[0].y)).sum();
                if p.overburn > lap + 1e-9 {
                    return Err(invalid(format!(
                        "{label} (a small hole) walks {lap:.3} mm all round, shorter than its {:.3} mm overburn - shorten the overburn, or cut it with the normal rule",
                        p.overburn
                    )));
                }
                along(&walk, p.overburn)
            }
            Some(q) => {
                // The overburn keeps its law: the torch goes off at the
                // exit, and the exit stands at or past the overburn.
                let at = q.at(PickRole::Exit);
                let ext = run_on(&walk, nearest(&ring, q.foot).1);
                let run = length(s, &ext);
                if run + 1e-9 < p.overburn {
                    return Err(invalid(format!(
                        "{at}: the exit stands {run:.3} mm past the start of {label}, inside its {:.3} mm overburn - move the exit point farther along the cut, shorten the overburn, or clear the exit point",
                        p.overburn
                    )));
                }
                notes.push(format!(
                    "plasma: {label} (small hole) runs on {run:.3} mm past its start to the {at} - the torch goes off there, with no lead-out"
                ));
                ext
            }
        };
        lit.extend(tail.into_iter().map(Piece::Line));
        if leads.own {
            // #4586: said, not dropped in silence.
            notes.push(format!("plasma: {label} (small hole) keeps the small-hole rule - its lead override is not used"));
        }
        if p.control_comp {
            notes.push(format!(
                "plasma: {label} (small hole) rides the computer's kerf offset - its rule has no lead-out to carry the G40 cancel"
            ));
        }
        return Ok(vec![Plan { pierce: cpt, lit, small: Some(p.small_hole_feed), comp: None, n_in: 1, n_out: 0, lap: lap(&ring), under: None, detours: Vec::new() }]);
    }
    // #4586: the start (a pick, a corner, the plate edge or the longest
    // edge) and the leads in the contour's own styles.
    let seated = Seat { c, ring: &ring, p, leads, ask, ground, label, reverse }.lay(notes)?;
    Ok(vec![Plan { pierce: seated.pierce, lit: seated.lit, small: None, comp: seated.comp, n_in: seated.n_in, n_out: seated.n_out, lap: lap(&ring), under: None, detours: seated.detours }])
}

/// Lay the contours down in `order` and certify the result. `picks` are
/// the user's start and exit picks (#3334); empty lists are the automatic
/// seam.
pub(super) fn cut(
    cs: &[Contour],
    order: &[usize],
    reverses: &[bool],
    part: &Region,
    p: &PlasmaParams,
    picks: &PathPicks,
    plate: Option<&Region>,
) -> Result<Toolpath, GenError> {
    let r = p.kerf * 0.5;
    let asks = assign(cs, picks, (p.kerf, p.control_comp), Voice::PLASMA)?;
    p.leads.check(cs, Voice::PLASMA)?;
    // One tolerance for both laws (#1053): the kerf law's forbidden band
    // and the cover law's reach read the same model-aware figure, so
    // neither can fall back to the plain one alone.
    let tol = p.kerf_tol();
    let max_lead = p
        .leads
        .contours
        .iter()
        .flat_map(|c| [c.lead_in, c.lead_out].into_iter().flatten())
        .fold(p.lead_in.max(p.lead_out), f64::max);
    // #4767 / #1870: with no silhouette the part is the picked rings by
    // nesting parity (or per-contour role-aware regions when overridden).
    let forbidden_map = build_forbidden(cs, part, (r - tol).max(0.0), max_lead.max(500.0) + p.kerf + 100.0)?;
    let mut id_of = vec![0u32; cs.len()];
    for (pos, &k) in order.iter().enumerate() {
        if let Some(slot) = id_of.get_mut(k) {
            *slot = u32::try_from(pos).map_err(|_| invalid("too many contours".into()))?;
        }
    }
    let mut notes: Vec<String> = Vec::new();
    // #4585: the tab gaps of each contour, on its kerf ring.
    let gaps = match &p.tabs {
        Some(t) => {
            let mut rings: Vec<Option<Vec<Point2>>> = vec![None; cs.len()];
            for (k, c) in cs.iter().enumerate().filter(|(_, c)| c.role != ContourRole::Open) {
                rings[k] = Some(kerf_ring(c, r, &format!("contour C{}", id_of[k]), Voice::PLASMA)?);
            }
            tabs::lay(t, cs, &rings, r, &|k| format!("contour C{}", id_of.get(k).copied().unwrap_or(0)), Voice::PLASMA)?
        }
        None => Vec::new(),
    };
    let mut plans: Vec<(usize, Plan)> = Vec::new();
    let mut longest = p.lead_in.max(p.lead_out);
    for &k in order {
        let c = &cs[k];
        let label = format!("contour C{}", id_of[k]);
        if c.role == ContourRole::Open {
            if p.leads.edge_start {
                open_edge_door(c.pts.first().copied(), plate, r, &format!("open run C{}", id_of[k]), Voice::PLASMA)?;
            }
            notes.push(format!("plasma: open run C{} is cut on its centre line - no kerf side, no leads, not judged by the kerf law", id_of[k]));
            let lit = c.pts[1..].iter().copied().map(Piece::Line).collect();
            plans.push((k, Plan { pierce: c.pts[0], lit, small: None, comp: None, n_in: 0, n_out: 0, lap: 0.0, under: None, detours: Vec::new() }));
            continue;
        }
        // One door for each closed contour, tabbed or not (#4585, #4586).
        let ground = Ground { forbidden: forbidden_map.of(k), plate };
        let reverse = reverses.get(k).copied().unwrap_or(false);
        let seat = (asks.get(k).copied().unwrap_or_default(), p.leads.of(k, p.lead_in, p.lead_out));
        let held = gaps.get(k).filter(|g| !g.is_empty()).map(Vec::as_slice);
        for plan in plan_closed((c, reverse), p, seat, ground, held, &mut notes, &label)? {
            // The bridge law must reach past the longest lead laid: an
            // override, or the straight lead of an edge start.
            let lead_in = plan.lit.first().filter(|_| plan.n_in > 0 && plan.small.is_none()).map_or(0.0, |q| dist(plan.pierce, q.to()));
            longest = longest.max(seat.1.lead_in).max(seat.1.lead_out).max(lead_in);
            plans.push((k, plan));
        }
    }
    let Some((_, first)) = plans.first() else {
        return Err(GenError::Empty("plasma profile: no contour to cut".into()));
    };
    // #4583: the path rules split and mark each contour's lit pieces.
    let planned: Vec<Planned> = plans
        .iter()
        .map(|(k, q)| Planned {
            id: id_of[*k],
            pierce: q.pierce,
            lit: &q.lit,
            n_in: q.n_in,
            n_out: q.n_out,
            small: q.small.is_some(),
            lap: q.lap,
            contour: q.under.as_ref().unwrap_or(&cs[*k]),
            detours: &q.detours,
        })
        .collect();
    let marked = path_rules::lay(&planned, p, &mut notes)?;
    let mut b = PathBuilder::new(Point3::new(first.pierce.x, first.pierce.y, p.clearance_z));
    let mut rec = header(p);
    for ((k, plan), pieces) in plans.iter().zip(&marked) {
        let c = &cs[*k];
        if b.at().z < p.clearance_z {
            b.push(MoveKind::Rapid, Point3::new(b.at().x, b.at().y, p.clearance_z), None);
        }
        b.push(MoveKind::Rapid, Point3::new(plan.pierce.x, plan.pierce.y, p.clearance_z), None);
        b.push(MoveKind::Rapid, Point3::new(plan.pierce.x, plan.pierce.y, p.cut_z), None);
        let on = b.moves_len();
        let feed = p.feed.map(|f| f * plan.small.unwrap_or(1.0));
        let mut laid = Vec::with_capacity(pieces.len());
        for m in pieces {
            let at = b.moves_len();
            let f = p.feed.map(|f| f * plan.small.unwrap_or(1.0).min(m.feed));
            push_piece(&mut b, m.piece, p.cut_z, f, None);
            laid.push((at, b.moves_len(), m));
            // #5053: the dwell after the last lit move at the piece's end.
            if let Some(secs) = m.dwell.filter(|_| b.moves_len() > on) {
                let at = b.moves_len() - 1;
                if rec.dwells.last().is_some_and(|d| d.at >= at) {
                    return Err(invalid(format!("contour C{}: two corner dwells meet at one move - refused", id_of[*k])));
                }
                rec.dwells.push(TorchDwell { at, secs });
            }
        }
        rec.signals.extend(signal_spans(&laid));
        if b.moves_len() == on {
            // #871: part-way refusals hand back the contours cut so far.
            return Err(invalid(format!("contour C{} lays down no cut", id_of[*k])).with_ghost_moves(b.moves()));
        }
        let off = b.moves_len() - 1;
        if let Some((side, prog)) = &plan.comp {
            let mut pb = PathBuilder::new(Point3::new(plan.pierce.x, plan.pierce.y, p.cut_z));
            for q in prog {
                push_piece(&mut pb, *q, p.cut_z, feed, None);
            }
            let programmed: Vec<Move> = pb.finish().moves;
            let span = CompSpan { side: *side, radius: r, wear: false, first: on, last: off, programmed };
            if !span.is_sane(b.moves()) {
                return Err(invalid(format!(
                    "contour C{}: the G41/G42 span does not chain onto its cut - cut it with the computer's offset",
                    id_of[*k]
                ))
                .with_ghost_moves(b.moves()));
            }
            b.push_comp(span);
        }
        rec.torches.push(TorchSpan {
            contour: id_of[*k],
            role: c.role,
            parent: c.parent.and_then(|q| id_of.get(q).copied()),
            on,
            off,
            small: plan.small,
            tabbed: plan.under.is_some(),
        });
    }
    b.push(MoveKind::Rapid, Point3::new(b.at().x, b.at().y, p.clearance_z), None);
    let mut path = b.finish();
    // #672: no edge may stand beyond the kerf's reach - a slot narrower
    // than the kerf that the offset bridged is refused, not left uncut.
    // #871: the laws judge the whole cut; a refusal hands it back.
    let lit: Vec<Lit> =
        rec.torches.iter().map(|t| Lit { contour: t.contour, role: t.role, on: t.on, off: t.off }).collect();
    let bridged = |pos: usize, q| order.get(pos).and_then(|k| gaps.get(*k)).is_some_and(|g| tabs::bridged(g, q));
    cover_law(&path, &lit, cs, order, (p.kerf, tol), Voice::PLASMA, &bridged).map_err(|e| e.with_ghost(&path))?;
    // #4585: each tab must still join its part to the sheet.
    let reach = tabs::bridge_reach(p.kerf, longest, longest);
    tabs::bridges_hold(&gaps, cs, order, &path, (r, tol, reach), Voice::PLASMA).map_err(|e| e.with_ghost(&path))?;
    forbidden_map.judge(&path, &lit, order, &mut notes)?;
    // Counted by contour: a tabbed contour is lit once per stretch.
    let holes = order.iter().filter(|k| cs.get(**k).is_some_and(|c| c.role == ContourRole::Inner)).count();
    let small = rec.torches.iter().filter(|t| t.small.is_some()).count();
    let mut head = vec![format!(
        "plasma: {} contour(s) cut inner first ({holes} hole(s), {small} by the small-hole rule), kerf {:.3} mm {}",
        order.len(),
        p.kerf,
        if p.control_comp { "compensated in the control (G41/G42)" } else { "offset in the computer" }
    )];
    head.push(if p.reversed {
        "plasma: cut direction REVERSED by the operation - outer contours counter-clockwise, holes clockwise (the square edge falls on the scrap side)".into()
    } else {
        "plasma: outer contours clockwise, holes counter-clockwise (the square edge on the part)".into()
    });
    let overridden_dirs = order.iter().filter(|k| reverses.get(**k).copied().unwrap_or(false)).count();
    if overridden_dirs > 0 {
        head.push(format!("plasma: {overridden_dirs} contour(s) reverse cut direction by per-chain override"));
    }
    let held = gaps.iter().filter(|g| !g.is_empty()).count();
    if held > 0 {
        head.push(format!(
            "plasma: {} tab(s) hold {held} contour(s) - {} torch span(s) in all, one for each stretch between two tabs",
            gaps.iter().map(Vec::len).sum::<usize>(),
            rec.torches.len()
        ));
    }
    if !p.leads.order.is_empty() {
        // #4586: the head line's order is the manual one, judged safe.
        head.push("plasma: the contours are cut in the operation's own sequence - checked: no contour is cut after the contour that frees it".into());
    }
    head.extend(notes);
    path.notes.extend(head);
    crate::cl::canonical_signals(&mut rec.signals);
    if !rec.is_sane(&path.moves) {
        return Err(invalid("the torch spans do not sit on the moves - refused".into()).with_ghost(&path));
    }
    path.plasma = Some(rec);
    Ok(path)
}
