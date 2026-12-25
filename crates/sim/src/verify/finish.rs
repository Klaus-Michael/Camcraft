//! Laws (f) and (f2), the finish-envelope verdict and posed contact.
//! Ball-rolling paths use `stock_sim::envelope_scan`. Straight (upright
//! or leaning, #7520; rotary too, #7523) flat and bull-nose cuts use the solid sweep for gouge; a Waterline of
//! them at a stated stepdown has its rest measured (`shaped_rest`,
//! #1531), any other leaves rest unjudged.

use super::laws::dist2_seg;
use super::midpose;
use super::probe::{Cutter, Frame};
use super::solid_index::SolidIndex;
use super::types::{Mode, VerifyContext, Warning};
use super::warning::{EnvelopeOver, EnvelopeUnjudgedWhy};
use super::upright::is_upright;

use crate::cl::{MoveKind, Toolpath};

/// Runs only the finish-envelope law (f) against `cx` (#7262: used for
/// live pattern-copy verification in setup coordinates).
#[must_use]
pub fn verify_finish_envelope(path: &Toolpath, cx: &VerifyContext) -> Vec<Warning> {
    let mut warns = Vec::new();
    finish_envelope(path, cx, cx.gouge_tol, &mut warns);
    warns
}

/// #7409: the allowance law (f) grows the part by on a rotary ball
/// program, None where it judges the bare part. The scan branch below
/// and the generator's verdict note read this one predicate.
#[must_use]
pub fn rotary_ball_leave(cx: &VerifyContext) -> Option<f64> {
    (cx.mode == Mode::Rotary && cx.ball_leave > 0.0 && cx.model.is_some() && cx.finish_tol.is_some()).then_some(cx.ball_leave)
}

/// #8072: the allowance law (f) grows the part by on a ball 3D Finish.
/// None where it judges the bare part: no allowance, a turning nose, or a
/// flat or bull-nose cutter (their branch of the law reads no allowance,
/// and the operation refuses one with them).
#[must_use]
pub fn finish_ball_leave(cx: &VerifyContext) -> Option<f64> {
    let nose = cx.tool.nose_radius.is_finite() && cx.tool.nose_radius > 0.0;
    (cx.mode == Mode::Envelope && !nose && cx.ball_leave > 0.0 && cx.model.is_some() && cx.finish_tol.is_some()).then_some(cx.ball_leave)
}

/// (f) Finish envelope - the measured verdict that replaces law (b)
/// for ball-rolling paths (`stock_sim::envelope_scan`): `gouge` is
/// facet truth (M5.2 E), model surface standing inside the swept
/// envelope - the exact distance of each triangle to each ball
/// center, honest on tilts, walls and under-passes where a column
/// floor was none of those; `rest` is distance truth, model
/// standing outside every ball at ridge points - surface points
/// the center path passed twice inside the promise band, where
/// the stepdown law promised tolerance. The band is `tol` wide,
/// so the tolerance is handed to the scan as well as to the gate.
/// The SAMPLED readings (rest, scallop) are read at lattice points,
/// so they are judged against `finish_tol` plus the scan's own
/// quantization floor, `cell^2 / (2r)` - the ball's sagitta across
/// one cell, the smallest deviation that measurement can honestly
/// resolve; a verdict tighter than the measurement is a lie in the
/// other direction. The gouge reading is not sampled: the lattice
/// only bins its triangles, so it is judged against the tolerance
/// alone, whatever the span of the part made of the cell (#5771).
/// The rest this law does NOT report - untouched
/// columns, shelves and crowns and missing-pass gaps - is another
/// op's jurisdiction (rest machining, M2.3), law documented in
/// finishing3d.rs. An Envelope context that cannot measure - no
/// model, no tolerance, an unscanable lattice - has proven
/// nothing, and says so by name at the first cut (#7036:
/// `EnvelopeUnjudged`, which holds the post), never as silence and
/// never as a gouge it did not measure.
pub(super) fn finish_envelope(
    path: &Toolpath,
    cx: &VerifyContext,
    chord_tol: f64,
    warns: &mut Vec<Warning>,
) {
    if matches!(cx.mode, Mode::Envelope | Mode::Rotary) {
        // The envelope ball is the CUT CIRCLE the path rolls: a
        // ground ball's great circle - the tool radius - or a turning
        // insert's smaller nose circle when the tool states one
        // (M5.2 A; `ToolGeom::nose_radius` is 0.0 for every mill
        // kind, so this reads unchanged for all pre-turning paths).
        // A stated nose radius marks the turning convention too: the
        // generator walked the nose CENTER, so the moves are centers
        // already and the scan must not lift them (M5.2 E; a `+r`
        // tilt-lift on an outward-facing cone reads a gouge of
        // r - r/v2 that no ball ever cut).
        let nose_centers = cx.tool.nose_radius.is_finite() && cx.tool.nose_radius > 0.0;
        let r = if nose_centers {
            cx.tool.nose_radius
        } else {
            cx.tool.radius
        };
        let first_cut = path
            .moves
            .iter()
            .position(|m| m.kind != MoveKind::Rapid)
            .unwrap_or(0);
        // #3370 review: a cutter read by its drawn outline is neither the
        // flat or bull nose the laws below measure nor the ball the scan
        // rolls, upright or about a rotary axis. Its rest is not measured:
        // said by name, the post held.
        if !nose_centers && cx.cutter.is_some_and(|c| c.outline.is_some()) {
            warns.push(Warning::EnvelopeUnjudged { at: first_cut, why: EnvelopeUnjudgedWhy::Unjudgeable });
            return;
        }
        // #7523: the radial law of the rotary kinds measures a ball; a
        // flat or bull-nose cutter there is swept on its real shape below
        // (#7520's posed sweep), its rest unjudged - never read as a ball.
        if !nose_centers
            && let Some(cutter) = cx.cutter.filter(|c| {
                // #1531: a flat end mill (corner 0) too. Turning tools
                // never reach here: they state a nose, and their kinds
                // refuse a zero one.
                c.corner_r >= 0.0 && c.corner_r < c.radius && c.tip_angle == 0.0 && c.undercut.is_none()
            })
        {
            match bullnose_gouge(path, cx, cutter, first_cut) {
                // #1531: a gouge-free Waterline at a stated stepdown has
                // its rest measured; any other path leaves it unjudged.
                Ok(gouge) => match (gouge, cx.level_stepdown.zip(cx.finish_tol)) {
                    // #7520: the rest of a leaning path is not measured by the
                    // upright level law; it stays unjudged and held (a rotary
                    // path too, #7523: the level law is a Waterline's).
                    (None, Some((s, tol))) if cx.mode == Mode::Envelope && !path.moves.iter().any(|m| m.axis.as_ref().is_some_and(|a| !is_upright(a))) => warns.extend(super::shaped_rest::judge(path, cx, cutter, tol, s, first_cut)),
                    (gouge, _) => {
                        warns.extend(gouge.map(|at| Warning::Gouge { at }));
                        warns.push(Warning::RestUnjudged { at: first_cut, cells: 0, claims: 0 });
                    }
                },
                // Law (f) holds the post when the geometry cannot be judged;
                // #7036: it says so by name, never as a gouge it did not measure.
                Err((at, why)) => warns.push(Warning::EnvelopeUnjudged { at, why }),
            }
            return;
        }
        // #7520: any other non-ball cutter (a cone, an undercut) is not
        // measured by the rotary radial law: said by name, post held.
        if cx.mode == Mode::Rotary && !nose_centers && cx.cutter.is_some_and(|c| c.corner_r < c.radius) {
            warns.push(Warning::EnvelopeUnjudged { at: first_cut, why: EnvelopeUnjudgedWhy::Unjudgeable });
            return;
        }
        let upright_reach = cx.cutter.filter(|_| cx.mode == Mode::Envelope).and_then(|c| super::upright_reach::reach(&c, r));
        let verdict = match cx.model.zip(cx.finish_tol) {
            Some((facets, tol)) => match if nose_centers {
                // #1408: the work turns under the nose - the hidden
                // half reads the spindle the caller fitted, if any,
                // and lets a rough's own leave stand.
                crate::stock_sim::envelope_scan_turned(facets, &path.moves, r, tol, (cx.lathe_axis, cx.stock_to_leave))
            } else if let Some(leave) = rotary_ball_leave(cx).or_else(|| finish_ball_leave(cx)) {
                // #7409: a rotary ball program that keeps an allowance
                // answers to the part grown by it (`scan_leave`); #8072: so does
                // a ball 3D Finish, inside its own scope and its upright reach.
                crate::stock_sim::envelope_scan_leave_scope(facets, cx.stock_model, cx.finish_scope, &path.moves, (r, leave), tol, upright_reach)
            } else if let Some(reach) = upright_reach {
                // A plain ball: what hides under the part's own roof beyond
                // its upright reach is not this pass's rest (`scan_reach`).
                crate::stock_sim::envelope_scan_upright_scope(facets, cx.stock_model, cx.finish_scope, &path.moves, r, tol, reach)
            } else {
                crate::stock_sim::envelope_scan_with_stock_scope(facets, cx.stock_model, cx.finish_scope, &path.moves, r, tol)
            } {
                Ok(rep) => {
                    // The hidden half unjudged (M13.1): said by name,
                    // beside whatever the judged half found - a rest
                    // number that covers only the ridge law must never
                    // pass as the whole verdict.
                    warns.extend(Warning::hidden_unjudged(&rep, first_cut));
                    // The allowance of the SAMPLED readings only (rest,
                    // scallop): the sagitta one lattice cell can hide.
                    let sampling_floor = rep.cell * rep.cell / (2.0 * r);
                    let sampled_gate = tol + sampling_floor + 1e-9;
                    // The cutting move nearest a deviation's XY: where
                    // a verdict is reported.
                    let nearest = |q: crate::geo2d::Point2| {
                        let mut at = 0usize;
                        let mut best = f64::INFINITY;
                        for (i, m) in path.moves.iter().enumerate() {
                            if m.kind == MoveKind::Rapid {
                                continue;
                            }
                            for (a, b) in m.chords(chord_tol) {
                                let d = dist2_seg(q, a, b);
                                if d < best {
                                    best = d;
                                    at = i;
                                }
                            }
                        }
                        at
                    };
                    // The spacing's scallop (M13.9): its own non-blocking
                    // kind, beside the envelope verdict, never in it.
                    if rep.scallop_mm > sampled_gate {
                        warns.push(Warning::Scallop {
                            at: nearest(rep.scallop_at),
                            mm: rep.scallop_mm.clamp(0.0, 1e9),
                            gate_mm: sampled_gate,
                        });
                    }
                    // Material no upright pose of the ball can touch: named
                    // where it stands, its own advisory kind, never rest.
                    if rep.beyond_reach_mm > sampled_gate {
                        warns.push(Warning::BeyondReach {
                            at: nearest(rep.beyond_reach_at),
                            mm: rep.beyond_reach_mm.clamp(0.0, 1e9),
                            x: rep.beyond_reach_at.x,
                            y: rep.beyond_reach_at.y,
                        });
                    }
                    // #864: the gouge half answers to the tolerance
                    // less a coarse model's excess chord error (its true
                    // convex surface stands that far outside the facets
                    // the scan measured); the rest half and the scan's
                    // own band keep the op's tolerance. #5771: the gouge
                    // is the exact distance of the model triangles to the
                    // ball centres, so no lattice term stands in its gate
                    // - a wide part must not buy a deeper gouge.
                    let gouge_gate = cx.tightened(tol) + 1e-9;
                    let gouge_over = rep.gouge_mm > gouge_gate;
                    if gouge_over || rep.rest_mm > sampled_gate {
                        // #7088: the half over its gate leads the text. With
                        // the gouge inside its gate (<= tol <= sampled_gate
                        // < rest) the rest is the larger reading, so `rep.at`
                        // is the rest point - named as such, not as a move.
                        // A turned scan's X/Y lie across the spindle and drop
                        // the Z station, so a lathe cannot find that point: it
                        // keeps the text that names the move.
                        let over = if gouge_over {
                            Some(EnvelopeOver::Gouge)
                        } else if nose_centers {
                            None
                        } else {
                            Some(EnvelopeOver::Rest { x: rep.at.x, y: rep.at.y })
                        };
                        Some(Warning::Envelope {
                            at: nearest(rep.at),
                            gouge_mm: rep.gouge_mm.clamp(0.0, 1e9),
                            rest_mm: rep.rest_mm.clamp(0.0, 1e9),
                            over,
                        })
                    } else {
                        None
                    }
                }
                // #7036: a refused scan measured nothing - said by name,
                // never as a gouge it did not see; it still holds the post.
                Err(_) => Some(Warning::EnvelopeUnjudged { at: first_cut, why: EnvelopeUnjudgedWhy::ScanRefused }),
            },
            None => Some(Warning::EnvelopeUnjudged {
                at: first_cut,
                why: if cx.model.is_none() { EnvelopeUnjudgedWhy::NoModel } else { EnvelopeUnjudgedWhy::NoTolerance },
            }),
        };
        warns.extend(verdict);
        // (f2) The posed-contact law: a LEANING cut claims its ball
        // rests on the part (the lean laws are functions of the
        // contact normal), so a leaning ball standing off the skin is
        // a pose and a position that disagree - the pivot-law failure
        // the ridge rest law cannot see (it judges only points two
        // passes came near; an all-air pass is near nothing). Mill
        // balls in Envelope only: the rotary kinds pose radially in
        // air by design (their radial field law owns them), and a
        // nose-centre turning path never leans.
        if cx.mode == Mode::Envelope
            && !nose_centers
            && let Some((facets, tol)) = cx.model.zip(cx.finish_tol)
        {
            warns.extend(super::contact::posed_contact(path, facets, cx.tool, r, tol, cx.stock_to_leave));
        }
    }
}

/// First gouging move of an upright, straight flat or bull-nose cut. An error
/// locates a cut we cannot judge, and says why (#7036). The cutting atoms intersect the model
/// solid; they carry no evidence about remaining stock.
fn bullnose_gouge(
    path: &Toolpath,
    cx: &VerifyContext,
    cutter: Cutter,
    first_cut: usize,
) -> Result<Option<usize>, (usize, EnvelopeUnjudgedWhy)> {
    let unjudged = |why| (first_cut, why);
    let facets = cx.model.filter(|f| !f.is_empty()).ok_or(unjudged(EnvelopeUnjudgedWhy::NoModel))?;
    let tol = cx.finish_tol.ok_or(unjudged(EnvelopeUnjudgedWhy::NoTolerance))?;
    if !tol.is_finite() || tol <= 0.0 {
        return Err(unjudged(EnvelopeUnjudgedWhy::ScanRefused));
    }
    let judged = Cutter::judged(cx.tool, Some(cutter));
    if judged.corner_r != cutter.corner_r {
        return Err(unjudged(EnvelopeUnjudgedWhy::Unjudgeable));
    }
    let mut atoms = judged.atoms();
    atoms.retain(|a| a.z0 < judged.flute_len);
    if atoms.is_empty() {
        return Err(unjudged(EnvelopeUnjudgedWhy::Unjudgeable));
    }
    let mut model = SolidIndex::build(facets).ok_or(unjudged(EnvelopeUnjudgedWhy::ScanRefused))?;
    let allow = cx.tightened(tol);
    for (at, (m, (from, to))) in path.moves.iter().zip(midpose::poses(path)).enumerate() {
        if m.kind == MoveKind::Rapid {
            continue;
        }
        if m.arc.is_some() || !m.from.is_finite() || !m.to.is_finite() {
            return Err((at, EnvelopeUnjudgedWhy::Unjudgeable));
        }
        // #7520: a leaning pose is swept on the real cutter too - the rim
        // and the corner of a tilted flat tool - or it is not judged.
        if !from.as_ref().is_none_or(is_upright) || !to.as_ref().is_none_or(is_upright) {
            match super::posed_gouge::leaning_hits(&mut model, m, from, to, &atoms, allow) {
                Ok(true) => return Ok(Some(at)),
                Ok(false) => continue,
                Err(why) => return Err((at, why)),
            }
        }
        let frame = Frame::new(m.from, None);
        if model.hits(&frame, frame.local(m.to), &atoms, allow, 0.0, &[], &[], false, &[]) {
            return Ok(Some(at));
        }
    }
    Ok(None)
}
