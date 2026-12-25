//! The play seed of a posted program (#2587, slice b): the inputs of
//! `camcraft_sim::play::FieldPlay` built from the arguments of
//! `camcraft-sim check` - the NC file, the post or dialect, the machine
//! file, the stock box and the T map - with no world and no UI. Each played
//! move keeps its NC line, so a window can map a line to its playback
//! position and back.
//!
//! The seed plays what the check reads, in the stock's frame (the first
//! section's work offset). It refuses what it cannot place, by NC line:
//! a G28, G30 or G53 move with no known position, a section in another
//! work offset whose origin is not given, and a section cut at an A index
//! (its moves are in the part frame, and a play op has no tool axis).
//! With no part model the seed plays material, not a verdict.
//!
//! Provenance: our own mapping over the `check` read path and the
//! `camcraft_sim::play` seed types; the box facets are the outward
//! quad split of our own app's `accessory::mesh::cuboid`.

use std::sync::OnceLock;
use std::time::{Duration, Instant};

use camcraft_sim::geometry::{Point3, Triangle};
use camcraft_sim::play::{PlayInputs, PlayOpPlan};
use camcraft_sim::stock_sim::auto_cell;

use crate::check::args::Args;
use crate::check::frames::{shift, shifted, span};
use crate::check::{read_inputs, Inputs};
use crate::playback::Rig;

/// A program ready to play: the inputs of `FieldPlay::from_seed` and the
/// NC line of each move it plays.
#[derive(Clone, Debug)]
pub struct PlaySeed {
    pub inputs: PlayInputs,
    /// The 1-based NC line of each played move, in playing order (the
    /// moves of all ops, one after the other, as `PlayIndex` counts them).
    pub lines: Vec<usize>,
    /// The machine to pose at the playhead, or why there is none.
    pub machine: Result<Rig, String>,
}

impl PlaySeed {
    /// The playback position (moves cut, as `FieldPlay::seek` takes it)
    /// just before the first move of NC line `line`, or `None` when no
    /// played move is on that line.
    #[must_use]
    pub fn position_of(&self, line: usize) -> Option<usize> {
        self.lines.iter().position(|l| *l == line)
    }

    /// The NC line of the move that a playhead at position `k` cuts next,
    /// or `None` at the end.
    #[must_use]
    pub fn line_at(&self, k: usize) -> Option<usize> {
        self.lines.get(k).copied()
    }
}

/// The time since the first read of this clock: the seed's host clock.
fn monotonic() -> Duration {
    static ORIGIN: OnceLock<Instant> = OnceLock::new();
    ORIGIN.get_or_init(Instant::now).elapsed()
}

/// The closed, outward box `lo..hi` as 12 triangles.
fn cuboid(lo: Point3, hi: Point3) -> Vec<Triangle> {
    let c = |i: usize| {
        Point3::new(
            if i & 1 == 0 { lo.x } else { hi.x },
            if i & 2 == 0 { lo.y } else { hi.y },
            if i & 4 == 0 { lo.z } else { hi.z },
        )
    };
    let quads = [[0, 2, 3, 1], [4, 5, 7, 6], [0, 1, 5, 4], [2, 6, 7, 3], [0, 4, 6, 2], [1, 3, 7, 5]];
    quads
        .iter()
        .flat_map(|q| [Triangle::new(c(q[0]), c(q[1]), c(q[2])), Triangle::new(c(q[0]), c(q[2]), c(q[3]))])
        .collect()
}

/// The play seed of the program of `a`.
///
/// # Errors
/// The bad input of [`read_inputs`], and each move the seed cannot place,
/// named by its NC lines.
pub fn seed(a: &Args) -> Result<PlaySeed, String> {
    let Inputs { program, job, machine, .. } = read_inputs(a)?;
    let name = &a.program;
    // A sim job (#2588) gives the stock and the tools; a seed never plays the empty box.
    let (tools, stock_box) = match &job {
        None => (&a.tools, a.stock),
        Some(j) => (&j.tools, j.play_box().map_err(|why| format!("{name}: {why}"))?),
    };
    let skipped = program.skipped_lines();
    if !skipped.is_empty() {
        let list: Vec<String> = skipped.iter().map(ToString::to_string).collect();
        return Err(format!(
            "{name}: lines {}: a G28, G30 or G53 move, or the move after it or after a change of work offset, in a work offset with no --wcs has no known position, and the play seed does not guess one",
            list.join(", ")
        ));
    }
    let base = program.sections.first().map(|s| (s.offset, s.origin));
    let (mut ops, mut lines) = (Vec::new(), Vec::new());
    for s in &program.sections {
        let Some((first, last)) = span(&s.lines, &s.skip) else { continue };
        if let Some(index) = s.index_a {
            return Err(format!("{name}: lines {first}-{last}: cut at A{index} (indexed A axis): the play seed does not play part-frame moves"));
        }
        let Some(d) = base.and_then(|b| shift(b, (s.offset, s.origin))) else {
            return Err(format!(
                "{name}: lines {first}-{last} (G{}): the machine positions of this work offset and the stock's are not both given (--wcs)",
                53 + s.offset
            ));
        };
        let Some(n) = s.tool else {
            return Err(format!("{name}: lines {first}-{last}: no tool is loaded (no T word before them)"));
        };
        // `read_inputs` refused each T that `--tools` or the job does not state.
        let Some(tool) = tools.get(&n) else { return Err(format!("{name}: line {first}: the size of T{n} is not stated")) };
        ops.push(PlayOpPlan {
            name: format!("T{n} (line {first})"),
            moves: s.moves.iter().map(|mv| shifted(mv, d)).collect(),
            radius: 0.5 * tool.diameter,
            ball: tool.ball,
            cone: job.as_ref().and_then(|j| j.point(n)),
            corner: job.as_ref().and_then(|j| j.corner(n)),
            drill: job.as_ref().is_some_and(|j| j.point(n).is_some()),
            rotary: None,
            lathe: None,
            undercut: None,
        });
        lines.extend_from_slice(&s.lines);
    }
    if ops.is_empty() {
        return Err(format!("{name}: the program has no move to play"));
    }
    let [x0, y0, z0, x1, y1, z1] = stock_box;
    let r_min = ops.iter().map(|o| o.radius).fold(f64::INFINITY, f64::min);
    let cell = a.cell.unwrap_or_else(|| auto_cell(r_min, x1 - x0, y1 - y0));
    let inputs = PlayInputs {
        stock_facets: cuboid(Point3::new(x0, y0, z0), Point3::new(x1, y1, z1)),
        ops,
        cell,
        part: None,
        tol: Err("no part model: the play seed plays material, not a verdict".to_owned()),
        rest: Vec::new(),
        clock: monotonic,
    };
    let machine = Rig::new(machine.as_ref(), program.sections.first().and_then(|s| s.origin));
    Ok(PlaySeed { inputs, lines, machine })
}
