//! Circular on the path kernel (#4888): each level of a round pocket or bore
//! is one unbroken path of G2/G3 arcs - the entry near the centre, a spiral
//! outwards, a ring just inside the wall, a half circle onto the wall, one
//! full circle on it, a half circle away from it that rises, and one lift. The entry
//! stage, the load stage and the converter of the kernel are used; no shared
//! stage changes, and the old planner is never called. The final moves are
//! the judge (`circular_v2_check`). A setting, a tool or a job that is not
//! planned is refused by name.
//! Provenance: our own design record `docs/decisions/4888-v2-circular.md`;
//! constant-step spiral clearing after Held, On the Computational Geometry
//! of Pocket Machining (1991); helical entry and the depth of cut against
//! the flute as in public machining handbooks.

use camcraft_pathkernel::entry::{ArcChoice, EntryChoice, EntryKind, EntryPlanner, EntryStage, Heights, MaterialChoice};
use camcraft_pathkernel::fit::FIT_TOL;
use camcraft_pathkernel::guide::{Curve, Family};
use camcraft_pathkernel::plan::{Cut, Plan, Step};
use camcraft_pathkernel::{Bounds, KernelRegion, MaterialSide, PlanePoint, Selection, ToolShape, Verdict, WorkPlane, region};

use super::{CircularParams, PassStart};
use crate::approach::DEFAULT_PLUNGE_HEIGHT;
use crate::cl::{MoveKind, PathBuilder, Toolpath};
use crate::entry::Entry3D;
use crate::geo2d::{Point2, Region};
use crate::geometry::Point3;
use crate::kernel_emit::{EmitFeeds, EmitHeights, LevelPlan, emit_levels};
use crate::links::Link;
use crate::machining2d::equal_steps::cut_levels_for;
use crate::machining2d::face::GenError;
use crate::machining2d::v2_links::supported_approach;
use crate::machining2d::v2_shared::{exit_at, named, refused};
use crate::machining2d::{Band, Obstacle};
use crate::plunge_law::CORE;

#[path = "circular_v2_check.rs"]
mod check;
#[path = "circular_v2_load.rs"]
mod load;
#[path = "circular_v2_path.rs"]
mod path;
#[cfg(test)]
#[path = "circular_v2_edge_tests.rs"]
mod edge_tests;
#[cfg(test)]
#[path = "circular_v2_tests.rs"]
mod tests;

use path::{Start, Track};

/// The text that leads each refusal that names a feature.
pub const V2_CIRCULAR: &str = "V2 circular";
/// The most turns of one level, and of all levels: the work bound of one plan.
const MAX_TURNS: f64 = 2000.0;
const MAX_WORK: f64 = 20_000.0;
/// The most turns of one helix (the limit of the entry stage).
const MAX_HELIX_TURNS: f64 = 1024.0;
/// The height (mm) above the material where a helix starts.
const HELIX_AIR: f64 = 0.5;
/// The sides of the outline that the entry stage reads; it stands outside the exact circle.
const SIDES: usize = 64;

/// The tool and the stock of one V2 Circular, beyond [`CircularParams`]. The top of the stock over the hole is
/// `links.approach.stock_top`: the ladder starts there. That read may lower a feed only, so three more heights are given,
/// each an upper bound of what stands: `raw_top` is the top of the stock ANYWHERE, `hole_top` the one over the hole (the
/// first rapid down stops over it), and `beside` the one that each band of `bands` can reach (an earlier operation can
/// lower the stock over the hole and leave a rib beside it). A band with no height of its own is read against `raw_top`.
#[derive(Clone, Debug, PartialEq)]
pub struct CircularV2Job<'a> {
    pub raw_top: f64,
    pub hole_top: f64,
    pub beside: &'a [f64],
    pub stock_bottom: f64,
    /// The flute (its length is the usable edge) and the other bands above it. A job with no flute is refused.
    pub flute: Option<Band>,
    pub bands: &'a [Band],
    /// The fixtures. The part is judged by the shared laws: a box of a facet of a round wall reaches into the hole.
    pub obstacles: &'a [Obstacle],
}

impl CircularV2Job<'_> {
    /// The highest stock that each band above the flute can reach.
    fn reached(&self) -> impl Iterator<Item = (&Band, f64)> {
        self.bands.iter().enumerate().map(|(i, b)| (b, self.beside.get(i).copied().filter(|z| z.is_finite()).unwrap_or(self.raw_top)))
    }
}

fn refuse(what: &str) -> GenError {
    refused(V2_CIRCULAR, what)
}

fn kernel<T, E: std::fmt::Display>(r: Result<T, E>) -> Result<T, GenError> {
    named(V2_CIRCULAR, r)
}

/// Each setting of `p` that V2 does not plan, refused by name, and the start that it asks for. Each field is named, so a
/// new field does not compile until its author decides.
fn supported(p: &CircularParams) -> Result<Start, GenError> {
    let CircularParams {
        center: _,
        radius: _,
        bottom_z: _,
        top_z: _,
        tool_diameter: _,
        stock_to_leave: _,
        stepover: _,
        stepdown: _,
        clearance_z: _,
        // No hop at the retract plane exists: it is only checked, as by the old planner (`idle` says so on the path).
        retract_z: _,
        feed: _,
        plunge_feed: _,
        climb: _,
        vault,
        pass_start,
        entry,
        helix_radius,
        links,
    } = p;
    if *vault {
        return Err(refuse("does not plan a Vault floor yet"));
    }
    if *pass_start == PassStart::Outside {
        return Err(refuse("cuts from the inside out: it does not plan Outside as the pass start (use Auto or Inside)"));
    }
    supported_approach(links).map_err(refuse)?;
    let crate::links::Links { transition, ramp_angle: _, helix_pitch, level, pass: _, max_stay_down: _, approach: _ } = links;
    if transition.is_some_and(|t| t != *entry) {
        return Err(refuse("does not plan a level transition that is not the entry yet: each level has the same entry"));
    }
    if *helix_pitch != 0.0 {
        return Err(refuse("does not plan a typed helix pitch yet: the ramp angle gives the pitch"));
    }
    if !matches!(level, Link::Clearance | Link::Auto) {
        return Err(refuse("does not plan a retract-plane or keep-down link between levels yet"));
    }
    match entry {
        Entry3D::Plunge => Ok(Start::Plunge),
        Entry3D::Helix => Ok(Start::Helix(*helix_radius)),
        Entry3D::Ramp => Err(refuse("does not plan a Ramp entry yet: use Plunge or Helix")),
        _ => Err(refuse("does not plan an Arc entry yet: use Plunge or Helix")),
    }
}

/// True when V2 refuses no setting of `p` by itself. The tool, the hole and the heights do not count.
#[must_use]
pub fn circular_v2_settings(p: &CircularParams) -> bool {
    supported(p).is_ok()
}

/// The settings of the page that are not at their defaults and do nothing here, for one note on the path.
fn idle(p: &CircularParams) -> Vec<&'static str> {
    let d = crate::links::Links::PLANAR;
    [(p.retract_z.is_some(), "Retract Z"), (p.links.pass != d.pass, "the link between passes"), (p.links.max_stay_down != d.max_stay_down, "the longest stay-down link")]
        .into_iter()
        .filter_map(|(set, name)| set.then_some(name))
        .collect()
}

/// The entry against the end cutting edges: a tool that does not cut at its centre takes no plunge, and a helix so small
/// that the dead centre rubs over the core is refused.
fn centre_law(p: &CircularParams, start: Start) -> Result<(), GenError> {
    let (r, cuts) = (0.5 * p.tool_diameter, p.links.approach.center_cutting);
    match start {
        Start::Plunge if !cuts => Err(refuse("cannot plunge this tool: it does not cut at its centre. Set Entry to Helix")),
        Start::Helix(h) if h > r + 1e-9 => Err(refuse(&format!("cannot use a helix of radius {h:.3} mm: over the tool radius ({r:.3} mm) a core stays standing"))),
        Start::Helix(h) if !cuts && h < CORE * r - 1e-9 => {
            Err(refuse(&format!("cannot use a helix of radius {h:.3} mm: this tool does not cut at its centre, so its helix needs a radius of {:.3} mm or more", CORE * r)))
        }
        _ => Ok(()),
    }
}

/// The whole tool against the wall that stands beside it: each bite within the flute, and each band above the flute that
/// goes down to the top of the stock no wider than the cutter: contact counts, as in the shared shank law. The
/// stock is taken as solid up to the highest top that the band can reach, so a rib beside a hole that was faced lower is
/// never missed.
fn assembly(job: &CircularV2Job<'_>, levels: &[(f64, f64)], r: f64) -> Result<(), GenError> {
    let Some(flute) = &job.flute else { return Err(refuse("needs the flute of the tool: its length is the usable edge, and none is known")) };
    for &(z, top) in levels {
        if top - z > flute.hi + 1e-6 {
            return Err(refuse(&format!("cannot cut a level of {:.3} mm at Z{z:.3}: it is deeper than the flute ({:.3} mm)", top - z, flute.hi)));
        }
        if let Some((b, stock)) = job.reached().find(|(b, stock)| z + b.lo <= stock + 1e-6 && b.r > r + 1e-6) {
            return Err(refuse(&format!(
                "cannot cut at Z{z:.3}: the {} (Ø{:.1}) is {:.3} mm too wide for the hole, from Z{:.3} up, and the stock beside the hole stands up to Z{:.3}",
                b.name, 2.0 * b.r, b.r - r, z + b.lo, stock
            )));
        }
    }
    Ok(())
}

/// The first fixture in the reach of a band: the tool centre goes up to `rc` from the centre, at each height from the
/// floor to the clearance plane. Contact counts (but the tip may run on the plane of what lies under the floor), and a clamp over the floor is as much in the way as one beside it.
fn steel(p: &CircularParams, job: &CircularV2Job<'_>, rc: f64) -> Result<(), GenError> {
    let c = p.center;
    for o in job.obstacles {
        let [x0, y0, _, x1, y1, top] = o.bx;
        let gap = (x0 - c.x).max(c.x - x1).max(0.0).hypot((y0 - c.y).max(c.y - y1).max(0.0));
        let hit = job.flute.iter().chain(job.bands).find(|b| (p.bottom_z + b.lo < top - 1e-6 || (b.lo > 0.0 && p.bottom_z + b.lo <= top + 1e-6)) && gap <= rc + b.r + 1e-6);
        // A box with a side that is no number hides nothing: it is a hit.
        if let Some(b) = hit.or_else(|| job.flute.as_ref().filter(|_| !o.bx.iter().all(|v| v.is_finite()))) {
            return Err(refuse(&format!("cannot keep the {} (Ø{:.1}) off the {}: it stands in the reach of the tool", b.name, 2.0 * b.r, o.who)));
        }
    }
    Ok(())
}

/// What each level shares: the area and the tool for the entry stage, and the finish step.
struct Shared<'a> {
    p: &'a CircularParams,
    area: KernelRegion,
    tool: ToolShape,
    choice: EntryChoice,
    kind: EntryKind,
    track: Track,
    start: Start,
}

impl<'a> Shared<'a> {
    fn new(p: &'a CircularParams, start: Start, track: Track, top: f64, flute: f64) -> Result<Self, GenError> {
        let r = 0.5 * p.tool_diameter;
        // The outline stands round the exact circle, so the area of the tool centre holds the whole circle `rc`. The
        // proofs on the final moves hold the wall, not this outline.
        let out = (track.rc + r) / (std::f64::consts::PI / SIDES as f64).cos();
        let ring = (0..SIDES).map(|k| (k as f64 / SIDES as f64 * std::f64::consts::TAU).sin_cos()).map(|(s, c)| Point2::new(out * c, out * s)).collect();
        let selection = kernel(Selection::face(ring, vec![]))?;
        let bounds = kernel(Bounds::new(None, Region::empty(), top, p.bottom_z))?;
        let tool = kernel(ToolShape::disc(r, 0.0, p.links.approach.center_cutting, flute))?;
        let area = kernel(region(&selection, MaterialSide::Inside, &bounds, kernel(WorkPlane::setup_xy(p.bottom_z))?, tool, 0.0))?;
        let (kind, radius) = match start {
            Start::Plunge => (EntryKind::Plunge, None),
            Start::Helix(h) => (EntryKind::Helix, Some(h)),
        };
        let choice = kernel(EntryChoice::new(kind, 0.0, vec![]))?.with_material(kernel(MaterialChoice::new(p.links.ramp_angle, radius))?);
        Ok(Self { p, area, tool, choice, kind, track, start })
    }

    /// The path of the level at `z` under material up to `top`, about the origin. Nothing over the hole can stand higher
    /// than `stands`: the rapid down stops over it.
    fn level(&self, (z, top): (f64, f64), stands: f64, finish: &Step, tool: &[(&Band, f64)]) -> Result<Toolpath, GenError> {
        let p = self.p;
        let air = if self.start == Start::Plunge { DEFAULT_PLUNGE_HEIGHT } else { HELIX_AIR }.min(p.clearance_z - top);
        let heights = kernel(Heights::new(top - z, air, p.clearance_z - z))?;
        let stage = kernel(EntryStage::new(heights, kernel(ArcChoice::new(self.tool.radius(), 90.0))?, FIT_TOL))?;
        let r0 = self.track.xs.first().copied().unwrap_or(0.0);
        // The first cut as the entry stage reads it: along +Y, so a helix that ends tangent to it is about the centre.
        let first = vec![kernel(PlanePoint::flat(Point2::new(r0, 0.0)))?, kernel(PlanePoint::flat(Point2::new(r0, r0)))?];
        let first = kernel(Cut::new(kernel(Curve::new(first, None, false, 0, Family::Row))?, None))?;
        let entry = match kernel(stage.entry(&first, &self.area, &Region::empty(), &self.choice))? {
            Verdict::Done { out, fallbacks, .. } if fallbacks.is_empty() && out.kind() == self.kind => out,
            Verdict::Done { out, .. } => return Err(refuse(&format!("cannot enter by a {}: the only entry that fits is a {}", self.kind.name(), out.kind().name()))),
            _ => return Err(refuse(&format!("cannot enter by a {}", self.kind.name()))),
        };
        if entry.arcs().iter().any(|a| a.centre().x.hypot(a.centre().y) > 1e-6) {
            return Err(refuse("cannot enter by a helix about the centre of the hole"));
        }
        let plan = kernel(Plan::new(vec![Step::Entry(entry), finish.clone(), Step::Exit(exit_at(V2_CIRCULAR, heights)?)]))?;
        let feeds = kernel(EmitFeeds::new(p.feed, p.plunge_feed, p.plunge_feed))?;
        let emitted = kernel(emit_levels(&[LevelPlan { plan: &plan, plane: kernel(WorkPlane::setup_xy(z))? }], kernel(EmitHeights::new(p.clearance_z, top))?, feeds))?;
        Ok(self.fast_down(&emitted.path, stands.max(top) + DEFAULT_PLUNGE_HEIGHT, tool))
    }

    /// The first fed move straight down from the clearance plane as a rapid, down to `to` at most. Only where the whole
    /// tool stays in the hole that the levels above opened; else the move stays a feed.
    fn fast_down(&self, path: &Toolpath, to: f64, tool: &[(&Band, f64)]) -> Toolpath {
        let Some(from) = path.start() else { return Toolpath::new(Vec::new()) };
        let wall = self.track.rc + self.tool.radius();
        let mut b = PathBuilder::new(from);
        let mut todo = true;
        for m in &path.moves {
            let straight = m.kind == MoveKind::Plunge && m.arc.is_none() && (m.from.x - m.to.x).hypot(m.from.y - m.to.y) <= 1e-9;
            if std::mem::take(&mut todo) && straight && m.from.z >= self.p.clearance_z - 1e-9 && m.from.z > to {
                // The converter reaches its own height by another sum: where the two are one height, its number is
                // used, so no move of a rounding step is left.
                let stop = if m.to.z > to - 1e-6 { m.to.z } else { to };
                if check::column_clear(tool, m.to.x.hypot(m.to.y), stop, wall).is_none() {
                    b.push(MoveKind::Rapid, Point3::new(m.to.x, m.to.y, stop), None);
                }
            }
            todo &= straight || m.kind == MoveKind::Rapid;
            match m.arc {
                Some(a) => b.push_arc(m.kind, m.to, m.feed, a.center, a.ccw),
                None => b.push(m.kind, m.to, m.feed),
            }
        }
        b.finish()
    }
}

/// The V2 path of a Circular: for each level one unbroken path from the entry near the centre to the wall and away from
/// it. Refused, never cut in part, when anything cannot be proved.
pub fn circular_v2(p: &CircularParams, job: &CircularV2Job<'_>) -> Result<Toolpath, GenError> {
    let start = supported(p)?;
    let r = 0.5 * p.tool_diameter;
    if p.stepover > r {
        return Err(refuse(&format!("cannot use a stepover of {:.3} mm: it is over the tool radius ({r:.3} mm)", p.stepover)));
    }
    if p.stepover < load::MIN_STEP * r {
        return Err(refuse(&format!("cannot read the load of so small a stepover ({} mm) for this tool: use a stepover of at least {:.3} mm", p.stepover, load::MIN_STEP * r)));
    }
    centre_law(p, start)?;
    p.validate()?;
    let Some(stock_top) = p.links.approach.stock_top.filter(|z| z.is_finite() && job.raw_top.is_finite()) else { return Err(refuse("needs the top of the stock, and none is known")) };
    let (top, raw_top) = (p.top_z.max(stock_top), job.raw_top.max(stock_top));
    if !(p.clearance_z > raw_top && p.clearance_z > top) {
        return Err(refuse(&format!("needs the clearance plane above the top of the stock (Z{:.3})", raw_top.max(top))));
    }
    if p.bottom_z < job.stock_bottom - 1e-6 || job.stock_bottom.is_nan() {
        return Err(refuse(&format!("cannot cut Z{:.3}: it is under the bottom of the stock (Z{:.3})", p.bottom_z, job.stock_bottom)));
    }
    if top - p.bottom_z <= 1e-6 {
        return Err(refuse("has no depth to cut: the floor is at the top of the stock"));
    }
    let rc = p.radius - p.stock_to_leave - r;
    if rc < path::MIN_ROOM - 1e-9 {
        return Err(refuse(&format!("has no room: a tool of {:.3} mm in a hole of {:.3} mm. Use Drill or Bore", p.tool_diameter, 2.0 * (p.radius - p.stock_to_leave))));
    }
    let sizes = path::sizes(V2_CIRCULAR, rc, r, p.stepover, start)?;
    // The work bound, before anything is allocated.
    let count = ((top - p.bottom_z) / p.stepdown).ceil().max(1.0);
    if !(sizes.turns <= MAX_TURNS && (sizes.turns + 1.0) * count <= MAX_WORK) {
        return Err(refuse(&format!("needs too much work ({:.0} turns on {count:.0} levels): use a larger stepover or stepdown", sizes.turns)));
    }
    let mut ladder = p.links.approach;
    ladder.stock_top = None;
    let mut above = top;
    let levels: Vec<(f64, f64)> = cut_levels_for(top, &ladder, p.bottom_z, p.stepdown)?.into_iter().map(|z| (z, std::mem::replace(&mut above, z))).collect();
    if let Start::Helix(h) = start {
        let deepest = levels.iter().map(|(z, top)| top - z).fold(0.0, f64::max) + HELIX_AIR;
        let turns = deepest / (std::f64::consts::TAU * h * p.links.ramp_angle.to_radians().tan());
        if turns > MAX_HELIX_TURNS - 1.0 {
            return Err(refuse(&format!("needs {turns:.0} turns of the helix for one level: use a larger helix radius or ramp angle, or a smaller stepdown")));
        }
    }
    assembly(job, &levels, r)?;
    steel(p, job, rc)?;
    let flute = job.flute.as_ref().map_or(r, |b| b.hi);
    let s = Shared::new(p, start, path::track(sizes, rc, r, p.clearance_z - levels.first().map_or(top, |l| l.0)), top, flute)?;
    let read = load::load(&s.track, &s.area, r, p.stepover, start)?;
    let finish = Step::Finish(s.track.step(V2_CIRCULAR)?);
    let tool: Vec<(&Band, f64)> = job.flute.iter().map(|b| (b, raw_top)).chain(job.reached()).collect();
    let hole_top = if job.hole_top.is_finite() { job.hole_top.max(top) } else { raw_top };
    let mut out = Toolpath::new(Vec::new());
    for (k, &level) in levels.iter().enumerate() {
        crate::cancel::check_inner()?;
        // A top that was read lower may start the ladder, never end a rapid (`hole_top` is an upper bound).
        let one = s.level(level, if k == 0 { hole_top } else { level.1 }, &finish, &tool)?;
        // Each level starts and ends at the clearance plane.
        if let (Some(end), Some(start)) = (out.end(), one.start()) {
            let mut b = PathBuilder::new(end);
            b.push(MoveKind::Rapid, start, None);
            out.moves.extend(b.finish().moves);
        }
        out.moves.extend(one.moves);
    }
    let mut out = path::placed(&out, p.center, !p.climb);
    let facts = check::Facts {
        at: p.center,
        rc,
        r,
        levels: &levels,
        raw_top,
        hole_top,
        clearance: p.clearance_z,
        feed: p.feed,
        plunge_feed: p.plunge_feed,
        climb: p.climb,
        plunge: start == Start::Plunge && p.links.approach.center_cutting,
        angle: p.links.ramp_angle,
        bands: &tool,
    };
    check::judge(&out, &facts).map_err(|why| refuse(&why))?;
    let widest = read.map_or(String::new(), |l| format!("; the widest cut reads {:.2} mm (up to {:.2} mm too high)", l.widest, l.within));
    out.notes.push(format!("{V2_CIRCULAR}: {} turns a level at a {:.3} mm step, then one circle on the wall{widest}", s.track.turns, s.track.pitch));
    let idle = idle(p);
    if !idle.is_empty() {
        out.notes.push(format!("{V2_CIRCULAR}: {} set and not used: each level is one path with no hop", idle.join(", ")));
    }
    Ok(out)
}
