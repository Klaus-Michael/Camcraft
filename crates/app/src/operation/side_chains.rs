//! #6076: the Rotary Flow guide picks group into SIDE chains. The
//! maintainer's report: on a shaped part (an oval with an angled end)
//! one end of the band is a CHAIN of segments - the arcs and the
//! straight between them - but each pick entered the kernel as its own
//! guide chain, so the band machines only between adjacent pairs and
//! the wrap is partial. The grouping (the maintainer's decision, the
//! issue thread 2026-12-07): the picks are CONNECTED COMPONENTS by
//! endpoint match - picks that connect end to end join into ONE side,
//! and each further disconnected group is the next side. No explicit
//! side field: the sides emerge from the picks, and the panel reads
//! them Side A, Side B, ... in the grouping order.
//!
//! The endpoint law is the chain machinery's own: a quantized vertex
//! key per coordinate (`boundary_chains::qkey`, the same dust-level
//! match two reads of one CAD vertex agree on), so only picks that
//! truly share a corner join - a ring whose corner lies INSIDE another
//! pick (the meridian-through-ring set, rotary_flow_lap) stays apart,
//! and the kernel's own meet-or-cross law still names that set.
//! Identity guarantee: picks that touch nothing resolve to the same
//! chains in the same order the walk always gave, so today's programs
//! (the single ring pick, the three-ring band set) are unchanged to
//! the byte.
//!
//! Provenance: connected-component chaining of picked runs is the 2D
//! stitcher's own published law in this codebase
//! (`camcraft_geometry::boundary_chains::group_runs`), lifted to world
//! 3D over the resolved drive chains; no vendor material consulted.

use super::*;

/// The endpoint key: one coordinate quantized to the micron, the
/// corner-lattice dust two reads of one vertex differ by. The 2D
/// chain machinery's own law (`boundary_chains::qkey`), spelled for a
/// world point.
fn pkey(p: &Point3) -> (i64, i64, i64) {
    let q = |v: f64| (v * 1e6).round().clamp(i64::MIN as f64, i64::MAX as f64) as i64;
    (q(p.x), q(p.y), q(p.z))
}

/// The panel's side name for the group at `index` (the grouping
/// order): Side A, Side B, ... past Z it counts.
#[must_use]
pub fn side_label(index: usize) -> String {
    if index < 26 {
        format!("Side {}", (b'A' + index as u8) as char)
    } else {
        format!("Side {}", index + 1)
    }
}

/// The side a pick belongs to, keyed by pick index.
type SideGroups = Vec<Vec<usize>>;

/// The picks' world chains grown into side chains: each connected
/// group joined end to end into ONE ordered polyline, a group whose
/// tail meets its own head closed by the point that closes it. Also
/// the group's pick indices in pick order, so the panel can name the
/// side each pick belongs to through the very walk generation takes.
///
/// Refusals are the Prime Directive's kind: two picks that both join
/// the side at one shared point branch the side there - the join is a
/// guess, never taken, and the message names the two picks.
fn join_sides(
    pts: &[Vec<Point3>],
    labels: &[String],
) -> Result<(Vec<Vec<Point3>>, SideGroups), GenError> {
    let ends = |v: &[Point3]| (v.first().map(pkey), v.last().map(pkey));
    let mut used = vec![false; pts.len()];
    let mut chains: Vec<Vec<Point3>> = Vec::new();
    let mut groups: Vec<Vec<usize>> = Vec::new();
    for start in 0..pts.len() {
        if used[start] {
            continue;
        }
        used[start] = true;
        let mut chain = pts[start].clone();
        let mut picks = vec![start];
        loop {
            let (head, tail) = ends(&chain);
            // Every unused pick that meets one of the growing side's
            // own two ends, split by the end it meets: one pick at
            // each end grows the side from both directions at once -
            // legal, and joined one round apart. Two at ONE end
            // branch the side there: which of them joins is a guess,
            // never taken, and the message names the two.
            let at = |end: &Option<(i64, i64, i64)>| {
                (0..pts.len())
                    .filter(|&i| {
                        !used[i]
                            && pts[i]
                                .first()
                                .map(pkey)
                                .zip(pts[i].last().map(pkey))
                                .is_some_and(|(a, b)| Some(a) == *end || Some(b) == *end)
                    })
                    .collect::<Vec<usize>>()
            };
            let (at_tail, at_head) = (at(&tail), at(&head));
            if at_tail.len() > 1 || at_head.len() > 1 {
                let (two, where_) = if at_tail.len() > 1 {
                    (&at_tail, "tail")
                } else {
                    (&at_head, "head")
                };
                return Err(GenError::Invalid(format!(
                    "Rotary Flow: {} and {} both join the side at its {where_} - the pick \
                     branches there; a side is one run through each corner, so pick the \
                     side's edges as one run or pick the sides apart",
                    labels[two[0]],
                    labels[two[1]],
                )));
            }
            let Some(one) = at_tail.first().or(at_head.first()).copied() else {
                // Nothing left to join. A side whose ends meet is the
                // closed ring the maintainer's end loop is: the join
                // that wraps back onto the start point is closed
                // already, and a dust gap between two reads of the
                // shared corner closes with the head itself - the
                // whole-turn extent then reads exact (#3630's law: the
                // closing span is walked, never dropped).
                if chain.len() > 2 {
                    let head = chain[0];
                    if chain.last() != Some(&head) && ends(&chain).0 == ends(&chain).1 {
                        chain.push(head);
                    }
                }
                chains.push(chain);
                groups.push(picks);
                break;
            };
            used[one] = true;
            picks.push(one);
            let (a, b) = ends(&pts[one]);
            let mut run = pts[one].clone();
            if a == tail {
                chain.extend(run.drain(1..));
            } else if b == tail {
                run.reverse();
                chain.extend(run.drain(1..));
            } else if a == head {
                run.reverse();
                run.extend(chain.drain(1..));
                chain = run;
            } else {
                run.extend(chain.drain(1..));
                chain = run;
            }
        }
    }
    Ok((chains, groups))
}

/// Whether a picked CLOSED chain reaches this kind with its closing
/// vertex back (#7372). `chain_points` drops it, and Rotary Flow tells
/// a ring from an arc by its ends (`rotary_flow_pair::closed_ring`):
/// without the closing vertex a whole end loop reads as an open arc
/// that misses its closing edge, and the band between two such loops
/// is cut over that arc only - on a stadium bar the dropped edge is a
/// whole flat, a strip about 100 degrees wide left in stock. The model
/// KNOWS the chain is closed (`Chain::closed`), so the resolver says
/// so; the kernel's end-to-end ring test stays exact, and a helix -
/// never `closed` - still reads open. Rotary Guided keeps the shipped
/// read: its guides are azimuth-against-station tracks, and an end
/// loop is refused there either way (#6462).
fn closes_rings(kind: &str) -> bool {
    kind == "Rotary Flow"
}

/// The Rotary Flow guide picks as the SIDE chains the kernel cuts
/// with: the resolved world chains of [`super::selection::drive_chains`],
/// grown into at most one chain per connected group. Every other
/// kind's drive chains keep the one-chain-per-pick shape.
pub(super) fn side_chains(
    world: &World,
    setup: Option<&str>,
    items: &[GeoSel],
    kind: &str,
) -> Result<Vec<Vec<Point3>>, GenError> {
    let pts = super::selection::drive_chains(world, setup, items, kind, closes_rings(kind))?;
    let labels: Vec<String> = items.iter().map(|g| crate::pick::geo_label(world, g)).collect();
    let (chains, _) = join_sides(&pts, &labels)?;
    Ok(chains)
}

/// Which side each Rotary Flow pick belongs to, as the generation walk
/// groups them: one entry per pick, "Side A", "Side B", ... in the
/// grouping order; `None` for a pick the walk cannot resolve. The
/// chips read this door (the stitcher's own pattern), so a row's side
/// name cannot disagree with the sides the program cuts.
#[must_use]
pub fn rotary_flow_sides(world: &World, items: &[GeoSel]) -> Vec<Option<String>> {
    group_names(world, items, "Rotary Flow", side_label)
}

/// Which guide each Rotary Guided pick joins (#6463), by the same walk
/// the generate arm groups its guides through: "Guide 1", "Guide 2",
/// ... in the grouping order (the kernel's own guide numbers).
#[must_use]
pub fn rotary_guided_guides(world: &World, items: &[GeoSel]) -> Vec<Option<String>> {
    group_names(world, items, "Rotary Guided", |i| format!("Guide {}", i + 1))
}

/// One name per pick for the group the grouping walk put it in.
fn group_names(world: &World, items: &[GeoSel], kind: &str, name: fn(usize) -> String) -> Vec<Option<String>> {
    let setup = crate::setup::active(world);
    let mut out: Vec<Option<String>> = vec![None; items.len()];
    let pts = match super::selection::drive_chains(world, setup.as_deref(), items, kind, closes_rings(kind)) {
        Ok(pts) => pts,
        Err(_) => return out,
    };
    let labels: Vec<String> = items.iter().map(|g| crate::pick::geo_label(world, g)).collect();
    if let Ok((_, groups)) = join_sides(&pts, &labels) {
        for (si, g) in groups.iter().enumerate() {
            let label = name(si);
            for &i in g {
                if let Some(slot) = out.get_mut(i) {
                    *slot = Some(label.clone());
                }
            }
        }
    }
    out
}

/// The generation arm's one call on the grouped sides (#6076): the
/// program's own sides note and the closure account (the notes a side
/// that does not wind a whole number of turns demands, measured on the
/// chains as resolved - the kernel's `closure_notes`), then the
/// pose-safe walk (the chains densified at the kernel's azimuth step,
/// `densify_sides`). generate.rs carries neither the reads nor the
/// densify - just this call, and the notes pushed after the kernel's.
pub(super) fn prepare(
    mut chains: Vec<Vec<Point3>>,
    ax: &crate::multiaxis::axis::Axis,
    r: f64,
) -> (Vec<Vec<Point3>>, Vec<String>) {
    let mut notes = vec![sides_note(chains.len())];
    notes.extend(crate::multiaxis::closure_notes(&chains, ax, side_label));
    crate::multiaxis::densify_sides(&mut chains, ax, r);
    (chains, notes)
}

/// The program's own sides note: the picked chains group into N
/// side(s) - Side A, Side B, ... in the grouping order (the same
/// names the panel's chips read through [`rotary_flow_sides`]).
#[must_use]
fn sides_note(n: usize) -> String {
    let sides: Vec<String> = (0..n).map(side_label).collect();
    format!(
        "Rotary Flow: the picked chains group into {n} side{} - {}",
        if n == 1 { "" } else { "s" },
        sides.join(", "),
    )
}

#[cfg(test)]
#[path = "side_chains_tests.rs"]
mod tests;
