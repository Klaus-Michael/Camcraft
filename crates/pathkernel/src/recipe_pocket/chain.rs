//! Implements the parts of the pocket recipe that the stages do not give (#4895 step c3, design `docs/design/path-kernel-k0-rev3.md` 2.2 and 5.2, `docs/decisions/4895-c3-pocket-recipes.md`): the first cut that the entry stage reads, the flat circle, the material reading of each cut, the link of each cut to the next and the fit of the finish laps; our own design record.

use super::carry::{Carry, PocketRefusal};
use super::stock::Cleared;
use super::{Fill, RECIPE_ENTRY_OFF_SEED, RECIPE_GEOMETRY};
use crate::entry::{Entry, EntryKind, Seed};
use crate::finish::Finish;
use crate::fit::fit_round;
use crate::guide::rings_limit::LimitedRings;
use crate::guide::{Curve, Family};
use crate::link::{Hop, Level, LinkPolicy, LinkProof, LinkStage, LinkTally};
use crate::load::{LimitInput, LimitReading, StockRead, load_limit};
use crate::plan::Cut;
use crate::recipe_spiral::LapArcs;
use crate::verdict::{Note, Refusal, Stage};
use crate::{KERNEL_TOL, KernelRegion, Loop, PlanePoint, Point2, Region};

/// The points of the flat circle that the link reads (a polygon inscribed in it).
const CIRCLE_POINTS: usize = 64;

fn bad() -> Refusal {
    Refusal::new(Stage::Recipe, RECIPE_GEOMETRY)
}

/// The point of the flat circle at `start`, and S.
fn on_circle(s: &Seed, start: f64) -> Result<(Point2, Point2), Refusal> {
    let (at, r) = (s.at(), s.helix_radius());
    let p0 = Point2::new(at.x + r * start.cos(), at.y + r * start.sin());
    if !crate::finite(&[p0.x, p0.y, start]) || r <= KERNEL_TOL {
        return Err(bad().at(at));
    }
    Ok((at, p0))
}

/// The first cut as the entry stage reads it: from the point of the flat
/// circle at `start`, along its counter-clockwise tangent, so that the helix
/// that ends tangent to it is centred on S (the rule of `recipe_spiral`).
pub(super) fn entry_cut(s: &Seed, start: f64) -> Result<Cut, Refusal> {
    let (at, p0) = on_circle(s, start)?;
    let q = Point2::new(p0.x - (p0.y - at.y), p0.y + (p0.x - at.x));
    Cut::new(Curve::new(vec![PlanePoint::flat(p0)?, PlanePoint::flat(q)?], None, false, 0, Family::Row)?, None)
}

/// The flat circle about S as a closed cut that ends where the helix meets it.
pub(super) fn flat_circle(s: &Seed, start: f64) -> Result<Cut, Refusal> {
    let (at, p0) = on_circle(s, start)?;
    let r = s.helix_radius();
    let pts = (0..CIRCLE_POINTS)
        .map(|i| {
            let a = start + std::f64::consts::TAU * i as f64 / CIRCLE_POINTS as f64;
            PlanePoint::flat(Point2::new(at.x + r * a.cos(), at.y + r * a.sin()))
        })
        .collect::<Result<Vec<_>, _>>()?;
    debug_assert!((pts[0].at().x - p0.x).abs() < 1e-9);
    Cut::new(Curve::new(pts, None, true, 0, Family::Ring)?, None)
}

/// Refused unless the entry is a helix whose arcs are each centred on S.
pub(super) fn centred(e: &Entry, at: Point2) -> Result<(), Refusal> {
    let off = |c: Point2| (c.x - at.x).hypot(c.y - at.y) > KERNEL_TOL;
    match e.arcs().iter().map(|a| a.centre()).find(|c| off(*c)) {
        _ if e.kind() != EntryKind::Helix || e.arcs().is_empty() => Err(Refusal::new(Stage::Recipe, RECIPE_ENTRY_OFF_SEED).at(at)),
        Some(c) => Err(Refusal::new(Stage::Recipe, RECIPE_ENTRY_OFF_SEED).at(c)),
        None => Ok(()),
    }
}

/// The material reading (a5) of the cuts on the stock after the entry. The
/// rings are read in one call (each ring leans on the ring cut before it).
/// The rows are read one by one, each on the stock that the rows before it
/// left, since a5 reads the turn between two rows of one call high
/// (`docs/decisions/4895-c2-rows-limit.md`). The readings are merged: the
/// largest, the reads added.
pub(super) fn load_cuts(
    clearing: &KernelRegion,
    bored: &dyn StockRead,
    input: &LimitInput,
    cuts: &[Vec<Point2>],
    reach: f64,
    one_by_one: bool,
    c: &mut Carry,
) -> Result<LimitReading, PocketRefusal> {
    if !one_by_one {
        return c.take(Stage::Load, load_limit(clearing, bored, input, cuts)?);
    }
    let mut cleared = Cleared::new(bored, reach).ok_or_else(bad)?;
    let mut all: Option<LimitReading> = None;
    for (i, cut) in cuts.iter().enumerate() {
        let r = c.take(Stage::Load, load_limit(clearing, &cleared, input, std::slice::from_ref(cut))?).map_err(|e| e.of(&format!("row {}", i + 1)))?;
        all = Some(match all {
            None => r,
            Some(a) => LimitReading {
                step: a.step,
                worst: a.worst.max(r.worst),
                worst_at: if r.worst > a.worst { r.worst_at } else { a.worst_at },
                reads: a.reads.saturating_add(r.reads),
                exempt: [a.exempt, r.exempt].concat(),
                resolution: a.resolution.max(r.resolution),
            },
        });
        if !cleared.add(cut) {
            return Err(bad().into());
        }
    }
    all.ok_or_else(|| bad().into())
}

/// The cuts as the link stage reads them: the flat circle, then each ring or row.
fn link_cuts(circle: &Cut, fill: &Fill) -> Result<Vec<Cut>, Refusal> {
    let mut out = vec![circle.clone()];
    match fill {
        Fill::Rings(g) => {
            for r in g.rings() {
                let pts = r.pts().iter().map(|p| PlanePoint::flat(*p)).collect::<Result<Vec<_>, _>>()?;
                out.push(Cut::new(Curve::new(pts, None, true, r.level(), Family::Ring)?, None)?);
            }
        }
        Fill::Rows(g) => {
            for r in g.rows() {
                let pts = vec![PlanePoint::flat(r.from())?, PlanePoint::flat(r.to())?];
                out.push(Cut::new(Curve::new(pts, None, false, r.index(), Family::Row)?, None)?);
            }
        }
    }
    Ok(out)
}

/// The hop from the flat circle to the first cut and from each cut to the
/// next, by the link stage. The lifts are counted in one note.
pub(super) fn link_all(clearing: &KernelRegion, circle: &Cut, fill: &Fill, policy: LinkPolicy, c: &mut Carry) -> Result<Vec<Hop>, PocketRefusal> {
    let cuts = link_cuts(circle, fill)?;
    let (mut tally, mut hops, mut stays) = (LinkTally::default(), Vec::new(), Vec::<Vec<Point2>>::new());
    for i in 1..cuts.len() {
        let level = Level::new(&cuts[..i], &cuts[i..]).with_links(&stays);
        let hop = LinkStage.link(&cuts[i - 1], &cuts[i], clearing, level, policy, &mut tally);
        if let Hop::Stay(p) = &hop {
            stays.push(p.points());
        }
        hops.push(hop);
    }
    if tally.lifts() > 0 {
        let why = tally.by_reason().iter().map(|(r, n)| format!("{n} x {r}")).collect::<Vec<_>>().join("; ");
        c.note(Note::new(Stage::Link, format!("{} of {} hop(s) lift: {why}", tally.lifts(), hops.len()))?);
    }
    Ok(hops)
}

/// The region that the rings swept: the tool-centre area, which the ring at level 0 bounds.
pub(super) fn swept_of_rings(g: &LimitedRings) -> Result<Region, Refusal> {
    let loops = g.rings().iter().filter(|r| r.level() == 0).map(|r| Loop::new(r.pts().to_vec()).map_err(|_| bad())).collect::<Result<Vec<_>, _>>()?;
    Region::new(loops).map_err(|_| bad())
}

/// The fit (8) of the lead in, the lap and the lead out of each finish lap.
pub(super) fn fit_laps(fin: &Finish, c: &mut Carry) -> Result<Vec<LapArcs>, PocketRefusal> {
    let flat = |pts: &[Point2]| pts.iter().map(|q| (*q, 0.0)).collect::<Vec<_>>();
    let mut arcs = Vec::with_capacity(fin.laps.len());
    for (k, lap) in fin.laps.iter().enumerate() {
        let mut fit = |run: &[(Point2, f64)], what: &str| {
            fit_round(run)
                .map_err(PocketRefusal::from)
                .and_then(|v| c.take(Stage::Fit, v))
                .map_err(|e| e.of(&format!("the fit of {what} of finish lap {}", k + 1)))
        };
        let lead_in = fit(&flat(lap.lead_in()), "the lead in")?;
        let round = fit(&flat(lap.lap()), "the lap")?;
        let lead_out = fit(lap.lead_out(), "the lead out")?;
        arcs.push(LapArcs { lead_in, lap: round, lead_out });
    }
    Ok(arcs)
}
