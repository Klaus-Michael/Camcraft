//! Circular under the V2 path planner (#4888): the job's inputs for
//! `machining2d::circular_v2`, built from the operation's parameters and the
//! job values that `generate` resolved, each option that the V2 planner does
//! not honour refused by name, and the mark that holds the post.
//! Provenance: our own design record `docs/decisions/4888-v2-circular.md`.

use crate::cl::Toolpath;
use crate::geo2d::{Loop, Point2, Region};
use crate::links::Links;
use crate::machining2d::{self, Band, CircularParams, CircularV2Job, GenError, V2_CIRCULAR};
use crate::operation::OpParams;
use crate::operation::circle_fit::circle_of_region;
use crate::operation::drill_prior::PriorCell;
use crate::operation::heights::ResolvedHeights;
use crate::operation::material::req_z;
use crate::operation::planner_choice::{JobPlanner, V2_EXPERIMENTAL};
use crate::operation::top_stock::LevelStock;
use crate::stock_sim::{Columns, region_top};
use crate::tools::{Tool, ToolKind};

/// What `generate` hands the V2 Circular arm: its own locals, borrowed or copied.
pub(in crate::operation::generate) struct Gen<'a> {
    pub d: f64,
    pub hl: ResolvedHeights,
    /// The links with the values of the job over them: `approach.stock_top` is the top of the stock ANYWHERE.
    pub links: Links,
    pub tool: &'a Tool,
    pub framed: bool,
    pub yawed: bool,
    pub planner: &'a JobPlanner,
    pub avoid: bool,
    /// Faces, edges or loops are picked: the hole is the circle through them, not the typed one.
    pub picked: bool,
    pub unit: crate::units::Unit,
    pub aabb: Option<(crate::geometry::Point3, crate::geometry::Point3)>,
    pub stack: Vec<crate::verify::SteelBand>,
    pub fixtures: &'a [crate::fixture::FixtureBox],
    pub names: &'a [String],
    pub unread: &'a [String],
}

fn refuse(what: &str) -> GenError {
    GenError::Invalid(format!("{V2_CIRCULAR} {what} (turn DEBUGGING V2 PATHS off for the old planner)"))
}

/// The parameters of the kernel from the ones of the operation. The heights, the circle, the tool and the links are
/// values of the job.
fn of_params(params: &OpParams, circle: (Point2, f64), d: f64, links: Links, hl: &ResolvedHeights) -> Result<CircularParams, GenError> {
    let OpParams::Circular {
        center: _, radius: _, vault, pass_start, stepover, stock_to_leave, clearance_z: _, retract_z: _, top_z: _, bottom_z: _, stepdown, feed, plunge_feed, climb, entry, helix_radius, links: _,
        tilt: _, picks: _,
    } = params
    else {
        return Err(GenError::Invalid("the V2 Circular planner was called for a different operation kind".to_string()));
    };
    Ok(CircularParams {
        center: circle.0,
        radius: circle.1,
        bottom_z: req_z(hl.bottom, "Bottom of Part Z")?,
        top_z: req_z(hl.top, "Top of Part Z")?,
        tool_diameter: d,
        stock_to_leave: *stock_to_leave,
        stepover: *stepover,
        stepdown: *stepdown,
        clearance_z: hl.clearance,
        retract_z: hl.retract,
        feed: *feed,
        plunge_feed: *plunge_feed,
        climb: *climb,
        vault: *vault,
        pass_start: *pass_start,
        entry: *entry,
        helix_radius: *helix_radius,
        links,
    })
}

/// A setting that this arm refuses by itself: the ones that the kernel's parameters do not hold.
fn setting_refusal(params: &OpParams) -> Option<&'static str> {
    match params {
        OpParams::Circular { tilt: Some(_), .. } => Some("does not plan a tilted 3+2 setup yet"),
        OpParams::Circular { picks, .. } if !picks.is_empty() => Some("does not plan start or exit picks yet: it starts near the centre"),
        _ => None,
    }
}

/// True when V2 refuses no setting of this Circular by itself, so a V2 path of it can exist: the stamp (#8181) reads
/// it. A refused setting keeps the old path current under V2.
pub(in crate::operation) fn settings_planned(params: &OpParams) -> bool {
    let OpParams::Circular { mut links, .. } = *params else { return false };
    links.approach.stock_top = None; // a value of the job, not a setting
    let hl = ResolvedHeights { clearance: 1.0, top: Some(0.0), bottom: Some(0.0), face_top: None, retract: None };
    setting_refusal(params).is_none() && of_params(params, (Point2::new(0.0, 0.0), 1.0), 1.0, links, &hl).is_ok_and(|p| machining2d::circular_v2_settings(&p))
}

/// Each setting, tool or job value that V2 does not plan, refused by name before any region is made.
fn check(params: &OpParams, g: &Gen<'_>) -> Result<(), GenError> {
    let swept = g.tool.indexable.as_ref().map_or(g.tool.diameter, |f| f.max_diameter);
    let refusals = [
        (g.framed, "does not plan a tilted 3+2 setup yet"),
        (g.yawed, "does not plan a rotated WCS yet"),
        (g.planner.sketch, "does not plan a DXF sketch source yet"),
        (g.planner.boundary, "does not plan Boundary settings yet"),
        (g.avoid, "does not plan to route around 'Do not touch' items yet"),
        (g.tool.kind != ToolKind::EndMill || g.tool.corner_r > 0.0, "needs an end mill with a flat bottom"),
        ((swept - g.tool.diameter).abs() > 1e-6 || (g.d - g.tool.diameter).abs() > 1e-6, "has a tool whose diameter does not agree with its swept outline: set the diameter of the body to its swept diameter"),
        (!g.unread.is_empty(), "cannot read the steel of a tagged fixture (its box is not known): fix the fixture"),
        (g.aabb.is_none(), "cannot read the bottom of the stock"),
        (g.links.approach.stock_top.is_none(), "needs the top of the stock, and none is known"),
    ];
    match setting_refusal(params).or_else(|| refusals.into_iter().find(|(yes, _)| *yes).map(|(_, what)| what)) {
        Some(what) => Err(refuse(what)),
        None => Ok(()),
    }
}

/// The flute as far as its edge cuts, and all that stands above it. An indexable body cuts only as far as the maximum
/// depth of its inserts: the rest of its flute is a band of its own.
fn bands_of(g: &Gen<'_>) -> (Option<Band>, Vec<Band>) {
    let (mut flute, mut bands, _) = super::face::steel_of(&g.stack, &[], &[], [&[], &[]], 0.0);
    if let (Some(f), Some(facts)) = (&mut flute, &g.tool.indexable)
        && facts.apmx < f.hi
    {
        bands.push(Band { name: "body".into(), lo: facts.apmx, ..f.clone() });
        f.hi = facts.apmx;
    }
    (flute, bands)
}

/// The highest that the stock can stand in the box of `reach` round `c` at the start of the operation. An operation ahead
/// lowers it only by its SURE cut: a grid that bounds each cell from above, the one that the laws of the verifier read
/// before they let a rapid or a shank pass. Where that grid gives no answer (a doubt about the program ahead, a stock with
/// no exact shape, a cell with no verdict) the top of the whole stock stands. A part that stands in the box is never cut.
fn standing(ls: &LevelStock<'_>, prior: &mut PriorCell, raw: f64, c: Point2, reach: f64) -> f64 {
    if !(ls.upright && ls.boxed && ls.analytic && ls.doubt.is_none() && prior.has_ahead()) {
        return raw;
    }
    let ring = [(-reach, -reach), (reach, -reach), (reach, reach), (-reach, reach)].iter().map(|(x, y)| Point2::new(c.x + x, c.y + y)).collect();
    let Ok(area) = Loop::new(ring).and_then(|l| Region::new(vec![l])) else { return raw };
    let over = |grid: Option<&crate::stock_sim::Dexel>| grid.and_then(|d| region_top(&area, &Columns::of_grid(d)));
    let read = over(prior.sure());
    let Some(left) = read.or_else(|| over(prior.setup_sure())) else { return raw };
    // With a stock of its own, the facets are the part's: the highest one whose box meets the reach.
    let part = if ls.declared.is_some() { ls.part } else { &[] };
    let near = |lo: f64, hi: f64, at: f64| lo <= at + reach && hi >= at - reach;
    let span = |a: f64, b: f64, c: f64| (a.min(b).min(c), a.max(b).max(c));
    let meets = |t: &crate::geometry::Triangle| {
        let ((x0, x1), (y0, y1)) = (span(t.a.x, t.b.x, t.c.x), span(t.a.y, t.b.y, t.c.y));
        near(x0, x1, c.x) && near(y0, y1, c.y)
    };
    let part = part.iter().filter(|t| meets(t)).map(|t| t.a.z.max(t.b.z).max(t.c.z)).fold(f64::NEG_INFINITY, f64::max);
    raw.min(left.max(part))
}

/// The machined area and the V2 path of one Circular job. `region` gives the area after each refusal of the job. The
/// ladder starts at the stock that the operations ahead left over the hole (`ls`, as the old arm reads it, and the plan
/// that is made again is the V2 plan). That read may only lower a feed: the first rapid and each band above the flute
/// are held to `standing`, the highest that the stock can stand where they reach. The top
/// that the ladder used is put back into `stock_top`.
pub(in crate::operation::generate) fn plan(
    params: &OpParams,
    g: Gen<'_>,
    (ls, prior, stock_top): (&LevelStock<'_>, &mut PriorCell, &mut Option<f64>),
    region: impl FnOnce() -> Result<Region, GenError>,
) -> Result<(Region, Toolpath), GenError> {
    check(params, &g)?;
    let OpParams::Circular { center, radius, .. } = params else {
        return Err(GenError::Invalid("the V2 Circular planner was called for a different operation kind".to_string()));
    };
    let area = region()?;
    let circle = if g.picked { circle_of_region(&area, g.unit)? } else { (*center, *radius) };
    let mut p = of_params(params, circle, g.d, g.links, &g.hl)?;
    let raw = p.links.approach.stock_top;
    let (flute, bands) = bands_of(&g);
    // The fixtures only: a box of each facet of a round wall would reach into the hole that it bounds. The part is
    // judged by the shared laws, as on the old planner.
    let (_, _, obstacles) = super::face::steel_of(&[], g.fixtures, g.names, [&[], &[]], f64::NEG_INFINITY);
    let raw_top = raw.unwrap_or(f64::INFINITY);
    let rc = p.radius - p.stock_to_leave - 0.5 * g.d;
    let mut stands = |r: f64| if rc + r > 0.0 { standing(ls, prior, raw_top, p.center, rc + r) } else { raw_top };
    let hole_top = stands(0.5 * g.d);
    let beside: Vec<f64> = bands.iter().map(|b| stands(b.r)).collect();
    let job = CircularV2Job { raw_top, hole_top, beside: &beside, stock_bottom: g.aabb.map_or(f64::INFINITY, |(lo, _)| lo.z), flute, bands: &bands, obstacles: &obstacles };
    let first = machining2d::circular_v2(&p, &job)?;
    let mut notes = Vec::new();
    let again = ls.reread(
        prior,
        &mut notes,
        raw,
        &first,
        |top, _| {
            p.links.approach.stock_top = top;
            machining2d::circular_v2(&p, &job)
        },
        |path| path,
    )?;
    let mut path = match again {
        Some(path) => {
            *stock_top = p.links.approach.stock_top;
            path
        }
        None => first,
    };
    path.notes.extend(notes);
    path.notes.push(format!("{V2_EXPERIMENTAL} the path kernel planned this Circular; it can be shown and simulated, and it cannot be posted"));
    Ok((area, path))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::operation::OpType;
    use crate::verify::{FixturePart, SteelBand};

    fn tool() -> Tool {
        crate::tools::catalog().into_iter().find(|(n, _)| *n == "EM-1000-4FL").map(|(_, t)| t).expect("catalog")
    }

    fn job<'a>(tool: &'a Tool, planner: &'a JobPlanner) -> Gen<'a> {
        let mut links = Links::PLANAR;
        links.approach.stock_top = Some(20.0);
        let at = |z: f64| crate::geometry::Point3::new(0.0, 0.0, z);
        Gen {
            d: 10.0,
            hl: ResolvedHeights { clearance: 40.0, top: Some(20.0), bottom: Some(0.0), face_top: None, retract: None },
            links,
            tool,
            framed: false,
            yawed: false,
            planner,
            avoid: false,
            picked: false,
            unit: crate::units::Unit::default(),
            aabb: Some((at(0.0), at(20.0))),
            stack: vec![SteelBand { part: FixturePart::Shank, lo: 22.0, hi: 62.0, r: 5.0 }, SteelBand { part: FixturePart::Flute, lo: 0.0, hi: 22.0, r: 5.0 }],
            fixtures: &[],
            names: &[],
            unread: &[],
        }
    }

    fn seed() -> OpParams {
        crate::operation::seed_params(OpType::Circular.ordinal())
    }

    fn why(params: &OpParams, g: &Gen<'_>) -> String {
        let e = check(params, g).expect_err("V2 refuses").to_string();
        assert!(e.contains(V2_CIRCULAR) && e.contains("turn DEBUGGING V2 PATHS off for the old planner"), "{e}");
        e
    }

    #[test]
    fn each_job_value_that_v2_does_not_plan_is_refused_by_name() {
        let (t, planner) = (tool(), JobPlanner::default());
        assert!(check(&seed(), &job(&t, &planner)).is_ok());
        type Edit = for<'a> fn(&mut Gen<'a>);
        let cases: [(&str, Edit); 7] = [
            ("tilted 3+2", |g| g.framed = true),
            ("rotated WCS", |g| g.yawed = true),
            ("Do not touch", |g| g.avoid = true),
            ("bottom of the stock", |g| g.aabb = None),
            ("top of the stock", |g| g.links.approach.stock_top = None),
            ("does not agree with its swept outline", |g| g.d = 9.0),
            ("cannot read the steel", |g| g.unread = &UNREAD),
        ];
        static UNREAD: [String; 1] = [String::new()];
        for (words, edit) in cases {
            let mut g = job(&t, &planner);
            edit(&mut g);
            assert!(why(&seed(), &g).contains(words), "{words}");
        }
        for (words, planner) in [("DXF sketch", JobPlanner { sketch: true, ..JobPlanner::default() }), ("Boundary settings", JobPlanner { boundary: true, ..JobPlanner::default() })] {
            assert!(why(&seed(), &job(&t, &planner)).contains(words), "{words}");
        }
    }

    #[test]
    fn a_tool_with_no_flat_bottom_is_refused_by_name() {
        let planner = JobPlanner::default();
        for bad in [Tool { kind: ToolKind::BallNose, corner_r: 5.0, ..tool() }, Tool { kind: ToolKind::BullNose, corner_r: 1.0, ..tool() }, Tool { corner_r: 0.5, ..tool() }] {
            assert!(why(&seed(), &job(&bad, &planner)).contains("flat bottom"));
        }
    }

    #[test]
    fn an_indexable_body_cuts_as_deep_as_its_inserts_and_the_rest_of_its_flute_is_a_band() {
        let facts = camcraft_tools::milling_cutter::IndexableFacts {
            nominal_diameter: 10.0,
            max_diameter: 10.0,
            diameter_basis: camcraft_tools::milling_cutter::DiameterBasis::Nominal,
            lead_angle_deg: Some(90.0),
            apmx: 9.0,
            max_ramp_angle_deg: None,
            insert_grade: None,
            body_material: None,
            occupied_seats: 2,
            engaged_edges_per_insert: 1,
        };
        let (t, planner) = (Tool { indexable: Some(facts), ..tool() }, JobPlanner::default());
        let (flute, bands) = bands_of(&job(&t, &planner));
        assert_eq!(flute.map(|f| f.hi), Some(9.0));
        assert!(bands.iter().any(|b| b.name == "body" && (b.lo, b.hi, b.r) == (9.0, 22.0, 5.0)), "{bands:?}");
        assert_eq!(bands_of(&job(&tool(), &planner)).0.map(|f| f.hi), Some(22.0), "a solid mill cuts with its whole flute");
    }

    #[test]
    fn a_pick_a_tilt_and_a_setting_of_the_kernel_are_not_planned_settings() {
        assert!(settings_planned(&seed()));
        let (t, planner) = (tool(), JobPlanner::default());
        let mut p = seed();
        if let OpParams::Circular { picks, .. } = &mut p {
            picks.start.push(crate::path_picks::PathPick::xy(Point2::new(1.0, 2.0)));
        }
        assert!(why(&p, &job(&t, &planner)).contains("start or exit picks") && !settings_planned(&p));
        let mut p = seed();
        if let OpParams::Circular { vault, .. } = &mut p {
            *vault = true;
        }
        assert!(!settings_planned(&p));
        assert!(!settings_planned(&crate::operation::seed_params(OpType::Pocket.ordinal())));
    }
}
