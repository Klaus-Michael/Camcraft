//! Feeds, plunges and arcs judged against the stock still standing (#7966).
//! Provenance: the column probe of the rapid check in this module. A hit
//! is a move whose flute meets stock that the earlier moves have not cut.
//! A move that a widened probe cannot prove clear is named: the grid
//! cannot tell a cut thinner than its cell from a touch.

use super::{
    Cutter, PROGRAM_STATIONS, PlungeChain, RapidProbe, RapidStockOut, StationBudget, StockRapidSection, cut,
    first_non_upright, rapid_probe,
};
use crate::cl::{Move, MoveKind};
use crate::geometry::Point3;
use crate::stock_sim::{Dexel, POSED_REFUSAL, StockError, check_ops};
use crate::verify::Warning;

/// What a watched feed, plunge or arc does to the standing stock.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Watched {
    Clear,
    /// A column inside the shrunk footprint of the rapid law stands over the tip: a cut.
    Hit,
    /// A column that the cutter can reach stands over the tip, and none proves a cut.
    Near,
    /// The move has more stations than one probe reads.
    TooLong,
    /// The program's station budget is spent.
    Spent,
}

/// The rapid law's probe proves a cut. It reads the columns whose centres are inside the
/// footprint less the tolerance, so a clear answer does not prove no cut. A flat cutter
/// 1.5 cells wider reads each column that the true footprint can overlap between two
/// stations (half a cell diagonal, plus half a station step): clear there is clear.
fn watched_probe(dex: &Dexel, m: &Move, cutter: &Cutter, tol: f64, z_tol: f64, budget: &mut StationBudget) -> Watched {
    let named = |probe: RapidProbe, left: usize, clear: Watched, hit: Watched| match probe {
        RapidProbe::Clear => clear,
        RapidProbe::Hit => hit,
        RapidProbe::NotJudged if left == 0 => Watched::Spent,
        RapidProbe::NotJudged => Watched::TooLong,
    };
    let sure = rapid_probe(dex, m, cutter, tol, z_tol, budget);
    if sure != RapidProbe::Clear {
        return named(sure, budget.left, Watched::Clear, Watched::Hit);
    }
    let wide = Cutter {
        radius: cutter.radius + 1.5 * dex.cell,
        corner_r: 0.0,
        tip_angle: 0.0,
        body: None,
        neck: None,
        undercut: None,
        pilot: None,
        outline: None,
        ..*cutter
    };
    let near = rapid_probe(dex, m, &wide, 0.0, z_tol, budget);
    named(near, budget.left, Watched::Clear, Watched::Near)
}

/// Whether `a` and `b` are the same endpoint within `tol`.
fn same_point(a: Point3, b: Point3, tol: f64) -> bool {
    (a.x - b.x).hypot(a.y - b.y) <= tol && (a.z - b.z).abs() <= tol
}

/// The continuous moves from `(sec_idx, at)` forward across sections that keep the hole open.
fn hole_rest<'a>(sections: &'a [StockRapidSection<'a>], sec_idx: usize, at: usize, tol: f64) -> Vec<&'a Move> {
    let mut out = Vec::new();
    let Some(first_sec) = sections.get(sec_idx) else { return out };
    let Some(first) = first_sec.op.moves.get(at) else { return out };
    let mut prev_to = first.to;
    out.push(first);
    for m in first_sec.op.moves.iter().skip(at + 1) {
        if !same_point(m.from, prev_to, tol) {
            return out;
        }
        prev_to = m.to;
        out.push(m);
    }
    for next in sections.iter().skip(sec_idx + 1) {
        if !(next.continue_plunge && next.plunge.is_some()) {
            break;
        }
        for m in next.op.moves {
            if !same_point(m.from, prev_to, tol) {
                return out;
            }
            prev_to = m.to;
            out.push(m);
        }
    }
    out
}

pub(super) fn check(
    dex: &mut Dexel,
    sections: &[StockRapidSection<'_>],
    tol: f64,
    z_tol: f64,
) -> Result<RapidStockOut, StockError> {
    let ops: Vec<_> = sections.iter().map(|s| s.op).collect();
    check_ops(&ops)?;
    for (i, op) in ops.iter().enumerate() {
        if let Some(k) = first_non_upright(op.moves) {
            return Err(StockError::Invalid(format!(
                "op {i} move {k}: {POSED_REFUSAL}"
            )));
        }
    }

    let chord_tol = (dex.cell * 0.25).max(1e-9);
    let mut budget = StationBudget {
        left: PROGRAM_STATIONS,
        spent: false,
    };
    // The watched feeds of the whole program share one budget of the same size (#6030).
    // It is not the rapids' budget: a stopped spindle does not change a rapid verdict.
    let mut watch = StationBudget {
        left: PROGRAM_STATIONS,
        spent: false,
    };
    let mut out = RapidStockOut {
        warnings: Vec::new(),
        spindle_hits: Vec::new(),
        spindle_unjudged: Vec::new(),
        spindle_near: Vec::new(),
        spindle_spent: None,
    };
    let mut chain = PlungeChain::default();
    let mut last_end: Option<Point3> = None;
    for (sec_idx, section) in sections.iter().enumerate() {
        let moves = section.op.moves;
        let mut pending_start = 0usize;
        let mut warns = Vec::new();
        let keeps_hole = sec_idx > 0
            && section.continue_plunge
            && section.plunge.is_some()
            && sections[sec_idx - 1].plunge.is_some()
            && moves.first().is_some_and(|m| last_end.is_some_and(|e| same_point(m.from, e, tol)));
        if !keeps_hole {
            chain = PlungeChain::default();
        }
        for (i, m) in moves.iter().enumerate() {
            if i > 0 && last_end.is_some_and(|e| !same_point(m.from, e, tol)) {
                chain = PlungeChain::default();
            }
            if let Some(tool) = &section.plunge {
                let plunge = chain.step(m, tol);
                // Each tiny step of a steep run, straight within `tol` or not, is read
                // on the stock that stood before the run (#8576).
                if let Some(start) = chain.steep_start(i).filter(|_| !tool.center_cutting) {
                    let flush = (pending_start < start).then_some(|dex: &mut Dexel| cut(dex, section, &moves[pending_start..start], chord_tol));
                    if chain.read_steep_surface(dex, m, &section.cutter, tool, tol, flush) {
                        pending_start = start;
                    }
                }
                let flush = (pending_start < i).then_some(|dex: &mut Dexel| cut(dex, section, &moves[pending_start..i], chord_tol));
                if plunge && (tool.center_cutting || !chain.tiny_steep(m, tol)) {
                    // The hole is read on the stock before its first plunge (#7967).
                    let rest = hole_rest(sections, sec_idx, i, tol);
                    if chain.read(dex, &rest, &section.cutter, tool, tol, flush) {
                        pending_start = i;
                    }
                    warns.extend(chain.faults(m, i, tool, tol));
                } else {
                    // A feed down steeper than a ramp is no ramp for a tool with no centre edge.
                    let (name, flushed) = chain.steep(dex, m, &section.cutter, tool, tol, flush);
                    if flushed {
                        pending_start = i;
                    }
                    warns.extend(name.then_some(Warning::PlungeNotJudged { at: i }));
                }
            }
            last_end = Some(m.to);
            if m.kind != MoveKind::Rapid {
                if !section.watch_spindle || watch.spent {
                    continue;
                }
                let mut probe = watched_probe(dex, m, &section.cutter, tol, z_tol, &mut watch);
                // Cutting only lowers the grid: a move clear before the pending cuts is
                // clear after them. Any other answer is read again on the exact grid.
                if !matches!(probe, Watched::Clear | Watched::Spent) && pending_start < i {
                    cut(dex, section, &moves[pending_start..i], chord_tol);
                    pending_start = i;
                    probe = watched_probe(dex, m, &section.cutter, tol, z_tol, &mut watch);
                }
                match probe {
                    Watched::Clear => {}
                    Watched::Hit => out.spindle_hits.push((sec_idx, i)),
                    Watched::Near => out.spindle_near.push((sec_idx, i)),
                    Watched::TooLong => out.spindle_unjudged.push((sec_idx, i)),
                    Watched::Spent => {}
                }
                if watch.left == 0 || probe == Watched::Spent {
                    watch.spent = true;
                    // A hit on the last station is judged: the moves after it are not.
                    let first = if probe == Watched::Spent { Some((sec_idx, i)) } else { next_watched(sections, sec_idx, i) };
                    out.spindle_spent = first;
                }
                continue;
            }
            if budget.spent {
                warns.push(Warning::RapidNotJudged { at: i });
                continue;
            }
            let mut probe = rapid_probe(dex, m, &section.cutter, tol, z_tol, &mut budget);
            if probe == RapidProbe::Hit && pending_start < i {
                cut(dex, section, &moves[pending_start..i], chord_tol);
                pending_start = i + 1;
                probe = rapid_probe(dex, m, &section.cutter, tol, z_tol, &mut budget);
            } else if pending_start == i {
                pending_start = i + 1;
            }
            match probe {
                RapidProbe::Clear => {}
                RapidProbe::Hit => warns.push(Warning::RapidInStock { at: i }),
                RapidProbe::NotJudged => warns.push(Warning::RapidNotJudged { at: i }),
            }
            if budget.left == 0 || probe == RapidProbe::NotJudged {
                budget.spent = true;
            }
        }
        if pending_start < moves.len() {
            cut(dex, section, &moves[pending_start..], chord_tol);
        }
        if !warns.is_empty() {
            out.warnings.push((sec_idx, warns));
        }
    }
    Ok(out)
}

/// The first watched feed, plunge or arc after move `at` of section `sec`.
fn next_watched(sections: &[StockRapidSection<'_>], sec: usize, at: usize) -> Option<(usize, usize)> {
    sections.iter().enumerate().skip(sec).filter(|(_, s)| s.watch_spindle).find_map(|(k, s)| {
        let from = if k == sec { at + 1 } else { 0 };
        s.op.moves.iter().enumerate().skip(from).find(|(_, m)| m.kind != MoveKind::Rapid).map(|(i, _)| (k, i))
    })
}

#[cfg(test)]
#[path = "nc_spindle_tests.rs"]
mod tests;
