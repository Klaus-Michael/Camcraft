//! The entry check's read of one move of the stock check (#7967): the wiring
//! of the straight plunge law into the section loop, and the feed down that is
//! not straight and is steeper than a ramp (review of PR #7977). Such a feed
//! is no ramp for a tool with no edge at its centre, and the plunge law does
//! not read it: where it meets material, or is not proved clear of it, it is
//! named as not judged, never taken as a pass.
//! Provenance: the plunge law of the `verify` module (shop practice from
//! machine-tool handbooks: the ramp angles that cutter tables give to a tool
//! with no centre edge are far under 30 degrees). The three answers of the
//! stock probe are those of `entry`.

use camcraft_sim::cl::Move;
use camcraft_sim::geometry::Point3;
use camcraft_sim::stock_sim::Stock;
use camcraft_sim::verify::PlungeChain;

use super::args::ToolSpec;
use super::cutter::{cut, Cutter};
use super::entry::{Entry, Plunge, CHECK, CLEAR, TOL};
use super::posed::ring_least;
use super::report::Report;

/// Stock-distance reads allowed for one steep feed.
const MAX_READS: usize = 2_000_000;
/// The most steep feeds that get their own line.
const MAX_LINES: usize = 8;

/// One move of the stock check, in the stock frame, before it is cut.
pub struct Feed<'a> {
    pub mv: &'a Move,
    /// The sample points of the tool tip along the move, and whether they are all of them.
    pub pts: (&'a [Point3], bool),
    pub line: usize,
    /// The move starts or ends at a position that the run does not know.
    pub blind: bool,
    /// The move has a tool axis, or comes after a cut at one.
    pub posed: bool,
    pub t_no: u32,
    pub tool: &'a ToolSpec,
    /// The shape that cuts the stock: a drill leaves its cone, a bull nose its corner.
    pub shape: Cutter,
    /// The stock's Z span, and the cell of the check.
    pub z: [f64; 2],
    pub cell: f64,
}

/// The steep feeds that the check names as not judged.
#[derive(Default)]
pub struct Steep {
    /// (line, T number, the read passed its work limit).
    lines: Vec<(usize, u32, bool)>,
}

impl Steep {
    /// What a pass of the entry check does not cover.
    pub const SCOPE: &'static str =
        "a feed down that is not straight is read only where it is steeper than 30 degrees from level and its tool is not stated as centre-cutting";

    /// Name each steep feed. `true`: there is none.
    pub fn close(&self, report: &mut Report) -> bool {
        let deg = PlungeChain::RAMP_LIMIT_DEG;
        for &(line, t, limit) in self.lines.iter().take(MAX_LINES) {
            let meets = if limit { "its read passes the work limit of the stock probe" } else { "it goes into material, or too near to it for the stock probe" };
            report.not_judged(
                CHECK,
                &format!("line {line}: T{t} is not stated as centre-cutting and feeds down steeper than {deg} degrees from level, and {meets}: that is no ramp and no straight plunge, so the feed is not judged"),
            );
        }
        if let (Some((a, ..)), Some((b, ..))) = (self.lines.get(MAX_LINES), self.lines.last()) {
            let n = self.lines.len() - MAX_LINES;
            report.not_judged(CHECK, &format!("lines {a}-{b}: {n} more feeds down steeper than {deg} degrees from level, each not judged"));
        }
        self.lines.is_empty()
    }
}

/// Whether a point of the steep feed is not proved clear of material.
///
/// # Errors
/// The feed needs more stock reads than the limit.
fn near(stock: &Stock, f: &Feed<'_>, r: f64) -> Result<bool, ()> {
    let thr = f.cell.max(TOL);
    let [z0, z1] = f.z;
    // The lowest plane that can show `thr` of material over the stock bottom:
    // the body over a tip that is under it is read there.
    let floor = z0 + (1.25 * thr).min(0.5 * (z1 - z0));
    let mut reads = MAX_READS;
    let xy = ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0]);
    // The tool already stands at the first point.
    for p in f.pts.0.iter().skip(1) {
        let at = Point3::new(p.x, p.y, p.z.max(floor));
        if ring_least(stock, at, xy, r, r, &mut reads)?.0 <= CLEAR * thr {
            return Ok(true);
        }
    }
    Ok(!f.pts.1)
}

impl Entry {
    /// Read the move `f` on the stock before it is cut. A suspected plunge or
    /// steep feed into material is read again on the exact stock, after the
    /// `pending` moves are cut.
    ///
    /// # Errors
    /// The stock engine refuses a pending move.
    pub fn visit(&mut self, f: &Feed<'_>, stock: &mut Stock, pending: &mut Vec<Move>, report: &mut Report) -> Result<(), String> {
        let r = 0.5 * f.tool.diameter;
        // The plunge law reads the stock from above, so a posed cut before it stops it.
        if f.blind {
            self.unread();
        } else if f.posed {
            self.posed(f.mv, f.line);
        } else if self.step(f.mv) {
            let plunge = Plunge { mv: f.mv, line: f.line, r, z: f.z };
            if self.needs_surface() {
                let mut takes = self.surface(stock, &plunge);
                if takes.is_ok_and(|s| s.meets()) && !pending.is_empty() {
                    cut(stock, pending, f.shape)?;
                    takes = self.surface(stock, &plunge);
                }
                self.start_hole(&plunge, takes, report);
            }
            self.judge(&plunge, f.cell, report);
        } else if f.tool.center_cut != Some(true) && !f.tool.probe && PlungeChain::steep_feed(f.mv, TOL) {
            let mut meets = near(stock, f, r);
            if meets != Ok(false) && !pending.is_empty() {
                cut(stock, pending, f.shape)?;
                meets = near(stock, f, r);
            }
            if meets != Ok(false) {
                self.steep.lines.push((f.line, f.t_no, meets.is_err()));
            }
        }
        Ok(())
    }
}
