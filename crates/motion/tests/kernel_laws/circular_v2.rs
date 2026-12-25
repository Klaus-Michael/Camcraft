//! #4888: Circular on the path kernel, read by the independent measure
//! (`circular_measure`, built from the emitted moves only): the smallest and
//! the largest holes, each entry, the wall and the floor with an allowance,
//! deep holes against the shank and the holder, and the seeded job beside
//! the old planner.
//!
//! Gate map (#4888): covers camcraft_motion::machining2d::{circular_v2,
//! circular_v2_path, circular_v2_check}.
//! Provenance: our own tests; the numbers are worked out in the plan of the issue.

use super::circular_measure::{Job, Patch, Report, measure};
use camcraft_cl::cl::Toolpath;
use camcraft_cl::geo2d::{Point2, Region};
use camcraft_motion::entry::Entry3D;
use camcraft_motion::links::Links;
use camcraft_motion::machining2d::{Band, CircularParams, CircularV2Job, PassStart, circular, circular_v2};

/// The tool of a case: its diameter, then the shank and the holder as (from, to, radius) over the tip.
#[derive(Clone, Copy)]
struct Tool {
    d: f64,
    flute: f64,
    shank: (f64, f64),
    holder: f64,
    centre: bool,
}

/// The bands of the catalog mills of 6 and 10 mm, and a shoulder mill of 50 mm.
const D6: Tool = Tool { d: 6.0, flute: 15.0, shank: (40.0, 4.0), holder: 22.0, centre: true };
const D10: Tool = Tool { d: 10.0, flute: 22.0, shank: (40.0, 5.0), holder: 22.0, centre: true };
const D20: Tool = Tool { d: 20.0, flute: 38.0, shank: (50.0, 10.0), holder: 22.0, centre: true };
const D50: Tool = Tool { d: 50.0, flute: 15.0, shank: (45.0, 11.0), holder: 22.0, centre: false };

#[derive(Clone)]
struct Case {
    tool: Tool,
    p: CircularParams,
    raw_top: f64,
    bottom: f64,
    patches: Vec<Patch>,
    contact: f64,
    slot: f64,
}

/// A hole of radius `radius` about X12.5 Y-8.25 from Z`depth` to Z0 in a block round it.
fn case(tool: Tool, radius: f64, depth: f64) -> Case {
    let mut links = Links::PLANAR;
    (links.approach.stock_top, links.approach.center_cutting) = (Some(depth), tool.centre);
    let p = CircularParams {
        center: Point2::new(12.5, -8.25),
        radius,
        bottom_z: 0.0,
        top_z: depth,
        tool_diameter: tool.d,
        stock_to_leave: 0.0,
        stepover: 3.0,
        stepdown: 5.0,
        clearance_z: depth + 15.0,
        retract_z: None,
        feed: 800.0,
        plunge_feed: 200.0,
        climb: true,
        vault: false,
        pass_start: PassStart::Auto,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        links,
    };
    Case { tool, p, raw_top: depth, bottom: 0.0, patches: Vec::new(), contact: 125.0, slot: 3.0 }
}

impl Case {
    fn with(mut self, edit: impl Fn(&mut CircularParams)) -> Self {
        edit(&mut self.p);
        self
    }
    fn helix(self, radius: f64) -> Self {
        self.with(|p| (p.entry, p.helix_radius) = (Entry3D::Helix, radius))
    }
    fn bands(&self) -> Vec<(f64, f64, f64)> {
        let t = self.tool;
        let shank = t.flute + t.shank.0;
        vec![(0.0, t.flute, 0.5 * t.d), (t.flute, shank, t.shank.1), (shank, shank + 60.0, t.holder)]
    }
    fn plan(&self) -> Result<Toolpath, String> {
        let bands: Vec<Band> = self.bands().iter().zip(["flute", "shank", "holder"]).map(|(b, n)| Band { name: n.into(), lo: b.0, hi: b.1, r: b.2 }).collect();
        let job = CircularV2Job { raw_top: self.raw_top, hole_top: self.raw_top, beside: &[], stock_bottom: self.bottom, flute: bands.first().cloned(), bands: &bands[1..], obstacles: &[] };
        circular_v2(&self.p, &job).map_err(|e| e.to_string())
    }
    fn job(&self) -> Job {
        let (p, half) = (&self.p, self.p.radius + 30.0);
        Job {
            c: [p.center.x, p.center.y],
            bore: p.radius,
            leave: p.stock_to_leave,
            r: 0.5 * p.tool_diameter,
            stock: [p.center.x - half, p.center.y - half, p.center.x + half, p.center.y + half],
            top: self.raw_top,
            bottom: self.bottom,
            patches: self.patches.clone(),
            floor: p.bottom_z,
            stepdown: p.stepdown,
            feed: p.feed,
            plunge_feed: p.plunge_feed,
            clearance: p.clearance_z,
            climb: p.climb,
            plunge_r: if p.entry == Entry3D::Plunge { 0.5 * p.tool_diameter } else { 0.0 },
            helix_deg: p.links.ramp_angle,
            slot_mm: self.slot,
            contact: self.contact,
            // Up to 0.3 mm of room there is no ring: the wall circle takes what the entry leaves, 0.307 mm at most.
            wall_stock: if p.radius - p.stock_to_leave - 0.5 * p.tool_diameter <= 0.3 + 1e-9 { 0.31 } else { 0.2f64.min(p.stepover) },
            jaws: Vec::new(),
            bands: self.bands(),
        }
    }
    /// The path and its measure, clean by the measure.
    fn clean(&self, name: &str) -> (Toolpath, Report) {
        let path = self.plan().unwrap_or_else(|e| panic!("{name}: refused: {e}"));
        let j = self.job();
        let r = measure(&path.moves, &j);
        eprintln!("V2 | {name} | {}", r.line());
        assert_eq!(r.problems(&j), Vec::<&str>::new(), "{name}: {}", r.line());
        (path, r)
    }
    fn refused(&self, words: &str) {
        let why = self.plan().map(|_| ()).expect_err(words);
        assert!(why.contains(words) && why.contains("turn DEBUGGING V2 PATHS off"), "{words}: {why}");
    }
}

/// Jobs 1 and 2: a hole that is almost the tool.
#[test]
fn a_hole_almost_as_small_as_the_tool_is_cut_exactly_and_the_tool_itself_is_refused() {
    let small = Case { slot: 1.0, contact: 180.0, ..case(D6, 3.05, 10.0) };
    let (path, _) = small.clean("1: D6 in 6.1");
    assert!(path.moves.iter().filter(|m| m.arc.is_some()).count() == 2 * 4);
    case(D6, 3.0, 10.0).refused("Use Drill or Bore");
    case(D6, 3.04, 10.0).refused("Use Drill or Bore");
    Case { slot: 2.0, contact: 180.0, ..case(D6, 3.3, 10.0) }.clean("the end of the short form");
    Case { slot: 2.0, contact: 180.0, ..case(D6, 3.31, 10.0) }.clean("the smallest hole with a ring");
}

/// Job 3: a helix that is exactly as wide as the ring, and one that is 0.01 mm too wide.
#[test]
fn a_helix_of_exactly_the_room_is_flown_and_a_wider_one_names_the_largest() {
    let (_, r) = Case { contact: 180.0, ..case(D6, 4.2, 10.0).helix(1.0) }.clean("3: D6 in 8.4, helix 1.0");
    assert!((r.steepest - 3.0).abs() < 0.02, "{}", r.line());
    case(D6, 4.19, 10.0).helix(1.0).refused("the largest that fits this hole is 0.990 mm");
}

/// The seeded job with a mill of 10 mm (job 5) and with one of 6 mm where its shank stays above the stock.
#[test]
fn the_seeded_hole_has_no_mark_and_no_slot_and_the_old_path_has_both() {
    let ten = case(D10, 25.0, 20.0);
    let long = Case { tool: Tool { flute: 25.0, ..D6 }, ..case(D6, 25.0, 20.0) };
    let six = Case { bottom: 8.0, ..case(D6, 25.0, 20.0).with(|p| p.bottom_z = 8.0) };
    for (name, c) in [("5: D10 R25", ten), ("6: D6 R25, 12 deep", six), ("default: D6 R25, 20 deep, a longer flute", long)] {
        let (path, r) = c.clean(name);
        let old = circular(&Region::empty(), &c.p).unwrap_or_else(|e| panic!("{e}"));
        let was = measure(&old.moves, &c.job());
        eprintln!("old | {name} | {:?} {}", was.problems(&c.job()), was.line());
        assert_eq!(r.levels, was.levels);
        let ring = std::f64::consts::TAU * c.job().rc();
        assert!(was.wall_breaks == r.levels.len() && was.slot_mm > 0.9 * ring && r.slot_mm < 2.0, "{} then {}", was.slot_mm, r.slot_mm);
        assert_eq!(r.lifts, r.levels.len(), "{name}: one lift for each level");
        // A rapid goes down to 2 mm over the material: only those 2 mm and the bite are fed.
        assert!((r.down_mm - (c.p.top_z - c.p.bottom_z) - 2.0 * r.levels.len() as f64).abs() < 1e-6, "{name}: fed down {}", r.down_mm);
        // With the 10 mm mill the old rings are linked at depth and the two paths compare; with the 6 mm mill the old
        // planner lifts between all rings (8 for each level).
        assert!(if c.tool.d > 6.0 { r.depth_mm < 1.15 * was.depth_mm } else { was.lifts == 8 * r.lifts }, "at depth {} against {}, lifts {}", r.depth_mm, was.depth_mm, was.lifts);
        let turns = (r.blocks / r.levels.len() - 10) / 2;
        assert!(r.blocks <= r.levels.len() * (2 * turns + 12) && path.moves.len() == r.blocks);
    }
}

/// Jobs 4, 7 and 8: the shank, the holder and the flute against the wall.
#[test]
fn a_deep_hole_is_refused_where_the_shank_or_the_holder_would_stand_in_the_wall() {
    case(D6, 25.0, 22.0).refused("at Z7.000: the shank (Ø8.0) is 1.000 mm too wide for the hole, from Z22.000 up");
    // The measure sees the same collision: the old path of that job strikes the wall with its shank.
    let c = case(D6, 25.0, 22.0);
    let old = measure(&circular(&Region::empty(), &c.p).unwrap_or_else(|e| panic!("{e}")).moves, &c.job());
    assert!(old.band_in_stock > 0 && old.problems(&c.job()).contains(&"band"), "{}", old.line());
    case(D10, 25.0, 60.0).clean("7: D10, 60 deep");
    case(D10, 25.0, 64.0).refused("at Z0.000: the holder (Ø44.0)");
    case(D6, 25.0, 20.0).with(|p| p.stepdown = 16.0).refused("deeper than the flute (15.000 mm)");
}

/// Job 9: a tool that does not cut at its centre.
#[test]
fn a_shoulder_mill_takes_a_helix_that_leaves_no_core_and_no_dead_centre() {
    let c = case(D50, 120.0, 10.0).with(|p| p.stepover = 20.0);
    c.refused("does not cut at its centre. Set Entry to Helix");
    c.clone().helix(5.0).refused("needs a radius of 12.500 mm or more");
    c.clone().helix(25.1).refused("a core stays standing");
    let (_, r) = c.helix(13.0).clean("9: D50 in 240, helix 13");
    assert_eq!(r.slot_mm, 0.0, "a helix leaves no slot");
}

/// Jobs 10 and 11: small first turns, and a small step.
#[test]
fn small_first_turns_and_small_steps_are_planned_as_arcs() {
    let (_, r) = case(D20, 40.0, 10.0).helix(1.0).with(|p| p.stepover = 2.0).clean("10: D20, step 2, helix 1");
    assert_eq!(r.lines, 0);
    let (_, r) = Case { contact: 180.0, ..case(D6, 6.0, 10.0).with(|p| p.stepover = 0.3) }.clean("11: D6, step 0.3, room 3");
    assert_eq!(r.lines, 0);
}

/// Jobs 13, 14, 21, 24 and 26.
#[test]
fn the_wall_the_floor_the_first_bite_and_the_hand_are_as_the_job_says() {
    let (_, r) = Case { bottom: 0.0, ..case(D10, 25.0, 20.0).with(|p| (p.stock_to_leave, p.bottom_z) = (0.3, 8.2)) }.clean("13: wall 0.3, floor 8.2");
    assert_eq!(r.levels, vec![15.0, 10.0, 8.2]);
    case(D10, 25.0, 20.0).with(|p| p.bottom_z = -0.5).refused("under the bottom of the stock (Z0.000)");
    // The stock stands 12 mm over Top Z: the ladder starts at the stock, so no bite is over the stepdown.
    let high = Case { raw_top: 22.0, ..case(D10, 25.0, 20.0).with(|p| (p.top_z, p.links.approach.stock_top, p.clearance_z) = (10.0, Some(22.0), 40.0)) };
    let (_, r) = high.clean("21: 12 mm over Top Z");
    assert_eq!(r.levels, vec![17.0, 12.0, 7.0, 2.0, 0.0]);
    let equal = case(D10, 25.0, 17.0).with(|p| p.links.approach.equal_steps = true);
    assert_eq!(equal.clean("equal steps").1.levels, vec![12.75, 8.5, 4.25, 0.0]);
    case(D10, 25.0, 20.0).with(|p| p.climb = false).clean("24: conventional");
    case(D10, 25.0, 20.0).helix(3.0).with(|p| p.climb = false).clean("conventional with a helix");
    let quick = std::time::Instant::now();
    case(D10, 1000.0, 20.0).with(|p| (p.stepover, p.stepdown) = (0.1, 0.05)).refused("too much work");
    assert!(quick.elapsed().as_millis() < 200, "a refusal by the work bound allocates nothing");
}

/// Job 18 by numbers: the block was faced to 14.9 over the hole only, and a rib stands at 22 beside it.
#[test]
fn a_rib_beside_a_faced_hole_is_read_at_its_own_height() {
    let faced = |tool: Tool, raw: f64| {
        let c = case(tool, 25.0, 14.9).with(|p| p.clearance_z = 40.0);
        let r = c.p.radius + 1.0;
        Case { raw_top: raw, patches: vec![Patch::Disc([c.p.center.x, c.p.center.y, r], 14.9)], ..c }
    };
    // The shank of the 6 mm mill starts 15 mm up: with the block at 14.9 it is free, with the rib at 22 it is not.
    Case { patches: Vec::new(), ..faced(D6, 14.9) }.clean("18: the block at 14.9");
    case(D6, 25.0, 15.0).refused("the shank (Ø8.0)");
    faced(D6, 22.0).refused("the shank (Ø8.0) is 1.000 mm too wide for the hole");
    // The same path flown beside the rib is seen by the measure: the rib is at R26 and the shank reaches R26.
    let near = Case { patches: vec![Patch::Disc([12.5, -8.25, 25.5], 14.9)], ..faced(D6, 22.0) };
    let blind = Case { raw_top: 14.9, ..near.clone() };
    let hit = measure(&blind.plan().unwrap_or_else(|e| panic!("{e}")).moves, &near.job());
    assert!(hit.band_in_stock > 0, "{}", hit.line());
    let (_, r) = faced(D10, 22.0).clean("18: D10 beside the rib");
    assert!(r.levels.len() == 3 && (r.levels[0] - 9.9).abs() < 1e-9, "the ladder starts at the faced floor: {:?}", r.levels);
}

/// Job 20: a hole of 10 mm was drilled at the centre first: the same path, and less load.
#[test]
fn a_drilled_centre_changes_nothing_but_the_load() {
    let c = case(D10, 25.0, 20.0);
    let drilled = Case { patches: vec![Patch::Disc([c.p.center.x, c.p.center.y, 5.0], 0.0)], ..c.clone() };
    let (a, solid) = c.clean("solid");
    let (b, open) = drilled.clean("20: drilled first");
    assert_eq!(a.moves, b.moves);
    assert!(open.contact_first <= solid.contact_first && open.slot_mm <= solid.slot_mm);
}
