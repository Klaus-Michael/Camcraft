//! A tabbed plasma contour under the lead plan (#4585 over #4586): each
//! stretch between two tabs enters through the door of each closed
//! contour, so it gets the edge-start refusals, the edge-start lead and
//! the lead override that the same contour gets with no tab.
//!
//! Provenance: our own tests over our own fixtures.

use super::*;
use crate::cl::{ContourRole, Toolpath};
use crate::path_picks::{PathPick, PathPicks};
use crate::sheet::tabs::{AutoTabs, SheetTabs, TabOverride};

fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Loop {
    Loop::new(vec![Point2::new(x0, y0), Point2::new(x1, y0), Point2::new(x1, y1), Point2::new(x0, y1)]).unwrap()
}

fn circle(cx: f64, cy: f64, r: f64) -> Loop {
    Loop::new(
        (0..96)
            .map(|k| {
                let t = std::f64::consts::TAU * f64::from(k) / 96.0;
                Point2::new(cx + r * t.cos(), cy + r * t.sin())
            })
            .collect(),
    )
    .unwrap()
}

fn params(tabs: Option<SheetTabs>, leads: LeadPlan) -> PlasmaParams {
    PlasmaParams {
        kerf: 1.5,
        control_comp: false,
        reversed: false,
        lead_in: 4.0,
        lead_out: 3.0,
        small_hole_dia: SMALL_HOLE_DIA,
        small_hole_feed: SMALL_HOLE_FEED,
        overburn: 2.0,
        thickness: 6.0,
        feed: Some(2500.0),
        clearance_z: 10.0,
        cut_z: 0.0,
        pierce_height: None,
        cut_height: None,
        pierce_delay: None,
        model_excess: 0.0,
        file_tolerance: false,
        rules: PathRules::default(),
        tabs,
        leads,
        finish: Default::default(),
    }
}

fn auto(n: u32) -> Option<SheetTabs> {
    Some(SheetTabs { width: 4.0, auto: Some(AutoTabs::Count(n)), ..SheetTabs::default() })
}

fn edge() -> LeadPlan {
    LeadPlan { edge_start: true, ..Default::default() }
}

fn sheet() -> Region {
    Region::new(vec![rect(-10.0, -15.0, 150.0, 100.0)]).unwrap()
}

fn cut(loops: &[Loop], p: &PlasmaParams, plate: Option<&Region>) -> Result<Toolpath, GenError> {
    let part = Region::new(loops.to_vec()).unwrap();
    plasma_profile_on_plate(loops, &[], &part, p, &PathPicks::default(), plate)
}

fn refusal(r: Result<Toolpath, GenError>) -> String {
    r.expect_err("the cut must be refused").to_string()
}

fn xy(p: crate::geometry::Point3) -> Point2 {
    Point2::new(p.x, p.y)
}

fn gap(a: Point2, b: Point2) -> f64 {
    (a.x - b.x).hypot(a.y - b.y)
}

/// Each torch span of the outer contour: the pierce, the length of the
/// lead-in, the length of the lead-out, and the cosine of the angle
/// between the lead-in and the first move of the ride.
fn outer_leads(path: &Toolpath) -> Vec<(Point2, f64, f64, f64)> {
    let rec = path.plasma.as_ref().unwrap();
    rec.torches
        .iter()
        .filter(|t| t.role == ContourRole::Outer)
        .map(|t| {
            let (pierce, s, next) = (xy(path.moves[t.on - 1].to), xy(path.moves[t.on].to), xy(path.moves[t.on + 1].to));
            let out = &path.moves[t.off];
            let (l_in, l_ride) = (gap(pierce, s), gap(s, next));
            let cos = ((s.x - pierce.x) * (next.x - s.x) + (s.y - pierce.y) * (next.y - s.y)) / (l_in * l_ride);
            (pierce, l_in, gap(xy(out.from), xy(out.to)), cos)
        })
        .collect()
}

#[test]
fn a_tabbed_contour_gets_the_edge_start_refusals_of_an_untabbed_one() {
    let slab = vec![rect(0.0, 0.0, 100.0, 60.0)];
    let plate = sheet();
    // No plate outline: the two cuts are refused in the same words.
    for tabs in [None, auto(4)] {
        let why = refusal(cut(&slab, &params(tabs, edge()), None));
        assert!(why.contains("contour C0: an edge start needs the outline of the plate"), "{why}");
    }
    // A hole: no edge start reaches it, with tabs on it or with none.
    let holed = vec![rect(0.0, 0.0, 100.0, 60.0), circle(30.0, 30.0, 20.0)];
    let on_hole = TabOverride { near: Point2::new(50.0, 30.0), auto: Some(AutoTabs::Count(2)) };
    let hole_tabs = SheetTabs { width: 4.0, overrides: vec![on_hole], ..SheetTabs::default() };
    for tabs in [None, Some(hole_tabs)] {
        let why = refusal(cut(&holed, &params(tabs, edge()), Some(&plate)));
        assert!(why.contains("contour C0 is a hole - an edge start cannot reach it"), "{why}");
    }
    // A part inside the window of a frame: each path from the plate edge
    // crosses the frame. The tabbed cut names the stretch that is blocked.
    let island = vec![rect(40.0, 40.0, 60.0, 60.0)];
    let framed = Region::new(vec![rect(0.0, 0.0, 100.0, 100.0), rect(20.0, 20.0, 80.0, 80.0), rect(40.0, 40.0, 60.0, 60.0)]).unwrap();
    for (tabs, named) in [(None, "contour C0: the edge start"), (auto(2), "contour C0 stretch 1: the edge start")] {
        let r = plasma_profile_on_plate(&island, &[], &framed, &params(tabs, edge()), &PathPicks::default(), Some(&plate));
        let why = refusal(r);
        assert!(why.contains(named) && why.contains("finds no clear straight path from the plate edge"), "{why}");
    }
}

#[test]
fn each_stretch_of_a_tabbed_contour_starts_off_the_plate_under_an_edge_start() {
    let slab = vec![rect(0.0, 0.0, 100.0, 60.0)];
    let plate = sheet();
    // With no tab: one torch span, its pierce off the plate.
    let plain = cut(&slab, &params(None, edge()), Some(&plate)).unwrap();
    let leads = outer_leads(&plain);
    assert!(leads.len() == 1 && !plate.contains(leads[0].0), "{leads:?}");
    // With four tabs: four spans, and no one of them pierces the plate.
    let path = cut(&slab, &params(auto(4), edge()), Some(&plate)).unwrap();
    let leads = outer_leads(&path);
    assert_eq!(leads.len(), 4, "{leads:?}");
    for (pierce, l_in, ..) in &leads {
        assert!(!plate.contains(*pierce), "the pierce {pierce:?} of a stretch stands on the plate");
        assert!(*l_in > 9.0, "the lead-in of {l_in:.3} mm does not come from the plate edge");
    }
    assert!(path.plasma.as_ref().unwrap().edge_start, "the plasma record states the edge start");
    assert!(path.notes.iter().any(|n| n.contains("starts each of its 4 stretch(es) off the plate edge")), "{:?}", path.notes);
    // The same tabs with no edge start pierce on the plate, beside the cut.
    let pierced = cut(&slab, &params(auto(4), LeadPlan::default()), Some(&plate)).unwrap();
    assert!(outer_leads(&pierced).iter().all(|(pierce, ..)| plate.contains(*pierce)));
}

#[test]
fn a_tabbed_contour_takes_the_lead_override_of_an_untabbed_one() {
    let slab = vec![rect(0.0, 0.0, 100.0, 60.0)];
    let own = ContourLead { contour: 1, style_in: Some(LeadStyle::Perpendicular), style_out: Some(LeadStyle::Perpendicular), lead_in: Some(2.0), lead_out: Some(1.0), ..Default::default() };
    let plan = LeadPlan { contours: vec![own.clone()], ..Default::default() };
    // The override gives each cut a 2 mm lead-in and a 1 mm lead-out:
    // one time on the contour with no tab, one time for each stretch.
    for (tabs, spans) in [(None, 1), (auto(4), 4)] {
        let leads = outer_leads(&cut(&slab, &params(tabs, plan.clone()), None).unwrap());
        assert_eq!(leads.len(), spans);
        for (_, l_in, l_out, cos) in &leads {
            assert!((l_in - 2.0).abs() < 1e-6 && (l_out - 1.0).abs() < 1e-6 && cos.abs() < 1e-6, "lead-in {l_in}, lead-out {l_out}, cosine {cos}");
        }
    }
    // With no override, the stretches keep the leads of the operation.
    for (_, l_in, l_out, _) in outer_leads(&cut(&slab, &params(auto(4), LeadPlan::default()), None).unwrap()) {
        assert!((l_in - 4.0).abs() < 1e-6 && (l_out - 3.0).abs() < 1e-6, "lead-in {l_in}, lead-out {l_out}");
    }
    // A tangent lead would run over the tab: it is laid square to the
    // cut at its own length, and the path says so.
    let tangent = ContourLead { style_in: Some(LeadStyle::Tangent), style_out: Some(LeadStyle::Tangent), ..own };
    let path = cut(&slab, &params(auto(4), LeadPlan { contours: vec![tangent], ..Default::default() }), None).unwrap();
    for (_, l_in, _, cos) in outer_leads(&path) {
        assert!((l_in - 2.0).abs() < 1e-6 && cos.abs() < 1e-6, "lead-in {l_in}, cosine {cos}");
    }
    assert!(path.notes.iter().any(|n| n.contains("contour C0 (tabbed) is led in and out square to the cut")), "{:?}", path.notes);
    // An override with no room is refused by name on the two cuts: a
    // 320 mm lead-in inside a Ø40 hole (each shorter try ends 40 mm from
    // its start, in the part beyond the hole).
    let holed = vec![rect(0.0, 0.0, 100.0, 60.0), circle(30.0, 30.0, 20.0)];
    let long = ContourLead { contour: 2, style_in: Some(LeadStyle::Perpendicular), lead_in: Some(320.0), ..Default::default() };
    let plan = LeadPlan { contours: vec![long], ..Default::default() };
    let on_hole = TabOverride { near: Point2::new(50.0, 30.0), auto: Some(AutoTabs::Count(2)) };
    let hole_tabs = SheetTabs { width: 4.0, overrides: vec![on_hole], ..SheetTabs::default() };
    let why = refusal(cut(&holed, &params(None, plan.clone()), None));
    assert!(why.contains("contour C0: the lead-in finds no room beside the part"), "{why}");
    let why = refusal(cut(&holed, &params(Some(hole_tabs), plan), None));
    assert!(why.contains("contour C0 stretch 1: the lead-in beside a tab finds no room"), "{why}");
}

/// The bridge law walks out past the longest lead that the cut lays. A
/// 10 mm lead-in of the right square (its own override) points at the
/// tab of the left square. It ends 9.25 mm from the left part - past the
/// reach that the 4 mm lead of the operation gives - and is refused.
#[test]
fn the_bridge_law_reaches_past_a_lead_override_longer_than_the_leads_of_the_operation() {
    let loops = vec![rect(0.0, 0.0, 40.0, 40.0), rect(60.0, 0.0, 100.0, 40.0)];
    let part = Region::new(loops.clone()).unwrap();
    let tabs = Some(SheetTabs { count: 1, width: 4.0, at: vec![Point2::new(40.0, 20.0)], ..SheetTabs::default() });
    let picks = PathPicks { start: vec![PathPick::xy(Point2::new(60.0, 20.0))], exit: Vec::new(), tabs: Vec::new() };
    let with = |lead_in: Option<f64>| {
        let own = ContourLead { contour: 2, style_in: Some(LeadStyle::Perpendicular), lead_in, ..Default::default() };
        let p = params(tabs.clone(), LeadPlan { contours: vec![own], ..Default::default() });
        plasma_profile_on_plate(&loops, &[], &part, &p, &picks, None).map(|_| ()).map_err(|e| e.to_string())
    };
    assert_eq!(with(None), Ok(()), "the 4 mm lead of the operation stays clear of the bridge");
    let why = with(Some(10.0)).unwrap_err();
    assert!(why.contains("tab 1 holds nothing") && why.contains("cuts through its bridge"), "{why}");
}
