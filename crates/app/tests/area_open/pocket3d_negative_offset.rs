//! #5998: a negative Boundary offset on a 3D Pocket with picked faces
//! shrinks the footprint of the picks, as the help text says ("the
//! selection's area"). Before the fix it shrank only the model's
//! silhouette, so a picked floor away from the silhouette's edge was
//! cleared to its full footprint. The fixture is a 100 x 60 x 20 block
//! centred on the origin in XY with one blind pocket 5 mm deep (X -45..5,
//! Y -25..25) round a full-height island (X -25..-15, Y -5..5). Every
//! cutting centre is read against the footprint inset by the offset and
//! the tool radius: the outer walls, their corners, and round the island.
//! A zero and a positive offset keep the old reading.
//! Gate map: covers app::operation (finish_picks, generate: the 3D
//! Pocket arm), sim::verify (gouge).
//! Provenance: this suite's original fixture; the law is the Boundary
//! offset's own help text and the Prime Directive.

use super::*;
use camcraft_app::verify::Warning;

/// The pocket's outer walls and its island, X and Y.
const PX: (f64, f64) = (-45.0, 5.0);
const PY: (f64, f64) = (-25.0, 25.0);
const IX: (f64, f64) = (-25.0, -15.0);
const IY: (f64, f64) = (-5.0, 5.0);

/// The block with its pocket round the island.
fn island_pocket() -> World {
    let xs = [-50.0, PX.0, IX.0, IX.1, PX.1, 50.0];
    let ys = [-30.0, PY.0, IY.0, IY.1, PY.1, 30.0];
    let pocket = |i: usize, j: usize, k: usize| k == 1 && (1..=3).contains(&i) && (1..=3).contains(&j) && !(i == 2 && j == 2);
    let mesh = voxel_mesh(&xs, &ys, &[0.0, FLOOR, TOP], |i, j, k| !pocket(i, j, k));
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", mesh));
    let stock = StockShape::Box { dx: 100.0, dy: 60.0, dz: TOP };
    h.execute(&world, SetStock::new(&world, stock, Location::default()).expect("stock"));
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog");
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
    world
}

/// Every face of the part whose facets all lie on the pocket's floor.
fn floor_faces(world: &World) -> Vec<GeoSel> {
    let e = model::find_by_name(world, "part").expect("part");
    let fs = model::features_of(world, &e).expect("features");
    let tris = model::facets_of(world, &e).expect("facets");
    let on = |i: u32| {
        let t = &tris[i as usize];
        [t.a, t.b, t.c].iter().all(|p| (p.z - FLOOR).abs() < 1e-9)
    };
    let picks: Vec<GeoSel> = fs
        .faces
        .iter()
        .filter(|f| !f.facets.is_empty() && f.facets.iter().all(|&i| on(i)))
        .map(|f| GeoSel { entity: "part".into(), feature: FeatureSel::Face(f.id) })
        .collect();
    assert!(!picks.is_empty(), "the floor is in the model");
    picks
}

/// The pocket's floor picked, under `offset` with `corner`.
fn island_op(world: &World, offset: f64, corner: CornerStyle) -> Operation {
    op(SrcRef::Selection(floor_faces(world)), pocket3d(), AreaControls { offset, corner, ..Default::default() })
}

/// The cutting centres below the block's top, and the verify's gouges.
fn cut(world: &World, o: &Operation) -> (Vec<Point3>, usize) {
    let (path, warns) = operation::generate(world, o, "").unwrap_or_else(|e| panic!("the picked pocket generates under {}: {e}", o.area.offset));
    let below: Vec<Point3> = feeds(&path).into_iter().filter(|p| p.z < TOP - 1e-6).collect();
    assert!(!below.is_empty(), "the pocket is cut under {}", o.area.offset);
    (below, warns.iter().filter(|w| matches!(w, Warning::Gouge { .. })).count())
}

/// The distance (mm) from `p` to the island in XY: 0 inside it.
fn island_gap(p: &Point3) -> f64 {
    let dx = (IX.0 - p.x).max(p.x - IX.1).max(0.0);
    let dy = (IY.0 - p.y).max(p.y - IY.1).max(0.0);
    dx.hypot(dy)
}

/// Every centre stays `keep` inside the floor's footprint: off the
/// outer walls (their corners included) and off the island.
fn assert_inside(below: &[Point3], keep: f64, what: &str) {
    for p in below {
        let inside = (PX.0 + keep - 0.05..=PX.1 - keep + 0.05).contains(&p.x) && (PY.0 + keep - 0.05..=PY.1 - keep + 0.05).contains(&p.y);
        assert!(inside, "{what}: a centre leaves the footprint inset by {keep}: {p:?}");
        assert!(island_gap(p) >= keep - 0.05, "{what}: a centre comes {} from the island (want {keep}): {p:?}", island_gap(p));
    }
}

/// The distance (mm) from `p` to the island grown by `d` with sharp
/// (square) corners, in XY: 0 inside it.
fn sharp_island_gap(p: &Point3, d: f64) -> f64 {
    let dx = (IX.0 - d - p.x).max(p.x - IX.1 - d).max(0.0);
    let dy = (IY.0 - d - p.y).max(p.y - IY.1 - d).max(0.0);
    dx.hypot(dy)
}

/// The issue's reading: the floor picked, offset -2. Every centre stays
/// the offset plus the radius inside the footprint - at the outer walls,
/// in their corners and round the island - and the inset floor is still
/// cleared out to that line. Before the fix the centres ran a radius off
/// the walls (X -40), as with no offset. Sharp corners square the inset
/// round the island, so there every centre also stays a radius off the
/// island grown by 2 with square corners (R + d*sqrt 2 = 7.83 from its
/// corner, where Round comes to 7).
#[test]
fn a_negative_offset_shrinks_a_picked_pocket_floor() {
    let world = island_pocket();
    let d = 2.0;
    for corner in [CornerStyle::Round, CornerStyle::Sharp] {
        let (below, gouges) = cut(&world, &island_op(&world, -d, corner));
        assert_inside(&below, R + d, &format!("-{d} {corner:?}"));
        let lo = below.iter().map(|p| p.x).fold(f64::INFINITY, f64::min);
        assert!(lo <= PX.0 + R + d + 0.3, "-{d} {corner:?}: the inset floor is cleared to its edge: min X {lo}");
        assert_eq!(gouges, 0, "-{d} {corner:?}: the verify finds no gouge");
        if corner == CornerStyle::Sharp {
            for p in &below {
                let gap = sharp_island_gap(p, d);
                assert!(gap >= R - 0.05, "-{d} Sharp: a centre comes {gap} from the square inset round the island (want {R}): {p:?}");
            }
        }
    }
}

/// Guard, not a pinning test (it passes before the fix too): a zero and
/// a positive offset keep the old reading. The centres run out to a
/// radius off the walls and the island, never past it.
#[test]
fn a_zero_or_positive_offset_keeps_the_picked_pocket_floor() {
    let world = island_pocket();
    for off in [0.0, 2.0] {
        let (below, gouges) = cut(&world, &island_op(&world, off, CornerStyle::Round));
        assert_inside(&below, R, &format!("{off}"));
        let lo = below.iter().map(|p| p.x).fold(f64::INFINITY, f64::min);
        assert!(lo <= PX.0 + R + 0.3, "{off}: the floor is cleared to a radius off the wall: min X {lo}");
        assert_eq!(gouges, 0, "{off}: the verify finds no gouge");
    }
}

/// A negative offset that leaves nothing of the picked floor is refused
/// by name. Before the fix the -15 shrank only the block's silhouette
/// (to X -35..35, Y -15..15), and the left pocket of `two_pockets` was
/// still cleared over X -35..-20.
#[test]
fn a_negative_offset_that_leaves_no_picked_floor_is_refused() {
    let world = two_pockets();
    let floor = face_where(&world, |p| (p.z - FLOOR).abs() < 1e-9 && p.x < -19.0);
    let o = op(SrcRef::Selection(vec![floor]), pocket3d(), AreaControls { offset: -15.0, ..Default::default() });
    let e = run(&world, &o).map(|_| ()).expect_err("nothing of the picked floor is left");
    assert!(e.contains("3D Pocket: the negative Boundary offset leaves nothing of the picked faces"), "refused by name: {e}");
}

/// #5998 case 2: with an other Boundary control set (a containment, an
/// extension, an extra boundary or an open boundary), the offset does not
/// move the footprint of the picks, and the operation says so by name.
/// The same control without an offset gives no such note.
#[test]
fn an_offset_beside_other_boundary_controls_is_named() {
    let world = two_pockets();
    let floor = face_where(&world, |p| (p.z - FLOOR).abs() < 1e-9 && p.x < -19.0);
    let other = face_where(&world, |p| (p.z - FLOOR).abs() < 1e-9 && p.x > 9.0);
    let controls: [(&str, AreaControls); 4] = [
        ("a containment", AreaControls { containment: Some(Containment::Inside), ..Default::default() }),
        ("an extension", AreaControls { extension: 1.0, ..Default::default() }),
        ("an extra boundary", AreaControls { extra: vec![ExtraBoundary { mode: BoundaryMode::Exclude, shape: BoundaryShape::Picks(vec![other.clone()]) }], ..Default::default() }),
        ("an open boundary", AreaControls { open: Some(OpenBoundary { picks: vec![floor.clone()], side: ChainSide::Outside }), ..Default::default() }),
    ];
    let generate = |area: AreaControls, what: &str| {
        let (path, _) = run(&world, &op(SrcRef::Selection(vec![floor.clone()]), pocket3d(), area)).unwrap_or_else(|e| panic!("{what}: the picked pocket generates: {e}"));
        path.notes
    };
    for (what, control) in controls {
        for offset in [-2.0, 2.0] {
            let notes = generate(AreaControls { offset, ..control.clone() }, &format!("{what}, offset {offset}"));
            let named = notes.iter().any(|n| n.contains("the Boundary offset does not move the footprint of the picked faces"));
            assert!(named, "{what}, offset {offset}: the note names it: {notes:?}");
        }
        let notes = generate(control, &format!("{what}, no offset"));
        assert!(!notes.iter().any(|n| n.contains("Boundary offset")), "{what}, no offset: no note: {notes:?}");
    }
}

/// #5998: only a negative offset that is the one region control shrinks
/// the selection, by its size and with its corner style; zero, -0.0, a
/// positive offset, NaN and a negative offset beside an extension do not.
#[test]
fn only_a_lone_negative_offset_shrinks_the_selection() {
    let round = AreaControls::default().corner;
    assert_eq!(AreaControls { offset: -3.0, ..Default::default() }.shrinks_selection(), Some((3.0, round)));
    let sharp = AreaControls { offset: -3.0, corner: CornerStyle::Sharp, ..Default::default() };
    assert_eq!(sharp.shrinks_selection(), Some((3.0, CornerStyle::Sharp)));
    assert_eq!(AreaControls::default().shrinks_selection(), None);
    assert_eq!(AreaControls { offset: -0.0, ..Default::default() }.shrinks_selection(), None);
    assert_eq!(AreaControls { offset: 3.0, ..Default::default() }.shrinks_selection(), None);
    assert_eq!(AreaControls { offset: f64::NAN, ..Default::default() }.shrinks_selection(), None);
    assert_eq!(AreaControls { offset: f64::NEG_INFINITY, ..Default::default() }.shrinks_selection(), None);
    assert_eq!(AreaControls { offset: -3.0, extension: 1.0, ..Default::default() }.shrinks_selection(), None);
}

/// The block with a narrow pocket (left, X -40..-20, Y -6..6) and a wide
/// one (right, X 10..40, Y -20..20), both 5 mm deep.
fn narrow_and_wide() -> World {
    let xs = [-50.0, -40.0, -20.0, 10.0, 40.0, 50.0];
    let ys = [-30.0, -20.0, -6.0, 6.0, 20.0, 30.0];
    let mesh = voxel_mesh(&xs, &ys, &[0.0, FLOOR, TOP], |i, j, k| !(k == 1 && ((i == 1 && j == 2) || (i == 3 && (1..=3).contains(&j)))));
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", mesh));
    let stock = StockShape::Box { dx: 100.0, dy: 60.0, dz: TOP };
    h.execute(&world, SetStock::new(&world, stock, Location::default()).expect("stock"));
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog");
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
    world
}

/// #7657: with two picked floors, an offset of -7 leaves nothing of the
/// narrow one (half width 6) and 13 of the wide one (half width 20): the
/// wide one is cut exactly as without the narrow pick, and the operation
/// says that one face is not cut. An offset of -2 keeps both: no note.
#[test]
fn a_picked_floor_that_the_offset_removes_is_named() {
    let world = narrow_and_wide();
    let narrow = face_where(&world, |p| (p.z - FLOOR).abs() < 1e-9 && p.x < -19.0);
    let wide = face_where(&world, |p| (p.z - FLOOR).abs() < 1e-9 && p.x > 9.0);
    let area = |offset: f64| AreaControls { offset, ..Default::default() };
    let make = |picks: Vec<GeoSel>, offset: f64| run(&world, &op(SrcRef::Selection(picks), pocket3d(), area(offset))).unwrap_or_else(|e| panic!("generates under {offset}: {e}")).0;
    let said = |t: &Toolpath| t.notes.iter().any(|n| n.contains("the negative Boundary offset leaves nothing of one picked face; it is not cut"));
    let both = make(vec![narrow.clone(), wide.clone()], -7.0);
    assert!(said(&both), "the vanished face is named: {:?}", both.notes);
    let alone = make(vec![wide.clone()], -7.0);
    assert!(!said(&alone), "a lone pick has no such note: {:?}", alone.notes);
    assert_eq!(feeds(&both), feeds(&alone), "the wide floor is cut as without the narrow pick");
    let kept = make(vec![narrow, wide], -2.0);
    assert!(!said(&kept), "both stay under -2: no note: {:?}", kept.notes);
}
