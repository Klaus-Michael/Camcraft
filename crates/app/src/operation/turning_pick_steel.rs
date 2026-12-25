//! Turning pick links against the setup's fixtures and chuck, and (#8352)
//! the cutting footprint on every move of a turning op.
//! Provenance: the existing lathe insert footprints, bore spans and continuous holder/steel intersection law.
//!
//! ## The laws here
//!
//! - **The footprint is judged, not the path point** (#8352). A turning
//!   path is the nose centre; the steel a cut meets stands up to a nose
//!   radius below it. Each move's meridian pieces carry the tool's
//!   cutting footprint ([`tool_bands`]: the nose box, a boring bar's head
//!   and shank) against each fixture box, with or without a modelled
//!   holder body (the body law leaves the insert zone out).
//! - **Turning steel is revolved.** A jaw or a block that turns with the
//!   part is read as its revolved envelope, so a box at any angle about
//!   the spindle is seen; standing steel is read where it stands.
//! - **Additive only.** These hits join the upright tool law's; they
//!   never take one away. A move outside the turning plane is refused by
//!   name, never read as clear.

use camcraft_tools::lathe_holder::Reach;

use crate::cl::{MoveKind, Toolpath};
use crate::fixture::FixtureBox;
use crate::geometry::Triangle;
use crate::tools::{Tool, ToolKind};
use crate::turning::profile::Frame;
use crate::verify::{FixturePart, Warning};

use super::kinds::Section;
use super::turning_holder::pieces_of;
use super::turning_holder_steel::{meets, read, Steel};
use super::OpParams;
use super::turning_pick_verdict::{Links, picks};
use super::turning_rapids::SignedMeridian;

/// A conservative box around the full cutting profile in the tool frame.
/// On a boring bar the head and the shank also extend up the bore from
/// the nose; on every other lathe tool the insert, the shank and the
/// holder cylinder (`holder_d`, `holder_len`) stand up from the nose
/// centre as the upright tool law models them (#8352). A modelled holder
/// body has its own independent steel check.
fn tool_bands(tool: &Tool) -> Result<Vec<(f64, f64, Reach, FixturePart)>, String> {
    let profile = crate::stock_sim::lathe::profile_of(tool).ok_or("no turning tool profile")?;
    let (outline, round) = profile.swept_outline(0.0, 0.0, 0.0, 0.0).map_err(|e| e.to_string())?;
    let span = |axis: usize| {
        outline.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), p| {
            (lo.min(p[axis] - round), hi.max(p[axis] + round))
        })
    };
    let reach = |(x_lo, x_hi), half| Reach {
        x_lo,
        x_hi,
        y_lo: 0.0,
        y_hi: half,
    };
    let (lo, hi) = span(1);
    let lateral = if tool.kind == ToolKind::Bore {
        tool.nose_radius
    } else {
        tool.diameter.max(tool.width) * 0.5
    };
    let mut bands = vec![(lo, hi, reach(span(0), lateral), FixturePart::Flute)];
    if tool.kind == ToolKind::Bore {
        let [head, shank] = crate::turning::bar_spans(tool.diameter, tool.shank_d);
        bands.push((
            0.0,
            tool.flute_len,
            reach(head, tool.diameter * 0.5),
            FixturePart::Flute,
        ));
        bands.push((
            tool.flute_len,
            tool.flute_len + tool.shank_len,
            reach(shank, tool.shank_d * 0.5),
            FixturePart::Shank,
        ));
    } else {
        // #8352: the rest of the tool as the upright tool law reads it -
        // the insert, the shank, then the holder cylinder, standing up
        // from the nose centre. Read here too, steel that turns with the
        // part meets them at any angle about the spindle.
        let (insert, shank, holder) = (tool.diameter * 0.5, tool.shank_d * 0.5, tool.holder_d * 0.5);
        bands.push((0.0, tool.flute_len, reach((-insert, insert), insert), FixturePart::Flute));
        let above = tool.flute_len + tool.shank_len;
        bands.push((tool.flute_len, above, reach((-shank, shank), shank), FixturePart::Shank));
        // Skipped: a holder of no radius or no length is no steel to revolve.
        if holder > 0.0 && tool.holder_len > 0.0 {
            bands.push((above, above + tool.holder_len, reach((-holder, holder), holder), FixturePart::Holder));
        }
    }
    Ok(bands)
}

pub(super) fn hits(
    params: &OpParams,
    path: &Toolpath,
    part: &[Triangle],
    tool: &Tool,
    (turning, fixed): (&[FixtureBox], &[FixtureBox]),
) -> Result<Vec<Warning>, String> {
    if (turning.is_empty() && fixed.is_empty()) || picks(params).is_none() {
        return Ok(Vec::new());
    }
    let frame = Frame::about(part).map_err(|e| e.to_string())?;
    let links = Links::of(params, path, &frame).ok_or("no turning pick path to check against the fixtures")?;
    let sm = SignedMeridian::of(&frame, path);
    let boxes = turning
        .iter()
        .map(|b| (b, true))
        .chain(fixed.iter().map(|b| (b, false)));
    let steel = boxes
        .map(|(b, turns)| {
            read(&sm, b, turns, super::GOUGE_TOL, 1.0)
                .map(|st| (st, turns))
                .ok_or("the fixture box is not finite")
        })
        .collect::<Result<Vec<_>, _>>()?;
    let bands = tool_bands(tool)?;
    let mut hits = Vec::new();
    for (i, m) in path.moves.iter().enumerate().filter(|(i, _)| links.role(*i).is_some()) {
        if m.arc.is_some() || !sm.in_plane(m.from, super::Z_TOL) || !sm.in_plane(m.to, super::Z_TOL) {
            return Err("cannot check a turning pick link outside the straight meridian path".into());
        }
        if let Some(band) = struck_band(tool, &bands, &steel, sm.sr(m.from), sm.sr(m.to)) {
            hits.push(Warning::FixtureHit { at: i, fixture_part: part_on(band, m.kind) });
        }
    }
    Ok(hits)
}

/// The first band of `bands` whose span meets a box of `steel` while the
/// tip runs straight from `p` to `q` (station, signed radius).
fn struck_band(
    tool: &Tool,
    bands: &[(f64, f64, Reach, FixturePart)],
    steel: &[(Steel, bool)],
    p: (f64, f64),
    q: (f64, f64),
) -> Option<FixturePart> {
    bands.iter().find(|(z0, z1, reach, _)| {
        steel.iter().any(|(st, turns)| {
            // A circular boring bar's full signed diameter already gives
            // both extreme radii against spinning steel.
            let revolved = Reach { y_hi: 0.0, ..*reach };
            let band = if *turns && tool.kind == ToolKind::Bore {
                &revolved
            } else {
                reach
            };
            meets(p, q, *z0, *z1, band, st)
        })
    }).map(|b| b.3)
}

/// A flute hit on a rapid is named as the rapid's.
fn part_on(band: FixturePart, kind: MoveKind) -> FixturePart {
    if band == FixturePart::Flute && kind == MoveKind::Rapid {
        FixturePart::Rapid
    } else {
        band
    }
}

/// #8352: the cutting footprint of `tool` on every move of the turning
/// op `params`, against `turning` (revolved) and `fixed` (standing)
/// steel grown by the gouge tolerance: one hit per move, named on the
/// band that struck. Nothing outside the turning section, with no steel,
/// or for a tool that is no turning steel (the upright tool law judges
/// that one); refuses by name a path that cannot be read in the meridian.
pub(super) fn footprint_hits(
    params: &OpParams,
    path: &Toolpath,
    part: &[Triangle],
    tool: &Tool,
    (turning, fixed): (&[FixtureBox], &[FixtureBox]),
) -> Result<Vec<Warning>, String> {
    if params.kind().info().section != Section::Turning
        || (turning.is_empty() && fixed.is_empty())
        || crate::stock_sim::lathe::profile_of(tool).is_none()
    {
        return Ok(Vec::new());
    }
    let unjudged = |why: String| format!("the turning tool's cutting footprint cannot be judged against the fixtures: {why}");
    let frame = Frame::about(part).map_err(|e| unjudged(format!("no spindle fits the part ({e})")))?;
    let sm = SignedMeridian::of(&frame, path);
    let mut steel = Vec::with_capacity(turning.len() + fixed.len());
    for (b, turns) in turning.iter().map(|b| (b, true)).chain(fixed.iter().map(|b| (b, false))) {
        steel.push((read(&sm, b, turns, super::GOUGE_TOL, 1.0).ok_or_else(|| unjudged("a fixture box is not finite".into()))?, turns));
    }
    let bands = tool_bands(tool).map_err(unjudged)?;
    let mut hits = Vec::new();
    for (i, m) in path.moves.iter().enumerate() {
        // A round arc about the axis (a thread's half-turn) rides one
        // radius: `pieces_of` (`kerf_of`) already folds its ends, which
        // stand on both sides by construction, to that radius.
        let (pieces, _) = pieces_of(m, &sm, super::Z_TOL).ok_or_else(|| unjudged(format!("move {i} leaves the turning plane")))?;
        let struck = pieces.into_iter().filter(|&(p, q)| [p.0, p.1, q.0, q.1].iter().all(|v| v.is_finite())).find_map(|(p, q)| struck_band(tool, &bands, &steel, p, q));
        if let Some(band) = struck {
            hits.push(Warning::FixtureHit { at: i, fixture_part: part_on(band, m.kind) });
        }
    }
    Ok(hits)
}

/// The pick links' hits ([`hits`]) and the footprint's on every move
/// ([`footprint_hits`], #8352), each move and band once: generation's
/// call.
pub(super) fn pick_and_footprint_hits(
    params: &OpParams,
    path: &Toolpath,
    part: &[Triangle],
    tool: &Tool,
    steel: (&[FixtureBox], &[FixtureBox]),
) -> Result<Vec<Warning>, String> {
    let mut out = hits(params, path, part, tool, steel)?;
    for w in footprint_hits(params, path, part, tool, steel)? {
        if !out.contains(&w) {
            out.push(w);
        }
    }
    Ok(out)
}

/// [`footprint_hits`] at the post gate (`fixture_struck::op_hits`): the
/// op's part read as generation reads it, the steel as it stands now.
pub(crate) fn lathe_footprint_steel_hits(
    world: &flecs_ecs::prelude::World,
    op: &crate::schema::Operation,
    path: &Toolpath,
    tool: &Tool,
    steel: (&[FixtureBox], &[FixtureBox]),
) -> Result<Vec<Warning>, String> {
    if op.params.kind().info().section != Section::Turning || (steel.0.is_empty() && steel.1.is_empty()) {
        return Ok(Vec::new());
    }
    let part = super::material_of(world, op.setup.as_deref(), &op.src)
        .map_err(|e| format!("the turning tool's cutting footprint cannot be judged against the fixtures: {e}"))?;
    footprint_hits(&op.params, path, &part.facets, tool, steel)
}

/// The same check against live fixtures at post time: their placement can
/// change while the generated toolpath remains current.
pub(crate) fn picked_tool_steel_hits(
    world: &flecs_ecs::prelude::World,
    op: &crate::schema::Operation,
    path: &Toolpath,
    tool: &Tool,
    steel: (&[FixtureBox], &[FixtureBox]),
) -> Result<Vec<Warning>, String> {
    if picks(&op.params).is_none() || (steel.0.is_empty() && steel.1.is_empty()) {
        return Ok(Vec::new());
    }
    let part = super::material_of(world, op.setup.as_deref(), &op.src).map_err(|e| e.to_string())?;
    hits(&op.params, path, &part.facets, tool, steel)
}

#[cfg(test)]
#[path = "turning_pick_steel_tests.rs"]
mod tests;
