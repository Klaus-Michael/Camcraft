//! #8136: 3D Pocket Waterline holds its stepover to one tool radius, as
//! the 2D Pocket does. The pocket is the issue's: 40 mm long, 28 to 32 mm
//! wide, 10 mm deep, cut with a 6 mm end mill. What the path leaves is
//! read on the measuring stock, not on the planned step.
//!
//! Gate map (#8136): covers camcraft_motion::machining3d (params),
//! camcraft_motion::quality (rest_area).

use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::geometry::{Point3, Triangle};
use camcraft_motion::machining2d::{GenError, PocketStrategy};
use camcraft_motion::machining3d::{Entry3D, Pocket3DParams, pocket3d};
use camcraft_motion::quality::{QualitySpec, measure, rest_area, stock_for};

const D: f64 = 6.0;
const DEEP: f64 = -10.0;

fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Region {
    let pts = [(x0, y0), (x1, y0), (x1, y1), (x0, y1)].map(|(x, y)| Point2::new(x, y)).to_vec();
    Region::new(vec![Loop::new(pts).unwrap()]).unwrap()
}

/// A 60 x 50 mm block, top at Z 0, with a closed pocket 40 mm by `w`.
fn block(w: f64) -> Vec<Triangle> {
    let (xs, ys) = ([0.0, 10.0, 50.0, 60.0], [0.0, 10.0, 10.0 + w, 50.0]);
    let mut t = Vec::new();
    let mut quad = |q: [(f64, f64, f64); 4]| {
        let v = q.map(|(x, y, z)| Point3::new(x, y, z));
        t.push(Triangle::new(v[0], v[1], v[2]));
        t.push(Triangle::new(v[0], v[2], v[3]));
    };
    for i in 0..3 {
        for j in 0..3 {
            let z = if (i, j) == (1, 1) { DEEP } else { 0.0 };
            let (a, b, c, d) = (xs[i], xs[i + 1], ys[j], ys[j + 1]);
            quad([(a, c, z), (b, c, z), (b, d, z), (a, d, z)]);
            quad([(a, c, -20.0), (a, d, -20.0), (b, d, -20.0), (b, c, -20.0)]);
        }
        let (a, b, c, d) = (xs[i], xs[i + 1], ys[i], ys[i + 1]);
        quad([(a, 0.0, -20.0), (b, 0.0, -20.0), (b, 0.0, 0.0), (a, 0.0, 0.0)]);
        quad([(b, 50.0, -20.0), (a, 50.0, -20.0), (a, 50.0, 0.0), (b, 50.0, 0.0)]);
        quad([(0.0, d, -20.0), (0.0, c, -20.0), (0.0, c, 0.0), (0.0, d, 0.0)]);
        quad([(60.0, c, -20.0), (60.0, d, -20.0), (60.0, d, 0.0), (60.0, c, 0.0)]);
    }
    let (x0, x1, y0, y1) = (xs[1], xs[2], ys[1], ys[2]);
    quad([(x0, y0, DEEP), (x0, y0, 0.0), (x1, y0, 0.0), (x1, y0, DEEP)]);
    quad([(x1, y1, DEEP), (x1, y1, 0.0), (x0, y1, 0.0), (x0, y1, DEEP)]);
    quad([(x0, y1, DEEP), (x0, y1, 0.0), (x0, y0, 0.0), (x0, y0, DEEP)]);
    quad([(x1, y0, DEEP), (x1, y0, 0.0), (x1, y1, 0.0), (x1, y1, DEEP)]);
    t
}

fn params(strategy: PocketStrategy, stepover: f64) -> Pocket3DParams {
    Pocket3DParams {
        pass_start: Default::default(),
        links: camcraft_motion::links::Links::ROUGH3D,
        tool_diameter: D,
        stepover,
        stock_to_leave: 0.0,
        clearance_z: 5.0,
        top_z: 0.0,
        bottom_z: DEEP,
        stepdown: 10.0,
        feed: 500.0,
        plunge_feed: 100.0,
        climb: true,
        strategy,
        retract_z: None,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        optimal_load: 0.25,
    }
}

/// The area (mm^2) standing in the pocket, clear of the corners that the
/// round tool cannot reach, or the refusal.
fn rest(w: f64, strategy: PocketStrategy, stepover: f64) -> Result<f64, String> {
    let path = pocket3d(&block(w), &rect(0.0, 0.0, 60.0, 50.0), &params(strategy, stepover)).map_err(|e| e.to_string())?;
    let pocket = rect(10.0, 10.0, 50.0, 10.0 + w);
    let spec = QualitySpec::new(D);
    let mut dex = stock_for(&pocket, 0.0, DEEP, D, &spec).unwrap();
    measure(&path, &mut dex, &spec).unwrap();
    let reached = pocket.offset(-D * 0.5 - 0.05).unwrap().offset(D * 0.5 - 0.2).unwrap();
    Ok(rest_area(&dex, &reached, DEEP).unwrap())
}

#[test]
fn waterline_refuses_a_stepover_past_one_radius_by_name() {
    for step in [3.001, 4.0, 6.0] {
        let why = rest(30.0, PocketStrategy::Waterline, step).expect_err("posts can stand");
        let want = format!("stepover {step:.3} mm leaves bands the tool cannot reach (at most 3.000 mm for the Waterline strategy");
        assert!(why.contains(&want), "{why}");
    }
    // A 3/16 in tool: the text rounds its limit down, and it is accepted.
    let slab = block(30.0);
    let inch = |s: f64| pocket3d(&slab, &rect(0.0, 0.0, 60.0, 50.0), &Pocket3DParams { tool_diameter: 4.7625, ..params(PocketStrategy::Waterline, s) });
    match inch(2.4) {
        Err(GenError::Invalid(why)) => assert!(why.contains("at most 2.381 mm"), "{why}"),
        other => panic!("2.4 mm must refuse, got {other:?}"),
    }
    assert!(inch(2.381).is_ok());
}

#[test]
fn waterline_at_one_radius_leaves_no_post_in_any_width() {
    for w in [28.0, 29.3, 30.0, 32.0] {
        let left = rest(w, PocketStrategy::Waterline, 3.0).expect("one radius is legal");
        assert!(left < 0.05, "{w} mm wide: {left} mm2 stand");
    }
}

#[test]
fn zigzag_and_auto_keep_the_limit_of_one_diameter() {
    for strategy in [PocketStrategy::Zigzag, PocketStrategy::Auto] {
        let left = rest(30.0, strategy, 6.0).expect("one diameter is legal for rows");
        assert!(left < 0.05, "{strategy:?}: {left} mm2 stand");
        let why = rest(30.0, strategy, 7.0).expect_err("past the diameter");
        assert!(why.contains("stepover 7 mm must be within the tool diameter (6 mm)"), "{why}");
    }
    // Offset rings step by the load and never read the field (#1512).
    assert!(rest(30.0, PocketStrategy::OffsetRings, 25.0).is_ok());
}
