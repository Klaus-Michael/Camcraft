//! The sheet lead plan on the jet and the beam (#5107): the lead styles,
//! the corner start, the edge start off the plate, the lead overrides of
//! single contours, the manual cut sequence and the tabbed rule - each
//! with its named refusal - and the pin that the default plan cuts each
//! earlier file byte for byte (each number read to 1e-9, #6978).
//!
//! Provenance: our own tests over our own fixtures.

use super::compat_fixtures::{cuts, laser_cut, stamp};
use super::*;
use crate::cl::{MoveKind, Toolpath};
use crate::laser::{laser_profile, laser_profile_on_plate, LaserParams};

fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Loop {
    Loop::new(vec![Point2::new(x0, y0), Point2::new(x1, y0), Point2::new(x1, y1), Point2::new(x0, y1)]).unwrap()
}

fn circle(cx: f64, cy: f64, r: f64) -> Loop {
    Loop::new((0..96).map(|k| {
        let t = std::f64::consts::TAU * f64::from(k) / 96.0;
        Point2::new(cx + r * t.cos(), cy + r * t.sin())
    }).collect()).unwrap()
}

fn params() -> WaterjetParams {
    WaterjetParams {
        kerf: 1.0,
        control_comp: false,
        reversed: false,
        lead_shape: LeadShape::Arc,
        lead_in: 3.0,
        lead_out: 2.0,
        open_side: OpenSide::Center,
        tabs: None,
        pierce_time: 1.5,
        abrasive_delay: 0.5,
        linearize: None,
        feed: 300.0,
        clearance_z: 10.0,
        cut_z: 0.0,
        model_excess: 0.0,
        voice: Voice::WATERJET,
        finish: Default::default(),
        leads: LeadPlan::default(),
    }
}

fn planned(leads: LeadPlan) -> WaterjetParams {
    WaterjetParams { leads, ..params() }
}

/// A 100 x 60 part with no hole.
fn slab() -> (Vec<Loop>, Region) {
    let loops = vec![rect(0.0, 0.0, 100.0, 60.0)];
    (loops.clone(), Region::new(loops).unwrap())
}

/// The slab with a Ø40 hole and a Ø10 hole: contours 1, 2, 3.
fn holed() -> (Vec<Loop>, Region) {
    let loops = vec![rect(0.0, 0.0, 100.0, 60.0), circle(30.0, 30.0, 20.0), circle(75.0, 30.0, 5.0)];
    (loops.clone(), Region::new(loops).unwrap())
}

fn cut(loops: &[Loop], part: &Region, leads: LeadPlan) -> Result<Toolpath, GenError> {
    waterjet_profile(loops, &[], part, &planned(leads))
}

fn refusal(r: Result<Toolpath, GenError>) -> String {
    r.expect_err("the cut must be refused").to_string()
}

fn xy(p: crate::geometry::Point3) -> Point2 {
    Point2::new(p.x, p.y)
}

fn sub(a: Point2, b: Point2) -> Point2 {
    Point2::new(a.x - b.x, a.y - b.y)
}

fn dot(a: Point2, b: Point2) -> f64 {
    a.x * b.x + a.y * b.y
}

fn len(a: Point2) -> f64 {
    a.x.hypot(a.y)
}

/// How far `q` stands outside the slab (0 on or inside it).
fn off_slab(q: Point2) -> f64 {
    (-q.x).max(q.x - 100.0).max(0.0).hypot((-q.y).max(q.y - 60.0).max(0.0))
}

/// The index of the descent to the cut plane of the `at`-th pierce.
fn descent(path: &Toolpath, at: usize) -> usize {
    let d = path.moves.iter().enumerate().filter(|(_, m)| m.kind == MoveKind::Rapid && m.to.z == 0.0 && m.from.z > 0.0);
    d.map(|(i, _)| i).nth(at).expect("the pierce")
}

/// The lead-in of the `at`-th pierce in cut order: the pierce, the start
/// on the ring, the unit direction of the first ride move, and whether
/// the lead-in is an arc.
fn lead_in(path: &Toolpath, at: usize) -> (Point2, Point2, Point2, bool) {
    let i = descent(path, at);
    let (pierce, s) = (xy(path.moves[i].to), xy(path.moves[i + 1].to));
    let ride = sub(xy(path.moves[i + 2].to), s);
    let l = len(ride);
    (pierce, s, Point2::new(ride.x / l, ride.y / l), path.moves[i + 1].arc.is_some())
}

fn noted(path: &Toolpath, words: &str) -> bool {
    path.notes.iter().any(|n| n.contains(words))
}

/// The fingerprints of `compat_fixtures::cuts` (each earlier option, the
/// default plan). The full-text stamps were recorded on the code before
/// #5107 (main 2b473cab0); #6978 read each number to 1e-9 and recorded
/// these on main d14c28c75, where the full text still matched those
/// stamps, so they stand for the same code.
const BEFORE: [(&str, u64); 16] = [
    ("arc", 0x2442_de80_35a8_21ca),
    ("straight", 0x2a9f_b6ba_8775_41b7),
    ("arc g41", 0xf776_ea43_48a6_46aa),
    ("straight g41", 0xf776_ea43_48a6_46aa),
    ("arc tabs", 0xb5b8_53d9_aeca_dbb6),
    ("straight tabs", 0x94d1_5013_44b6_3df3),
    ("auto tabs g41", 0x7867_f82f_e7fa_f420),
    ("tight hole", 0x4883_d3c2_aa47_dff9),
    ("tight hole straight", 0x5f82_d05b_541b_d4fa),
    ("finish", 0x9948_53db_3dc4_6363),
    ("open runs left", 0xba27_f79f_e98a_9cb8),
    ("reversed chords", 0xe9c5_9ddc_9d11_dca1),
    ("no silhouette", 0xd00b_7a5b_4ab3_5dc9),
    ("long lead shortened", 0x4f1c_7513_e9ef_8cbc),
    ("zero leads", 0x1902_25f9_f509_7176),
    ("laser", 0x5f46_a616_106b_7769),
];

#[test]
fn the_default_plan_cuts_each_earlier_file_byte_for_byte() {
    let got = cuts(&params());
    assert_eq!(got.len(), BEFORE.len());
    for ((name, debug), (want_name, want)) in got.iter().zip(BEFORE) {
        assert_eq!(*name, want_name);
        assert_eq!(stamp(&debug.replacen(", lost: []", "", 1)), want, "the {name} cut changed under the default plan: {debug}");
    }
    // The fixtures reach the rules they name.
    let has = |name: &str, words: &str| got.iter().any(|(n, d)| *n == name && d.contains(words));
    assert!(has("tight hole", "is a tight hole") && has("tight hole straight", "is a tight hole"));
    assert!(has("arc tabs", "(tabbed) is led in and out straight") && has("auto tabs g41", "(tabbed) is led in and out straight"));
    assert!(has("long lead shortened", "shortened to") && has("finish", "(overcut)") && has("laser", "laser: "));
    // The laser through `laser_profile` itself (its door and power note),
    // recorded on the same code.
    let laser = laser_cut(&beam(LeadPlan::default()));
    assert!(laser.contains("requested power 80.0 %"), "{laser}");
    assert_eq!(stamp(&laser.replacen(", lost: []", "", 1)), 0x53e3_ac23_6137_25d2, "the laser cut changed under the default plan: {laser}");
}

#[test]
fn each_lead_style_lays_its_own_shape_in_the_scrap() {
    let (loops, part) = slab();
    let styled = |style| cut(&loops, &part, LeadPlan { style_in: style, style_out: style, ..Default::default() }).unwrap();
    let (pierce, _, _, arc) = lead_in(&styled(LeadStyle::Arc), 0);
    assert!(arc && off_slab(pierce) > 0.5, "the default lead-in is an arc in the scrap");
    assert_eq!(styled(LeadStyle::Arc).moves, cut(&loops, &part, LeadPlan::default()).unwrap().moves);
    // The perpendicular line: square to the cut, the stated length.
    let (pierce, s, t, arc) = lead_in(&styled(LeadStyle::Perpendicular), 0);
    let v = sub(s, pierce);
    assert!(!arc && (len(v) - 3.0).abs() < 1e-6 && dot(v, t).abs() < 1e-6, "perpendicular lead-in {v:?} against {t:?}");
    assert!((off_slab(pierce) - 3.5).abs() < 1e-6, "the pierce stands the lead off the cut, in the scrap");
    // The tangent line: along the cut, from behind the start; the
    // lead-out runs on along the cut.
    let path = styled(LeadStyle::Tangent);
    let (pierce, s, t, arc) = lead_in(&path, 0);
    let v = sub(s, pierce);
    assert!(!arc && (dot(v, t) - 3.0).abs() < 1e-6, "tangent lead-in {v:?} against {t:?}");
    let up = (descent(&path, 0) + 1..path.moves.len()).find(|&i| path.moves[i].kind == MoveKind::Rapid).unwrap();
    let (out, before) = (&path.moves[up - 1], &path.moves[up - 2]);
    let (v, w) = (sub(xy(out.to), xy(out.from)), sub(xy(before.to), xy(before.from)));
    assert!(out.arc.is_none() && (len(v) - 2.0).abs() < 1e-6 && (dot(v, w) - len(v) * len(w)).abs() < 1e-6, "tangent lead-out {v:?}");
    // The angled line: 30 degrees from the tangent, on the scrap side.
    let (pierce, s, t, arc) = lead_in(&styled(LeadStyle::Angled(30.0)), 0);
    let v = sub(s, pierce);
    assert!(!arc && (dot(v, t) - 3.0 * 30f64.to_radians().cos()).abs() < 1e-6, "angled lead-in {v:?} against {t:?}");
    assert!((off_slab(pierce) - 2.0).abs() < 1e-6, "an angled lead of 3 mm at 30 degrees stands 1.5 mm off the cut");
}

#[test]
fn a_straight_lead_shape_lays_the_arc_style_square_and_an_explicit_style_wins() {
    let (loops, part) = slab();
    let straight = WaterjetParams { lead_shape: LeadShape::Straight, ..params() };
    let square = LeadPlan { style_in: LeadStyle::Perpendicular, style_out: LeadStyle::Perpendicular, ..Default::default() };
    let old = waterjet_profile(&loops, &[], &part, &straight).unwrap();
    assert_eq!(old.moves, cut(&loops, &part, square).unwrap().moves, "Straight is the perpendicular style");
    let tangent = WaterjetParams { leads: LeadPlan { style_in: LeadStyle::Tangent, ..Default::default() }, ..straight };
    let (pierce, s, t, arc) = lead_in(&waterjet_profile(&loops, &[], &part, &tangent).unwrap(), 0);
    assert!(!arc && (dot(sub(s, pierce), t) - 3.0).abs() < 1e-6, "the plan's tangent style stands under Straight");
}

#[test]
fn a_bad_lead_angle_and_a_short_override_under_g41_are_refused_by_name() {
    let (loops, part) = slab();
    for bad in [0.0, 180.0, f64::NAN] {
        let why = refusal(cut(&loops, &part, LeadPlan { style_out: LeadStyle::Angled(bad), ..Default::default() }));
        assert!(why.contains("waterjet profile: the angle of an angled lead-out must lie between 0 and 180 degrees"), "{why}");
    }
    let short = LeadPlan { contours: vec![ContourLead { contour: 1, lead_in: Some(0.1), ..Default::default() }], ..Default::default() };
    let p = WaterjetParams { control_comp: true, lead_in: 3.0, lead_out: 3.0, ..planned(short) };
    let why = refusal(waterjet_profile(&loops, &[], &part, &p));
    assert!(why.contains("the lead override of contour 1") && why.contains("kerf radius (0.500 mm)"), "{why}");
    // G41/G42 keeps its straight entry: a tangent style is a line.
    let p = WaterjetParams { control_comp: true, lead_in: 3.0, lead_out: 3.0, ..planned(LeadPlan { style_in: LeadStyle::Tangent, ..Default::default() }) };
    let path = waterjet_profile(&loops, &[], &part, &p).unwrap();
    assert!(!lead_in(&path, 0).3 && path.comps.len() == 1);
}

#[test]
fn a_corner_start_hides_the_pierce_beside_an_outside_corner() {
    let (loops, part) = slab();
    let corners = [(0.0, 0.0), (100.0, 0.0), (100.0, 60.0), (0.0, 60.0)];
    let nearest = |q: Point2| corners.iter().map(|c| (q.x - c.0).hypot(q.y - c.1)).fold(f64::INFINITY, f64::min);
    assert!(nearest(lead_in(&cut(&loops, &part, LeadPlan::default()).unwrap(), 0).1) > 10.0, "the automatic start is mid-edge");
    let path = cut(&loops, &part, LeadPlan { corner_start: true, style_in: LeadStyle::Tangent, ..Default::default() }).unwrap();
    let (pierce, s, _, _) = lead_in(&path, 0);
    assert!((nearest(s) - 0.5).abs() < 0.02, "the start stands the kerf radius off a corner, it is {} off", nearest(s));
    assert!(off_slab(pierce) > 2.9, "the tangent lead-in comes from past the corner");
    assert!(noted(&path, "waterjet: contour C0 starts at its outside corner"), "{:?}", path.notes);
    // A round part has no corner: the automatic start, said in a note.
    let disc = vec![circle(30.0, 30.0, 20.0)];
    let round = Region::new(disc.clone()).unwrap();
    let asked = cut(&disc, &round, LeadPlan { corner_start: true, ..Default::default() }).unwrap();
    assert_eq!(asked.moves, cut(&disc, &round, LeadPlan::default()).unwrap().moves);
    assert!(noted(&asked, "has no outside corner of 30 degrees or more"), "{:?}", asked.notes);
}

fn sheet() -> Region {
    Region::new(vec![rect(-10.0, -15.0, 150.0, 100.0)]).unwrap()
}

fn edge() -> WaterjetParams {
    planned(LeadPlan { edge_start: true, ..Default::default() })
}

#[test]
fn an_edge_start_leads_in_from_off_the_plate_and_is_refused_by_name_where_it_cannot() {
    let (loops, part) = slab();
    let plate = sheet();
    let path = waterjet_profile_on_plate(&loops, &[], &part, &edge(), Some(&plate)).unwrap();
    let (pierce, s, _, arc) = lead_in(&path, 0);
    assert!(!arc && !plate.contains(pierce), "the pierce {pierce:?} stands off the plate");
    assert!((pierce.x + 10.5).abs() < 1e-6 && (s.x + 0.5).abs() < 1e-6 && (pierce.y - s.y).abs() < 1e-6, "{pierce:?} -> {s:?}");
    assert!(noted(&path, "starts off the plate edge") && noted(&path, "10.000 mm"), "{:?}", path.notes);
    assert!(noted(&path, "with no pierce on the plate"), "{:?}", path.notes);
    let dwell = "waterjet: the edge start has no record in the cut data - the post still writes its pierce dwell (and its valve and abrasive start) at each start off the plate";
    assert!(noted(&path, dwell), "{:?}", path.notes);
    assert!(!noted(&cut(&loops, &part, LeadPlan::default()).unwrap(), "the edge start has no record"));
    // No plate outline: refused, never a guessed edge.
    let why = refusal(waterjet_profile(&loops, &[], &part, &edge()));
    assert!(why.contains("contour C0: an edge start needs the outline of the plate"), "{why}");
    // A hole cannot be reached from the plate edge.
    let (holes, holed_part) = holed();
    let why = refusal(waterjet_profile_on_plate(&holes, &[], &holed_part, &edge(), Some(&plate)));
    assert!(why.contains("is a hole - an edge start cannot reach it"), "{why}");
    // An open run must start off the plate already.
    let on = vec![vec![Point2::new(0.0, 80.0), Point2::new(20.0, 80.0)]];
    let why = refusal(waterjet_profile_on_plate(&loops, &on, &part, &edge(), Some(&plate)));
    assert!(why.contains("starts on the plate at X0.000 Y80.000 - an edge start pierces no cut on the plate"), "{why}");
    let off = vec![vec![Point2::new(-12.0, 80.0), Point2::new(20.0, 80.0)]];
    waterjet_profile_on_plate(&loops, &off, &part, &edge(), Some(&plate)).unwrap();
    // A part in the window of a frame: each path crosses the frame.
    let island = vec![rect(40.0, 40.0, 60.0, 60.0)];
    let framed = Region::new(vec![rect(0.0, 0.0, 100.0, 100.0), rect(20.0, 20.0, 80.0, 80.0), rect(40.0, 40.0, 60.0, 60.0)]).unwrap();
    let why = refusal(waterjet_profile_on_plate(&island, &[], &framed, &edge(), Some(&sheet())));
    assert!(why.contains("the edge start finds no clear straight path from the plate edge"), "{why}");
}

#[test]
fn a_contour_takes_its_own_lead_and_a_blocked_one_is_refused_by_name() {
    let (loops, part) = holed();
    let own = ContourLead { contour: 2, style_in: Some(LeadStyle::Perpendicular), lead_in: Some(2.0), ..Default::default() };
    let path = cut(&loops, &part, LeadPlan { contours: vec![own.clone()], ..Default::default() }).unwrap();
    let at = |near: Point2| (0..3).find(|&i| len(sub(lead_in(&path, i).1, near)) < 25.0 && len(sub(lead_in(&path, i).1, near)) > 15.0);
    let hole = at(Point2::new(30.0, 30.0)).expect("the Ø40 hole");
    let (pierce, s, _, arc) = lead_in(&path, hole);
    assert!(!arc && (len(sub(s, pierce)) - 2.0).abs() < 1e-6, "the hole takes its own straight 2 mm lead-in");
    assert!(lead_in(&path, 2).3, "the outline keeps the operation's arc");
    // An override must name a closed contour of this cut.
    let why = refusal(cut(&loops, &part, LeadPlan { contours: vec![ContourLead { contour: 9, ..own.clone() }], ..Default::default() }));
    assert!(why.contains("a lead override names contour 9, but the cut has 3 contour(s)"), "{why}");
    let run = vec![vec![Point2::new(0.0, 80.0), Point2::new(50.0, 80.0)]];
    let plan = LeadPlan { contours: vec![ContourLead { contour: 4, ..own }], ..Default::default() };
    let why = refusal(waterjet_profile(&loops, &run, &part, &planned(plan)));
    assert!(why.contains("(open run 1) - an open run is cut on its centre line and takes no lead"), "{why}");
    // A bar 2 mm inside the window of a frame: the operation's lead is
    // shortened into the gap, a 40 mm square lead of its own finds no
    // room and is refused.
    let loops = vec![rect(10.0, 10.0, 90.0, 20.0), rect(0.0, 0.0, 100.0, 30.0), rect(8.0, 8.0, 92.0, 22.0)];
    let part = Region::new(loops.clone()).unwrap();
    cut(&loops, &part, LeadPlan::default()).unwrap();
    let long = ContourLead { contour: 1, style_in: Some(LeadStyle::Perpendicular), lead_in: Some(40.0), ..Default::default() };
    let why = refusal(cut(&loops, &part, LeadPlan { contours: vec![long], ..Default::default() }));
    assert!(why.contains("the lead-in finds no room beside the part"), "{why}");
}

#[test]
fn a_manual_cut_sequence_is_taken_when_safe_and_refused_by_name_when_not() {
    let loops = vec![rect(0.0, 0.0, 40.0, 40.0), rect(60.0, 0.0, 100.0, 40.0)];
    let part = Region::new(loops.clone()).unwrap();
    let first_x = |path: &Toolpath| lead_in(path, 0).1.x;
    assert!(first_x(&cut(&loops, &part, LeadPlan::default()).unwrap()) < 50.0, "the automatic order starts on the left part");
    let path = cut(&loops, &part, LeadPlan { order: vec![2, 1], ..Default::default() }).unwrap();
    assert!(first_x(&path) > 50.0, "the manual sequence starts on the right part");
    assert!(noted(&path, "waterjet: the contours are cut in the operation's own sequence"), "{:?}", path.notes);
    let (loops, part) = holed();
    let order = |order: &[usize]| cut(&loops, &part, LeadPlan { order: order.to_vec(), ..Default::default() });
    let path = order(&[3, 2, 1]).unwrap();
    assert!(len(sub(lead_in(&path, 0).1, Point2::new(75.0, 30.0))) < 6.0, "the Ø10 hole is cut first");
    let why = refusal(order(&[1, 2, 3]));
    assert!(why.contains("waterjet profile: the cut sequence cuts contour 1 (picked contour 1) before contour 2 (picked contour 2)"), "{why}");
    let why = refusal(order(&[2, 3]));
    assert!(why.contains("the cut sequence leaves out contour 1 (picked contour 1)"), "{why}");
    let why = refusal(order(&[2, 2, 1]));
    assert!(why.contains("the cut sequence names contour 2 two times"), "{why}");
    let why = refusal(order(&[2, 3, 5]));
    assert!(why.contains("the cut sequence names contour 5, but the cut has 3 contour(s)"), "{why}");
}

fn tabbed(leads: LeadPlan) -> WaterjetParams {
    let at = vec![Point2::new(50.0, 0.0), Point2::new(50.0, 60.0)];
    WaterjetParams { tabs: Some(JetTabs { count: 2, width: 6.0, at, ..JetTabs::default() }), ..planned(leads) }
}

#[test]
fn beside_a_tab_a_leaning_style_is_laid_square_and_an_angle_off_the_gap_stands() {
    let (loops, part) = slab();
    let square = waterjet_profile(&loops, &[], &part, &tabbed(LeadPlan::default())).unwrap();
    let both = |s| LeadPlan { style_in: s, style_out: s, ..Default::default() };
    let tangent = waterjet_profile(&loops, &[], &part, &tabbed(both(LeadStyle::Tangent))).unwrap();
    assert_eq!(tangent.moves, square.moves, "a tangent lead beside a tab is laid square to the cut");
    assert!(noted(&tangent, "(tabbed) is led in and out square to the cut - its tangent or angled lead would run over a tab"), "{:?}", tangent.notes);
    let away = waterjet_profile(&loops, &[], &part, &tabbed(both(LeadStyle::Angled(120.0)))).unwrap();
    for at in 0..2 {
        let (pierce, s, t, arc) = lead_in(&away, at);
        let v = sub(s, pierce);
        assert!(!arc && (dot(v, t) - 3.0 * 120f64.to_radians().cos()).abs() < 1e-6, "an angle of 120 degrees leans off the gap: {v:?}");
    }
    let corner = waterjet_profile(&loops, &[], &part, &tabbed(LeadPlan { corner_start: true, ..Default::default() })).unwrap();
    assert!(noted(&corner, "starts each stretch beside its tab - the corner start is not used"), "{:?}", corner.notes);
    // Under an edge start each stretch is led in from off the plate.
    let p = tabbed(LeadPlan { edge_start: true, ..Default::default() });
    let path = waterjet_profile_on_plate(&loops, &[], &part, &p, Some(&sheet())).unwrap();
    for at in 0..2 {
        assert!(!sheet().contains(lead_in(&path, at).0), "stretch {at} is pierced off the plate");
    }
    assert!(noted(&path, "starts each of its 2 stretch(es) off the plate edge"), "{:?}", path.notes);
}

fn beam(leads: LeadPlan) -> LaserParams {
    LaserParams {
        kerf: 0.2,
        control_comp: false,
        reversed: false,
        lead_shape: LeadShape::Straight,
        lead_in: 2.0,
        lead_out: 1.0,
        open_side: OpenSide::Center,
        tabs: None,
        power: 80.0,
        pierce_time: 0.5,
        linearize: None,
        feed: 600.0,
        clearance_z: 5.0,
        cut_z: 0.0,
        model_excess: 0.0,
        finish: Default::default(),
        leads,
    }
}

#[test]
fn the_laser_reads_the_plan_in_its_own_voice() {
    let (loops, part) = holed();
    let plan = LeadPlan { style_in: LeadStyle::Tangent, corner_start: true, order: vec![2, 3, 1], ..Default::default() };
    let path = laser_profile(&loops, &[], &part, &beam(plan)).unwrap();
    assert!(noted(&path, "laser: contour C2 starts at its outside corner"), "{:?}", path.notes);
    assert!(noted(&path, "laser: the contours are cut in the operation's own sequence"), "{:?}", path.notes);
    assert!(len(sub(lead_in(&path, 0).1, Point2::new(30.0, 30.0))) > 15.0, "the Ø40 hole is cut first");
    let why = refusal(laser_profile(&loops, &[], &part, &beam(LeadPlan { order: vec![1, 2, 3], ..Default::default() })));
    assert!(why.contains("laser profile: the cut sequence cuts contour 1"), "{why}");
    let why = refusal(laser_profile(&loops, &[], &part, &beam(LeadPlan { style_in: LeadStyle::Angled(200.0), ..Default::default() })));
    assert!(why.contains("laser profile: the angle of an angled lead-in"), "{why}");
    let (slab, slab_part) = slab();
    let edge = beam(LeadPlan { edge_start: true, ..Default::default() });
    let why = refusal(laser_profile(&slab, &[], &slab_part, &edge));
    assert!(why.contains("laser profile: contour C0: an edge start needs the outline of the plate"), "{why}");
    let path = laser_profile_on_plate(&slab, &[], &slab_part, &edge, Some(&sheet())).unwrap();
    assert!(noted(&path, "laser: contour C0 starts off the plate edge"), "{:?}", path.notes);
    let dwell = "laser: the edge start has no record in the cut data - the post still writes its pierce dwell at each start off the plate";
    assert!(noted(&path, dwell), "{:?}", path.notes);
}
