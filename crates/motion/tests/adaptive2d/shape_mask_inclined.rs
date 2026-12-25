//! Self-tests of the second number of the shape mask (#3581): the lateral width and the
//! angle of a ramp, a helix and a plunge, on synthetic paths whose answer is known.
//! Gate map: covers camcraft_motion::machining2d (adaptive, pocket, pocket_hsm, slots, slot_ends, trochoid_slot).
//! Provenance: our own synthetic paths; no vendor material consulted.

use crate::common;

use std::fs;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;

use camcraft_motion::cl::{MoveKind, PathBuilder, Toolpath};
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::geometry::Point3;
use common::shape_mask::{CutDepth, InclinedCut, MaskSpec, ShapeMask, StartStock};

const D: f64 = 6.0;
const CELL: f64 = 0.25;
/// One cell and a half: the raster slack every width law of the helper carries.
const SLACK: f64 = 1.5 * CELL;

fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Region {
    let pts = vec![Point2::new(x0, y0), Point2::new(x1, y0), Point2::new(x1, y1), Point2::new(x0, y1)];
    Region::new(vec![Loop::new(pts).expect("loop")]).expect("region")
}

/// A path from a rapid above `start`: a plunge-kind drop to its Z, then feeds.
fn feeds(start: (f64, f64, f64), to: &[(f64, f64, f64)]) -> Toolpath {
    let mut b = PathBuilder::approached(Point3::new(start.0, start.1, 5.0));
    b.push(MoveKind::Plunge, Point3::new(start.0, start.1, start.2), Some(200.0));
    for &(x, y, z) in to {
        b.push(MoveKind::Feed, Point3::new(x, y, z), Some(600.0));
    }
    b.finish()
}

/// One evaluated mask and its own diagnostics directory, removed with it.
struct Case {
    mask: ShapeMask,
    dir: PathBuf,
}

impl std::ops::Deref for Case {
    type Target = ShapeMask;
    fn deref(&self) -> &ShapeMask {
        &self.mask
    }
}

impl Drop for Case {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

fn evaluate(name: &str, expected: &Region, path: &Toolpath, stock: StartStock<'_>) -> Case {
    let dir = common::png::default_diff_dir();
    let spec = MaskSpec {
        name,
        expected,
        path,
        tool_diameter: D,
        cell: CELL,
        depth: CutDepth::AtOrBelow(-4.0),
        diff_dir: Some(&dir),
    };
    Case { mask: ShapeMask::evaluate_on(&spec, stock).expect("evaluate"), dir }
}

fn top() -> StartStock<'static> {
    StartStock { top_z: Some(0.0), precleared: None }
}

/// Whether the inclined law refuses the mask at `max_width`, with the full width
/// allowed up to `angle` degrees (`None`: for no move).
fn refused(mask: &ShapeMask, max_width: f64, angle: Option<f64>) -> bool {
    catch_unwind(AssertUnwindSafe(|| mask.assert_inclined_engagement(max_width, angle))).is_err()
}

fn worst(mask: &ShapeMask) -> InclinedCut {
    mask.metrics().worst_inclined.expect("an inclined cut in stock")
}

/// A ramp into solid stock cuts the full tool width at its own angle, and the
/// planar number does not see it. The law refuses it unless the stated angle
/// allowance reaches the ramp's angle.
#[test]
fn a_ramp_into_solid_stock_reads_the_full_width_at_its_angle() {
    let path = feeds((-7.0, 0.0, 0.0), &[(7.0, 0.0, -4.0)]);
    let mask = evaluate("inclined_ramp_solid", &rect(-12.0, -5.0, 12.0, 5.0), &path, top());
    let got = worst(&mask);
    let angle = (4.0f64 / 14.0).atan().to_degrees();
    assert!((got.width - D).abs() <= SLACK, "ramp width {got:?}");
    assert!((got.angle_deg - angle).abs() < 1e-9, "ramp angle {got:?}, want {angle}");
    assert_eq!(mask.metrics().max_cut_width, 0.0, "a ramp is not on the planar number");
    assert!(refused(&mask, 1.5, None), "no allowance: a full-width ramp is refused");
    assert!(refused(&mask, 1.5, Some(angle - 0.01)), "an allowance under the ramp's angle");
    assert!(!refused(&mask, 1.5, Some(angle)), "the allowance at the ramp's own angle");
    assert!(!refused(&mask, D, None), "a limit of the full width");
}

/// The same ramp along a slot already cut to the ramp's floor meets no stock:
/// the stock map is in path order. Cut to a level above the floor only, the slot
/// does not hide the ramp below that level. (The rim meter looks 0.75 cell ahead
/// of the disc, so the ramp ends short of the slot's end wall.)
#[test]
fn a_ramp_inside_an_already_cut_slot_reads_no_width() {
    let stock = rect(-12.0, -5.0, 12.0, 5.0);
    let slot_then_ramp = |slot_z: f64| {
        feeds((-9.0, 0.0, slot_z), &[(9.0, 0.0, slot_z), (9.0, 0.0, 0.0), (-7.0, 0.0, 0.0), (7.0, 0.0, -4.0)])
    };
    let open = evaluate("inclined_ramp_in_slot", &stock, &slot_then_ramp(-4.0), top());
    let ramp = open.inclined_cuts().iter().filter(|c| c.angle_deg < 89.0).collect::<Vec<_>>();
    assert!(!ramp.is_empty(), "the ramp is measured");
    // The slot's walls at the disc's sides read as a rub under the raster slack.
    assert!(ramp.iter().all(|c| c.width <= SLACK), "a ramp in the open slot: {ramp:?}");
    // The first drop into solid stock is the one wide move of this path.
    let wide = open.inclined_cuts().iter().filter(|c| c.width > SLACK).collect::<Vec<_>>();
    assert!(wide.len() == 1 && wide[0].angle_deg == 90.0 && wide[0].move_index == 1, "{wide:?}");
    let shallow = evaluate("inclined_ramp_under_slot", &stock, &slot_then_ramp(-2.0), top());
    let under = shallow.inclined_cuts().iter().find(|c| c.angle_deg < 89.0).expect("the ramp");
    // Open down to the slot's floor at -2, the full width from the first step below it.
    assert!((under.width - D).abs() <= SLACK && under.z < -2.0 && under.z > -2.2, "under the slot: {under:?}");
    // Ramp first, slot after: the order is the path's, the ramp cuts solid stock.
    let first = feeds((-7.0, 0.0, 0.0), &[(7.0, 0.0, -4.0), (-7.0, 0.0, -4.0)]);
    let solid = evaluate("inclined_ramp_before_slot", &stock, &first, top());
    assert!((worst(&solid).width - D).abs() <= SLACK);
}

/// A non-planar move lowers the stock map before the next one is measured: a ramp down, then a
/// steeper climb back over it, reads the full width going down and only the
/// slot's walls coming up (the ramp left the stock there below the climb's
/// every height). A climb at the ramp's own slope would meet the sliver its
/// lead leaves at the turn, so it is at 45 deg.
#[test]
fn a_climb_back_along_a_ramp_reads_no_width() {
    let path = feeds((-7.0, 0.0, 0.0), &[(7.0, 0.0, -4.0), (3.0, 0.0, 0.0)]);
    let mask = evaluate("inclined_ramp_and_climb", &rect(-12.0, -5.0, 12.0, 5.0), &path, top());
    let down = mask.inclined_cuts().iter().filter(|c| c.move_index == 2).map(|c| c.width).fold(0.0, f64::max);
    let up: Vec<&InclinedCut> = mask.inclined_cuts().iter().filter(|c| c.move_index == 3).collect();
    assert!((down - D).abs() <= SLACK, "the ramp down: {down}");
    assert!(!up.is_empty() && up.iter().all(|c| c.width <= SLACK), "the climb back: {up:?}");
}

/// A helix into solid stock cuts the full width on each turn (the turn above
/// cleared only to its own height) and reads its true lead angle.
#[test]
fn a_helix_into_solid_stock_reads_the_full_width_at_its_lead_angle() {
    let (radius, pitch) = (2.0, 1.0);
    let mut b = PathBuilder::approached(Point3::new(radius, 0.0, 0.0));
    let center = Point2::new(0.0, 0.0);
    for half in 1..=8 {
        let x = if half % 2 == 1 { -radius } else { radius };
        b.push_arc(MoveKind::Feed, Point3::new(x, 0.0, -0.5 * pitch * f64::from(half)), Some(600.0), center, true);
    }
    let mask = evaluate("inclined_helix_solid", &rect(-8.0, -8.0, 8.0, 8.0), &b.finish(), top());
    let lead = (pitch / (std::f64::consts::TAU * radius)).atan().to_degrees();
    let got = worst(&mask);
    assert!((got.width - D).abs() <= SLACK, "helix width {got:?}");
    assert!((got.angle_deg - lead).abs() < 1e-6, "helix angle {got:?}, want {lead}");
    let last_turn = mask.inclined_cuts().iter().filter(|c| c.z < -3.0).map(|c| c.width).fold(0.0, f64::max);
    assert!((last_turn - D).abs() <= SLACK, "the last turn still cuts the full width: {last_turn}");
    assert!(refused(&mask, 1.5, None), "no allowance: a full-width helix is refused");
    assert!(refused(&mask, 1.5, Some(lead - 0.01)));
    assert!(!refused(&mask, 1.5, Some(lead)));
    // The same helix in a bore already open to the floor meets nothing.
    let bore = rect(-5.5, -5.5, 5.5, 5.5);
    let widest = |m: &ShapeMask| m.inclined_cuts().iter().map(|c| c.width).fold(0.0, f64::max);
    let mut again = PathBuilder::approached(Point3::new(radius, 0.0, 0.0));
    for half in 1..=8 {
        let x = if half % 2 == 1 { -radius } else { radius };
        again.push_arc(MoveKind::Feed, Point3::new(x, 0.0, -0.5 * pitch * f64::from(half)), Some(600.0), center, true);
    }
    let stock = StartStock { top_z: Some(0.0), precleared: Some((&bore, -4.0)) };
    let open = evaluate("inclined_helix_bore", &rect(-8.0, -8.0, 8.0, 8.0), &again.finish(), stock);
    assert_eq!(widest(&open), 0.0, "a helix in an open bore");
}

/// A plunge reads 90 degrees and the width of the stock under its disc: the
/// diameter in solid stock, the overlap beside a straight edge, nothing in a
/// bore open to its depth. Above the stock top it cuts nothing; with no top
/// stated, the stock stands at every height.
#[test]
fn a_plunge_reads_the_stock_under_its_disc() {
    let stock = rect(-8.0, -8.0, 8.0, 8.0);
    let drop = |x: f64| feeds((x, 0.0, -4.0), &[]);
    let solid = evaluate("inclined_plunge_solid", &stock, &drop(0.0), top());
    let got = worst(&solid);
    assert!(got.angle_deg == 90.0 && (got.width - D).abs() <= SLACK, "plunge in solid {got:?}");
    assert_eq!(solid.inclined_cuts().len(), 1, "one drop, one reading");
    assert!(refused(&solid, 1.5, Some(45.0)), "a plunge is steeper than any ramp allowance");
    // The tool centre 2 mm outside the edge at x = 8: 1 mm of the disc is over stock.
    let edge = evaluate("inclined_plunge_edge", &stock, &drop(10.0), top());
    assert!((worst(&edge).width - 1.0).abs() <= SLACK, "plunge beside an edge {:?}", worst(&edge));
    let bore = rect(-3.5, -3.5, 3.5, 3.5);
    let deep = StartStock { top_z: Some(0.0), precleared: Some((&bore, -4.0)) };
    let open = evaluate("inclined_plunge_bore", &stock, &drop(0.0), deep);
    assert_eq!(open.metrics().worst_inclined, None, "a plunge in a bore open to its depth");
    let short = StartStock { top_z: Some(0.0), precleared: Some((&bore, -3.0)) };
    assert!((worst(&evaluate("inclined_plunge_short_bore", &stock, &drop(0.0), short)).width - D).abs() <= SLACK);
    // The drop to the stock top: air with the top stated, solid stock without.
    let to_top = feeds((0.0, 0.0, 0.0), &[]);
    assert_eq!(evaluate("inclined_air", &stock, &to_top, top()).metrics().worst_inclined, None);
    let no_top = evaluate("inclined_no_top", &stock, &to_top, StartStock::default());
    assert!((worst(&no_top).width - D).abs() <= SLACK, "no stated top: stock at every height");
}

/// A level move that is not of kind Feed is not on the planar number: it reads
/// on the second one at 0 degrees, and no angle allowance covers a level cut.
#[test]
fn a_level_plunge_feed_in_solid_stock_is_never_covered_by_the_allowance() {
    let mut b = PathBuilder::approached(Point3::new(-7.0, 0.0, 5.0));
    b.push(MoveKind::Plunge, Point3::new(-7.0, 0.0, -4.0), Some(200.0));
    b.push(MoveKind::Plunge, Point3::new(7.0, 0.0, -4.0), Some(200.0));
    let bore = rect(-10.5, -3.5, -3.5, 3.5);
    let stock = StartStock { top_z: Some(0.0), precleared: Some((&bore, -4.0)) };
    let mask = evaluate("inclined_level_plunge", &rect(-12.0, -5.0, 12.0, 5.0), &b.finish(), stock);
    let got = worst(&mask);
    assert!(got.angle_deg == 0.0 && (got.width - D).abs() <= SLACK, "level plunge feed {got:?}");
    assert_eq!(mask.metrics().max_cut_width, 0.0);
    assert!(refused(&mask, 1.5, Some(45.0)) && refused(&mask, 1.5, None));
}
