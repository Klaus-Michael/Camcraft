//! Face on the path kernel (#4885): the level ladder, the zigzag rows of the
//! kernel row guide over a box stock, the air entry beside the stock, the
//! plan of each level as kernel steps and the steps as moves
//! (`kernel_emit`). The step is held to the flat of the tool, the plan is
//! complete only when the flat sweeps the whole stock rectangle (read from
//! the stock and the rows, never from the verdict of the guide), and the
//! first row's load is read by the load stage. Each feature that the planner
//! does not honour is refused by name; the old planner is never called.
//! Provenance: our own design record `docs/decisions/4885-v2-face.md`;
//! zigzag rows after Held, On the Computational Geometry of Pocket
//! Machining (1991); the facing practice of public machining handbooks.

use camcraft_pathkernel::entry::{EntryChoice, EntryKind, Heights};
use camcraft_pathkernel::link::LinkTally;
use camcraft_pathkernel::load::{LimitInput, load_limit};
use camcraft_pathkernel::plan::{Cut, Plan};
use camcraft_pathkernel::{ToolShape, Verdict, WorkPlane};

use crate::machining2d::face::{FaceParams, GenError};
use crate::machining2d::face_holes::FaceHoles;
use crate::machining2d::face_stage::levels;
use crate::machining2d::v2_shared::{named, refused};
use crate::cl::Toolpath;
use crate::geo2d::Point2;
use crate::kernel_emit::{EmitFeeds, EmitHeights, LevelPlan, emit_levels};

/// The text that leads each refusal that names a feature.
pub const V2_FACE: &str = "V2 face";

#[path = "face_v2_entry.rs"]
mod entry;
#[path = "face_v2_rows.rs"]
mod rows;
#[path = "face_v2_stock.rs"]
mod stock;
#[cfg(test)]
#[path = "face_v2_tests.rs"]
mod tests;

/// One band of the tool assembly, from the tip up: its height range (`lo` to `hi` above the tip) and its radius.
/// The flute is a field of the job of its own; the shank, the holder and the spindle are the other bands.
#[derive(Clone, Debug, PartialEq)]
pub struct Band {
    pub name: String,
    pub lo: f64,
    pub hi: f64,
    pub r: f64,
}

/// A thing that stands beside or inside the stock, as a box `[x0, y0, z0, x1, y1, z1]`, with who it is (a fixture by
/// its name, a part, another model). The recipe keeps the assembly off it.
#[derive(Clone, Debug, PartialEq)]
pub struct Obstacle {
    pub who: std::borrow::Cow<'static, str>,
    pub bx: [f64; 6],
}

/// The tool and the stock of one V2 Face, beyond [`FaceParams`] (whose `tool_diameter` is the LARGEST swept
/// diameter of the cutter): the box stock footprint `[x0, y0, x1, y1]` and its bottom, the width of the flat that the
/// tool leaves at its tip, the usable height of a lead edge (an indexable body), the flute, the other bands and the obstacles.
#[derive(Clone, Debug, PartialEq)]
pub struct FaceV2Job<'a> {
    pub stock: [f64; 4],
    pub stock_bottom: f64,
    pub flat_width: f64,
    pub lead_height: Option<f64>,
    /// The flute of the tool (its length is the usable edge) and the other bands above it. A job with no flute is refused.
    pub flute: Option<Band>,
    pub bands: &'a [Band],
    pub obstacles: &'a [Obstacle],
}

/// The tolerance (mm) of the load reading.
const LOAD_TOL: f64 = 0.001;

fn refuse(what: &str) -> GenError {
    refused(V2_FACE, what)
}

/// Each setting of `p` that V2 does not plan, refused by name. Each field is
/// named, so a new field does not compile until its author decides.
fn supported(p: &FaceParams) -> Result<(), GenError> {
    let FaceParams {
        tool_diameter: _,
        edge_over,
        stepover: _,
        clearance_z: _,
        cut_z: _,
        top_z: _,
        stepdown: _,
        feed: _,
        plunge_feed: _,
        climb: _,
        blend_turns,
        // Inactive while blends are off.
        blend_radius: _,
        holes,
        // Read by `face_v2` itself, which needs its value.
        stock_top: _,
    } = p;
    if *blend_turns {
        return Err(refuse("does not plan Arc turns at row ends yet"));
    }
    if *holes != FaceHoles::Lift {
        return Err(refuse("does not plan Cut across air or Cut straight through yet: set Holes to Lift over"));
    }
    if edge_over.iter().any(|o| *o != 0.0) {
        return Err(refuse("plans its own overhang at the free edges: the old overhang is not an input"));
    }
    Ok(())
}

/// The envelope that the recipe plans and proves free of steel, as
/// `[x0, y0, x1, y1]`: the stock rectangle grown across Y to where the disc of
/// the outer rows reaches (the first row hangs over the low edge). The shared
/// gouge law judges the emitted moves against it, so a row that leaves it is
/// still seen. The same inputs as [`face_v2`] give the same numbers.
pub fn face_v2_envelope(p: &FaceParams, job: &FaceV2Job<'_>) -> Result<[f64; 4], GenError> {
    let l = rows::layout(V2_FACE, job.stock, p.tool_diameter, job.flat_width, p.stepover)?;
    let [_, v_lo, _, v_hi] = l.centres();
    let [x0, y0, x1, y1] = job.stock;
    Ok([x0, y0.min(v_lo - l.r), x1, y1.max(v_hi + l.r)])
}

/// The most rows of one plan and the most cuts (rows times levels) that the recipe plans: the work is bounded here.
const MAX_ROWS: usize = 2000;
const MAX_CUTS: f64 = 100_000.0;

/// The assembly against the stock that stands when each level is cut: each bite within the usable edge (the flute,
/// or the lead edge where it is shorter), and the shank, the holder and the rest above the standing stock, so that
/// no band touches it on the descent beside the stock or along the row. Refused by name with the depth.
fn assembly(job: &FaceV2Job<'_>, zs: &[f64], stock_top: f64) -> Result<(), GenError> {
    let Some(flute) = &job.flute else { return Err(refuse("needs the flute of the tool: its length is the usable edge, and none is known")) };
    let usable = job.lead_height.map_or(flute.hi, |l| l.min(flute.hi));
    let mut standing = stock_top;
    for z in zs {
        let bite = standing - z;
        if bite > usable + 1e-6 {
            return Err(refuse(&format!("cannot cut a level of {bite:.3} mm at Z{z:.3}: it is deeper than the usable edge of this cutter ({usable:.3} mm)")));
        }
        if let Some(b) = job.bands.iter().find(|b| z + b.lo < standing - 1e-6) {
            let into = standing - (z + b.lo);
            return Err(refuse(&format!("cannot cut at Z{z:.3}: the {} (Ø{:.1}) would stand {into:.3} mm in the stock that stands at Z{standing:.3}", b.name, 2.0 * b.r)));
        }
        standing = standing.min(*z);
    }
    Ok(())
}

/// The V2 path of a Face over the box stock of `job`: for each level the
/// zigzag rows from the low edge, entered from the air beside the stock and
/// joined in the air; the last level is the exact Cut Z. Refused, never
/// cut in part, when anything cannot be proved.
pub fn face_v2(p: &FaceParams, job: &FaceV2Job<'_>) -> Result<Toolpath, GenError> {
    p.validate()?;
    supported(p)?;
    let Some(stock_top) = p.stock_top else { return Err(refuse("cannot prove the remaining stock top under the complete tool sweep")) };
    let layout = rows::layout(V2_FACE, job.stock, p.tool_diameter, job.flat_width, p.stepover)?;
    if p.cut_z < job.stock_bottom - 1e-6 {
        return Err(refuse(&format!("cannot cut Z{:.3}: it is under the bottom of the stock (Z{:.3})", p.cut_z, job.stock_bottom)));
    }
    let zs = levels(p)?;
    if p.clearance_z <= stock_top.max(p.cut_z) {
        return Err(refuse("needs the clearance plane above the stock top"));
    }
    // Each work bound before any allocation: the rows, and the cuts of all levels.
    if layout.n > MAX_ROWS || (zs.len() as f64) * (layout.n as f64) > MAX_CUTS {
        return Err(refuse(&format!("needs too much work ({} rows on {} levels): use a larger stepover or stepdown", layout.n, zs.len())));
    }
    assembly(job, &zs, stock_top)?;
    let flute = job.flute.as_ref().map_or(layout.r, |b| b.hi);
    let tool = named(V2_FACE, ToolShape::disc(layout.r, 0.0, false, flute.max(1e-3)))?;
    let air = rows::air(V2_FACE, &layout)?;
    let region = rows::region(V2_FACE, &layout, named(V2_FACE, WorkPlane::setup_xy(p.cut_z))?, tool, &air)?;
    let cuts = rows::cuts(V2_FACE, &layout, &region, p.climb)?;
    if let Some(why) = rows::obstacle_in_reach(&layout, &cuts, job.obstacles, job.flute.iter().chain(job.bands), p.cut_z) {
        return Err(refuse(&why));
    }
    // The proof of complete: the stock rectangle against the sweep of the flat.
    if let Some(why) = stock::uncovered(&rows::Layout::rows_of(&cuts), job.stock, layout.f) {
        return Err(refuse(&format!("cannot prove that the flat sweeps the whole stock: {why}")));
    }
    let notes = load(&layout, &region, &cuts, flute)?;
    let choice = named(V2_FACE, EntryChoice::new(EntryKind::Air, 0.0, Vec::new()))?;
    let mut tally = LinkTally::default();
    let mut plans: Vec<(Plan, WorkPlane)> = Vec::new();
    for z in &zs {
        crate::cancel::check_inner()?;
        let heights = named(V2_FACE, Heights::new(stock_top - z, p.clearance_z - stock_top, p.clearance_z - z))?;
        let input = entry::LevelInput { lead: V2_FACE, layout: &layout, region: &region, air: &air, heights, choice: &choice, tool };
        plans.push((entry::level_plan(&input, &cuts, &mut tally)?, named(V2_FACE, WorkPlane::setup_xy(*z))?));
    }
    let levels: Vec<LevelPlan<'_>> = plans.iter().map(|(plan, plane)| LevelPlan { plan, plane: *plane }).collect();
    let emit_h = named(V2_FACE, EmitHeights::new(p.clearance_z, stock_top))?;
    let feeds = named(V2_FACE, EmitFeeds::new(p.feed, p.plunge_feed, p.plunge_feed))?;
    let mut path = named(V2_FACE, emit_levels(&levels, emit_h, feeds))?.path;
    path.notes.extend(notes);
    stock::check_moves(V2_FACE, &path, job.stock, stock_top, p.cut_z, layout.r)?;
    Ok(path)
}

/// The load stage on the ordered rows over the solid box, with the first row too, read on the swept disc and then on
/// the flat of the tip (the share is of the flat: a step equal to the flat is a full slot of it, as the owner of the
/// kernel asked). The notes of the stage.
fn load(l: &rows::Layout, region: &camcraft_pathkernel::KernelRegion, cuts: &[Cut], flute: f64) -> Result<Vec<String>, GenError> {
    let reader = stock::BoxStock::new(V2_FACE, l.stock)?;
    let input = named(V2_FACE, LimitInput::new(l.pitch, LOAD_TOL))?;
    let pts: Vec<Vec<Point2>> = cuts.iter().map(|c| c.curve().pts().iter().map(|q| q.at()).collect()).collect();
    let mut notes = Vec::new();
    let mut regions = vec![("the swept disc", region.clone())];
    if l.f < l.r - 1e-9 {
        let flat = named(V2_FACE, ToolShape::disc(l.f, 0.0, false, flute.max(1e-3)))?;
        let air = rows::air(V2_FACE, l)?;
        regions.push(("the flat", rows::region(V2_FACE, l, region.planar().map_or(WorkPlane::setup_xy(0.0).map_err(|e| refuse(&e.to_string()))?, |p| p.plane()), flat, &air)?));
    }
    for (what, r) in &regions {
        match load_limit(r, &reader, &input, &pts) {
            Ok(Verdict::Done { out, fallbacks, notes: n }) if fallbacks.is_empty() && out.worst <= l.pitch * 1.05 => notes.extend(n.iter().map(|n| n.text().to_string())),
            Ok(_) => return Err(refuse(&format!("could not read the load of the rows on {what} as complete"))),
            Err(e) => return Err(refuse(&format!("is refused on {what}: {}", e.text()))),
        }
    }
    Ok(notes)
}
