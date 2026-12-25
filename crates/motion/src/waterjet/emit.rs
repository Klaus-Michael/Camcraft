//! The waterjet cut's moves (#1883): per contour in cut order, its
//! kerf ring and tab gaps, its plans, then per plan the jet-off travel
//! at the clearance plane, the descent to the cut plane and the lit
//! moves - and the kerf and cover laws over the whole cut. The path
//! rules (#5052) split and slow the lit pieces first.
//!
//! Provenance: see the module head (`super`). Our own code.

use crate::cl::{CompSpan, ContourRole, Move, MoveKind, PathBuilder, Toolpath};
use crate::geo2d::Region;
use crate::geometry::Point3;
use crate::machining2d::GenError;
use crate::path_picks::PathPicks;
use crate::sheet::laws::{cover_law, kerf_law};
use crate::sheet::lead::push_piece;
use crate::sheet::nest::{self, Contour};
use crate::sheet::picks::assign;
use crate::sheet::ring::{dist, kerf_ring};
use crate::sheet::rules::PathRules;
use crate::sheet::rules_lay::{self, LayHow, Planned, PICK_REACH_KERFS};
use crate::sheet::tabs::{self, Gap};
use crate::sheet::{Lit, Voice};

use super::plan::{self, Plan};
use super::seat::{self, Ground, Seat};
use super::WaterjetParams;

fn invalid(v: Voice, why: String) -> GenError {
    v.invalid(why)
}

/// Lay the contours down in `order` and certify the result. `plate` is
/// the sheet outline that an edge start reads (#5107). `picks` are the
/// user's start and exit picks (#3983); empty lists are the automatic
/// seam of every earlier file. The path `rules` slow the lit pieces
/// they name (#5052).
pub(super) fn cut(
    cs: &[Contour],
    order: &[usize],
    part: &Region,
    p: &WaterjetParams,
    (picks, plate): (&PathPicks, Option<&Region>),
    rules: &PathRules,
) -> Result<Toolpath, GenError> {
    let r = p.kerf * 0.5;
    let asks = assign(cs, picks, (p.kerf, p.control_comp), p.voice)?;
    p.leads.check(cs, p.voice)?;
    let tol = p.kerf_tol();
    // #4802: with no silhouette the part is the closed contours by
    // nesting parity (the roles' own reading), so each lead and each lit
    // move is still judged. Only a cut of open runs alone has no part.
    let nested = if part.is_empty() { nest::part_by_nesting(cs)? } else { Region::empty() };
    let read_by_nesting = !nested.is_empty();
    let part = if part.is_empty() { &nested } else { part };
    let forbidden = if part.is_empty() { None } else { Some(part.offset((r - tol).max(0.0))?) };
    // Cut-order ids: contour `order[pos]` is C{pos}.
    let label = |pos: usize| format!("contour C{pos}");
    let mut rings: Vec<Option<Vec<_>>> = vec![None; cs.len()];
    for (pos, &k) in order.iter().enumerate() {
        let Some(c) = cs.get(k) else { continue };
        if c.role != ContourRole::Open {
            rings[k] = Some(kerf_ring(c, r, &label(pos), p.voice)?);
        }
    }
    let gaps: Vec<Vec<Gap>> = match &p.tabs {
        Some(t) => {
            // A refusal names a contour by its cut-order id.
            let name = |k: usize| label(order.iter().position(|o| *o == k).unwrap_or(k));
            tabs::lay(t, cs, &rings, r, &name, p.voice)?
        }
        None => vec![Vec::new(); cs.len()],
    };
    let mut notes: Vec<String> = Vec::new();
    let mut plans: Vec<(usize, Plan)> = Vec::new();
    // The bridge law must reach past the longest lead laid: an override,
    // or the straight lead of an edge start (#5107).
    let mut longest = p.lead_in.max(p.lead_out);
    let ground = Ground { forbidden: forbidden.as_ref(), plate };
    for (pos, &k) in order.iter().enumerate() {
        let Some(c) = cs.get(k) else { continue };
        let here = label(pos);
        let Some(ring) = &rings[k] else {
            plans.push((pos, plan::open(c, p, plate, &mut notes, &here)?));
            continue;
        };
        if c.role == ContourRole::Inner && p.leads.edge_start {
            // #4586: no straight path from the plate edge reaches a hole
            // without a cut through the part around it.
            return Err(invalid(p.voice, format!(
                "{here} is a hole - an edge start cannot reach it from the plate edge without a cut through the part; cut the holes in an operation that pierces, or clear the edge start"
            )));
        }
        let leads = seat::asked(p, k);
        longest = longest.max(leads.lead_in).max(leads.lead_out);
        let ask = asks.get(k).copied().unwrap_or_default();
        let seat = Seat { c, ring, p, leads, ask, ground, label: &here };
        let laid = match gaps.get(k).filter(|g| !g.is_empty()) {
            None => vec![seat.lay(&mut notes)?],
            Some(g) => plan::tabbed(&seat, &tabs::stretches(ring, g, plan::ccw_of(c.role, p)), &mut notes)?,
        };
        for pl in laid {
            if p.leads.edge_start {
                longest = longest.max(pl.lit.first().map_or(0.0, |q| dist(pl.pierce, q.to())));
            }
            plans.push((pos, pl));
        }
    }
    let Some((_, first)) = plans.first() else {
        return Err(GenError::Empty(format!("{}: no contour to cut", p.voice.who)));
    };
    // #5052: the path rules split and mark each contour's lit pieces;
    // with no rule they come back as they are, at the plain feed.
    let planned: Vec<Planned> = plans
        .iter()
        .map(|(pos, pl)| Planned {
            id: u32::try_from(*pos).unwrap_or(u32::MAX),
            pierce: pl.pierce,
            lit: &pl.lit,
            n_in: pl.n_in,
            n_out: pl.n_out,
            small: false,
            lap: pl.lap,
            contour: pl.under.as_ref().unwrap_or(&cs[order[*pos]]),
            detours: &pl.detours,
        })
        .collect();
    let how = LayHow { reach: PICK_REACH_KERFS * p.kerf, voice: p.voice, thc: false };
    let marked = rules_lay::lay(&planned, rules, how, &mut notes)?;
    let feed = Some(p.feed);
    let mut b = PathBuilder::new(Point3::new(first.pierce.x, first.pierce.y, p.clearance_z));
    let mut lit: Vec<Lit> = Vec::with_capacity(plans.len());
    for ((pos, pl), pieces) in plans.iter().zip(&marked) {
        let c = &cs[order[*pos]];
        if b.at().z < p.clearance_z {
            b.push(MoveKind::Rapid, Point3::new(b.at().x, b.at().y, p.clearance_z), None);
        }
        b.push(MoveKind::Rapid, Point3::new(pl.pierce.x, pl.pierce.y, p.clearance_z), None);
        b.push(MoveKind::Rapid, Point3::new(pl.pierce.x, pl.pierce.y, p.cut_z), None);
        let on = b.moves_len();
        for m in pieces {
            // The door refuses both; a mark that still carries one is
            // refused here, never dropped.
            if m.thc || !m.signals.is_empty() || m.dwell.is_some() {
                return Err(invalid(p.voice, format!("contour C{pos}: a THC lock, a signal or a dwell reached a cut that cannot voice it - refused")));
            }
            push_piece(&mut b, m.piece, p.cut_z, Some(p.feed * m.feed), p.linearize);
        }
        if b.moves_len() == on {
            return Err(invalid(p.voice, format!("contour C{pos} lays down no cut")).with_ghost_moves(b.moves()));
        }
        let off = b.moves_len() - 1;
        if let Some((side, prog)) = &pl.comp {
            let mut pb = PathBuilder::new(Point3::new(pl.pierce.x, pl.pierce.y, p.cut_z));
            for q in prog {
                push_piece(&mut pb, *q, p.cut_z, feed, p.linearize);
            }
            let programmed: Vec<Move> = pb.finish().moves;
            let span = CompSpan { side: *side, radius: r, wear: false, first: on, last: off, programmed };
            if !span.is_sane(b.moves()) {
                return Err(invalid(p.voice, format!(
                    "contour C{pos}: the G41/G42 span does not chain onto its cut - cut it with the computer's offset"
                ))
                .with_ghost_moves(b.moves()));
            }
            b.push_comp(span);
        }
        let contour = u32::try_from(*pos).map_err(|_| invalid(p.voice, "too many contours".into()))?;
        lit.push(Lit { contour, role: c.role, on, off });
    }
    b.push(MoveKind::Rapid, Point3::new(b.at().x, b.at().y, p.clearance_z), None);
    let mut path = b.finish();
    let bridged = |pos: usize, q| order.get(pos).and_then(|k| gaps.get(*k)).is_some_and(|g| tabs::bridged(g, q));
    cover_law(&path, &lit, cs, order, (p.kerf, tol), p.voice, &bridged).map_err(|e| e.with_ghost(&path))?;
    let reach = tabs::bridge_reach(p.kerf, longest, longest);
    tabs::bridges_hold(&gaps, cs, order, &path, (r, tol, reach), p.voice).map_err(|e| e.with_ghost(&path))?;
    if let Some(f) = &forbidden {
        kerf_law(&path, &lit, f, p.voice).map_err(|e| e.with_ghost(&path))?;
        if read_by_nesting {
            notes.push(format!(
                "{}: no part silhouette given - the part is read from the closed contours by nesting, and the leads and the kerf law are judged against it",
                p.voice.short
            ));
        }
    } else {
        notes.push(format!("{}: no part silhouette to judge - roles read by nesting, the kerf law not run", p.voice.short));
    }
    path.notes.extend(head(cs, order, &gaps, plans.len(), p));
    path.notes.extend(notes);
    Ok(path)
}

/// The path's head notes: what was cut, in what order, how.
fn head(cs: &[Contour], order: &[usize], gaps: &[Vec<Gap>], pierces: usize, p: &WaterjetParams) -> Vec<String> {
    let holes = order.iter().filter(|&&k| cs.get(k).is_some_and(|c| c.role == ContourRole::Inner)).count();
    let tabs: usize = gaps.iter().map(Vec::len).sum();
    let mut out = vec![format!(
        "{}: {} contour(s) cut inner first ({holes} hole(s), {tabs} tab(s)), {pierces} pierce(s), kerf {:.3} mm {}",
        p.voice.short,
        order.len(),
        p.kerf,
        if p.control_comp { "compensated in the control (G41/G42)" } else { "offset in the computer" }
    )];
    out.push(if p.reversed {
        format!("{}: cut direction REVERSED by the operation - outer contours counter-clockwise, holes clockwise", p.voice.short)
    } else {
        format!("{}: outer contours clockwise, holes counter-clockwise", p.voice.short)
    });
    out.push(if p.voice == Voice::WATERJET {
        format!(
            "{}: requested pierce time {:.2} s and abrasive delay {:.2} s at each pierce; jet and dwell records are not implemented",
            p.voice.short, p.pierce_time, p.abrasive_delay
        )
    } else {
        // #4081: the laser's power and pierce time ride the section to its post.
        format!("{}: requested pierce time {:.2} s at each pierce", p.voice.short, p.pierce_time)
    });
    if p.lead_in == 0.0 {
        out.push(format!("{}: zero lead-in can place a pierce on the kerf ring at the part edge", p.voice.short));
    }
    if p.leads.edge_start {
        // #5107: said, so no reader takes the edge start for a cut
        // without a pierce dwell.
        out.push(format!(
            "{}: the edge start has no record in the cut data - the post still writes its pierce dwell{} at each start off the plate",
            p.voice.short,
            if p.voice == Voice::WATERJET { " (and its valve and abrasive start)" } else { "" }
        ));
    }
    if !p.leads.order.is_empty() {
        // #5107: the head line's order is the manual one, judged safe.
        out.push(format!(
            "{}: the contours are cut in the operation's own sequence - checked: no contour is cut after the contour that frees it",
            p.voice.short
        ));
    }
    if let Some(t) = p.linearize {
        out.push(format!("{}: arcs sent as chords within {t:.4} mm - the control reads no G2/G3", p.voice.short));
    }
    out
}
