//! The entry check of `camcraft-sim check` (#7967): a straight feed plunge
//! into material by a tool with no edge at its centre, or deeper than the
//! flute, named on its NC line. What the check cannot judge is named as not
//! judged, never taken as a pass: a property that the T map does not state,
//! a plunge that the stock probe can prove neither in material nor clear, and
//! a feed along Z from a height that the run does not know (`height`).
//! Provenance: the plunge law of the `verify` module (shop practice from
//! machine-tool handbooks), read on the stock field of the stock check. The
//! proof of a clear disc: a signed distance is 1-Lipschitz (textbook).

use camcraft_sim::cl::{Move, MoveKind};
use camcraft_sim::geometry::Point3;
use camcraft_sim::stock_sim::Stock;
use camcraft_sim::verify::{PlungeChain, PlungeFault, PlungeTool};

use super::args::ToolSpec;
use super::posed::ring_least;
use super::report::{Frame, Position, Report};
use super::stock::disc_in_material;

pub(super) const CHECK: &str = "entry";
/// The lateral slack of a straight move, and the depth slack, mm.
pub(super) const TOL: f64 = 0.01;
/// The lateral share of a posed descent that still reads as straight (as the plunge law).
const STRAIGHT: f64 = 0.01;
/// Halvings of the surface search: 1 m of stock to under 0.001 mm.
const HALVINGS: usize = 20;
/// Stock-distance reads allowed for one plunge.
const MAX_READS: usize = 2_000_000;
/// The most lines of feeds from a height that is not known that get their own line.
const MAX_BLIND: usize = 8;
/// Reads of a disc that are all clearer of material than this many cells prove the disc
/// clear: the field answers with the distance at the centre of the read's cell (at most
/// √3 / 2 cell away), and a point of the disc is at most √2 / 2 cell from a read.
pub(super) const CLEAR: f64 = 1.6;

/// One plunge to judge: the move in the stock frame, its NC line, the tool
/// radius and the stock's Z span.
pub struct Plunge<'a> {
    pub mv: &'a Move,
    pub line: usize,
    pub r: f64,
    pub z: [f64; 2],
}

/// The stock under the tool's disc before the first move of a hole.
#[derive(Clone, Copy, Debug)]
pub struct Standing {
    /// The highest material that the probe shows.
    surface: Option<f64>,
    /// No material stands at or over this height: proved on the full disc.
    clear_from: f64,
}

impl Standing {
    /// Whether the disc is not proved clear down to the stock bottom.
    #[must_use]
    pub fn meets(&self) -> bool {
        self.surface.is_some() || self.clear_from > f64::NEG_INFINITY
    }
}

/// The standing stock and deepest reach of the straight hole currently open.
#[derive(Clone, Copy, Debug)]
struct Hole {
    stock: Standing,
    /// The start of the hole's first plunge.
    from: f64,
    min_z: f64,
    resolved: bool,
    under_res: Option<(usize, f64)>,
    /// The first line whose verdict depends on material that the probe cannot read.
    open: Option<usize>,
    /// The probe cannot tell, and the tool can make the plunge in each case.
    harmless: bool,
}

/// `(tool, offset, origin, index_a)` of the open hole's section.
type SectionKey = (u32, u8, Option<[f64; 3]>, Option<f64>);

/// The state of the check over the program.
#[derive(Default)]
pub struct Entry {
    chain: PlungeChain,
    t_no: u32,
    tool: Option<ToolSpec>,
    section: Option<SectionKey>,
    last_end: Option<Point3>,
    hole: Option<Hole>,
    found: usize,
    plunges: usize,
    /// Holes that the probe cannot read, by a tool that can make them.
    harmless: usize,
    /// Whether a plunge passed the work limit of the probe.
    exhausted: bool,
    /// Touch probes whose straight plunge into material was named as not judged.
    probed: Vec<u32>,
    /// (T number, what is not stated): each is named one time.
    unstated: Vec<(u32, &'static str)>,
    /// Straight holes whose deepest cut into stock stayed under the probe resolution.
    unresolved: Vec<(usize, u32, f64)>,
    /// (line, T number) of the holes whose verdict needs a finer probe.
    open: Vec<(usize, u32)>,
    /// The first and last line that the law cannot read.
    unread: Option<(usize, usize)>,
    /// The lines of the section that has not started yet.
    waiting: Option<(usize, usize)>,
    /// The lines of the sections that the stock check left out.
    left_out: Vec<(usize, usize)>,
    /// The lines of the feeds along Z from a height that the run does not know.
    blind: Vec<usize>,
    /// The feeds down that are steeper than a ramp and not straight (`entry_feed`).
    pub(super) steep: super::entry_feed::Steep,
}

/// Whether `mv` is a straight feed along its own tool axis into the work.
fn feeds_down(mv: &Move) -> bool {
    let w = mv.axis.unwrap_or([0.0, 0.0, 1.0]);
    let len = (w[0] * w[0] + w[1] * w[1] + w[2] * w[2]).sqrt();
    let d = [mv.to.x - mv.from.x, mv.to.y - mv.from.y, mv.to.z - mv.from.z];
    let down = -(d[0] * w[0] + d[1] * w[1] + d[2] * w[2]) / len;
    let side = (0..3).map(|k| (d[k] + down * w[k] / len).powi(2)).sum::<f64>().sqrt();
    mv.kind != MoveKind::Rapid && mv.arc.is_none() && down > 0.0 && side <= TOL.max(STRAIGHT * down)
}

impl Entry {
    /// Record what an open hole leaves unjudged before switching away from it.
    fn finish_hole(&mut self) {
        let Some(hole) = self.hole.take() else { return };
        if let (false, Some((line, depth))) = (hole.resolved, hole.under_res) {
            self.unresolved.push((line, self.t_no, depth));
        } else if let Some(line) = hole.open {
            self.open.push((line, self.t_no));
        } else if hole.harmless && !hole.resolved {
            self.harmless += 1;
        }
    }

    /// A section of the program comes next. It is named as left out unless
    /// [`Self::section`] starts it.
    pub fn arrive(&mut self, lines: (usize, usize)) {
        if let Some(prev) = self.waiting.replace(lines) {
            self.finish_hole();
            self.chain = PlungeChain::default();
            self.last_end = None;
            self.section = None;
            self.left_out.push(prev);
        }
    }

    /// The section starts with this tool, work offset, origin and A index.
    /// Keeps an open hole when all four match; the next move's start is
    /// checked against the previous endpoint in [`Self::step`].
    pub fn section(&mut self, t_no: u32, tool: &ToolSpec, offset: u8, origin: Option<[f64; 3]>, index_a: Option<f64>) {
        self.waiting = None;
        let key = (t_no, offset, origin, index_a);
        if self.section != Some(key) {
            self.finish_hole();
            self.chain = PlungeChain::default();
            self.last_end = None;
        }
        self.section = Some(key);
        self.t_no = t_no;
        self.tool = Some(*tool);
    }

    /// A move at an indexed A, or after a cut at one: the law cannot read the
    /// stock from above, so a straight feed down is named as not judged.
    pub fn posed(&mut self, mv: &Move, line: usize) {
        self.finish_hole();
        self.chain = PlungeChain::default();
        self.last_end = None;
        if feeds_down(mv) {
            self.unread = Some(self.unread.map_or((line, line), |(a, b)| (a.min(line), b.max(line))));
        }
    }

    /// The feed on `line` can go along Z, and the run does not know the height
    /// that it starts from: it is named as not judged, whatever its end is.
    pub fn blind(&mut self, line: usize) {
        self.blind.push(line);
    }

    /// A move that the law does not read: the hole and the chain end here.
    pub fn unread(&mut self) {
        self.finish_hole();
        self.chain = PlungeChain::default();
        self.last_end = None;
    }

    /// Whether `mv` is a straight feed down.
    pub fn step(&mut self, mv: &Move) -> bool {
        if self.last_end.is_some_and(|e| (mv.from.x - e.x).hypot(mv.from.y - e.y) > TOL || (mv.from.z - e.z).abs() > TOL) {
            self.finish_hole();
            self.chain = PlungeChain::default();
        }
        self.last_end = Some(mv.to);
        let prev_xy = self.chain.xy();
        let plunge = self.chain.step(mv, TOL);
        let cur_xy = self.chain.xy();
        if prev_xy.is_some_and(|p| cur_xy.is_none_or(|c| (c.x - p.x).hypot(c.y - p.y) > TOL)) {
            self.finish_hole();
        }
        plunge
    }

    /// Whether the current straight hole still needs its initial stock surface.
    #[must_use]
    pub fn needs_surface(&self) -> bool {
        self.hole.is_none()
    }

    /// The stock in the hole column before its first move: the highest
    /// material that the probe shows, and the height from which the full disc
    /// is proved clear. Upright cuts leave no material over air, so halving
    /// over `[floor, z1]` finds the two even when individual steps are thinner
    /// than the stock cell.
    ///
    /// # Errors
    /// The plunge needs more stock reads than the limit.
    pub fn surface(&self, stock: &Stock, p: &Plunge<'_>) -> Result<Standing, ()> {
        let cell = stock.cell();
        let thr = cell.max(TOL);
        let [z0, z1] = p.z;
        let mut reads = MAX_READS;
        let at = |z: f64| Point3::new(p.mv.to.x, p.mv.to.y, z);
        // The lowest plane that can show `thr` of material over the bottom.
        let floor = z0 + (1.25 * thr).min(0.5 * (z1 - z0));
        if floor >= z1 {
            return Ok(Standing { surface: None, clear_from: z1 });
        }
        // The highest plane over which `meets` is false, or `None` when it is false at `floor`.
        let top_of = |meets: &mut dyn FnMut(f64) -> Result<bool, ()>| -> Result<Option<f64>, ()> {
            if !meets(floor)? {
                return Ok(None);
            }
            let (mut lo, mut hi) = (floor, z1);
            for _ in 0..HALVINGS {
                let mid = 0.5 * (lo + hi);
                if meets(mid)? {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
            Ok(Some(hi))
        };
        let shown = top_of(&mut |z| disc_in_material(stock, at(z), (p.r - cell).max(0.0), thr, &mut reads))?;
        let near = top_of(&mut |z| {
            let xy = ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0]);
            Ok(ring_least(stock, at(z), xy, p.r, p.r, &mut reads)?.0 <= CLEAR * thr)
        })?;
        Ok(Standing {
            // The probe shows material from `thr` under the surface down.
            surface: shown.map(|hi| (hi + thr).min(z1)),
            clear_from: near.unwrap_or(f64::NEG_INFINITY),
        })
    }

    /// Record the stock that stood before the current hole's first move.
    pub fn start_hole(&mut self, p: &Plunge<'_>, takes: Result<Standing, ()>, report: &mut Report) {
        let stock = takes.unwrap_or_else(|()| {
            self.exhausted = true;
            report.not_judged(
                CHECK,
                &format!("line {}: the plunge of T{} exceeds the work limit of the disc probe", p.line, self.t_no),
            );
            Standing { surface: None, clear_from: f64::NEG_INFINITY }
        });
        self.hole = Some(Hole { stock, from: p.mv.from.z, min_z: p.mv.to.z, resolved: false, under_res: None, open: None, harmless: false });
    }

    /// Judge the plunge move against the accumulated depth of the whole hole.
    pub fn judge(&mut self, p: &Plunge<'_>, cell: f64, report: &mut Report) {
        let (Some(mut hole), Some(tool)) = (self.hole, self.tool) else { return };
        hole.min_z = hole.min_z.min(p.mv.to.z);
        let thr = cell.max(TOL);
        // The material that the probe shows, and the most that can stand there.
        let into_stock = hole.stock.surface.map_or(f64::NEG_INFINITY, |s| s - hole.min_z);
        let most = hole.from.min(hole.stock.clear_from) - hole.min_z;
        let past_flute = |flute: f64| most > flute + TOL;
        if into_stock > thr {
            self.judge_shown(p, &mut hole, &tool, report);
            // A higher rim can make the hole deeper than the shown material says.
            let shown = hole.from.min(hole.min_z + into_stock) - hole.min_z;
            let deep = tool.flute.is_some_and(|flute| shown > flute + TOL);
            hole.open = if deep { None } else { hole.open.or(tool.flute.is_some_and(past_flute).then_some(p.line)) };
        } else if into_stock > TOL {
            hole.under_res = Some((hole.under_res.map_or(p.line, |(l, _)| l), into_stock));
        } else if most > TOL {
            // The probe shows no material and does not prove the disc clear. The
            // tool can make the plunge only if the two laws hold for `most`.
            if tool.center_cut == Some(true) && tool.flute.is_some_and(|f| !past_flute(f)) {
                hole.harmless = true;
            } else {
                hole.open.get_or_insert(p.line);
            }
        }
        self.hole = Some(hole);
    }

    /// Judge a plunge into material that the probe shows.
    fn judge_shown(&mut self, p: &Plunge<'_>, hole: &mut Hole, tool: &ToolSpec, report: &mut Report) {
        let Some(surface) = hole.stock.surface else { return };
        let (line, t) = (p.line, self.t_no);
        if !hole.resolved {
            hole.resolved = true;
            hole.under_res = None;
            hole.open = None;
            if tool.probe {
                if !self.probed.contains(&t) {
                    self.probed.push(t);
                    report.not_judged(CHECK, &format!("line {line}: T{t} is a touch probe and feeds straight into material, so its plunge is not judged"));
                }
                return;
            }
            self.plunges += 1;
            let missing = [
                (tool.center_cut.is_none(), "if it cuts at its centre (center-cut or no-center-cut)"),
                (tool.flute.is_none(), "its flute length (flute=)"),
            ];
            for (_, what) in missing.into_iter().filter(|(m, _)| *m) {
                if !self.unstated.contains(&(t, what)) {
                    self.unstated.push((t, what));
                    report.not_judged(CHECK, &format!("line {line}: T{t} plunges straight into material, and the T map does not state {what}"));
                }
            }
        }
        if tool.probe {
            return;
        }
        self.chain.seed_top(hole.from.min(surface));
        // An unstated property is named above; the law judges the other one.
        let law = PlungeTool { center_cutting: tool.center_cut.unwrap_or(true), flute: tool.flute, center_only: false };
        let to = p.mv.to;
        for fault in self.chain.judge(p.mv, surface, &law, TOL) {
            self.found += 1;
            let why = match fault {
                PlungeFault::NotCenterCutting => "and it does not cut at its centre".to_owned(),
                PlungeFault::DeeperThanFlute { depth_mm, flute_mm } => format!("{depth_mm:.3} mm deep, past its {flute_mm:.3} mm flute"),
            };
            let what = format!("line {line}: T{t} plunges straight into material at X{:.3} Y{:.3} Z{:.3}, {why}", to.x, to.y, to.z);
            report.fail_at(CHECK, &what, Position { x: to.x, y: to.y, z: to.z, frame: Frame::Stock });
        }
    }

    /// The verdict of the whole program.
    pub fn close(&mut self, cell: f64, report: &mut Report) {
        self.finish_hole();
        self.left_out.extend(self.waiting.take());
        let thr = cell.max(TOL);
        for &(line, t, depth) in &self.unresolved {
            report.not_judged(
                CHECK,
                &format!("line {line}: T{t} plunges {depth:.3} mm into material, under the {thr:.4} mm stock probe resolution"),
            );
        }
        for &(line, t) in &self.open {
            let why = "a thin floor, a rim or a wall that the stock probe cannot tell from air";
            report.not_judged(CHECK, &format!("line {line}: T{t} feeds straight down at {why} (cell {cell:.4} mm; --cell sets it)"));
        }
        for &(a, b) in &self.left_out {
            report.not_judged(CHECK, &format!("lines {a}-{b}: the stock check leaves these lines out, so a plunge in them is not judged"));
        }
        if let Some((a, b)) = self.unread {
            report.not_judged(CHECK, &format!("lines {a}-{b}: a plunge at an indexed A, or after a cut at one, is not judged"));
        }
        let why = "starts or ends at a position (X, Y or Z) that this run does not know (X, Y and Z must each be stated before the feed, by --start or by a G0 or G1 line in G90; a G28, G30 or G53 move with no --wcs loses all three)";
        for line in self.blind.iter().take(MAX_BLIND) {
            report.not_judged(CHECK, &format!("line {line}: a feed along Z {why}, so a plunge is not judged"));
        }
        if let (Some(a), Some(b)) = (self.blind.get(MAX_BLIND), self.blind.last()) {
            let n = self.blind.len() - MAX_BLIND;
            report.not_judged(CHECK, &format!("lines {a}-{b}: {n} more feeds along Z, each {why}"));
        }
        let ramps = self.steep.close(report);
        let judged = !self.exhausted
            && ramps
            && self.blind.is_empty()
            && self.probed.is_empty()
            && self.unstated.is_empty()
            && self.unread.is_none()
            && self.unresolved.is_empty()
            && self.open.is_empty()
            && self.left_out.is_empty();
        if self.found == 0 && judged {
            let what = match (self.plunges, self.harmless) {
                (0, 0) => "no straight plunge goes into material".to_owned(),
                (n, 0) => format!("each straight plunge into material ({n}) is by a centre-cutting tool and inside its flute"),
                (n, m) => format!("each straight plunge into material ({n}), or too near to it for the probe ({m}), is by a centre-cutting tool and inside its flute"),
            };
            report.pass(CHECK, &format!("{what}; {} (cell {cell:.4} mm)", super::entry_feed::Steep::SCOPE));
        }
    }
}

#[cfg(test)]
#[path = "entry_tests.rs"]
mod tests;
