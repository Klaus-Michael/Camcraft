//! The planner's own laws (Gate map (M11.4 C): covers
//! motion::machining2d::adaptive).

use super::*;

#[test]
fn the_planner_stock_reads_a_side_cut_as_the_yardstick_does() {
    // A channel, then a parallel pass 2 mm beside it: the planner's
    // stock reads the angle the measuring stock's law gives a straight
    // wall at that width on the same rim (`quality::rim_for`).
    let Ok(sq) = Region::square(60.0) else { panic!("square") };
    let Ok(mut ras) = Raster::from_region(&sq, 0.1, 0.0) else { panic!("ras") };
    let rim = crate::quality::rim_for(10.0, 0.1);
    ras.walk(&[Point2::new(5.0, 30.0), Point2::new(55.0, 30.0)], 5.0, rim, 0.625);
    let (deg, at) = ras.walk(&[Point2::new(5.0, 32.0), Point2::new(40.0, 32.0)], 5.0, rim, 0.625);
    let want = crate::load::deg_at_rim(0.2, 10.0, rim);
    assert!((deg - want).abs() < 3.0, "a 2 mm side cut reads {deg} at {at:?}, want {want}");
}

#[test]
fn a_degenerate_spec_is_refused_not_planned() {
    let Ok(sq) = Region::square(30.0) else { panic!("square") };
    let spec = AdaptiveSpec {
        r: 0.0,
        load: 0.1,
        tol: 0.0,
        climb: true,
        seed: Point2::new(15.0, 15.0),
        start: Point2::new(15.0, 15.0),
        bore: 0.0,
        helix_r: 0.0,
        smooth: 1.0,
    };
    assert!(plan(&sq, &sq, &spec).is_err());
}

/// The 60 x 14 slot (1.4 D wide; `dy` wider) as `pocket_hsm` plans it:
/// the center area, what the cutter standing in it can reach, its plan.
fn slot_plan(dy: f64) -> (Region, Region, AdaptivePlan) {
    let pts = vec![Point2::new(0.0, 0.0), Point2::new(60.0, 0.0), Point2::new(60.0, 14.0 + dy), Point2::new(0.0, 14.0 + dy)];
    let (Ok(l), r) = (crate::geo2d::Loop::new(pts), 5.0) else { panic!("loop") };
    let Ok(slot) = Region::new(vec![l]) else { panic!("slot") };
    let (Ok(center), r) = (slot.offset(-r), r) else { panic!("center") };
    let Ok(reach) = center.offset(r) else { panic!("reach") };
    let seed = Point2::new(30.0, 7.0);
    let spec = AdaptiveSpec {
        r,
        load: crate::load::DEFAULT_OPTIMAL_LOAD,
        tol: 0.05,
        climb: true,
        seed,
        start: Point2::new(30.0 - 1.2, 7.0),
        bore: r + 1.2,
        helix_r: 1.2,
        smooth: 2.5,
    };
    let Ok(pl) = plan(&reach, &center, &spec) else { panic!("plan") };
    (center, reach, pl)
}

/// The slot's verdict: cut where it bites, its pieces joined by microlift
/// returns (one join a pass, nine in ten of them lifted), never crossing,
/// the load held - no overload named, the lifted plan not dropped for the
/// bare spiral - and nothing but grid crumbs left.
fn assert_lifted_within_the_load(what: &str, reach: &Region, pl: &AdaptivePlan) {
    assert!(pl.passes.len() > 1 && pl.joins.len() == pl.passes.len(), "{what}: lifted pieces: {:?}", pl.notes);
    assert!(pl.joins.iter().skip(1).filter(|j| j.is_some()).count() * 10 >= 9 * (pl.passes.len() - 1), "{what}: returns lifted: {:?}", pl.notes);
    assert!(first_crossing(&pl.passes).is_none(), "{what}: {:?}", pl.notes);
    assert!(!pl.notes.iter().any(|n| n.contains("exceeds") || n.contains("overload") || n.contains("posted as planned")), "{what}: {:?}", pl.notes);
    assert!(pl.rest < crate::machining2d::pocket_hsm::HSM_REST_MAX * reach.area(), "{what}: rest {} {:?}", pl.rest, pl.notes);
}

/// Round 3: a 60 x 14 slot (1.4 D wide) is no star cell from its middle; it
/// is grown as one ring family - never crossing itself, the load held,
/// nothing but the named corner scallops left. Round 4: cut where it
/// bites, its pieces joined by microlift returns (one join a pass).
#[test]
fn a_channel_is_grown_as_one_spiral_that_never_crosses() {
    budget::PEAK.with(|p| p.set(0));
    let (center, reach, pl) = slot_plan(0.0);
    // Issue #850: it spends ~246 k of the 600 k geometry budget.
    let peak = budget::PEAK.with(|p| p.get());
    assert!(peak > 0 && peak as f64 * 1.9 <= budget::GEOM_MAX as f64, "{peak} vertices");
    assert_lifted_within_the_load("the slot", &reach, &pl);
    // Every point stays in the center area (the walls are never cut).
    let Ok(grown) = center.offset(1e-3) else { panic!("grown") };
    assert!(pl.passes.iter().flatten().all(|&q| grown.contains(q)));
}

/// The slot planned with every ring's opening eroded `inset` mm deeper
/// than it dilates back (`rings::OPEN_INSET`), on a slot `dy` mm wider.
fn perturbed_slot(inset: f64, dy: f64) -> (Region, AdaptivePlan) {
    rings::OPEN_INSET.with(|c| c.set(inset));
    let (_, reach, pl) = slot_plan(dy);
    rings::OPEN_INSET.with(|c| c.set(0.0));
    (reach, pl)
}

/// Issue #982: the slot's verdict does not turn on nanometres. Its twin
/// with every opening 32 nm deeper read 48.0 deg on the lifted plan
/// against the spiral's 47.5 before the fix (a sliver the pieces' longer
/// chords left, one rim sample), which dropped the lifted plan for the
/// bare spiral - and that one falls to Offset rings on the travel law.
/// The twin now decides as the slot does: lifted, the load held.
#[test]
fn the_slot_and_its_32_nm_twin_decide_the_same_way() {
    let (reach, pl) = perturbed_slot(3.2e-5, 0.0);
    assert_lifted_within_the_load("the opening 32 nm deeper", &reach, &pl);
}

fn check_slot_opening(nm: f64) {
    let (reach, pl) = perturbed_slot(nm * 1e-6, 0.0);
    assert_lifted_within_the_load(&format!("the opening {nm} nm deeper"), &reach, &pl);
}

fn check_slot_width(nm: f64) {
    let (reach, pl) = perturbed_slot(0.0, nm * 1e-6);
    assert_lifted_within_the_load(&format!("the slot {nm} nm wider"), &reach, &pl);
}

/// Issue #982's sweep: openings 8 nm to 0.25 um deeper, and the slot
/// itself 8 nm to 0.51 um wider or narrower (split per #3430 so each
/// case runs independently in the heavy lane).
#[test]
#[ignore = "heavy lane: release --ignored (slot opening +180 nm and width -125 nm; twin of _light)"]
fn the_slot_keeps_its_verdict_under_sub_micron_perturbations() {
    check_slot_opening(180.0);
    check_slot_width(-125.0);
}

#[test]
#[ignore = "heavy lane: release --ignored (slot opening +8 nm)"]
fn the_slot_opening_8nm_keeps_its_verdict() { check_slot_opening(8.0); }
#[test]
#[ignore = "heavy lane: release --ignored (slot opening +16 nm)"]
fn the_slot_opening_16nm_keeps_its_verdict() { check_slot_opening(16.0); }
#[test]
#[ignore = "heavy lane: release --ignored (slot opening +24 nm)"]
fn the_slot_opening_24nm_keeps_its_verdict() { check_slot_opening(24.0); }
#[test]
#[ignore = "heavy lane: release --ignored (slot opening +32 nm)"]
fn the_slot_opening_32nm_keeps_its_verdict() { check_slot_opening(32.0); }
#[test]
#[ignore = "heavy lane: release --ignored (slot opening +48 nm)"]
fn the_slot_opening_48nm_keeps_its_verdict() { check_slot_opening(48.0); }
#[test]
#[ignore = "heavy lane: release --ignored (slot opening +62 nm)"]
fn the_slot_opening_62nm_keeps_its_verdict() { check_slot_opening(62.0); }
#[test]
#[ignore = "heavy lane: release --ignored (slot opening +90 nm)"]
fn the_slot_opening_90nm_keeps_its_verdict() { check_slot_opening(90.0); }
#[test]
#[ignore = "heavy lane: release --ignored (slot opening +125 nm)"]
fn the_slot_opening_125nm_keeps_its_verdict() { check_slot_opening(125.0); }
#[test]
#[ignore = "heavy lane: release --ignored (slot opening +250 nm)"]
fn the_slot_opening_250nm_keeps_its_verdict() { check_slot_opening(250.0); }

#[test]
#[ignore = "heavy lane: release --ignored (slot width -250 nm)"]
fn the_slot_width_m250nm_keeps_its_verdict() { check_slot_width(-250.0); }
#[test]
#[ignore = "heavy lane: release --ignored (slot width -62 nm)"]
fn the_slot_width_m62nm_keeps_its_verdict() { check_slot_width(-62.0); }
#[test]
#[ignore = "heavy lane: release --ignored (slot width -32 nm)"]
fn the_slot_width_m32nm_keeps_its_verdict() { check_slot_width(-32.0); }
#[test]
#[ignore = "heavy lane: release --ignored (slot width -8 nm)"]
fn the_slot_width_m8nm_keeps_its_verdict() { check_slot_width(-8.0); }
#[test]
#[ignore = "heavy lane: release --ignored (slot width +8 nm)"]
fn the_slot_width_p8nm_keeps_its_verdict() { check_slot_width(8.0); }
#[test]
#[ignore = "heavy lane: release --ignored (slot width +32 nm)"]
fn the_slot_width_p32nm_keeps_its_verdict() { check_slot_width(32.0); }
#[test]
#[ignore = "heavy lane: release --ignored (slot width +62 nm)"]
fn the_slot_width_p62nm_keeps_its_verdict() { check_slot_width(62.0); }
#[test]
#[ignore = "heavy lane: release --ignored (slot width +250 nm)"]
fn the_slot_width_p250nm_keeps_its_verdict() { check_slot_width(250.0); }
#[test]
#[ignore = "heavy lane: release --ignored (slot width +510 nm)"]
fn the_slot_width_p510nm_keeps_its_verdict() { check_slot_width(510.0); }

/// The light twin of the sweep above (#2569): one row of each kind, both
/// rows that dropped the lifted plan before the #982 fix. It runs at
/// review and merge time (`cargo xtask gate light`). The full sweep keeps
/// the 20 rows; when this twin is red, run the full sweep in release.
#[test]
#[ignore = "light lane: release --ignored (the slot planned 2 times, ~5 s each in release); the full test is the_slot_keeps_its_verdict_under_sub_micron_perturbations"]
fn the_slot_keeps_its_verdict_under_sub_micron_perturbations_light() {
    let (reach, pl) = perturbed_slot(180.0 * 1e-6, 0.0);
    assert_lifted_within_the_load("the opening 180 nm deeper", &reach, &pl);
    let (reach, pl) = perturbed_slot(0.0, -125.0 * 1e-6);
    assert_lifted_within_the_load("the slot -125 nm wider", &reach, &pl);}

/// Issue #4010: the center area the Z 15 level of the user's
/// `Milling-test.step` bore hands the planner after the solidcore bump of
/// PR #3802 (dumped from the 3-D ladder, 328 vertices), with the spec the
/// ladder gives it (D10, helix R2 at the area's kernel spot).
fn bore_z15() -> (Region, Region, AdaptiveSpec) {
    let pts: Vec<Point2> = include_str!("../../../tests/fixtures/bore_z15_center.txt")
        .lines()
        .filter_map(|l| {
            let mut it = l.split_whitespace().map(str::parse::<f64>);
            match (it.next(), it.next()) {
                (Some(Ok(x)), Some(Ok(y))) => Some(Point2::new(x, y)),
                _ => None,
            }
        })
        .collect();
    assert_eq!(pts.len(), 328, "the Z 15 center outline");
    let (Ok(l), r) = (crate::geo2d::Loop::new(pts), 5.0) else { panic!("fixture loop") };
    let Ok(center) = Region::new(vec![l]) else { panic!("fixture region") };
    let Ok(reach) = center.offset(r) else { panic!("reach") };
    let seed = Point2::new(0.0012, 0.0012);
    let spec = AdaptiveSpec {
        r,
        load: crate::load::DEFAULT_OPTIMAL_LOAD,
        tol: crate::machining2d::pocket_hsm::PLAN_TOL,
        climb: true,
        seed,
        start: Point2::new(seed.x - 2.0, seed.y),
        bore: r + 2.0,
        helix_r: 2.0,
        smooth: 2.5,
    };
    (center, reach, spec)
}

/// Issue #4010: the bore's disc is one star cell from its middle. Before
/// the fix, the opening of this outline kept edges one Clipper unit long
/// (1.4e-6 mm) that turned back about the pole. The star law read each as
/// a shadow, so the level went to the growth rings: 1000 mm of feed
/// against the 334 mm of the morph spiral on the same disc.
#[test]
fn the_users_z15_bore_is_one_star_cell() {
    let (center, _, spec) = bore_z15();
    let Ok(cell) = star::star_cell(&center, &spec) else { panic!("star cell") };
    assert!(cell.is_some(), "the bore's disc is a star cell from its middle");
}

/// Issue #7376: control 2 of #4895 - the T pocket in a 100 x 100 square
/// (bar X-50..50 Y20..50, stem X-15..15 Y-50..20; D8 end mill, helix D6,
/// optimal load 0.2) - as the 2-D plane planner hands the star cell its
/// tool-centre area (the pocket inset by the 4 mm tool radius), with the
/// spec `pocket_hsm::choose_entry` builds for it.
fn control2_t_center() -> (Region, AdaptiveSpec) {
    let (r, helix_r) = (4.0, 3.0);
    let outline = vec![
        Point2::new(50.0, 50.0),
        Point2::new(-50.0, 50.0),
        Point2::new(-50.0, 20.0),
        Point2::new(-15.0, 20.0),
        Point2::new(-15.0, -50.0),
        Point2::new(15.0, -50.0),
        Point2::new(15.0, 20.0),
        Point2::new(50.0, 20.0),
    ];
    let Ok(l) = crate::geo2d::Loop::new(outline) else { panic!("the T outline") };
    let Ok(pocket) = Region::new(vec![l]) else { panic!("the T pocket") };
    let Ok(center) = pocket.offset(-r) else { panic!("the T's tool-centre area") };
    // `pocket_hsm::choose_entry`: the kernel spot the morph spiral wants
    // its entry at, with the helix's own radius as the margin.
    let margin = helix_r + 0.02;
    let Ok(pick) = preferred_seed(&center, corner_radius(&center, r), margin) else {
        panic!("the seed search")
    };
    let Some(seed) = pick else { panic!("the T's kernel has no seed") };
    let spec = AdaptiveSpec {
        r,
        load: 0.2,
        tol: crate::machining2d::pocket_hsm::PLAN_TOL,
        climb: true,
        seed,
        start: Point2::new(seed.x - helix_r, seed.y),
        bore: r + helix_r,
        helix_r,
        smooth: r * 0.5,
    };
    (center, spec)
}

/// Issue #7376: the issue read the Offset-ring fallback on this T pocket
/// as `star_cell` returning `None`, and named three steps that could
/// refuse it. The star exists, so none of the three does. The pin holds
/// the deciding value of each:
/// - `wide_enough` at half of 2.8 radii (5.6 mm on this D8) returns
///   `Ok(true)`;
/// - `Star::new` keeps four rows. The last is `rho_c * 1.6^3`. The next
///   ladder radius is still one loop and is not a row;
/// - the closing filter cannot refuse a star that has a row: row 0 is
///   `rho_c * 1.6^0`, so `min_rho == rho_c`.
///
/// The fallback is not that star admission. `plan` on this fixture
/// returns a morph spiral that stops early and leaves most of the reach
/// uncut. The retract-hop sentence is only the first line
/// `adaptive_ordered` prints when that travel has more than eight hops.
/// `docs/decisions/7376-t-pocket-star.md` records the run. The
/// maintainer's decision 4 leaves a spiral that clears the T to #4895
/// milestone a.
#[test]
fn the_control_2_t_pocket_is_a_star_cell() {
    let (center, spec) = control2_t_center();
    let rho_c = corner_radius(&center, spec.r);
    let half = 0.5 * star::STAR_WIDTH_PER_R * spec.r;
    assert!(
        matches!(star::wide_enough(&center, half), Ok(true)),
        "the width law at {half:.2} mm refuses the T's centre area"
    );
    let Ok(cell) = star::star_cell(&center, &spec) else { panic!("star cell") };
    let Some(cell) = cell else {
        panic!(
            "no star cell from the seed ({:.3}, {:.3}): the width law passed, so the rows of `Star::new` refuse it",
            spec.seed.x, spec.seed.y
        )
    };
    assert!(
        (cell.min_rho() - rho_c).abs() < 1e-12,
        "the star's first row stands for {} mm, not the corner radius {rho_c}",
        cell.min_rho()
    );
    // Four rows, not five: a ladder cut to one row stays at `rho_c` and
    // goes red here. The next radius is still a single loop, and it is
    // not a row (its entry orbit does not sit in the kernel).
    let fourth = rho_c * 1.6f64.powi(3);
    assert!(
        (cell.max_rho() - fourth).abs() < 1e-9,
        "the star's last row is {:.6} mm, not the fourth ladder radius {fourth:.6}",
        cell.max_rho()
    );
    let fifth = rho_c * 1.6f64.powi(4);
    let Ok(opened) = center.offset(-fifth).and_then(|e| e.offset(fifth)) else {
        panic!("the fifth ladder opening at {fifth:.4} mm")
    };
    assert_eq!(opened.loops().len(), 1, "the fifth ladder opening at {fifth:.4} mm is not one loop");
    let Ok(alone) = star::Star::new(&center, spec.seed, &[fifth], (spec.seed, star::orbit_radius(&spec))) else {
        panic!("the fifth ladder radius {fifth:.4} mm")
    };
    assert!(alone.is_none(), "the fifth ladder radius {fifth:.4} mm is a row, so the star grew past four");
    // The rows carry the whole T, not a sliver of it: from the seed the
    // bar's ends are 46 mm out, the stem's floor 77 mm down, the bar's
    // top 15 mm up.
    assert!(
        cell.reach() > 70.0 && cell.shortest() > 13.0,
        "the star's rays run {:.2} to {:.2} mm about the seed ({:.3}, {:.3}), not out to the T's walls",
        cell.shortest(),
        cell.reach(),
        spec.seed.x,
        spec.seed.y
    );
}

/// Issue #4010: the Z 15 bore level plans the short morph spiral, as the
/// other levels of the same disc do (334 mm of feed), not the growth
/// rings' 1000 mm.
#[test]
fn the_users_z15_bore_plans_the_short_spiral() {
    let (center, reach, spec) = bore_z15();
    let Ok(pl) = plan(&reach, &center, &spec) else { panic!("plan") };
    let len: f64 = pl.passes.iter().flat_map(|w| w.windows(2)).map(|s| (s[1].x - s[0].x).hypot(s[1].y - s[0].y)).sum();
    assert!(len < 500.0, "the bore's walk is {len:.2} mm: {:?}", pl.notes);
    assert!(first_crossing(&pl.passes).is_none(), "{:?}", pl.notes);
    assert!(pl.rest < crate::machining2d::pocket_hsm::HSM_REST_MAX * reach.area(), "rest {} {:?}", pl.rest, pl.notes);
}
