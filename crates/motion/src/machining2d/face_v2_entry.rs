//! The entries, the links and the exit of one level of the V2 Face (#4885):
//! each row is entered by a vertical descent proved in the air beside the
//! stock; between two rows the tool stays down only along a connector that
//! the link stage proves AND that lies wholly in the corridor outside the
//! stock; else it lifts and enters again. The exit is a straight retract.
//! Provenance: our own design record `docs/decisions/4885-v2-face.md`.

use camcraft_pathkernel::entry::{Area, Entry, EntryChoice, EntryKind, Heights, Proof};
use camcraft_pathkernel::link::{Hop, Level, LinkPolicy, LinkProof, LinkStage, LinkTally};
use camcraft_pathkernel::plan::{Plan, Step};
use camcraft_pathkernel::{KernelRegion, PlanePoint, ToolShape};

use crate::machining2d::face::GenError;
use super::rows::Layout;
use crate::machining2d::v2_shared::{exit_at, named, refused};
use crate::geo2d::Point2;
use camcraft_pathkernel::plan::Cut;

/// What a level needs besides its cuts: the proved air, the heights and the tool.
pub(super) struct LevelInput<'a> {
    pub lead: &'static str,
    pub layout: &'a Layout,
    pub region: &'a KernelRegion,
    pub air: &'a Area,
    pub heights: Heights,
    pub choice: &'a EntryChoice,
    pub tool: ToolShape,
}

fn start_of(c: &Cut) -> Option<PlanePoint> {
    c.curve().pts().first().copied()
}

/// A vertical descent onto the start of `cut`, proved in the air.
fn entry(i: &LevelInput<'_>, cut: &Cut) -> Result<Entry, GenError> {
    let Some(at) = start_of(cut) else { return Err(refused(i.lead, "found a row with no point")) };
    let above = named(i.lead, PlanePoint::new(at.at(), i.heights.start()))?;
    let made = Entry::new(EntryKind::Air, vec![above], vec![at], Proof::InAir(i.air.clone()), i.choice, i.tool);
    made.map_err(|e| refused(i.lead, &format!("has no safe air entry beside the stock at X{:.3} Y{:.3}: {e}", at.at().x, at.at().y)))
}

/// True when every point of `path`, and every point along each of its segments (read each quarter millimetre), stands
/// in the corridor outside the stock: its disc keeps half the air margin from the stock rectangle.
pub(super) fn outside(l: &Layout, path: &[Point2]) -> bool {
    let [x0, y0, x1, y1] = l.stock;
    let clear = l.r + 0.5 * l.g - 1e-9;
    let far = |p: Point2| (x0 - p.x).max(p.x - x1).max(0.0).hypot((y0 - p.y).max(p.y - y1).max(0.0)) >= clear;
    let mut ok = path.iter().all(|p| far(*p));
    for w in path.windows(2) {
        let n = (((w[1].x - w[0].x).hypot(w[1].y - w[0].y)) / 0.25).ceil().clamp(1.0, 1e6) as usize;
        ok &= (1..n).all(|k| {
            let t = k as f64 / n as f64;
            far(Point2::new(w[0].x + t * (w[1].x - w[0].x), w[0].y + t * (w[1].y - w[0].y)))
        });
    }
    ok
}

/// The steps of one level: the entry, each row, a stay-down connector or a
/// lift and a new entry between two rows, the exit. The lifts are counted in `tally`.
pub(super) fn level_plan(i: &LevelInput<'_>, cuts: &[Cut], tally: &mut LinkTally) -> Result<Plan, GenError> {
    let Some(first) = cuts.first() else { return Err(refused(i.lead, "has no row to cut")) };
    let mut steps = vec![Step::Entry(entry(i, first)?), Step::Cut(first.clone())];
    let mut stays: Vec<Vec<Point2>> = Vec::new();
    for k in 1..cuts.len() {
        let level = Level::new(&cuts[..k], &cuts[k..]).with_links(&stays);
        let hop = match LinkStage.link(&cuts[k - 1], &cuts[k], i.region, level, LinkPolicy::StayWhereProved, tally) {
            Hop::Stay(path) if outside(i.layout, &path.points()) => {
                stays.push(path.points());
                Hop::Stay(path)
            }
            // A connector that is not wholly in the proved corridor is no stay: the tool lifts, with the name of why.
            Hop::Stay(_) => tally.record(named(i.lead, Hop::lift("the stay-down connector leaves the air beside the stock"))?),
            lift => lift,
        };
        let lifted = matches!(hop, Hop::Lift(_));
        steps.push(Step::Link(hop));
        if lifted {
            steps.push(Step::Entry(entry(i, &cuts[k])?));
        }
        steps.push(Step::Cut(cuts[k].clone()));
    }
    steps.push(Step::Exit(exit_at(i.lead, i.heights)?));
    named(i.lead, Plan::new(steps))
}
