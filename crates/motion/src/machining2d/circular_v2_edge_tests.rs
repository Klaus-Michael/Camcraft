//! Unit tests of the V2 Circular (#4888) at the edges of its numbers: the
//! load reading at each stepover, large holes, plain ladders in millimetres
//! and inches, the heights of the stock, and the texts that say what to do.
//! Provenance: our own tests.

use super::path::{Sizes, Start, Track, sizes, track};
use super::tests::{band, job, made, params, plan};
use super::*;
use crate::links::Links;

/// The load stage reads the track itself. The turns of [`track`] hold the stepover, so no job of the recipe is refused;
/// a track whose turns take 1.2 times the stepover is, at each stepover from the smallest one up to the tool radius, and
/// so is a wall circle that takes more than the stepover.
#[test]
fn the_load_stage_takes_each_stepover_and_refuses_one_that_is_a_fifth_over() {
    let p = params();
    let run = |t: &Track, step: f64, start: Start| {
        let s = Shared::new(&p, start, t.clone(), 20.0, 22.0)?;
        load::load(t, &s.area, 5.0, step, start)
    };
    for step in [0.05, 0.1, 0.2, 0.3, 0.5, 1.0, 2.0, 3.0, 5.0] {
        for start in [Start::Plunge, Start::Helix(2.5)] {
            let (s, good) = made(45.0, 5.0, step, start);
            let read = run(&good, step, start).unwrap_or_else(|e| panic!("{step} {start:?}: {e}")).expect("read");
            assert!(read.widest <= step + read.within + 1e-6, "{step}: {read:?}");
            let turns = ((44.8 - s.r0) / (1.2 * step)).floor();
            let wide = track(Sizes { turns, ..s }, 45.0, 5.0, 10.0);
            assert!(wide.pitch >= 1.2 * step);
            assert!(run(&wide, step, start).map(|_| ()).expect_err("a fifth over").to_string().contains("above the step"), "{step} {start:?}");
        }
    }
    let (s, _) = made(20.0, 5.0, 3.0, Start::Plunge);
    let thick = track(Sizes { ring: Some(16.0), turns: 5.0, ..s }, 20.0, 5.0, 10.0);
    assert!(run(&thick, 3.0, Start::Plunge).map(|_| ()).expect_err("4 mm on the wall").to_string().contains("above the step"));
}

/// Large holes with ordinary stepovers, and the smallest stepover: planned. Under it: refused with the number to use.
#[test]
fn a_large_hole_and_a_small_stepover_are_planned() {
    let one = |d: f64, radius: f64, step: f64, entry: Entry3D| {
        let p = CircularParams { tool_diameter: d, radius, stepover: step, stepdown: 20.0, entry, helix_radius: 0.25 * d, ..params() };
        circular_v2(&p, &CircularV2Job { flute: Some(band("flute", 0.0, 40.0, 0.5 * d)), ..job(&[]) }).map(|_| ()).map_err(|e| e.to_string())
    };
    for (d, radius, step) in [(6.0, 25.0, 0.24), (10.0, 25.0, 0.3), (16.0, 25.0, 0.64), (25.0, 50.0, 1.0), (6.0, 50.0, 0.36), (6.0, 100.0, 1.2), (10.0, 100.0, 0.8), (10.0, 25.0, 0.05), (50.0, 300.0, 10.0)] {
        for entry in [Entry3D::Plunge, Entry3D::Helix] {
            assert_eq!(one(d, radius, step, entry), Ok(()), "D{d} R{radius} step {step} by {entry:?}");
        }
    }
    let why = one(10.0, 25.0, 0.049, Entry3D::Plunge).expect_err("too small");
    assert!(why.contains("use a stepover of at least 0.050 mm"), "{why}");
}

/// The two bounds of the work, each a little over: 2,009 turns on one level, and 202 turns on 105 levels.
#[test]
fn the_bounds_of_the_work_are_where_the_refusal_says() {
    for (radius, step, down, words) in [(206.0, 0.1, 20.0, "2009 turns on 1 levels"), (25.0, 0.0985, 20.0 / 105.0, "202 turns on 105 levels")] {
        let why = plan(&CircularParams { radius, stepover: step, stepdown: down, ..params() }).expect_err(words);
        assert!(why.contains("too much work") && why.contains(words), "{words}: {why}");
    }
}

/// The rapid down ends 2 mm over the material, and the converter reaches that height by another sum. A grid of tops and
/// stepdowns in tenths of a millimetre and in inches: a rounding step between the two leaves no move.
#[test]
fn each_plain_ladder_is_planned_with_each_entry() {
    let mut refused = Vec::new();
    let mut one = |top: f64, down: f64, helix: bool| {
        let mut p = CircularParams { radius: 5.4, top_z: top, stepdown: down, clearance_z: top + 10.0, ..params() };
        p.links.approach.stock_top = Some(top);
        if helix {
            (p.entry, p.helix_radius) = (Entry3D::Helix, 0.2);
        }
        let job = CircularV2Job { raw_top: top, hole_top: top, flute: Some(band("flute", 0.0, 60.0, 5.0)), ..job(&[]) };
        if let Err(e) = circular_v2(&p, &job) {
            refused.push(format!("top {top} stepdown {down}: {e}"));
        }
    };
    for a in (20..=200).step_by(3) {
        for b in 3..=50 {
            one(f64::from(a) * 0.1, f64::from(b) * 0.1, a % 2 == 0 && b > 20);
        }
    }
    for a in 1..=60 {
        for b in 1..=16 {
            one(f64::from(a) / 32.0 * 25.4, f64::from(b) / 64.0 * 25.4, false);
        }
    }
    assert!(refused.is_empty(), "{} are refused: {:?}", refused.len(), refused.first());
}

/// A band is read against the stock that it can reach; the first rapid stops over all that can stand over the hole.
#[test]
fn each_height_of_the_stock_is_read_where_it_counts() {
    let bands = [band("shank", 15.0, 60.0, 6.0), band("holder", 60.0, 90.0, 22.0)];
    let mut p = params();
    (p.top_z, p.links.approach.stock_top, p.clearance_z) = (14.0, Some(14.0), 60.0);
    let run = |hole: f64, beside: &[f64]| circular_v2(&p, &CircularV2Job { raw_top: 22.0, hole_top: hole, beside, ..job(&bands) }).map_err(|e| e.to_string());
    assert!(run(14.0, &[]).expect_err("the raw top").contains("stands up to Z22.000"));
    assert!(run(14.0, &[15.0, 22.0]).expect_err("contact").contains("the shank"));
    let low = |path: &Toolpath| path.moves.iter().filter(|m| m.kind == MoveKind::Rapid && m.to.z < m.from.z).map(|m| m.to.z).fold(f64::NEG_INFINITY, f64::max);
    assert_eq!(low(&run(14.0, &[14.0, 22.0]).expect("free")), 16.0, "the rapid ends 2 mm over the hole");
    assert_eq!(low(&run(17.0, &[14.0, 22.0]).expect("free")), 19.0, "and 2 mm over what can stand there");
    assert_eq!(low(&run(f64::NAN, &[14.0, 22.0]).expect("free")), 24.0, "an unknown height is the raw top");
    assert!(run(14.0, &[f64::NAN, 22.0]).expect_err("unknown").contains("Z22.000"));
}

/// The way off the wall stays under the clearance plane, a helix next to the wall is refused with the largest radius, a
/// helix with too many turns says what to change, and settings with no use are named on the path.
#[test]
fn the_edges_of_the_recipe_say_what_they_do() {
    let flat = CircularParams { tool_diameter: 1.0, radius: 2.914, stepover: 0.4, top_z: 0.169, stepdown: 0.169, clearance_z: 0.17, ..params() };
    let low = CircularParams { links: Links { approach: crate::approach::Approach { stock_top: Some(0.169), ..flat.links.approach }, ..flat.links }, ..flat };
    let path = circular_v2(&low, &CircularV2Job { raw_top: 0.169, hole_top: 0.169, flute: Some(band("flute", 0.0, 3.0, 0.5)), ..job(&[]) }).unwrap_or_else(|e| panic!("{e}"));
    assert!(path.moves.iter().all(|m| m.from.z <= 0.17 && m.to.z <= 0.17));
    let why = sizes("test", 0.198, 1.5, 0.8, Start::Helix(0.191)).expect_err("on the wall").to_string();
    assert!(why.contains("the largest that fits this hole is 0.149 mm"), "{why}");
    let mut slow = CircularParams { entry: Entry3D::Helix, helix_radius: 0.01, ..params() };
    slow.links.ramp_angle = 1.0;
    let why = plan(&slow).expect_err("turns");
    assert!(why.contains("use a larger helix radius or ramp angle"), "{why}");
    let mut idle = params();
    (idle.retract_z, idle.links.max_stay_down) = (Some(25.0), 4.0);
    let path = plan(&idle).expect("planned");
    assert!(path.notes.iter().any(|n| n.contains("Retract Z, the longest stay-down link set and not used")), "{:?}", path.notes);
    assert_eq!(path.moves, plan(&params()).expect("planned").moves);
    assert!(plan(&params()).expect("planned").notes.iter().all(|n| !n.contains("not used")));
}

/// The class of a fault of Face (#8900: a proof with a tolerance under the lattice of the kernel):
/// each inch hole from 3/8 to 4 in, in steps of 1/64 in, at an inch place, is planned and proved: the odd ones by a
/// plunge, the even ones by a helix, and both hands.
#[test]
fn every_inch_hole_is_planned() {
    let bands = [band("shank", 22.0, 62.0, 3.175)];
    let job = CircularV2Job { flute: Some(band("flute", 0.0, 22.0, 3.175)), ..job(&bands) };
    let mut refused = Vec::new();
    for k in 24..=256 {
        let inch = |n: i32| f64::from(n) * 25.4 / 64.0;
        let one = CircularParams { center: Point2::new(inch(k + 7), -inch(3 * k + 1)), radius: 0.5 * inch(k), tool_diameter: 6.35, stepover: 3.0, bottom_z: 20.0 - 0.1875 * 25.4, ..params() };
        let entry = if k % 2 == 1 { Entry3D::Plunge } else { Entry3D::Helix };
        let p = CircularParams { entry, helix_radius: 1.27, climb: k % 4 < 2, ..one };
        if let Err(e) = circular_v2(&p, &job) {
            refused.push(format!("{} mm by {entry:?}: {e}", 2.0 * p.radius));
        }
    }
    assert!(refused.is_empty(), "{} of 233 are refused: {:?}", refused.len(), refused.first());
}
