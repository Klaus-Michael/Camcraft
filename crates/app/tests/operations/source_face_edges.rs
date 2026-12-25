//! #6582: the boundary between two source faces of an import is a feature
//! edge, also where the faces are tangent. `filleted_block` (a block with a
//! 3 mm fillet tangent to its walls) from STEP (its B-rep face table) and
//! from `.sc` (its SolidCraft face record): the fillet-wall boundary is a
//! pickable edge chain, a click on it picks it, a 2D Contour takes it and
//! the pick follows a `.sc` re-import.
//! The same facets with no record (an STL) keep the rule of #692; inside
//! one source face (a cylinder wall) the crease rule stays.
//! Provenance: our own pins over our own fixtures; no vendor material.
//!
//! Gate map (#6582): covers app::pick::feature_graph,
//! app::pick::source_partition, app::pick::feature_sel,
//! app::pick::feature_pick, app::commands (ImportModel, CreateOperation,
//! GenerateOperation, UpdateModel), app::commands::update_model_follow.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, SetStock, UpdateModel};
use camcraft_app::geometry::source_faces::{FaceName, SourceFaces};
use camcraft_app::geometry::{Mesh, Point3, Triangle, cylinder};
use camcraft_app::machining2d::{Lead, Side};
use camcraft_app::machining3d::Entry3D;
use camcraft_app::model;
use camcraft_app::operation::{self, FeatureSel, GeoSel, Height, OpParams, OpStatus, SrcRef};
use camcraft_app::pick::{
    self, EdgeUnit, FeatureGraph, PickKinds, PickQuery, PickRay, PickTarget, Projection, SourcePartition,
    check_pickable,
};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;
use flecs_ecs::prelude::World;

pub(super) const TOOL: &str = "EM-0600-4FL";

fn testdata(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/models").join(name)
}

/// A world holding `import` as "part".
pub(super) fn world_with(import: ImportModel) -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, import.renamed("part"));
    (world, h)
}

pub(super) fn import(file: &str) -> ImportModel {
    ImportModel::new(&testdata(file)).unwrap_or_else(|e| panic!("{file} imports: {e:?}"))
}

/// The source face of each facet of "part", from the record its import landed.
pub(super) fn source_of(world: &World) -> Option<Vec<u32>> {
    let e = model::find_by_name(world, "part")?;
    let n = model::facets_of(world, &e)?.len();
    let face = |i: usize| -> Option<u32> {
        camcraft_app::brep_faces::of(world, &e)
            .and_then(|t| t.face_of(i))
            .or_else(|| camcraft_app::source_faces::of(world, &e).and_then(|r| r.face_of(i)))
    };
    (0..n).map(face).collect()
}

pub(super) fn graph(world: &World) -> Arc<FeatureGraph> {
    pick::graph_of(world, "part").expect("the part's graph")
}

pub(super) fn unit_normal(t: &Triangle) -> [f64; 3] {
    let n = (t.b - t.a).cross(t.c - t.a);
    let m = n.dot(n).sqrt();
    [n.x / m, n.y / m, n.z / m]
}

/// The topology edges between two facets of different source faces that
/// bend less than the crease angle: the tangent source-face boundaries.
fn tangent_seams(g: &FeatureGraph, tris: &[Triangle], faces: &[u32]) -> Vec<u32> {
    let cos = pick::feature_graph::CREASE_DEG.to_radians().cos();
    let f = &g.features;
    (0..f.edges.len())
        .filter(|&i| {
            let e = &f.edges[i];
            let [a, b, _] = e.facets;
            let (a, b) = (a as usize, b as usize);
            if e.n_facets != 2 || faces[a] == faces[b] {
                return false;
            }
            let (na, nb) = (unit_normal(&tris[a]), unit_normal(&tris[b]));
            na[0] * nb[0] + na[1] * nb[1] + na[2] * nb[2] > cos
        })
        .filter_map(|i| u32::try_from(i).ok())
        .collect()
}

pub(super) fn facets(world: &World) -> Arc<[Triangle]> {
    let e = model::find_by_name(world, "part").expect("part");
    model::facets_of(world, &e).expect("facets")
}

/// A click straight at the middle of topology edge `edge` from outside,
/// along the mean normal of its two facets; the pick and its chain.
fn click_edge(world: &World, edge: u32) -> (pick::FeaturePick, Option<FeatureSel>) {
    let g = graph(world);
    let tris = facets(world);
    let e = &g.features.edges[edge as usize];
    let (na, nb) = (unit_normal(&tris[e.facets[0] as usize]), unit_normal(&tris[e.facets[1] as usize]));
    let n = [na[0] + nb[0], na[1] + nb[1], na[2] + nb[2]];
    let m = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
    let n = [n[0] / m, n[1] / m, n[2] / m];
    let (a, b) = g.edge_ends(edge).expect("ends");
    let mid = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0, (a[2] + b[2]) / 2.0];
    let q = PickQuery {
        ray: PickRay {
            origin: [mid[0] + 100.0 * n[0], mid[1] + 100.0 * n[1], mid[2] + 100.0 * n[2]],
            dir: [-n[0], -n[1], -n[2]],
            projection: Projection::Ortho,
        },
        radius: 0.05,
        radius_per_depth: 0.0,
        kinds: PickKinds::EDGES,
        through: false,
    };
    pick::pick_selection(world, &q, EdgeUnit::Chain, |_| false).expect("the click lands")
}

/// The tangent seams of the imported part, checked to exist.
pub(super) fn seams_of(world: &World) -> Vec<u32> {
    let faces = source_of(world).expect("the import landed its face record");
    let seams = tangent_seams(&graph(world), &facets(world), &faces);
    assert!(!seams.is_empty(), "the fillet meets its walls tangent: some source boundary bends under 40 degrees");
    seams
}

/// A tangent seam whose tangent chain is a feature chain, on the wall side
/// (one facet vertical) when `wall`, else on the top side (one facet flat):
/// the plain fillet at X -20, whose seams run straight along it. (The
/// sloped fillet at X +20 ends in fans whose own seams the chain rule joins
/// tangent to its boundary: its tangent seams are edges, but their chains
/// are not feature chains - see the decision record.)
fn clean_seam(world: &World, wall: bool) -> u32 {
    let g = graph(world);
    let tris = facets(world);
    let seams = seams_of(world);
    let on_side = |e: u32| {
        let te = &g.features.edges[e as usize];
        te.facets[..2].iter().any(|&t| {
            let nz = unit_normal(&tris[t as usize])[2].abs();
            if wall { nz < 1e-6 } else { nz > 1.0 - 1e-9 }
        })
    };
    let clean = |e: u32| g.chains().iter().find(|c| c.edges.contains(&e)).is_some_and(|c| pick::is_feature_chain(&g, c));
    seams.into_iter().find(|&e| on_side(e) && clean(e)).expect("a tangent seam on a clean feature chain")
}

/// The record's tangent seams are feature edges, and a click on one picks a
/// feature chain along them.
fn assert_tangent_chain_pickable(world: &World) {
    let seams = seams_of(world);
    let g = graph(world);
    let missing: Vec<_> = seams.iter().filter(|e| g.edges.binary_search(e).is_err()).collect();
    assert!(missing.is_empty(), "{} of {} tangent source boundaries are no feature edge", missing.len(), seams.len());
    for wall in [false, true] {
        assert_click_picks_tangent_chain(world, &seams, clean_seam(world, wall));
    }
}

/// A click on tangent seam `seam` picks a pickable chain of tangent seams.
fn assert_click_picks_tangent_chain(world: &World, seams: &[u32], seam: u32) {
    let g = graph(world);
    let (p, sel) = click_edge(world, seam);
    assert_eq!(p.entity, "part");
    let PickTarget::Edge { edge } = p.target else { panic!("an edge pick, got {:?}", p.target) };
    assert!(seams.contains(&edge), "the click lands on a tangent source boundary, got edge {edge}");
    let Some(FeatureSel::Chain(id)) = sel else { panic!("the edge pick stores a chain, got {sel:?}") };
    let pick = GeoSel { entity: "part".into(), feature: FeatureSel::Chain(id) };
    assert_eq!(check_pickable(world, &pick), Ok(()), "the picked chain is pickable by id too");
    let chain = model::resolve_chain_in(&g.features, g.sides.as_ref(), id).expect("the chain resolves");
    assert!(chain.edges.iter().all(|e| seams.contains(e)), "the chain runs along the tangent boundary only");
}

/// Pin 1: STEP.
#[test]
fn a_step_fillet_meets_its_wall_on_a_pickable_tangent_chain() {
    let (world, _h) = world_with(import("filleted_block.step"));
    assert!(model::find_by_name(&world, "part").and_then(|e| camcraft_app::brep_faces::of(&world, &e)).is_some());
    assert_tangent_chain_pickable(&world);
}

/// Pin 2: `.sc`.
#[test]
fn an_sc_fillet_meets_its_wall_on_a_pickable_tangent_chain() {
    let (world, _h) = world_with(import("filleted_block.sc"));
    assert!(model::find_by_name(&world, "part").and_then(|e| camcraft_app::source_faces::of(&world, &e)).is_some());
    assert_tangent_chain_pickable(&world);
}

/// Pin 3: the same facets with no record (as an STL hands them in) keep
/// today's graph: no tangent boundary is a feature edge.
#[test]
fn the_same_facets_with_no_record_have_no_tangent_edge() {
    let step = import("filleted_block.step");
    let mesh = step.mesh().clone();
    let (with, _h) = world_with(step);
    let seams = seams_of(&with);
    let (bare, _h2) = world_with(ImportModel::from_mesh("part", mesh));
    assert!(source_of(&bare).is_none(), "a mesh handed in has no record");
    let g = graph(&bare);
    assert!(seams.iter().all(|e| g.edges.binary_search(e).is_err()), "no tangent boundary is an edge without a record");
    assert!(g.edges.len() < graph(&with).edges.len());
}

/// A closed cylinder (r 10, h 20, 48 chords) with its source faces: the
/// wall is face 0 (or faces 0 and 3, split in two halves by angle), the
/// caps faces 1 and 2 (or the top cap faces 1 and 4, split in two coplanar
/// halves).
pub(super) fn cylinder_with(split_wall: bool, split_cap: bool) -> ImportModel {
    let mesh: Mesh = cylinder(20.0, 20.0, 48);
    let face = |t: &Triangle| -> u32 {
        let n = unit_normal(t);
        if n[2] > 0.5 {
            return if split_cap && t.a.y + t.b.y + t.c.y < 0.0 { 4 } else { 1 };
        }
        if n[2] < -0.5 {
            return 2;
        }
        if split_wall && t.a.y + t.b.y + t.c.y < 0.0 { 3 } else { 0 }
    };
    let tri_face: Vec<u32> = mesh.facets.iter().map(face).collect();
    let names = (0..5).map(|f| FaceName { name: format!("F{f}"), verified: true, former: None }).collect();
    let record = SourceFaces::from_tri_face(&tri_face, names).expect("every face is named");
    ImportModel::from_mesh("part", mesh).with_source_faces(Some(Arc::new(record)))
}

/// Pin 4: one curved source face shows no tessellation edge - only its two
/// rims; split in two source faces, its two seam lines join them.
#[test]
fn a_cylinder_wall_of_one_source_face_shows_only_its_rims() {
    let (world, _h) = world_with(cylinder_with(false, false));
    assert!(source_of(&world).is_some(), "the record landed");
    assert_eq!(graph(&world).edges.len(), 96, "two 48-chord rims, no wall seam");
    let (split, _h2) = world_with(cylinder_with(true, false));
    let g = graph(&split);
    let added = g.edges.len() - 96;
    assert!(added >= 2, "the two source seams of a split wall are edges, got {added} more");
}

/// Pin 5: a 2D Contour takes the picked tangent chain and generates.
#[test]
fn a_contour_takes_the_picked_tangent_chain() {
    let (world, _h) = contoured();
    let e = model::find_by_name(&world, "C").expect("op");
    assert_eq!(operation::status_of(&world, &e), OpStatus::Ok);
    let path = model::toolpath_of(&world, &e).expect("path").path;
    assert!(path.moves.iter().any(|m| m.kind == camcraft_app::cl::MoveKind::Feed), "the chain is cut");
}

/// The `.sc` part re-imported 5 mm higher (its chain ids move): the Contour's
/// tangent chain pick follows its SolidCraft faces like a sharp one (#4215).
#[test]
fn a_tangent_chain_pick_follows_its_face_names_at_a_reimport() {
    let (world, mut h) = contoured();
    let rec = model::find_by_name(&world, "part").and_then(|e| camcraft_app::source_faces::of(&world, &e)).expect("rec");
    let up = |p: Point3| Point3::new(p.x, p.y, p.z + 5.0);
    let moved = Mesh::from_facets(facets(&world).iter().map(|t| Triangle::new(up(t.a), up(t.b), up(t.c))).collect());
    let upd = UpdateModel::new(&world, "part", moved).expect("an update").with_source_faces(Some(rec));
    let report = upd.follow_report().clone();
    h.execute(&world, upd);
    assert!(report.lost.is_empty(), "{:?}", report.lost);
    assert_eq!(report.followed.len(), 1, "the edge pick follows: {:?}", report.followed);
    assert_eq!(report.followed[0].kind, "edge");
}

/// "part" from the `.sc` file, a stock, the tool and a 2D Contour "C" on the
/// tangent chain a click on the fillet's wall seam picks, generated.
fn contoured() -> (World, History) {
    let (world, mut h) = world_with(import("filleted_block.sc"));
    let (_, sel) = click_edge(&world, clean_seam(&world, true));
    let pick = GeoSel { entity: "part".into(), feature: sel.expect("a chain") };
    h.execute(
        &world,
        SetStock::new(&world, StockShape::Box { dx: 80.0, dy: 80.0, dz: 40.0 }, Location::default()).expect("stock"),
    );
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog");
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
    let (lo, hi) = z_span(&world);
    let params = contour_params(lo, hi);
    h.execute(&world, CreateOperation::new(&world, "C", TOOL, SrcRef::Selection(vec![pick]), params).expect("create"));
    h.execute(&world, GenerateOperation::new(&world, "C").expect("generate"));
    (world, h)
}

pub(super) fn z_span(world: &World) -> (f64, f64) {
    let tris = facets(world);
    let zs = tris.iter().flat_map(|t| [t.a.z, t.b.z, t.c.z]);
    zs.fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), z| (lo.min(z), hi.max(z)))
}

/// A plain open-chain Contour from `hi` down to `lo`, cut on the chain's auto side.
pub(super) fn contour_params(lo: f64, hi: f64) -> OpParams {
    OpParams::Contour {
        floor_stock: 0.0,
        tilt: None,
        stock_to_leave: 0.0,
        clearance_z: Height::fixed(hi + 20.0),
        retract_z: Height::fixed(hi + 10.0),
        top_z: Height::fixed(hi),
        bottom_z: Height::fixed(lo),
        stepdown: 5.0,
        feed: 800.0,
        plunge_feed: 200.0,
        climb: true,
        side: Side::Auto,
        lead: Lead::None,
        tolerance: 0.01,
        tab_count: 0,
        tab_width: 0.0,
        tab_height: 0.0,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        blend_turns: false,
        blend_radius: None,
        links: camcraft_app::links::Links::PLANAR,
        chain_overrides: Vec::new(),
        finish: None,
        finish_feed: None,
        picks: Default::default(),
    }
}

/// Pin 6: the graph caches key on the partition too - the same facets
/// with and without a record never share a graph, in either order, by
/// allocation or by content; a partition that does not tile the facets is
/// no partition.
#[test]
fn the_same_facets_with_and_without_a_record_never_share_a_graph() {
    let cmd = cylinder_with(true, false);
    let tris: Arc<[Triangle]> = cmd.mesh().facets.clone();
    let part = SourcePartition::of_names(cmd.source_faces().expect("record"));
    let with = pick::feature_graph_shared_in(&tris, Some(&part));
    let bare = pick::feature_graph_shared_in(&tris, None);
    assert_eq!(bare.edges.len(), 96, "no record: the two rims");
    assert!(with.edges.len() > 96, "the record adds the wall's two source seams");
    assert!(Arc::ptr_eq(&bare, &pick::feature_graph_shared(&tris)), "the plain call is the no-record graph");
    assert!(Arc::ptr_eq(&with, &pick::feature_graph_shared_in(&tris, Some(&part))), "a hit keeps the record's");
    let copy: Vec<Triangle> = tris.to_vec();
    assert_eq!(pick::feature_graph_cached_in(&copy, None).edges.len(), 96);
    assert_eq!(pick::feature_graph_cached_in(&copy, Some(&part)).edges.len(), with.edges.len());
    let short = SourcePartition::of_tri_face(&[0, 1]);
    assert_eq!(pick::feature_graph_cached_in(&copy, Some(&short)).edges.len(), 96, "a record of other facets");
    // Two different records on one facet allocation never share a graph.
    let one_face = SourcePartition::of_tri_face(&vec![0; tris.len()]);
    assert_eq!(pick::feature_graph_shared_in(&tris, Some(&one_face)).edges.len(), 96, "one source face: no seam");
    assert!(Arc::ptr_eq(&with, &pick::feature_graph_shared_in(&tris, Some(&part))), "the first record's graph stays");
}
