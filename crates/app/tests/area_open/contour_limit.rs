//! A 2D Contour confined to a Limit boundary: a plate wider than the
//! machine's travel is cut in two setups turned 180 degrees, and each
//! setup cuts only its half of the outline, past the joint by the overlap
//! its Limit takes in. The ring is cut open where it leaves the Limit,
//! each stretch is cut on the plate's air side with its leads past both
//! ends, the tool never enters the plate across the joint, and a Limit
//! round the whole outline changes nothing.
//!
//! Gate map: covers app::operation (contour_limit, boundary, boundary_ctx,
//! generate), app::posting, motion machining2d (contour_limit,
//! contour_run_side).
//!
//! Provenance: synthetic plate and rectangles; our own law.

use super::*;
use camcraft_app::commands::GenerateOperation;
use camcraft_app::posting;

/// The plate: 120 x 40 x 10, centred on the origin. The joint of the two
/// setups is x = 0.
const HALF_X: f64 = 60.0;
const HALF_Y: f64 = 20.0;
/// How far each setup's Limit runs past the joint.
const OVERLAP: f64 = 3.0;
const LEAD: f64 = 4.0;

/// The plate in a 150 x 70 x 10 stock, the tool, and a mask model below
/// the stock for each setup's Limit (a geometry-only rectangle that the
/// tool never reaches): "west" holds x <= OVERLAP, "east" x >= -OVERLAP,
/// "all" the whole plate.
fn plate_world() -> World {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-HALF_X, -HALF_Y, 0.0), Point3::new(HALF_X, HALF_Y, 10.0))));
    for (name, x0, x1) in [("west", -90.0, OVERLAP), ("east", -OVERLAP, 90.0), ("all", -90.0, 90.0)] {
        h.execute(&world, ImportModel::from_mesh(name, cube(Point3::new(x0, -50.0, -3.0), Point3::new(x1, 50.0, -2.0))));
    }
    let loc = Location { pos: Point3::new(0.0, 0.0, 0.0), ..Default::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 150.0, dy: 70.0, dz: 10.0 }, loc).expect("stock"));
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog");
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
    world
}

fn limit(world: &World, mask: &str) -> AreaControls {
    AreaControls {
        extra: vec![ExtraBoundary { mode: BoundaryMode::Limit, shape: BoundaryShape::Picks(pick(mask, top_face(world, mask, -2.0))) }],
        ..Default::default()
    }
}

/// An outside contour of the plate's outline in two levels, `lead` at
/// both ends.
fn outline_contour(lead: Lead) -> OpParams {
    let mut p = contour(10.0, 0.0, Side::Outside);
    if let OpParams::Contour { lead: l, stepdown, .. } = &mut p {
        *l = lead;
        *stepdown = 5.0;
    }
    p
}

fn outline_op(world: &World, mask: Option<&str>, lead: Lead) -> Operation {
    let area = mask.map_or_else(AreaControls::default, |m| limit(world, m));
    op(sel("part", top_face(world, "part", 10.0)), outline_contour(lead), area)
}

/// Every cutting move (feeds and plunges, arcs as chords) in XY.
fn cuts(t: &Toolpath) -> Vec<(Point3, Point3)> {
    t.moves.iter().filter(|m| matches!(m.kind, MoveKind::Feed | MoveKind::Plunge)).flat_map(|m| m.segments3(0.0005)).collect()
}

fn to_segment(px: f64, py: f64, a: Point3, b: Point3) -> f64 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let l2 = dx * dx + dy * dy;
    let t = if l2 > 0.0 { (((px - a.x) * dx + (py - a.y) * dy) / l2).clamp(0.0, 1.0) } else { 0.0 };
    (px - a.x - t * dx).hypot(py - a.y - t * dy)
}

/// How far a point stands outside the plate's outline (0 inside).
fn off_plate(x: f64, y: f64) -> f64 {
    (x.abs() - HALF_X).max(0.0).hypot((y.abs() - HALF_Y).max(0.0))
}

/// The tool centre's nearest approach to the plate over the cuts below
/// its top, sampled every 0.05 mm along each segment.
fn nearest_to_plate(cuts: &[(Point3, Point3)]) -> f64 {
    let mut best = f64::INFINITY;
    for (a, b) in cuts.iter().filter(|(a, b)| a.z < 10.0 - EPS || b.z < 10.0 - EPS) {
        let n = ((b.x - a.x).hypot(b.y - a.y) / 0.05).ceil().max(1.0) as usize;
        for i in 0..=n {
            let t = i as f64 / n as f64;
            best = best.min(off_plate(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t));
        }
    }
    best
}

/// Points along the plate's outline, 0.5 mm apart.
fn outline_samples() -> Vec<(f64, f64)> {
    let mut v = Vec::new();
    let mut x = -HALF_X;
    while x <= HALF_X + 1e-9 {
        v.push((x, -HALF_Y));
        v.push((x, HALF_Y));
        x += 0.5;
    }
    let mut y = -HALF_Y;
    while y <= HALF_Y + 1e-9 {
        v.push((-HALF_X, y));
        v.push((HALF_X, y));
        y += 0.5;
    }
    v
}

/// Whether the tool's edge reaches the outline point at the bottom level.
fn finished(cuts: &[(Point3, Point3)], (x, y): (f64, f64)) -> bool {
    cuts.iter().filter(|(a, b)| a.z.abs() < EPS && b.z.abs() < EPS).any(|&(a, b)| to_segment(x, y, a, b) <= R + 0.01)
}

/// Generate through the command and the post gate, as a user does.
fn generate_and_post(world: &World, name: &str, o: Operation) -> (Toolpath, usize) {
    let mut h = History::default();
    let create = CreateOperation::new(world, name, TOOL, o.src.clone(), o.params.clone()).expect("create");
    h.execute(world, create);
    let e = model::find_by_name(world, name).expect("op");
    h.execute(world, EditOperationParams::with_area(world, name, o.params, o.area).expect("area"));
    h.execute(world, GenerateOperation::new(world, name).expect("generate"));
    let c = model::toolpath_of(world, &e).expect("a toolpath");
    (c.path, c.warnings.len())
}

#[test]
fn each_setup_cuts_only_its_half_of_the_outline_past_the_joint_by_the_overlap() {
    let world = plate_world();
    let mut both = Vec::new();
    for (mask, sign) in [("west", -1.0), ("east", 1.0)] {
        let (t, warnings) = run(&world, &outline_op(&world, Some(mask), Lead::None)).expect("limited contour");
        assert_eq!(warnings, 0, "{mask}: nothing gouges: {:?}", t.notes);
        let c = cuts(&t);
        assert!(!c.is_empty(), "{mask}: the half is cut");
        // The tool centre never passes the Limit: x <= 3 on the west, >= -3 on the east.
        let past = c.iter().flat_map(|(a, b)| [a.x, b.x]).map(|x| sign * x).fold(f64::INFINITY, f64::min);
        assert!(past >= -OVERLAP - EPS, "{mask}: the cut runs {} mm past the joint", -past);
        for p in outline_samples() {
            if sign * p.0 >= -OVERLAP + 0.01 {
                assert!(finished(&c, p), "{mask}: its half is finished at the bottom level at {p:?}");
            }
            if sign * p.0 <= -OVERLAP - 0.5 {
                assert!(!finished(&c, p), "{mask}: the other half is left at {p:?}");
            }
        }
        assert!(t.notes.iter().any(|n| n.contains("Limit boundary") && n.contains("cut open")), "{mask}: {:?}", t.notes);
        both.push(c);
    }
    // Together the two setups finish the whole outline, the joint twice.
    for p in outline_samples() {
        assert!(both.iter().any(|c| finished(c, p)), "the outline is finished at {p:?}");
        if p.0.abs() <= OVERLAP - 0.01 {
            assert!(both.iter().all(|c| finished(c, p)), "the overlap is cut by both setups at {p:?}");
        }
    }
}

#[test]
fn no_cut_enters_the_plate_across_the_joint_and_the_program_posts() {
    let world = plate_world();
    let (t, warnings) = generate_and_post(&world, "West", outline_op(&world, Some("west"), Lead::Arc { radius: LEAD }));
    assert_eq!(warnings, 0, "the verify finds no gouge: {:?}", t.notes);
    let c = cuts(&t);
    let gap = nearest_to_plate(&c);
    assert!(gap >= R - EPS, "a cut stands {gap} mm off the plate - inside the tool radius");
    assert!(gap <= R + EPS, "the half is finished to size ({gap})");
    assert!(
        posting::post_setup_unwritten(&world).is_ok(),
        "the program posts: {:?}",
        posting::post_setup_unwritten(&world).err()
    );
}

#[test]
fn each_cut_end_is_led_in_and_out_off_the_wall() {
    let world = plate_world();
    let (t, _) = run(&world, &outline_op(&world, Some("west"), Lead::Arc { radius: LEAD })).expect("led contour");
    // Each level: the first cut at the level and the last stand a lead off
    // the wall; the cut between them rides one radius off it.
    let low: Vec<_> = t.moves.iter().filter(|m| m.kind == MoveKind::Feed && m.from.z.abs() < EPS && m.to.z.abs() < EPS).collect();
    let (first, last) = (low.first().expect("a bottom cut"), low.last().expect("a bottom cut"));
    let start = off_plate(first.from.x, first.from.y);
    let end = off_plate(last.to.x, last.to.y);
    assert!(start >= R + LEAD - 0.01, "the lead-in starts {start} mm off the plate");
    assert!(end >= R + LEAD - 0.01, "the lead-out ends {end} mm off the plate");
    for p in [first.from, last.to] {
        assert!(p.x > OVERLAP - EPS && p.x <= OVERLAP + LEAD + EPS, "the leads sit at the cut ends past the joint: {p:?}");
    }
    let (no_lead, _) = run(&world, &outline_op(&world, Some("west"), Lead::None)).expect("unled contour");
    let low: Vec<_> = no_lead.moves.iter().filter(|m| m.kind == MoveKind::Feed && m.from.z.abs() < EPS).collect();
    let first = low.first().expect("a bottom cut");
    assert!((off_plate(first.from.x, first.from.y) - R).abs() < EPS, "without a lead the cut starts on its ride");
}

#[test]
fn a_limit_round_the_whole_outline_changes_nothing() {
    let world = plate_world();
    for lead in [Lead::None, Lead::Arc { radius: LEAD }] {
        let (plain, w0) = run(&world, &outline_op(&world, None, lead)).expect("plain contour");
        let (limited, w1) = run(&world, &outline_op(&world, Some("all"), lead)).expect("limited contour");
        assert_eq!(w0, w1);
        assert_eq!(format!("{:?}", plain.moves), format!("{:?}", limited.moves), "the closed ring is cut as before");
        assert_eq!(plain.notes, limited.notes);
    }
}

#[test]
fn a_limit_is_refused_by_name_where_it_trims_nothing() {
    let world = plate_world();
    let top = top_face(&world, "part", 10.0);
    let whole = op(SrcRef::Entity("part".into()), outline_contour(Lead::None), limit(&world, "west"));
    let why = run(&world, &whole).expect_err("whole model");
    assert!(why.contains("pick the outline's edges or faces"), "{why}");
    // Another kind: the area law refuses it at generation (the edit door
    // refuses it first, `mcp::contour_limit`).
    let facing = op(sel("part", top), face(10.0), limit(&world, "west"));
    let why = run(&world, &facing).expect_err("face");
    assert!(why.contains("a Limit boundary trims the rings a 2D Contour rides"), "{why}");
    // A selection of open runs only: the Limit trims closed rings, and the
    // refusal names it (not the general area refusal).
    let north = rim_edge(&world, |q| (q[1] - HALF_Y).abs() < 1e-9);
    let why = run(&world, &op(sel("part", north), outline_contour(Lead::None), limit(&world, "west"))).expect_err("runs only");
    assert!(why.contains("a Limit boundary trims the closed rings") && why.contains("open runs only"), "{why}");
    // The stock outline holds the whole plate: a Limit on it trims nothing.
    let stock = AreaControls {
        extra: vec![ExtraBoundary { mode: BoundaryMode::Limit, shape: BoundaryShape::Stock }],
        ..Default::default()
    };
    let (t, _) = run(&world, &op(sel("part", top_face(&world, "part", 10.0)), outline_contour(Lead::None), stock)).expect("stock limit");
    assert!(!t.notes.iter().any(|n| n.contains("Limit boundary")), "{:?}", t.notes);
}
