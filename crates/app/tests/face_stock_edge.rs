//! #1659: a stock-source Face whose last row is tangent to the stock's
//! edge, above the stock top and with no part in the document, read a
//! false `Warning::Gouge` and the post refused the program. The stock's
//! outline carries vertices on its straight sides, on the rows' own
//! lines; the Boundary wall reading (`sim::verify::section`, no model)
//! excuses a row that crosses the rim, but counted only a crossing
//! through an edge's interior - a row run exactly through a vertex was
//! read as a move inside the region, tangent to the far side. Now a row
//! through a vertex from one side to the other crosses the rim too. A
//! real cut into a part near that edge is still refused.
//!
//! Provenance: the issue's own repro (catalog mill, box stock, Face on
//! the stock), over the section and solid laws; no vendor material.
//!
//! #7115: a bull-nose Face runs its corner radius past each free Y edge,
//! so its flat reaches the stock edge; an edge with a wall, a fixture, an
//! open boundary or a protected item beside it keeps the tangent row.
//!
//! Gate map (#1659, #7115): covers app::operation::generate (the Face on a
//! stock source), app::operation::face_beside,
//! app::operation::keep_law, app::posting.

mod area_support;

use area_support::*;
use camcraft_app::commands::{GenerateOperation, SetOperationDoNotTouch, TagFixture};
use camcraft_app::operation::DoNotTouch;
use camcraft_app::posting;
use camcraft_app::tools::{Tool, ToolKind};
use camcraft_app::verify::Warning;

/// The issue's 4 mm two-flute mill.
const MILL: &str = "EM-0400-2FL";
/// The stock: 64 x 64 x 32 at (30, 30, 0), so x and y -2..62, z 0..32.
const CUT_Z: f64 = 34.0;

/// The issue's job: the mill, the box stock and (when given) a part.
fn job(part: Option<camcraft_app::geometry::Mesh>) -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    let tool = catalog().into_iter().find(|(n, _)| *n == MILL).map(|(_, t)| t).expect("tool");
    h.execute(&world, AddTool::new(&world, MILL, tool).expect("tool"));
    if let Some(m) = part {
        h.execute(&world, ImportModel::from_mesh("part", m));
    }
    let at = Location { pos: Point3::new(30.0, 30.0, 0.0), ..Default::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 64.0, dy: 64.0, dz: 32.0 }, at).expect("stock"));
    (world, h)
}

/// The issue's Face on the stock: stepover 3, cut Z 34, clearance Z 45;
/// its cached path's warnings and its last cutting row's move number.
fn face_on_stock(world: &World, h: &mut History) -> (Vec<Warning>, usize) {
    let mut p = face(CUT_Z);
    if let OpParams::Face { stepover, clearance_z, .. } = &mut p {
        *stepover = 3.0;
        *clearance_z = Height::fixed(45.0);
    }
    h.execute(world, CreateOperation::new(world, "F1", MILL, SrcRef::Stock, p).expect("create"));
    h.execute(world, GenerateOperation::new(world, "F1").expect("generate"));
    let e = model::find_by_name(world, "F1").expect("op");
    let tp = model::toolpath_of(world, &e).expect("cached path");
    let last = tp.path.moves.iter().rposition(|m| m.kind == MoveKind::Feed).expect("a cutting row");
    let row = &tp.path.moves[last];
    assert!((row.from.y - 60.0).abs() < 1e-9 && (row.to.y - 60.0).abs() < 1e-9, "the last row is y 60: {row:?}");
    (tp.warnings.clone(), last)
}

fn gouges(w: &[Warning]) -> Vec<usize> {
    w.iter().filter_map(|w| if let Warning::Gouge { at } = w { Some(*at) } else { None }).collect()
}

fn nc(tag: &str) -> std::path::PathBuf {
    std::env::temp_dir().join(format!("camcraft-face-stock-edge-{tag}-{}.nc", std::process::id()))
}

#[test]
fn a_face_row_tangent_to_the_stock_edge_in_air_with_no_part_is_clean_and_posts() {
    let (world, mut h) = job(None);
    let (warns, last) = face_on_stock(&world, &mut h);
    assert_eq!(last, 43, "the issue's move 42, one later since #6549 adds the rapid to the feed height");
    assert!(warns.iter().all(|w| !w.blocks_post()), "no part, no material in the way: {warns:?}");
    let out = nc("clean");
    let _ = std::fs::remove_file(&out);
    posting::post_setup(&world, &out).unwrap_or_else(|e| panic!("the clean Face posts: {e}"));
    assert!(out.exists(), "the program was written");
    let _ = std::fs::remove_file(&out);
}

/// The post is refused and nothing is written.
fn assert_refused(world: &World, tag: &str) {
    let out = nc(tag);
    let _ = std::fs::remove_file(&out);
    let err = posting::post_setup(world, &out).expect_err("a gouge blocks the post");
    assert!(err.contains("post blocked"), "{tag}: {err}");
    assert!(!out.exists(), "{tag}: blocked output is never written");
}

#[test]
fn the_same_face_over_a_part_whose_top_stands_above_cut_z_is_refused() {
    // A 40 x 40 part in the stock's middle, its top at 36: 2 mm over the
    // Face's cut Z.
    let part = cube(Point3::new(10.0, 10.0, 0.0), Point3::new(50.0, 50.0, 36.0));
    let (world, mut h) = job(Some(part));
    let (warns, _) = face_on_stock(&world, &mut h);
    assert!(!gouges(&warns).is_empty(), "a row through the part is a gouge: {warns:?}");
    assert_refused(&world, "part-top");
}

#[test]
fn a_tangent_last_row_0_02_mm_into_a_part_is_refused() {
    // A part whose -Y wall stands at y 61.98 along the stock's +Y edge,
    // its top over cut Z: the last row's edge (y 62) is 0.02 mm into it,
    // twice the gouge tolerance; every other row clears it by 3 mm.
    let part = cube(Point3::new(10.0, 61.98, 0.0), Point3::new(50.0, 66.0, 36.0));
    let (world, mut h) = job(Some(part));
    let (warns, last) = face_on_stock(&world, &mut h);
    assert_eq!(gouges(&warns), vec![last], "only the tangent row cuts into the part: {warns:?}");
    assert_refused(&world, "tangent-0.02");
}

/// #7115: a 10 mm bull nose with a 1 mm corner radius; its flat is 4 mm.
const BULL: &str = "Bull";
const CORNER: f64 = 1.0;

fn add_bull(world: &World, h: &mut History) {
    let mill = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog");
    let bull = Tool { kind: ToolKind::BullNose, corner_r: CORNER, ..mill };
    h.execute(world, AddTool::new(world, BULL, bull).expect("bull nose"));
}

/// The lowest and the highest row of a path, with the warnings that block.
fn outer_rows(world: &World, h: &mut History) -> (f64, f64, Vec<Warning>) {
    h.execute(world, GenerateOperation::new(world, "F1").expect("generate"));
    let e = model::find_by_name(world, "F1").expect("op");
    let tp = model::toolpath_of(world, &e).expect("cached path");
    let f = feeds(&tp.path);
    let blocks = tp.warnings.iter().filter(|w| w.blocks_post()).cloned().collect();
    (-max_by(&f, |p| -p.y), max_by(&f, |p| p.y), blocks)
}

/// The stock of [`job`] (y -2..62) with a bull-nose Face on it.
fn bull_job(part: Option<camcraft_app::geometry::Mesh>) -> (World, History) {
    let (world, mut h) = job(part);
    add_bull(&world, &mut h);
    h.execute(&world, CreateOperation::new(&world, "F1", BULL, SrcRef::Stock, face(CUT_Z)).expect("create"));
    (world, h)
}

#[test]
fn a_bull_nose_face_puts_its_flat_on_both_free_stock_edges() {
    let (world, mut h) = bull_job(None);
    let (lo, hi, blocks) = outer_rows(&world, &mut h);
    assert!((lo - (-2.0 + R - CORNER)).abs() < EPS && (hi - (62.0 - R + CORNER)).abs() < EPS, "rows {lo}..{hi}");
    assert!(blocks.is_empty(), "{blocks:?}");
}

#[test]
fn a_bull_nose_face_keeps_the_tangent_row_at_a_wall() {
    // The part's wall stands on the stock's +Y edge, its top over Cut Z.
    let part = cube(Point3::new(10.0, 62.0, 0.0), Point3::new(50.0, 66.0, 36.0));
    let (world, mut h) = bull_job(Some(part));
    let (lo, hi, blocks) = outer_rows(&world, &mut h);
    assert!((hi - (62.0 - R)).abs() < EPS, "the row at the wall is tangent to it: {hi}");
    assert!((lo - (-2.0 + R - CORNER)).abs() < EPS, "the free edge still gets the flat: {lo}");
    assert!(blocks.is_empty(), "the cutter does not enter the wall: {blocks:?}");
}

#[test]
fn a_bull_nose_face_keeps_the_tangent_row_at_a_protected_item() {
    // 1.4 mm past the edge with a 1 mm clearance: the tangent row keeps it,
    // the 1 mm overrun would leave 0.4 mm. The wall itself is out of reach.
    let part = cube(Point3::new(10.0, 63.4, 0.0), Point3::new(50.0, 66.0, 36.0));
    let (world, mut h) = bull_job(Some(part));
    let e = model::find_by_name(&world, "part").expect("part");
    let faces = model::features_of(&world, &e).expect("features").faces.clone();
    let picks = faces.iter().map(|f| GeoSel { entity: "part".into(), feature: FeatureSel::Face(f.id) }).collect();
    let dnt = DoNotTouch { clearance: 1.0, picks };
    h.execute(&world, SetOperationDoNotTouch::new(&world, "F1", dnt).expect("protect"));
    let (_, hi, blocks) = outer_rows(&world, &mut h);
    assert!((hi - (62.0 - R)).abs() < EPS, "the row beside the item is tangent to the edge: {hi}");
    assert!(blocks.is_empty(), "{blocks:?}");
}

/// A fixture along the stock's +Y side, its near face at `y`.
fn plant_jaw(world: &World, h: &mut History, y: f64, top: f64) {
    let jaw = model::spawn(world, "Jaw");
    let mesh = cube(Point3::new(10.0, y, 0.0), Point3::new(50.0, y + 8.0, top));
    model::set_facets(world, &jaw, mesh.facets.to_vec().into());
    model::set_rev(world, &jaw, 1);
    h.execute(world, TagFixture::new(world, "Jaw", None).expect("tagged"));
}

/// The +Y row runs `over` past the tangent row, the -Y edge stays free and
/// the program posts.
fn assert_high_row(world: &World, h: &mut History, over: f64, case: &str) {
    let (lo, hi, blocks) = outer_rows(world, h);
    assert!((hi - (62.0 - R + over)).abs() < EPS, "{case}: the +Y row is at {hi}");
    assert!((lo - (-2.0 + R - CORNER)).abs() < EPS, "{case}: the free edge still gets the flat: {lo}");
    assert!(blocks.is_empty(), "{case}: {blocks:?}");
}

#[test]
fn a_bull_nose_face_keeps_the_tangent_row_at_a_fixture() {
    // The fixture law reads contact as a strike, so a jaw that stands one
    // corner radius out would be struck too.
    for (y, top, over) in [(62.4, 36.0, 0.0), (62.0 + CORNER, 36.0, 0.0), (63.5, 36.0, CORNER), (62.4, 30.0, CORNER)] {
        let (world, mut h) = bull_job(None);
        plant_jaw(&world, &mut h, y, top);
        assert_high_row(&world, &mut h, over, &format!("jaw at y {y}, top {top}"));
    }
}

#[test]
fn a_bull_nose_face_keeps_the_tangent_row_where_only_the_holder_meets_a_fixture() {
    // A 40 mm holder reaches 15 mm past the cutter: y 77 from the tangent
    // row, y 78 with the overrun. The jaw stands up beside the holder.
    for (y, over) in [(77.5, 0.0), (78.5, CORNER)] {
        let (world, mut h) = job(None);
        let mill = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog");
        let bull = Tool { kind: ToolKind::BullNose, corner_r: CORNER, holder_d: 40.0, ..mill };
        let top = CUT_Z + bull.flute_len + bull.shank_len + 5.0;
        h.execute(&world, AddTool::new(&world, BULL, bull).expect("bull nose"));
        let mut p = face(CUT_Z);
        if let OpParams::Face { clearance_z, .. } = &mut p {
            *clearance_z = Height::fixed(top + 10.0);
        }
        h.execute(&world, CreateOperation::new(&world, "F1", BULL, SrcRef::Stock, p).expect("create"));
        plant_jaw(&world, &mut h, y, top);
        assert_high_row(&world, &mut h, over, &format!("tall jaw at y {y}"));
    }
}

#[test]
fn a_bull_nose_face_never_crosses_an_open_boundary() {
    // The rim edge at y 20 of the block; nothing stands beyond it, so no
    // gouge check would name a crossing.
    let world = block_world();
    let mut h = History::default();
    add_bull(&world, &mut h);
    let (lo, hi) = stock_box(&world);
    let north = rim_edge(&world, |q| (q[1] - 20.0).abs() < 1e-9);
    let top = top_face(&world, "part", 10.0);
    for side in [ChainSide::Inside, ChainSide::Outside] {
        let a = AreaControls { open: Some(OpenBoundary { picks: pick("part", north.clone()), side }), ..Default::default() };
        let mut o = op(sel("part", top.clone()), face(10.0), a);
        o.tool = BULL.into();
        let (t, _) = run(&world, &o).expect("open-boundary face");
        let f = feeds(&t);
        let (low, high) = (-max_by(&f, |p| -p.y), max_by(&f, |p| p.y));
        let (at_chain, at_stock) = match side {
            ChainSide::Inside => (high + R - 20.0, lo.y - (low - R)),
            _ => (20.0 - (low - R), high + R - hi.y),
        };
        assert!(at_chain.abs() < EPS, "{side:?}: the edge rides the chain, {at_chain} past it");
        assert!((at_stock - CORNER).abs() < EPS, "{side:?}: the flat reaches the stock edge, {at_stock} past it");
    }
}
