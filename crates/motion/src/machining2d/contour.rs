//! Offset contouring (split from `machining2d.rs` by M5.0.1); M11.1 B
//! adds the optional corner fillets - provenance in `fillet.rs`
//! (tangent circle to two lines, RS-274 / ISO 6983 G2/G3); M11.2 C/D the
//! user's level transitions and links (`contour_link`, `links.rs`).

use crate::cl::{MoveKind, PathBuilder, Toolpath};
use crate::entry::Entry3D;
use crate::geo2d::Point2;
use crate::geometry::Point3;
use crate::links::{Link, LinkTally};

use super::arcs::push_segs;
use super::contour_depth::Ladder;
use super::contour_entry::{Engage, OpenedArc, crosses, flatten, say, seam_leads, wall_arc_to, wall_arc_top};
use super::contour_comp::{self, SpanCtx};
use super::contour_link::{plan_links, push_stay, ring_entry, ring_link, wall_arc_hop};
use super::contour_peck::uncut_floor;
use super::contour_ring_link::ring_dive;
use super::contour_stay_default::push_lead_out;
use super::contour_step::{Said, Step, engage_level};
use super::levels::{Cert, Motion};
use super::ring::Ring;
use super::{tab_bridge::{at_seat, cached, fit_tabs, keep_cut}, tab_leads::CutLeads};
use super::face::GenError;
use super::fillet::Legal;
use super::fillet_tally::{FilletTally, fillet_floor};
use super::contour_start;
use super::lead_ext::{extend_leads, push_lead_down, retrace};

pub use super::contour_params::{ContourParams, Lead, Side};
pub use super::contour_region::{contour, contour_on_bodies, contour_on_part, contour_on_picked};
pub(super) use super::contour_band::{PreparedBand, prepare_band};

#[allow(clippy::too_many_arguments)]
pub(super) fn emit_band(
    b: &mut PathBuilder,
    band: &PreparedBand,
    p: &ContourParams,
    lad: &Ladder,
    pick: Option<(usize, Point2)>,
    exit: Option<(usize, Point2)>,
    said: &mut Said,
    lead_notes: &mut Vec<String>,
    tally: &mut FilletTally,
) -> Result<(), GenError> {
    let promoted = super::contour_stay_default::promote(p, exit.is_some(), band.loops.len()); let p = promoted.as_ref().unwrap_or(p); // #6548
    let inside = p.side == Side::Inside;
    // The shared motion envelope: dive_link and substituted_dive read
    // their lifts and feeds through it, so the contour's arms speak
    // the pocket ladders' word verbatim (hop = retract clamped at
    // clearance, exactly what `hop` below computes).
    let m = Motion::new(p.clearance_z, Some(p.retract_z), p.feed, p.plunge_feed)
        .with_entry(p.entry, p.helix_radius)
        .with_arc_radius(p.tool_diameter)
        .with_links_and_feed_start(p.links, p.helix_radius);
    // #4303: a fenced bore-side room certifies the descents too (no dive crosses another band).
    let cert = Cert::Region(if inside { band.room.as_ref().unwrap_or(&band.center) } else { &band.center });
    // Climb travel keeps the part on the RIGHT on both sides (#1555, see
    // the per-loop flip below), so the air - the only side a fillet may
    // stand on - is left for climb, right for conventional.
    let legal = Legal { region: band.room.as_ref().unwrap_or(&band.center), inside, air_left: Some(p.climb) };
    let eng = Engage { p, center: &band.center, cert: &cert, plan: &band.plan, m: &m, legal: &legal, prior: &band.prior };
    let prog = &band.prog;
    let hop = p.retract_z.min(p.clearance_z);
    let (mut first_entry, mut whole) = (true, CutLeads::default());
    let mut lifted = LinkTally::default();
    // The dive links cut on one plane (the bore side's descents): planar
    // feeds a keep-down ring link at that plane must not cross.
    let mut dives: (f64, Vec<Vec<Point2>>) = (f64::NAN, Vec::new());
    // The last ring's leads: a keep-down link proves itself against them
    // and the next ring's, cut paths too (#1555: climb's leads cross it).
    let mut last_leads: Vec<Vec<Point2>> = Vec::new();
    let mut last_arc: Vec<Option<OpenedArc>> = vec![None; band.loops.len()];
    let is_tabbed = |z: f64| p.tab_count > 0 && z < p.bottom_z + p.tab_height;
    // #2480 / #2561 / #2562: each ring's tab windows, fitted once (tab_bridge), held against every
    // other cut of its tabbed levels (tab_clear) and kept off the tabs of the bands below (tab_band).
    let (tab_levels, mut fits) = super::tab_band::band_fits(band, lad, pick, p, &legal);
    // The cut order, and where the stay-down link joins it (contour_link).
    let (sched, stay) = plan_links(p, lad, &super::tab_round::plan(band, p, &legal), lead_notes);
    crate::progress::expect(sched.len()); // #6956: one progress step per ring of each level
    for (si, &(z, li)) in sched.iter().enumerate() {
        crate::cancel::check()?; // #6956: a cancelled job stops at the next ring
        let l = &band.loops[li];
        let tabbed = is_tabbed(z);
        // A standing tab is material at its window, so a tabbed level never
        // traverses under the tab top. `validate` keeps the tab inside the
        // cut (#5978), so this does not rise above `hop`.
        let hop_z = if tabbed { hop.max(p.bottom_z + p.tab_height) } else { hop };
        // Another ring was the last cut, at this same level: link ring
        // to ring; anything else crosses in from above.
        let same_level = si > 0 && sched[si - 1].0.to_bits() == z.to_bits();
        // This item is reached by staying down / the next one leaves so.
        let stay_in = stay[si];
        let stay_out = stay.get(si + 1).copied().flatten().is_some();
        // This ring's own ladder: the level above it is the one IT was
        // last cut at, whatever another ring's floor added.
        let rz = lad.ring(li);
        let rzi = rz.iter().position(|q| q.to_bits() == z.to_bits()).unwrap_or(0);
        // #1555: with the M3 spindle every 2D op posts, climb milling
        // keeps the material on the RIGHT of travel (down milling: the
        // tooth meets the stock at full chip and leaves it thin) - an
        // outside ring runs clockwise, an inside one counter-clockwise;
        // conventional reverses it. A stored ring keeps its area on the
        // left: grown (Outside), that area is the part, so climb walks
        // it reversed; eroded (Inside), it is the bore's air and the
        // material already stands right of the stored walk.
        let (pts, rounded) = super::tab_round::ring(super::ring::walked(l.points(), p.climb == inside, inside), p, &legal);
        tally.add(rounded);
        // The ring's start (contour_start::seat): the pick, or an axis start,
        // a comp seam, the lead room's reseat; tabbed levels keep the start
        // their windows are measured from; #3453 starts the untabbed levels
        // of a tabbed ring that shares no level (no other ring or band) at
        // its first window, so a shared level keeps its seam.
        let ap = &p.links.approach;
        let picked = pick.filter(|&(pi, _)| pi == li).map(|(_, q)| q);
        let seated = contour_start::seat(pts.clone(), picked, tabbed, prog.is_some(), p, &legal, lead_notes);
        let alone = !tabbed && picked.is_none() && band.room.is_none() && !(0..band.loops.len()).any(|lj| lj != li && rz.iter().any(|&q| lad.walks(lj, q)));
        let seated = super::tab_clear::level_start(seated, pts, fits.get(&li).filter(|_| alone && !tab_levels[li].is_empty()));
        let ring = Ring::new(seated);
        // The overlap past the start on closed rings (M11.3 C): not on
        // tabbed levels (their windows are the tab law's) and not under a
        // keep-down level link (the next level descends from the seam).
        let ov = if tabbed || ap.overlap <= 0.0 {
            0.0
        } else if p.links.level == Link::KeepDown {
            say(lead_notes, "lead: the overlap stands down under the keep-down level link - the next level descends from the seam".into());
            0.0
        } else {
            ap.overlap.min(ring.len)
        };
        let keeps = if tabbed {
            // #2480 / #1473: windows grown until the bridge is the tab
            // width at corners and past the leads; from a picked start
            // the windows end on the spacing marks.
            cached(&mut fits, li, || fit_tabs(&ring, p, picked.is_some(), &legal), lead_notes)
        } else {
            vec![(0.0, ring.len)]
        };
        for (k, &ke) in keeps.iter().enumerate() {
            // Both leads keep the cutter center in the legal room
            // (lead_fit.rs), meet the wall on its own tangent, and stay
            // off each other at the seam (contour_entry::seam_leads); the
            // extensions ride the same room (lead_ext).
            let Some(cut) = keep_cut(&ring, ke, p, &legal, lead_notes, tally) else {
                continue;
            };
            if picked.is_some() && k == 0 && at_seat(&ring, ke) {
                // The first window begins at the pick (tabbed levels too);
                // a later one begins after a tab, the tab law's start -
                // also a first one that a tab grew over the pick moved
                // (#2734; its `tabs:` note names the move). Before #8369 drops a lead.
                contour_start::lead_held(p, cut.0[0], &cut.3)?;
            }
            let (poly, walk, entry, lead, lead_off) = whole.leads(li, rzi.checked_sub(1).and_then(|i| rz.get(i)).copied(), cut, (k, keeps.len()), (tabbed, rz.first().is_some_and(|&t| is_tabbed(t))), lead_notes);
            // The overlap (M11.3 C): the walk retraces its own first
            // moves - the same segments, so the same chords, never a new
            // crossing - and the lead-out leaves from where that ends.
            let mut window = (poly, walk, entry, lead, lead_off);
            if let Some((_, q)) = exit.filter(|&(ei, _)| ei == li) {
                // #1473: on past the seam to the user's exit point.
                window = contour_start::exit_at(window, q, p, &legal, lead_notes)?;
            } else if ov > 0.0 {
                let (rpoly, rwalk) = retrace(&window.0, &window.1, ov);
                let (en, li, lo) = seam_leads(&rwalk, &rpoly, p, &legal, lead_notes);
                let (en, li, lo) = extend_leads(en, li, lo, &rwalk, &rpoly, p, &legal, lead_notes);
                let last = rpoly[rpoly.len() - 1];
                if crosses(en, &li, last, &lo) {
                    say(lead_notes, format!("lead: the {ov:.3} mm overlap's lead-out crosses the lead-in at ({:.3}, {:.3}) - overlap dropped", last.x, last.y));
                } else {
                    window = (rpoly, rwalk, en, li, lo);
                }
            }
            let (poly, walk, entry, lead, lead_off) = window;
            let e2 = Point2::new(entry.x, entry.y);
            let here = vec![flatten(e2, &lead), flatten(poly.last().copied().unwrap_or(e2), &lead_off)];
            let link_leads: Vec<Vec<Point2>> = std::mem::replace(&mut last_leads, here.clone()).into_iter().chain(here).collect();
            let lf = ap.lead_feed(p.feed);
            // The vertical lead-in's top (M11.3 C): a dive at the lead's
            // start stops this high and the lead descends along itself -
            // not above a level that lands on its cut plane (#8367).
            let lead_top = super::contour_step::lead_top(p, &lead, z, rz.get(rzi + 1), is_tabbed, inside, lead_notes);
            // Stayed down: the tool stands on the seam at the level
            // above (back from its lead-out); descend on the ring.
            if let (Some(s), Some(&zp)) = (stay_in, rzi.checked_sub(1).and_then(|i| rz.get(i)))
                && push_stay(b, s, &poly, &walk, zp, z, p, &legal, lead_notes)
            {
                first_entry = false;
                push_segs(b, &walk, z, p.feed);
                push_lead_out(b, poly.last().copied(), &lead_off, z, p.feed, stay_out);
                continue;
            }
            // The level change's motion: the entry on the path's first
            // engagement, the user's transition after it.
            let arm = if first_entry { p.entry } else { p.links.arm(p.entry) };
            // The wall side's arc: every engagement of an untabbed
            // outside ring descends a proved arc beside the wall
            // (contour_entry::wall_arc); a tabbed level, or a ring with
            // no room for one, takes the graze and says why.
            // Ring to ring at one level re-enters by the arc too (the
            // pre-M11.2 shape) - unless the pass link keeps down, which
            // feeds straight over where proved (contour_link::ring_link).
            let ring_to_ring = k == 0 && same_level && !first_entry;
            // A ring after another one is entered by the user's arm too, never
            // by the pass link's plunge into material (#3830, #3917 wall side).
            let ring_in = ring_entry(p, ring_to_ring && !tabbed, inside, rzi == 0, arm, hop_z);
            let enter_ring = ring_in.is_some();
            let keep = ring_to_ring && p.links.pass == Link::KeepDown;
            let wall_arc_on = !inside && arm == Entry3D::Arc && k == 0 && !keep;
            if wall_arc_on && ring_to_ring && p.links.pass == Link::Clearance {
                wall_arc_hop(b, p, hop_z);
            }
            let mut arced = false;
            // #3132: a None lead-in adds no XY travel at the seam - the
            // wall arc runs back along the seam's tangent like a lead.
            let no_lead_in = p.lead == Lead::None;
            let cut = if dives.0.to_bits() == z.to_bits() { dives.1.as_slice() } else { &[] };
            let asked = if rzi == 0 { p.entry } else { arm };
            // #6254: a keep-down link that fails its proof enters the wall side by the asked arc, as the retract links do.
            let keep_arc = keep && !inside && arm == Entry3D::Arc && !tabbed && !no_lead_in;
            let kept = keep_arc && ring_link(b, p, &legal, &[&band.plan, cut, &link_leads], e2, z, hop_z, tabbed, &mut lifted, true, Some(asked), None);
            let try_arc = (wall_arc_on || keep_arc && !kept) && !tabbed && !no_lead_in;
            if try_arc {
                let z_top = wall_arc_top(p, rz, rzi, hop_z);
                let first = lead.first().or(walk.first());
                match wall_arc_to(b, &eng, &mut last_arc[li], e2, z, z_top, rzi, hop_z, first) {
                    Ok(()) => arced = true,
                    Err(why) => say(lead_notes, format!("entry: no arc fits beside the wall at the lead-in ({:.3}, {:.3}) - {why}; grazing dive there instead", e2.x, e2.y)),
                }
            } else if wall_arc_on && !tabbed {
                say(lead_notes, "entry: the arc stands down with no lead-in - its descent would run along the seam like a lead; grazing dive at the ring's start".into());
            } else if wall_arc_on {
                say(
                    lead_notes,
                    "entry: the arc stands down on tabbed levels - a standing tab is material \
                     beside the wall the room law cannot see; grazing dive at the lead-in there"
                        .into(),
                );
            }
            // Ring to ring within one level: the pass link, proved against
            // the rings and this level's dive links.
            // A dive that the refused arc's note names stands in once (`try_arc`).
            let asked = (!try_arc).then_some(asked);
            let linked = kept || !arced && ring_to_ring && if keep_arc { ring_dive(b, p, e2, z, hop_z, asked, None); true } else {
                ring_link(b, p, &legal, &[&band.plan, cut, &link_leads], e2, z, hop_z, tabbed, &mut lifted, enter_ring, asked, None)
            };
            if arced || linked {
                // Engaged: the arc ends standing at (e2, z), or the pass link posted the move.
            } else if k == 0 {
                // The level's first engagement: a crossing, or the path's
                // first entry (prev_z falls back to clearance there).
                let prev_z = if rzi == 0 { p.clearance_z } else { rz[rzi - 1] };
                // #2004: the column of this descent is open down to prev_z
                // when the descent one level up was the same arm.
                let arm = ring_in.as_ref().map_or(arm, |r| r.arm);
                let opened = super::contour_step::column_opened(rzi, arm, p.entry);
                let step = Step { arm, e2, z, prev_z, first: first_entry, opened, inside, tabbed, lead_top, uncut: uncut_floor(p, rz, rzi), rzi, traverse: ring_in.as_ref().map(|r| r.plane) };
                if let Some(d) = engage_level(b, &eng, &step, &lead, &walk, said, &mut last_arc[li]) {
                    if dives.0.to_bits() != z.to_bits() {
                        dives = (z, Vec::new());
                    }
                    dives.1.push(vec![d, e2]);
                }
            } else {
                let over = (keeps.get(k - 1).map_or(ke.0, |kp| kp.1), ke.0); // #7117: over the tab on the same pass
                super::contour_tab_ride::tab_ride(b, p, &ring, over, e2, (z, lead_top), (hop_z, rz), uncut_floor(p, rz, rzi), legal.air_left);
            }
            first_entry = false;
            whole.cut(li, z, poly[0], e2, &lead); // #8369: the level below may cut it too
            let (at, lead_at) = (b.at(), b.moves_len());
            if at.x == e2.x && at.y == e2.y && at.z > z {
                push_lead_down(b, &lead, at.z, z, lf);
            } else {
                if lead_top > z {
                    say(lead_notes, "lead: the vertical lead-in rides only a dive at the lead-in's start - this entry lands on the cut plane".into());
                }
                push_segs(b, &lead, z, lf);
            }
            let walk_at = b.moves_len();
            push_segs(b, &walk, z, p.feed);
            let out_at = b.moves_len();
            // The control's span ends on the lead-out: no way back in it (refused below).
            if !stay_out || prog.is_none() {
                push_lead_out(b, poly.last().copied(), &lead_off, z, p.feed, stay_out);
            }
            // The control's span (M13.11): the lead-in move that lands
            // on the wall engages, the lead-out move that leaves it
            // cancels; a lead the room law refused is a refusal here
            // too, by name - never a centre path under a Control op.
            if let Some(prog) = prog {
                if walk_at == lead_at || b.moves_len() == out_at {
                    return Err(contour_comp::refused_as(p, format!(
                        "needs a lead-in and a lead-out at ({:.3}, {:.3}) - the room law refused one ({})",
                        e2.x,
                        e2.y,
                        lead_notes.join("; ")
                    ))
                    .with_ghost_moves(b.moves()));
                }
                // #871: a part-way refusal hands back the rings so far.
                contour_comp::push_span(b, &SpanCtx { prog, p, picked }, walk_at - 1, out_at)
                    .map_err(|e| e.with_ghost_moves(b.moves()))?;
            }
        }
    }
    lifted.say(b, "ring-to-ring");
    let cur = b.at();
    b.push(MoveKind::Rapid, Point3::new(cur.x, cur.y, p.clearance_z), None);
    Ok(())
}

pub(super) fn finish_contour(
    mut b: PathBuilder,
    lead_notes: Vec<String>,
    tally: &FilletTally,
    p: &ContourParams,
) -> Result<Toolpath, GenError> {
    for n in lead_notes {
        b.note(n);
    }
    for n in tally.notes("walked", fillet_floor(p.tolerance)) {
        b.note(n);
    }

    let path = b.finish();
    if let Some(why) = crate::approach::refusal(&path) {
        // #261 part 3: the moves built so far ride the refusal, display-only.
        return Err(GenError::Invalid(why).with_ghost(&path));
    }
    if !path.all_finite() {
        return Err(GenError::Invalid("path left the finite horizon".into()));
    }
    Ok(path)
}

/// Which side of travel is air: climb travel (M3, #1555) keeps the
/// material on the right, so air is left; conventional flips both.
pub(super) fn air_side(t: Point2, climb: bool) -> Point2 {
    if climb {
        Point2::new(-t.y, t.x)
    } else {
        Point2::new(t.y, -t.x)
    }
}

pub(super) fn unit(dx: f64, dy: f64) -> Point2 {
    let m = (dx * dx + dy * dy).sqrt();
    if m == 0.0 || !m.is_finite() {
        Point2::new(1.0, 0.0)
    } else {
        Point2::new(dx / m, dy / m)
    }
}
