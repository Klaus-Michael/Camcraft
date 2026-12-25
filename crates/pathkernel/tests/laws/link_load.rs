//! The load read of the stay-down links (#4272): the load stage reads each
//! stay-down link of the finished plan with the engagement law and names
//! each link place above the limit; a full-width place has its own reason.
//! The cases are the four K4 cases (`order_link.rs`), each from Inside and
//! from Outside. The full-width places are checked against the stock of
//! the case with exact area geometry (not the raster of the stage): the
//! band just ahead of the tool front is uncut stock on its whole width.
//! The negative pins: a mutated plan without its approach names nothing, a
//! link reading above the limit with no record is refused (law 6), and a
//! tool radius that is not a number is refused.

use camcraft_pathkernel::link::Hop;
use camcraft_pathkernel::load::{LINK_FULL_WIDTH, LINK_OVER, LinkLoad, LoadStage, PLAN_TOL, Reading, UNNAMED_OVERLOAD};
use camcraft_pathkernel::order::StartSide;
use camcraft_pathkernel::plan::{Plan, Step};
use camcraft_pathkernel::{Loop, Point2, Region, Verdict};

use super::guide_kit::circle;
use super::kit::{Case, Run, dist, plan_cuts, poly, poly_dist, run};
use super::order_link::{cases, kernel};

const R: f64 = 4.0;
/// The load limit of the read: the ring step of the K4 cases over the
/// tool diameter (2 / 8).
const LIMIT: f64 = 0.25;
/// The width (mm) of the band ahead of the tool front that the area check
/// reads.
const BAND: f64 = 0.5;

fn read(r: &Run, c: &Case) -> (LinkLoad, Vec<String>) {
    let v = LoadStage::new(LIMIT).unwrap().read_links(&r.plan, &r.region, c.reader.as_ref(), R).unwrap();
    let Verdict::Done { out, notes, .. } = v else { panic!("the link read is done") };
    (out, notes.iter().map(|n| n.text().to_string()).collect())
}

/// The stay-down links of a plan, each with the cuts made before it.
fn stays(plan: &Plan) -> Vec<(Vec<Point2>, Vec<Vec<Point2>>)> {
    let (mut made, mut out) = (Vec::new(), Vec::new());
    for s in plan.steps() {
        match s {
            Step::Cut(c) => {
                let mut line = poly(c.curve());
                if c.curve().closed() {
                    line.push(line[0]);
                }
                made.push(line);
            }
            Step::Link(Hop::Stay(path)) => out.push((path.points(), made.clone())),
            _ => {}
        }
    }
    out
}

/// The share of the band ahead of the tool front at `at` (the tool moves
/// along `d`) that is stock which no cut of `made` has cleared.
fn front_share(stock: &Region, made: &[Vec<Point2>], at: Point2, d: Point2) -> f64 {
    let disc = |r: f64| Region::new(vec![Loop::new(circle(at.x, at.y, r, 256)).unwrap()]).unwrap();
    // The front half plane, as a box ahead of the centre.
    let (n, far) = (Point2::new(-d.y, d.x), 4.0 * R);
    let corner = |a: f64, b: f64| Point2::new(at.x + a * d.x + b * n.x, at.y + a * d.y + b * n.y);
    let ahead = Region::new(vec![Loop::new(vec![corner(0.0, -far), corner(far, -far), corner(far, far), corner(0.0, far)]).unwrap()]).unwrap();
    let band = disc(R + BAND).difference(&disc(R)).unwrap().intersect(&ahead).unwrap();
    let cleared = if made.is_empty() { Region::empty() } else { Region::sweep(made, R).unwrap() };
    band.intersect(stock).unwrap().difference(&cleared).unwrap().area() / band.area()
}

/// For each case and side: [link readings, link places above the limit,
/// full-width link places]. Measured. A link from one ring to the next
/// steps over by the ring step within the swath of the ring just cut: it
/// cuts, and reads above the limit (the worst 0.991 in the disc pocket,
/// under full width). Where a band is cut from Outside, a link comes in to
/// the next piece with the approach from the air (#4254), whose disc cuts
/// the swath of that piece; on the dog bone one approach arrives at full
/// width, at (-2.397, 24.999) on the top stock edge. With both #4555
/// (boundary cell marks) and #4615 (8x8 sub-cell clear), the Outside rows
/// of the two "material round it" cases read more places above the limit
/// (disc 197 to 201, dog bone 205 to 213). With #4636 (a sub-cell that a
/// disc only cuts keeps its material), the two Inside rows go from 10 to 11
/// and the disc Outside row from 201 to 202. The full-width approach stays
/// the one place on the dog bone.
const READ: [(&str, [usize; 3], [usize; 3]); 4] = [
    ("disc pocket", [18, 15, 0], [18, 3, 0]),
    ("disc, material round it", [3803, 11, 0], [3893, 202, 0]),
    ("dog bone, material round it", [1365, 11, 0], [1311, 213, 1]),
    ("pocket with an island", [14, 0, 0], [97, 0, 0]),
];

#[test]
fn the_load_stage_reads_the_stay_links_and_names_a_full_width_approach() {
    let mut got = Vec::new();
    for c in cases() {
        let mut rows = Vec::new();
        for side in [StartSide::Inside, StartSide::Outside] {
            let r = run(&kernel(), &c, side).unwrap();
            let (load, notes) = read(&r, &c);
            let links = stays(&r.plan);
            eprintln!("{} {side:?}: {} stay links, {} readings, {} over, notes {notes:?}", c.name, links.len(), load.readings().len(), load.over().len());
            for o in load.over() {
                // Each record is a place of a stay-down link, and is said
                // on the status line with its reason.
                let (path, made) = links.iter().find(|(p, _)| poly_dist(o.at(), p) <= 1e-6).unwrap_or_else(|| panic!("{}: {:?} is on no stay link", c.name, o.at()));
                assert!(o.reason() == LINK_FULL_WIDTH || o.reason() == LINK_OVER, "{}", o.reason());
                assert!(notes.iter().any(|n| n.contains(o.reason())), "{}: {} is not on the status line", c.name, o.reason());
                assert!(o.load() > LIMIT * (1.0 + PLAN_TOL));
                if o.reason() != LINK_FULL_WIDTH {
                    continue;
                }
                // The direction of the link at the place: its segment there.
                let w = path.windows(2).find(|w| poly_dist(o.at(), &[w[0], w[1]]) <= 1e-6).unwrap();
                let len = dist(w[0], w[1]);
                let d = Point2::new((w[1].x - w[0].x) / len, (w[1].y - w[0].y) / len);
                let share = front_share(&c.stock, made, o.at(), d);
                eprintln!("  full width at ({:.3}, {:.3}) load {:.4}: {:.3} of the band ahead is uncut stock", o.at().x, o.at().y, o.load(), share);
                assert!(share > 0.95, "{}: the place named full width at {:?} has uncut stock on {share} of its front", c.name, o.at());
            }
            rows.push([load.readings().len(), load.over().len(), load.full_width().count()]);
        }
        got.push((c.name, rows[0], rows[1]));
    }
    assert_eq!(got, READ.to_vec(), "the load readings of the stay-down links");
}

#[test]
fn a_plan_without_the_approach_names_no_full_width_link() {
    // The dog bone from Outside, cut off before its first link (the entry,
    // the first cut and the exit): the read has no link to read and names
    // nothing.
    let c = cases().remove(2);
    let r = run(&kernel(), &c, StartSide::Outside).unwrap();
    let (load, _) = read(&r, &c);
    assert!(load.full_width().count() > 0, "the plan has a full-width approach");
    let first: Vec<Step> = r.plan.steps().iter().take_while(|s| !matches!(s, Step::Link(_))).cloned().collect();
    let exit = r.plan.steps().last().unwrap().clone();
    let plan = Plan::new(first.into_iter().chain([exit]).collect()).unwrap();
    assert_eq!(plan_cuts(&plan).len(), 1);
    let cut = Run { plan, ..r };
    let (load, notes) = read(&cut, &c);
    assert!(load.readings().is_empty() && load.over().is_empty() && notes.is_empty(), "no link, no reading: {notes:?}");
}

#[test]
fn an_unnamed_link_place_above_the_limit_and_a_bad_radius_are_refused() {
    let hot = vec![Reading::new(Point2::new(0.0, 25.0), 1.0).unwrap()];
    assert_eq!(LinkLoad::new(hot, vec![], LIMIT).unwrap_err().reason(), UNNAMED_OVERLOAD);
    let c = cases().remove(2);
    let r = run(&kernel(), &c, StartSide::Outside).unwrap();
    let stage = LoadStage::new(LIMIT).unwrap();
    for bad in [f64::NAN, 0.0, -4.0] {
        assert!(stage.read_links(&r.plan, &r.region, c.reader.as_ref(), bad).is_err(), "a tool radius of {bad}");
    }
}
