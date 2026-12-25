//! The 3-D roughing level ladder (split from `machining3d.rs` by M5.0.1;
//! M11.2 C/D adds the user's level transitions and links - provenance in
//! `links.rs`, the descents in `descent.rs`).

use camcraft_sim::verify::{AVOID_PAD, AvoidSpec};

use super::descent::{self, Ask};
use super::{coarse_cross, developed_entry, level_exit};
use super::hsm;
use super::level_ctx::{LevelCtx, feed_leg, walk_pass};
use super::params::{Entry3D, Pocket3DParams};
use super::predrilled;
use super::reentry;
use super::level_seam::{self, LevelSeam};
use super::level_side::{lead_in, ring_arcs, ring_lead, seat_in_air};
use super::open_side::OpenStock;
use super::rest::{level_target, mask_center, rest_target};
use super::rest_standing::{StockNow, rest_top};
use super::shell::Field;
use super::thin_rest::Thin;
use super::short_moves;
use super::tool_fit;
use super::troch;

use crate::cl::{Move, MoveKind, PathBuilder, Toolpath};
use crate::entry::chord_hits_plan;
use crate::geo2d::{Point2, Region};
use crate::geometry::{Point3, Triangle};
use crate::links::{Link, LinkTally, NOT_PROVED, TOO_LONG};
use crate::machining2d::{chord_clears, in_air, AdaptiveMethod, GenError, PocketStrategy, PlungeLaw, PreHole};
use crate::stock_sim::Columns;

/// Said once per path where a ring is entered from the side (#5445).
pub const SIDE_ENTRY: &str =
    "entry: a ring the air beside the stock reaches goes down there and is fed in from the side - no ramp or helix into the stock";

/// One ladder run: the level loop shared by both entry points. `zs` is
/// the plane list, `rest` the post-coarse state whose still-standing
/// columns the pass is aimed at (None: the pure level law), `mask` the
/// state LEFT BY PREVIOUS OPERATIONS that bounds the coarse run
/// itself (M3.1 D: rest machining - a column already machined at or
/// below this plane is cut by nobody twice), and `start` where the
/// builder begins - the home position for the coarse run, the coarse
/// path's end for the rest run, so the two legs chain into one path.
///
/// Why the mask cannot endanger an entry motion: a ramp's legality is
/// the islands superset - a chord legal in the deepest (most crowded)
/// center is legal at every plane above it. The mask term shrinks
/// upward too, but a chord point the mask removes at an intermediate
/// plane is a column whose standing top sits below that plane, and a
/// cutter whose bottom travels at or above a column's top touches
/// nothing there. Air, never a wall: the island term is the only one
/// with walls to prove against, and the island superset is untouched.
///
/// `shell` (M2.5 F) leaves the region law exactly as the plain ladder
/// has it - the level's islands, XY-eroded at `r + leave`, the only
/// XY set the entry arms and the dive superset law ever read - and
/// lifts every CUT VERTEX off the level plane onto the model's offset
/// shell: `min(plane, roof(q, r + ℓ) + leave)`, floored at the plane's
/// own stepdown budget and the pocket's drawn floor, so no level
/// bites deeper axially than a plain ladder's dive already does and
/// none descends past `bottom_z`. ℓ, the chord cap `feed_leg` subdivides
/// every XY leg to, is the tool radius: a vertex decides within one
/// diameter, and because both of a capped leg's endpoints decide
/// within `r + ℓ` of themselves, no interpolation between the two
/// bounds can slip under a part point the leg's tube covers - the
/// rising-leg gouge an uncapped leg is open to (see
/// `machining3d::shell`). A ring XY inside the eroded center has no
/// part above the plane within its disc at all, so a lifted vertex
/// bites part material nowhere, exactly as the flat one never did.
/// Where the surface is steep the roof outgrows the plane and the
/// vertex stays AT it - the waterline the plain ladder always cut
/// there; where the surface is shallow it follows the surface at the
/// leave standoff, and the staircase's pyramid between plane and
/// surface is gone from the single pass. Rapids and hops never lift:
/// they cut nothing. See `machining3d::entry::pocket3d_offset`.
// One slot per law the run threads: the model, the plan, the planes, the
// rest mask, the program mask, the tip source (M2.5 F's `shell`), the
// start, the proved holes (#1449) - flat reads for one walk.
#[allow(clippy::too_many_arguments)]
pub(super) fn ladder(
    facets: &[Triangle],
    footprint: &Region,
    p: &Pocket3DParams,
    (zs, step): (&[f64], Option<f64>),
    rest: Option<(&Columns<'_>, &[f64], &[Move])>,
    mask: Option<&Columns<'_>>,
    start: Point3,
    shell: bool,
    seam: Option<&hsm::Seam>,
    stock: Option<OpenStock<'_>>,
    avoid: Option<&AvoidSpec>,
    method: AdaptiveMethod,
    axial_leave: f64,
    picks: Option<&LevelSeam>,
    holes: &[PreHole],
) -> Result<Toolpath, GenError> {
    let r = p.tool_diameter * 0.5;
    // #5624, #7122: a rest leg brings its coarse leg's planes and moves.
    let (rest, coarse_planes, coarse): (Option<&Columns<'_>>, &[f64], &[Move]) = match rest {
        Some((cols, planes, moves)) => (Some(cols), planes, moves),
        None => (None, &[], &[]),
    };
    let hop_z = p.retract_z.unwrap_or(p.clearance_z).min(p.clearance_z);
    // The shell's roof query boxes the model once per call; the plain
    // ladder never pays for it and never reads it (every leg then
    // lands at its plane, exactly as always).
    let field = match shell {
        true => Some(
            match avoid {
                Some(av) => Field::new_with_avoid(facets, Some(av)),
                None => Field::new(facets),
            }
            .map_err(GenError::Invalid)?,
        ),
        false => None,
    };

    let mut b = PathBuilder::new(start);
    let now = StockNow::new(); // #8610: `rest` or `mask`, less this run's cuts
    // The last level that actually cut: its plane and center area, the
    // most crowded the entry motions of the next level can meet (a
    // deeper level's target only grows). None until one has cut.
    let mut prev_state: Option<(f64, Region)> = None;
    // That level's planned paths: a keep-down link at its plane must
    // cross none of them (M11.2 D). Keep-down lifts, tallied and named.
    let mut prev_passes: Vec<Vec<Point2>> = Vec::new();
    // (The previous level's dive link rides in it too: a planar cut at
    // that plane, which the Crossing law reads like any pass.)
    let mut lifted = LinkTally::default();
    let mut narrow = tool_fit::Skipped::new(footprint);
    let mut thin = Thin::default(); // #5624: thin rest stock the mask drops
    let mut avoid_blocked = 0usize;
    let mut masked_empty = false;
    // #1591: the Trochoidal method's levels (`troch`). Its levels can
    // leave stock standing, so no level of such a run reads the plane
    // above as cleared: each one enters as a first level does.
    let mut tr = troch::Run::new(method, p, rest.is_none() && !shell && seam.is_none());
    // #3329: the plane of the last level that cut (the exit's law).
    let mut last_z = None;
    // #5445: the ring planner reads the stock only where the footprint holds
    // the air band round it (#1950), as it did; the side leads below read
    // the outline that is proved clear at every height (`OpenStock::clear`).
    let (band, clear) = (stock.map(|s| s.band), stock.and_then(|s| s.clear));
    let plan_stock = band.filter(|s| s.offset(r).and_then(|g| g.difference(footprint)).is_ok_and(|d| d.is_empty()));
    level_seam::say_z(&mut b, picks);
    // #5446: a flat level cuts its band; a shell level (dips under its plane) keeps it whole.
    let flats = super::floor_levels::FlatPlan::new((facets, footprint), p, (zs, step.filter(|_| !shell)), r, [band, clear])?;
    crate::progress::expect(zs.len()); // #4444: one progress step per level
    for &z in zs {
        crate::cancel::check()?; // #3035: a cancelled job stops at the next level
        if tr.on() {
            prev_state = None;
            prev_passes.clear();
        }
        // The level law, in two region ops: the footprint minus the part
        // material standing above `z - axial_leave` - its cross-section and
        // the shadow of anything hanging over it - so tops, shallow slopes,
        // and floors keep their axial stock allowance too.
        let full = narrow.read(level_target(facets, footprint, z - axial_leave)?); // #6124
        let target = rest_target(&full, rest, z)?;
        let limited = flats.limit(target, z, p.stock_to_leave)?; // #5446
        let target = limited.target.clone();
        if target.is_empty() {
            continue; // nothing above this plane: model material across
                      // the whole footprint, or nothing standing at all
        }
        // The center's erosion: erodes the UNMASKED target so only part
        // islands act as walls (#1749); a mask boundary is air an
        // earlier op cut, never a wall. `mask_center` then keeps only
        // centers whose disc meets material still standing in `mask`.
        // #5624: between the coarse leg's planes a rest leg erodes the
        // unmasked level too - the coarse leg's cut is air, never a wall
        // - so a rest band narrower than the tool (the stair on a slope, a
        // sliver beside a pin) keeps the centers whose disc reaches it, by
        // the same `mask_center` law. On a coarse plane that level already
        // cut all its centers reach: what still reads standing there is
        // the lattice's, and rings for it would cross the level's own
        // passes, so the rest target is eroded as it always was.
        // #4739: by the tool's true tip where the flat law finds no room.
        let between = rest.is_some() && !coarse_planes.iter().any(|c| (c - z).abs() < 1e-6);
        let center = tool_fit::center(facets, footprint, p, z, axial_leave, if between { &full } else { &target })?;
        let center = limited.hold_back(center)?;
        if center.is_empty() {
            narrow.level(z);
            continue; // narrower than the tool at this level: named in
                      // the path's note, never a silent skip (#4739)
        }
        let center = match rest {
            Some(dex) if between => {
                let c = mask_center(center, dex, z, r, &mut thin)?;
                if c.is_empty() {
                    continue; // what stands here is out of every disc's reach
                }
                c
            }
            _ => center,
        };
        let center = match avoid.filter(|a| !a.is_empty()) {
            None => center,
            Some(av) => {
                let top_above = prev_state.as_ref().map_or(p.clearance_z, |(pz, _)| *pz);
                let ko = av
                    .keepout_region(z, top_above.max(z), AVOID_PAD)
                    .map_err(GenError::Invalid)?;
                let c = if ko.is_empty() { center } else { center.difference(&ko)? };
                if c.is_empty() {
                    avoid_blocked += 1;
                    continue;
                }
                c
            }
        };
        // #5445: the area before earlier operations' cuts trim it, where a
        // ring may still be entered from the side (`lead_in`). #1449 reads a
        // proved hole in it too: the mask drops the hole's own air.
        // #5624: the mask names the thin rest stock it drops.
        let open = center.clone();
        let center = match mask {
            None => center,
            Some(dex) => mask_center(center, dex, z, r, &mut thin)?,
        };
        if narrow.cut_if(center.is_empty()) { // #6124: cleared by the program ahead
            masked_empty = true;
            continue;
        }
        // The level's plan: the strategy's tiling, or the HSM plan
        // (M11.4, `hsm`) - whose entry bore the level's params carry.
        // #871: a part-way refusal hands back the levels so far.
        if narrow.cut_if(tr.level(&mut b, &center, p, z, hop_z).map_err(|e| e.with_ghost_moves(b.moves()))?) {
            continue;
        }
        let mut lp = hsm::plan_level(&mut b, &center, p, z, hop_z, rest.is_some(), shell, seam, plan_stock, band)
            .map_err(|e| e.with_ghost_moves(b.moves()))?;
        // #3329: the picks seat the plan's own passes (`level_seam`).
        let moved = picks.map_or(Ok(Vec::new()), |sm| level_seam::seat_plan(sm, &mut lp, p, z))?;
        // #5445: a plain ring level's rings start where they are entered
        // from the side, beside the stock (no picks, rest, shell or wrap).
        let lead_st = clear.filter(|_| !lp.hsm && rest.is_none() && !shell && seam.is_none() && picks.is_none());
        let plan = if lead_st.is_some() { lp.passes.clone() } else { Vec::new() };
        let lead = |w: &[Point2], k: usize| lead_st.and_then(|st| ring_lead(st, &open, w, k, r, &plan));
        let lead_len = |w: &[Point2], k: usize| lead(w, k).map(|a| (a.x - w[k].x).hypot(a.y - w[k].y));
        if lead_st.is_some() {
            seat_in_air(&center, &mut lp.passes, lead_len);
        }
        // #1449: the plan seated on a proved hole. A level entered from the
        // air beside the stock (#5445) keeps that entry: it bores into nothing.
        let from_air = lp.passes.first().is_some_and(|w| lead(w, 0).is_some());
        let hole = if from_air { None } else { predrilled::seat(&mut b, &mut lp, holes, &open, p, z) };
        // #5440: a ring level off the wrap rides arcs, fitted to its passes
        // as seated (a picked level walks its points; a level entered down a
        // hole keeps the chords that entry was proved on).
        if hole.is_none() && !lp.hsm && seam.is_none() && picks.is_none() && matches!(p.strategy, PocketStrategy::OffsetRings | PocketStrategy::Waterline) {
            let (runs, note) = ring_arcs(&center, &lp.passes, (z, hop_z, p.feed), |w| lead(w, 0));
            if let Some(n) = note {
                b.note(format!("Z {z:.3}: {n}"));
            }
            lp.arcs = Some(runs);
        }
        let passes = &lp.passes;
        let level_p = developed_entry::level_params(super::ring_feed3d::level_params(&lp, p, &mut b), seam, z); // #7479, ring law
        let Some(first_pass) = passes.first() else { continue };
        let Some(&entry) = first_pass.first() else { continue };
        // The plane an entry descends from: the previous cutting level's
        // own, or - nothing has cut below the surface yet - the safe
        // plane. The superset law makes both honest: room at the
        // destination is room across every plane above it (M8.1: the
        // arms read this at the FIRST level too).
        let prev_z = prev_state.as_ref().map_or(p.clearance_z, |(q, _)| *q);
        let at = b.at();
        let leg = Point2::new(at.x, at.y);
        // The motion: the entry on the ladder's first level, the user's
        // transition after it (M11.2 C). A rest pass starts inside
        // planes already cut, so every arm stands down to the wall dive.
        let crossing = prev_state.is_some();
        // (#1449: a level entered down a proved hole has no side entry.)
        let side = lead(first_pass, 0).filter(|_| hole.is_none());
        let ask = Ask {
            arm: if crossing { p.links.arm(p.entry) } else { p.entry },
            transition: crossing && p.links.transition.is_some(),
            rest: rest.is_some(),
            entry: side.unwrap_or(entry),
            first_pass,
            prev_z,
            prev_cut: prev_state.as_ref().map(|(q, _)| *q),
            // #1950: every tool takes the air entry, proved at the seated start.
            // #5445: on a ring level against the outline that is clear at
            // every height too; else the tool's own entry law.
            air: ((lp.hsm || clear.is_some_and(|h| in_air(h, entry, r))) && hsm::air_at(&mut b, lp.air_entry, band, entry, r)) || side.is_some(),
            restart: false,
        };
        let mut lvl = LevelCtx {
            cen: &center,
            passes,
            z,
            hop_z,
            p: &level_p,
            field: field.as_ref(),
            // The stock this run starts from, for the plunge law: the rest
            // leg's post-coarse state, else the program ahead's mask (no
            // caller hands both), whose lattice holds the whole stock.
            rest: rest.or(mask),
            rest_whole: rest.is_none() && mask.is_some(),
            now: Some(&now),
            tz: p.clearance_z,
            kept: false,
            settle: std::cell::Cell::new(0.0),
            arcs: lp.arcs.as_deref(),
            feed_scales: &lp.feed_scales,
            active_feed_scale: std::cell::Cell::new(1.0),
        };
        // The level link (M11.2 D). Before the first cut, and always on
        // a rest pass (its planes sit inside floors the coarse run owns,
        // where no keep-down proof is written), the climb to clearance
        // every 3-D ladder has posted.
        let link = if crossing { p.links.level } else { Link::Clearance };
        let link = match (link, rest.is_some()) {
            (Link::KeepDown, true) => {
                lifted.lift("a rest pass starts inside floors already cut", leg, prev_z);
                Link::Retract
            }
            (l, _) => l,
        };
        match link {
            Link::Clearance | Link::Auto => {
                if at.z != p.clearance_z {
                    b.push(MoveKind::Rapid, Point3::new(at.x, at.y, p.clearance_z), None);
                }
            }
            Link::Retract => {
                b.push(MoveKind::Rapid, Point3::new(at.x, at.y, hop_z), None);
                lvl.tz = hop_z;
            }
            Link::KeepDown => {
                // Stay on the level just cut: reach the descent's start
                // at that plane by a feed proved inside THIS level's
                // center (a subset of every plane above it, so no part
                // stands within the disc there), crossing none of the
                // previous level's paths (cut at that plane), within the
                // stay-down limit; else lift to the retract plane, named.
                let s = hole.unwrap_or_else(|| descent::start(&lvl, &ask, leg));
                let proof = if !p.links.within_stay_down((s.x - leg.x).hypot(s.y - leg.y)) {
                    Err(TOO_LONG)
                } else if (s.x == leg.x && s.y == leg.y)
                    || (chord_clears(&center, leg, s)
                        && (avoid.is_none() || prev_state.as_ref().is_none_or(|(_, pc)| chord_clears(pc, leg, s)))
                        && !chord_hits_plan(leg, s, &prev_passes))
                    // #5445: out to the air beside the stock, where the last
                    // level ended in from the same point (`lead_in`'s proof).
                    || (side == Some(s)
                        && lead_st.and_then(|st| lead_in(st, &open, leg, r)) == Some(s)
                        && !chord_hits_plan(leg, s, &prev_passes))
                {
                    Ok(())
                } else {
                    Err(NOT_PROVED)
                };
                match proof {
                    Ok(()) => {
                        b.push(MoveKind::Feed, Point3::new(s.x, s.y, prev_z), Some(level_p.feed));
                        lvl.tz = prev_z;
                        lvl.kept = true;
                    }
                    Err(why) => {
                        lifted.lift(why, leg, prev_z);
                        b.push(MoveKind::Rapid, Point3::new(at.x, at.y, hop_z), None);
                        lvl.tz = hop_z;
                    }
                }
            }
        }
        // The engagement limit (M11.3 D, the planar ladder's law): the
        // level's first tool diameter of plane cut out of its descent -
        // the dive link and the first pass - runs at the scaled feed,
        // the rest of the level at the cutting feed. Off, nothing owed.
        if p.links.approach.engagement_scale() < 1.0 {
            lvl.settle.set(p.tool_diameter);
        }
        let mark = b.notes().len();
        now.mark(&b);
        let dove = predrilled::descend(&mut b, &lvl, &ask, hole);
        developed_entry::name_level(&mut b, mark, seam, p, z); // #7479: the level is named
        if let Some(sm) = picks {
            sm.descent(dove, z, p.tool_diameter)?;
            level_seam::columns(&[moved.as_slice(), dove.as_slice()].concat(), |q| lvl.tip(q, 0.0), r, p.clearance_z, facets)?;
        }
        last_z = Some(narrow.cut_at(z)); // #6124: a level that cut
        lvl.tz = p.clearance_z;
        lvl.kept = false;
        if side.is_some_and(|a| a != entry) {
            b.note_once(SIDE_ENTRY);
            feed_leg(&mut b, &lvl, entry, 0.0);
        }
        walk_pass(&mut b, first_pass, &lvl, 0, /*skip_first=*/ true);
        lvl.settle.set(0.0);
        // Remaining passes: connect as far as the floor allows - and no
        // further than the level's own planned paths allow (the boss
        // bug: a chord can clear the cutter-center area yet cross every
        // ring scheduled under it, which `verify` then reports as a
        // Crossing at the cut depth; fly over it instead). The pass link
        // (M11.2 D): keep down where proved (every earlier 3-D rough),
        // or always lift - to the retract plane or to clearance.
        let mut restarts: Vec<Vec<Point2>> = Vec::new();
        for (pi, pass) in passes.iter().enumerate().skip(1) {
            let Some(&next_entry) = pass.first() else {
                continue;
            };
            now.mark(&b);
            // The HSM plan's microlift return (M11.4): proved by the plan
            // over the stock it cleared, posted as feeds over the floor.
            // Its fallback descends as the plain join below does (the
            // review of #8527): the landing proved with the level's own
            // stock top - the full tool disc at the lead against the
            // moves posted - and the dive as the plain join's dive, at
            // the plunge feed. The landing test precedes any post, so
            // where the disc is proved `feed_down` alone is the plain
            // join's descent; its substitute arms stand down there.
            if let Some(Some(ret)) = lp.joins.get(pi) {
                let micro_ask = |e: Point2| Ask {
                    arm: Entry3D::Plunge,
                    transition: false,
                    rest: false,
                    entry: e,
                    first_pass: pass,
                    prev_z: prev_state.as_ref().map_or(hop_z, |(q, _)| *q),
                    prev_cut: prev_state.as_ref().map(|(q, _)| *q),
                    air: false,
                    restart: true,
                };
                let land = |pb: &PathBuilder, e: Point2| {
                    let top = rest_top(&lvl, e, lvl.tip(e, 0.0), descent::mat_top(&lvl, &micro_ask(e)));
                    crate::plunge_law::disc_into_solid(pb, e, lvl.tip(e, 0.0), top, p.tool_diameter * 0.5)
                };
                let descend = |pb: &mut PathBuilder, e: Point2| {
                    descent::feed_down(pb, &lvl, &micro_ask(e), e, lvl.tip(e, 0.0), p.plunge_feed);
                };
                let law = PlungeLaw { land: &land, descend: &descend };
                hsm::microlift(&mut b, ret, z, hop_z, p.feed, &law);
                walk_pass(&mut b, pass, &lvl, pi, /*skip_first=*/ true);
                continue;
            }
            let prev = b.at();
            let p2 = Point2::new(prev.x, prev.y);
            // An HSM level's unjoined pass takes the hop (M11.4): the
            // plan's budget counted it, and no chord at depth is proved
            // against the stock it would cross.
            let link = if lp.hsm { Link::Retract } else { p.links.pass };
            let plane = match link {
                Link::KeepDown => {
                    // A plane chord is held to what this level has already
                    // fed too (a restart's dive link, an earlier join):
                    // crossing one is the Crossing `verify` reports. A shell
                    // leg hops each crossing chord itself (`feed_leg`).
                    let fed = lvl.field.is_none()
                        && (crate::machining2d::seg_crosses_prior(p2, next_entry, lvl.z, lvl.z, b.moves()) || coarse_cross::link_crosses(&b, next_entry, lvl.z, coarse));
                    let proved = chord_clears(&center, p2, next_entry) && !chord_hits_plan(p2, next_entry, passes) && !fed;
                    if proved && p.links.within_stay_down((next_entry.x - p2.x).hypot(next_entry.y - p2.y)) {
                        None
                    } else {
                        if proved {
                            // Proved but past the limit - the user's
                            // number, named. (An unproved chord hops by
                            // the plan law, as this ladder always has.)
                            lifted.lift(TOO_LONG, p2, z);
                        }
                        Some(hop_z)
                    }
                }
                Link::Retract => Some(hop_z),
                Link::Clearance | Link::Auto => Some(p.clearance_z),
            };
            match plane {
                // Feed straight on at this level (the join chord the
                // test just proved) - on the shell, vertex by vertex.
                None => feed_leg(&mut b, &lvl, next_entry, 0.0),
                Some(hz) => {
                    b.push(MoveKind::Rapid, Point3::new(prev.x, prev.y, hz), None);
                    // #5445: a ring the air beside the stock reaches goes down
                    // there and is fed in, as a level's first ring is.
                    if let Some(a) = lead(pass, 0) {
                        b.push(MoveKind::Rapid, Point3::new(a.x, a.y, hz), None);
                        let down = Ask { arm: Entry3D::Plunge, transition: false, rest: false, entry: a, first_pass: pass, prev_z: hz, prev_cut: None, air: true, restart: true };
                        descent::feed_down(&mut b, &lvl, &down, a, lvl.tip(a, 0.0), p.plunge_feed);
                        if a != next_entry {
                            b.note_once(SIDE_ENTRY);
                            feed_leg(&mut b, &lvl, next_entry, 0.0);
                        }
                        walk_pass(&mut b, pass, &lvl, pi, /*skip_first=*/ true);
                        continue;
                    }
                    // M11.3, #3670: Uncleared pass start entered like a level
                    // (helix, ramp along the pass, or refused by plunge law).
                    let again = Ask {
                        arm: Entry3D::Plunge,
                        transition: false,
                        rest: false,
                        entry: next_entry,
                        first_pass: pass,
                        prev_z: prev_state.as_ref().map_or(hz, |(q, _)| *q),
                        prev_cut: prev_state.as_ref().map(|(q, _)| *q),
                        air: false,
                        restart: true,
                    };
                    lvl.tz = hz;
                    let re = reentry::reenter(&mut b, &lvl, &again, p.entry, coarse);
                    lvl.tz = p.clearance_z;
                    if let Some(dove) = re {
                        restarts.extend(dove.map(|d| vec![d, next_entry]));
                        walk_pass(&mut b, pass, &lvl, pi, /*skip_first=*/ true);
                        continue;
                    }
                    // #3852: rapid to the plunge height over the material
                    // first, as a level entry does; feed only the rest.
                    b.push(MoveKind::Rapid, Point3::new(next_entry.x, next_entry.y, hz), None);
                    descent::feed_down(&mut b, &lvl, &again, next_entry, lvl.tip(next_entry, 0.0), p.plunge_feed);
                }
            }
            walk_pass(&mut b, pass, &lvl, pi, /*skip_first=*/ true);
        }
        level_exit::close(&mut b, &lvl, hop_z, seam); // #7479: the level end's lead-out
        // A whole-region level bounds every plane a descent from here
        // crosses; a flat band left stock standing (#5446).
        if limited.whole {
            prev_passes = passes.clone();
            prev_passes.extend(dove.map(|d| vec![d, entry]));
            prev_passes.extend(restarts);
            prev_state = Some((z, center));
        }
    }
    lifted.say(&mut b, "level/pass");
    tr.say(&mut b);
    if rest.is_none() {
        narrow.say(&mut b, p); // a rest leg's report is the sim's verdict
    }
    thin.say(&mut b);
    if let Some(n) = p.links.approach.engagement_note()
        && prev_state.is_some()
    {
        b.note_once(&n);
    }
    let cur = b.at();
    if let Some(sm) = picks {
        sm.exit_at(cur, last_z, p.tool_diameter)?;
    }
    if avoid_blocked > 0 && let Some(av) = avoid.filter(|a| !a.is_empty()) {
        b.note(format!(
            "Do not touch ({}) blocked {avoid_blocked} cut level(s); remaining levels stayed clear",
            av.names_list()
        ));
    }
    b.push(MoveKind::Rapid, Point3::new(cur.x, cur.y, p.clearance_z), None);
    let mut path = b.finish();
    if path.comps.is_empty() {
        short_moves::merge_short_feeds(&mut path.moves); // #3852
    }
    if let Some(why) = crate::approach::refusal(&path) {
        // #261 part 3: the moves built so far ride the refusal, display-only.
        return Err(GenError::Invalid(why).with_ghost(&path));
    }
    if path.moves.is_empty() {
        return Err(super::empty_reason::ladder_empty(avoid, avoid_blocked, &thin, &narrow, masked_empty, p));
    }
    if !path.all_finite() {
        return Err(GenError::Invalid("path left the finite horizon".into()));
    }
    Ok(path)
}

