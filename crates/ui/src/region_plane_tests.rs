//! #6866: the machined area of a 3+2-indexed operation draws on the
//! operation's own tilted plane, at its region level: the fill of each
//! selected operation, its outline, the Boundary group's area preview,
//! and an open boundary's end squares and side arrows. An operation
//! without a tilt draws exactly as before, and a playback work turn
//! applies once, on top.
//!
//! Gate map: covers ui::region_plane, ui::boundary_viz, ui::boundary_draft,
//! ui::boundary_summary, ui::egui_app::world, ui::interact.
//! Provenance: our own fixtures - a box stock and a part laid square to
//! the tilted frame, so every expected point is read in the frame.

use camcraft_app::cl::TiltedFrame;
use camcraft_app::commands::{AddTool, CreateOperation, ImportModel, SelectEntity, SetStock};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{Mesh, Point3, Triangle, cube, feature};
use camcraft_app::model;
use camcraft_app::operation::{self, ChainSide, FeatureSel, GeoSel, Height, HeightReference, OpParams, OpType, OpenBoundary, SrcRef, Tilt};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;

use super::RegionPlane;
use crate::boundary_viz::MarkKind;
use crate::state::{CommandKind, State};
use crate::work_turn::TurnView;

/// The two indexes: the part is laid square to `A`.
const A: f64 = 30.0;
const B: f64 = -40.0;
/// f32 vertices, read back through the frame.
const EPS: f64 = 2e-3;
/// The part in `A`'s frame: -10..70 x -10..20 x -40..0.
const PART: [[f64; 3]; 2] = [[-10.0, -10.0, -40.0], [70.0, 20.0, 0.0]];
/// The upright box stock: the part's world box grown by this.
const PAD: f64 = 5.0;
/// The Pocket's top: the part's top along `A`'s axis.
const TOP: f64 = 0.0;

fn tilt(a: f64) -> Tilt {
    Tilt { a_deg: a, b_deg: 0.0, origin: [4.0, -3.0, 2.0], basis_version: 1 }
}

fn frame(a: f64) -> TiltedFrame {
    tilt(a).frame().expect("a frame")
}

fn local(f: &TiltedFrame, v: [f32; 3]) -> Point3 {
    f.to_local(Point3::new(f64::from(v[0]), f64::from(v[1]), f64::from(v[2])))
}

/// An axis-aligned box of `A`'s frame, placed in the world.
fn laid(lo: Point3, hi: Point3) -> Mesh {
    let f = frame(A);
    let m = cube(lo, hi);
    Mesh::from_facets(m.facets.iter().map(|t| Triangle::new(f.to_world(t.a), f.to_world(t.b), f.to_world(t.c))).collect())
}

fn with_tilt(mut p: OpParams, t: Option<Tilt>) -> OpParams {
    let (OpParams::Face { tilt, .. } | OpParams::Pocket { tilt, .. }) = &mut p else { panic!("a Face or a Pocket") };
    *tilt = t;
    p
}

/// A Face at the stock top, so its plane is not the Pocket's (a new Face
/// cuts to the part top, #7910).
fn face(t: Option<Tilt>) -> OpParams {
    let mut p = crate::state::OpUi::default().params;
    if let OpParams::Face { cut_z, .. } = &mut p {
        *cut_z = Height::of(HeightReference::TopOfStock, 0.0);
    }
    with_tilt(p, t)
}

fn pocket(t: Option<Tilt>) -> OpParams {
    let mut p = operation::retype_params(&face(None), OpType::Pocket.ordinal());
    if let OpParams::Pocket { top_z, .. } = &mut p {
        *top_z = Height::of(HeightReference::TopOfModel, 0.0);
    }
    with_tilt(p, t)
}

/// The eight corners of the box `lo`..`hi`.
fn corners(lo: [f64; 3], hi: [f64; 3]) -> Vec<Point3> {
    [lo[0], hi[0]].into_iter().flat_map(|x| [lo[1], hi[1]].into_iter().flat_map(move |y| [lo[2], hi[2]].map(|z| Point3::new(x, y, z)))).collect()
}

/// The part's world box (the corners of the laid box).
fn part_box() -> ([f64; 3], [f64; 3]) {
    let w: Vec<Point3> = corners(PART[0], PART[1]).into_iter().map(|c| frame(A).to_world(c)).collect();
    let m = |g: fn(&Point3) -> f64, s: f64| w.iter().map(|p| s * g(p)).fold(f64::MIN, f64::max) * s;
    ([m(|p| p.x, -1.0), m(|p| p.y, -1.0), m(|p| p.z, -1.0)], [m(|p| p.x, 1.0), m(|p| p.y, 1.0), m(|p| p.z, 1.0)])
}

/// The stock's eight world corners.
fn stock_corners() -> Vec<Point3> {
    let (lo, hi) = part_box();
    corners(lo.map(|v| v - PAD), hi.map(|v| v + PAD))
}

/// The stock seen in `f`: its top along the tool axis, and its local
/// XY bounds (min x, max x, min y, max y) - the outline a Face covers.
fn stock_in(f: &TiltedFrame) -> (f64, [f64; 4]) {
    let l: Vec<Point3> = stock_corners().into_iter().map(|c| f.to_local(c)).collect();
    let m = |g: fn(&Point3) -> f64, s: f64| l.iter().map(|p| s * g(p)).fold(f64::MIN, f64::max) * s;
    (m(|p| p.z, 1.0), [m(|p| p.x, -1.0), m(|p| p.x, 1.0), m(|p| p.y, -1.0), m(|p| p.y, 1.0)])
}

/// The part, an upright box stock around it and a tool; the named
/// operations on Stock.
fn doc(ops: &[(&str, OpParams)]) -> State {
    let mut state = State::new();
    let (lo, hi) = part_box();
    // A box stock stands on its placement: centred in X and Y, its floor at Z.
    let pos = Point3::new((lo[0] + hi[0]) * 0.5, (lo[1] + hi[1]) * 0.5, lo[2] - PAD);
    let shape = StockShape::Box { dx: hi[0] - lo[0] + 2.0 * PAD, dy: hi[1] - lo[1] + 2.0 * PAD, dz: hi[2] - lo[2] + 2.0 * PAD };
    let stock = SetStock::new(&state.world, shape, Location { pos, ..Location::default() }).expect("stock");
    state.history.execute(&state.world, stock);
    let part = laid(Point3::new(PART[0][0], PART[0][1], PART[0][2]), Point3::new(PART[1][0], PART[1][1], PART[1][2]));
    state.history.execute(&state.world, ImportModel::from_mesh("part", part));
    let tool = catalog().into_iter().find(|(n, _)| *n == "EM-0400-2FL").expect("tool").1;
    state.history.execute(&state.world, AddTool::new(&state.world, "tool", tool).expect("tool"));
    for (name, params) in ops {
        let op = CreateOperation::new(&state.world, name, "tool", SrcRef::Stock, params.clone()).expect("op");
        state.history.execute(&state.world, op);
    }
    state
}

/// The part's top edge at local Y 20, across its whole width.
fn top_edge(state: &State) -> GeoSel {
    let f = frame(A);
    let e = model::find_by_name(&state.world, "part").expect("part");
    let feats = model::features_of(&state.world, &e).expect("features");
    let edge = feature::chains(&feats)
        .into_iter()
        .find(|c| {
            let p = feature::chain_points(&feats, c);
            !c.closed && p.len() >= 2 && p.iter().all(|q| {
                let l = f.to_local(Point3::new(q[0], q[1], q[2]));
                l.z.abs() < 1e-6 && (l.y - 20.0).abs() < 1e-6
            })
        })
        .expect("the edge");
    GeoSel { entity: "part".into(), feature: FeatureSel::Chain(edge.id) }
}

fn open(state: &mut State, name: &str) {
    state.pending.push_back(CommandKind::Select(Some(name.into())));
    state.drain_actions();
    state.sync_ops_ui();
}

/// Mark `name` selected too: a multi-selection.
fn also_select(state: &mut State, name: &str) {
    assert!(SelectEntity::new(Some(name)).add_to(&state.world, &mut state.selection), "op");
}

/// The scene's filled parts (the region fills and the area preview).
fn fills(state: &State) -> Vec<Vec<[f32; 3]>> {
    crate::egui_app::world::collect(state).parts.into_iter().filter(|p| p.fill).map(|p| p.verts).collect()
}

/// Every vertex stands on `f`'s plane at local Z `z`; their local XY
/// bounds (min x, max x, min y, max y).
fn on_plane(f: &TiltedFrame, z: f64, verts: &[[f32; 3]], what: &str) -> [f64; 4] {
    assert!(!verts.is_empty(), "{what}: drawn");
    let mut b = [f64::MAX, f64::MIN, f64::MAX, f64::MIN];
    for v in verts {
        let p = local(f, *v);
        assert!((p.z - z).abs() < EPS, "{what}: {v:?} is at local Z {} not {z}", p.z);
        b = [b[0].min(p.x), b[1].max(p.x), b[2].min(p.y), b[3].max(p.y)];
    }
    b
}

/// The drawn area is the stock outline in the frame: centred on it, and
/// inside it by at most 1.5 mm a side (the region law's own margin).
fn near(b: [f64; 4], want: [f64; 4], what: &str) {
    let mid = |v: [f64; 4]| [(v[0] + v[1]) * 0.5, (v[2] + v[3]) * 0.5];
    let (g, w) = (mid(b), mid(want));
    assert!((g[0] - w[0]).abs() < 0.05 && (g[1] - w[1]).abs() < 0.05, "{what}: local bounds {b:?} off the centre of {want:?}");
    let inside = [b[0] - want[0], want[1] - b[1], b[2] - want[2], want[3] - b[3]];
    assert!(inside.iter().all(|d| (-0.05..1.5).contains(d)), "{what}: local bounds {b:?}, want {want:?}");
}

fn outline(state: &State) -> Vec<[f32; 3]> {
    crate::interact::region_lines(state).into_iter().map(|l| [l[0], l[1], l[2]]).collect()
}

/// The issue's Face: the fill, the outline and the Boundary group's
/// preview stand on the tilted plane at the region level, over the stock
/// as the frame sees it - where the height planes stand.
#[test]
fn a_tilted_face_fills_and_outlines_the_tilted_plane() {
    let mut state = doc(&[("face", face(Some(tilt(A))))]);
    open(&mut state, "face");
    let f = frame(A);
    let (top, stock) = stock_in(&f);
    let parts = fills(&state);
    assert_eq!(parts.len(), 1, "one selected op, one fill");
    near(on_plane(&f, top, &parts[0], "the fill"), stock, "the fill");
    near(on_plane(&f, top, &outline(&state), "the outline"), stock, "the outline");
    // The Cut height plane (a Face without a Top) is the same level.
    let plane = crate::interact::height_planes(&state).into_iter().find(|p| p.name == "Cut").expect("a Cut plane");
    assert!((plane.z - f.origin.z - top).abs() < 1e-9, "the Cut plane is the region level: {}", plane.z);
    state.boundary_view.shown = true;
    crate::boundary_draft::refresh_preview(&mut state);
    let (_, _, plane) = crate::boundary_viz::preview_fill(&state).expect("a preview fill");
    assert!(plane.is_some(), "the preview carries the draft's plane");
    let parts = fills(&state);
    assert_eq!(parts.len(), 2, "the fill and the preview");
    for (i, p) in parts.iter().enumerate() {
        on_plane(&f, top, p, &format!("fill {i}"));
    }
}

/// The user's case: a tilted Pocket with an open boundary on the part's
/// edge. The preview fill, the end squares and the side arrows stand on
/// the tilted plane; the squares sit on the chain's ends and the arrows
/// start on the chain and point into the side the preview fills.
#[test]
fn a_tilted_pocket_open_boundary_draws_its_marks_on_the_tilted_plane() {
    let mut state = doc(&[("pocket", pocket(Some(tilt(A))))]);
    open(&mut state, "pocket");
    let f = frame(A);
    let picks = vec![top_edge(&state)];
    state.op_ui.area.open = Some(OpenBoundary { picks, side: ChainSide::Inside });
    state.boundary_view.shown = true;
    crate::boundary_draft::refresh_preview(&mut state);
    let preview = state.boundary_view.preview.as_ref().expect("a preview");
    assert!(preview.refusal.is_none(), "{:?}", preview.refusal);
    let z = preview.z - f.origin.z;
    assert!((z - TOP).abs() < 1e-9, "the region level is the part top along the axis: {z}");
    let fill = fills(&state);
    assert_eq!(fill.len(), 2, "the selected op's fill and the preview");
    let b = on_plane(&f, TOP, &fill[1], "the preview");
    // The preview keeps one side of the chain (local Y 20).
    let filled_above = b[2] > 20.0 - 0.05;
    assert!(filled_above || b[3] < 20.0 + 0.05, "the preview is one side of the chain: {b:?}");
    let entry = crate::boundary_draft::entries(&state).into_iter().find(|e| e.role.is_open()).expect("the open entry");
    let marks = crate::boundary_viz::chain_marks(&state, &entry, preview.z);
    let ends: Vec<_> = marks.iter().filter(|m| m.2 == MarkKind::Endpoint).collect();
    let sides: Vec<_> = marks.iter().filter(|m| m.2 == MarkKind::Side).collect();
    assert_eq!(ends.len(), 8, "a square at each end");
    assert!(!sides.is_empty(), "the side arrows");
    let l = |p: [f64; 3]| f.to_local(Point3::new(p[0], p[1], p[2]));
    for (a, b, _) in ends.iter().chain(&sides) {
        for p in [l(*a), l(*b)] {
            assert!((p.z - TOP).abs() < 1e-6, "a mark off the plane: {p:?}");
        }
    }
    for (a, _, _) in &ends {
        let p = l(*a);
        assert!((p.y - 20.0).abs() < 4.01 && ((p.x + 10.0).abs() < 4.01 || (p.x - 70.0).abs() < 4.01), "a square off the ends: {p:?}");
    }
    // Each shaft starts on the chain and points into the filled side.
    for shaft in sides.chunks(3) {
        let (foot, tip) = (l(shaft[0].0), l(shaft[0].1));
        assert!((foot.y - 20.0).abs() < 1e-6 && foot.x > -10.0 && foot.x < 70.0, "an arrow off the chain: {foot:?}");
        assert_eq!(tip.y > foot.y, filled_above, "the arrow points into the filled side: {foot:?} -> {tip:?}");
    }
    // The summary's side word reads the arrows' own law.
    let word = crate::boundary_summary::open_side_word(&state).expect("a side word");
    assert_eq!(word, if filled_above { "+Y" } else { "−Y" });
}

/// Two selected operations with different tilts: each fill and each
/// outline stands in its own frame, whichever op the draft holds.
#[test]
fn two_selected_ops_with_different_tilts_each_draw_in_their_own_frame() {
    let mut state = doc(&[("a", face(Some(tilt(A)))), ("b", face(Some(tilt(B))))]);
    open(&mut state, "a");
    also_select(&mut state, "b");
    let (fa, fb) = (frame(A), frame(B));
    // Each top along its own axis: the highest stock corner.
    let (top_a, top_b) = (stock_in(&fa).0, stock_in(&fb).0);
    let parts = fills(&state);
    assert_eq!(parts.len(), 2, "two selected ops, two fills");
    let on = |f: &TiltedFrame, z: f64, v: &[[f32; 3]]| v.iter().all(|v| (local(f, *v).z - z).abs() < EPS);
    assert_eq!(parts.iter().filter(|p| on(&fa, top_a, p)).count(), 1, "one fill on a's plane");
    assert_eq!(parts.iter().filter(|p| on(&fb, top_b, p)).count(), 1, "one fill on b's plane");
    let lines = outline(&state);
    let (on_a, on_b) = (lines.iter().filter(|v| on(&fa, top_a, &[**v])).count(), lines.iter().filter(|v| on(&fb, top_b, &[**v])).count());
    assert!(on_a > 0 && on_b > 0 && on_a + on_b == lines.len(), "each outline on its own plane: {on_a} + {on_b} of {}", lines.len());
}

/// An operation without a tilt draws exactly what main drew: the region's
/// own points at the region level, bit for bit.
#[test]
fn an_untilted_op_draws_flat_as_before() {
    let mut state = doc(&[("face", face(None))]);
    open(&mut state, "face");
    let op = model::find_by_name(&state.world, "face").and_then(|e| model::operation_of(&state.world, &e)).expect("op");
    let z = operation::region_z(&state.world, None, Some(&op.src), &op.params).expect("a level");
    let region = operation::region_of(&state.world, &op).expect("a region");
    let flat = |p: &Point2| [p.x as f32, p.y as f32, z as f32];
    let want: Vec<[f32; 3]> = region.triangles().expect("tris").iter().flat_map(|t| t.iter().map(flat)).collect();
    assert_eq!(fills(&state), vec![want], "the fill is the flat region");
    let mut lines = Vec::new();
    for l in region.loops() {
        let p = l.points();
        for i in 0..p.len() {
            lines.extend([flat(&p[i]), flat(&p[(i + 1) % p.len()])]);
        }
    }
    assert_eq!(outline(&state), lines, "the outline is the flat loops");
    assert!(RegionPlane::of(&state, &op).is_some_and(|p| p.is_none()), "no plane");
}

/// The open draft's Top rectangle is dropped only where a FLAT outline
/// stands at its level: a tilted op selected at the same level does not
/// stand in for it.
#[test]
fn a_tilted_outline_does_not_hide_a_flat_drafts_top_rectangle() {
    let fixed = |mut p: OpParams| {
        if let OpParams::Face { top_z, cut_z, .. } = &mut p {
            *top_z = Some(Height::fixed(5.0));
            *cut_z = Height::fixed(4.0);
        }
        p
    };
    let mut state = doc(&[("flat", fixed(face(None))), ("tilted", fixed(face(Some(tilt(A)))))]);
    open(&mut state, "flat");
    SelectEntity::new(Some("tilted")).select(&state.world, &mut state.selection);
    assert_eq!(crate::interact::shown_regions(&state).len(), 1, "only the tilted op is shown");
    let top = crate::interact::height_planes(&state).into_iter().find(|p| p.name == "Top").expect("a Top plane");
    assert!((top.z - 5.0).abs() < 1e-9);
    assert!(!top.skip_rect, "the flat draft's Top rectangle stands");
}

/// The playback turn applies once, on top of the plane, and a cached fill
/// answer is keyed on the plane: the same fill id under another tilt is
/// built again.
#[test]
fn the_work_turn_applies_once_on_the_plane_and_the_tilt_keys_the_cache() {
    let state = doc(&[]);
    // Two planes whose shadows are cast from their own level 12, so a
    // vertex lifts straight up or down. The first and the last vertex
    // stand where the two planes meet, so the cache probe (the ends)
    // reads the same under both tilts: only the key's plane bits tell the
    // two answers apart.
    let (fa, fb) = (frame(A), frame(B));
    let (zl, o) = (12.0 - fa.origin.z, fa.origin);
    let (pa, pb) = (RegionPlane { frame: fa, shadow: zl }, RegionPlane { frame: fb, shadow: zl });
    let (a, b) = (fa.axis, fb.axis);
    // At world X = o.x: a[1] dy + a[2] dz = zl and b[1] dy + b[2] dz = zl.
    let det = a[1] * b[2] - a[2] * b[1];
    let y0 = o.y + zl * (b[2] - a[2]) / det;
    let tris = [
        [Point2::new(0.0, y0), Point2::new(30.0, y0 + 20.0), Point2::new(0.0, y0 + 20.0)],
        [Point2::new(0.0, y0 - 20.0), Point2::new(30.0, y0 - 20.0), Point2::new(30.0, y0)],
    ];
    let ends = |p: &RegionPlane| (p.lift(tris[0][0], 12.0), p.lift(tris[1][2], 12.0));
    let (ea, eb) = (ends(&pa), ends(&pb));
    let gap = |d: Point3| d.dot(d).sqrt();
    assert!(gap(ea.0 - eb.0) < 1e-9 && gap(ea.1 - eb.1) < 1e-9, "the ends are shared: {ea:?} {eb:?}");
    let (origin, dir, angle) = ([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 0.4_f64);
    let mut bits = [0u64; 8];
    bits[0] = 1;
    bits[7] = angle.to_bits();
    let view = TurnView { origin, dir, angle, bits };
    let want = |p: &RegionPlane| -> Vec<[f32; 3]> {
        tris.iter()
            .flatten()
            .map(|q| {
                let w = p.lift(*q, 12.0);
                let t = camcraft_app::sim_machine_view::turn_point(origin, dir, [w.x, w.y, w.z], angle);
                [t[0] as f32, t[1] as f32, t[2] as f32]
            })
            .collect()
    };
    let id = Some((0xFEED, 2));
    let draw = |p: &RegionPlane| super::turned_flat(&state, &tris, 12.0, Some(p), id, Some(&view));
    for (p, what) in [(&pa, "a"), (&pb, "b"), (&pa, "a again")] {
        let got = draw(p);
        assert!(got.iter().zip(want(p)).all(|(g, w)| (0..3).all(|i| (g[i] - w[i]).abs() < 1e-4)), "{what}: {got:?} vs {:?}", want(p));
    }
}




/// A tilted Contour on a picked edge: generation refuses a picked source
/// under a tilt, and `region_of` draws no region for it - so its open run
/// draws no outline either (it was laid flat in the setup plane before).
#[test]
fn a_tilted_picked_run_draws_no_outline() {
    let mut state = doc(&[]);
    let sel = SrcRef::Selection(vec![top_edge(&state)]);
    let mut c = operation::retype_params(&face(None), OpType::Contour.ordinal());
    if let OpParams::Contour { tilt: t, .. } = &mut c {
        *t = Some(tilt(A));
    }
    let op = CreateOperation::new(&state.world, "contour", "tool", sel, c).expect("the door takes it");
    state.history.execute(&state.world, op);
    open(&mut state, "contour");
    let op = model::find_by_name(&state.world, "contour").and_then(|e| model::operation_of(&state.world, &e)).expect("op");
    assert!(operation::generate(&state.world, &op, "").is_err(), "generation refuses it");
    assert!(!operation::chains_of(&state.world, &op).is_empty(), "the pick resolves a run");
    assert!(crate::interact::region_lines(&state).is_empty(), "no outline");
    assert!(crate::interact::shown_regions(&state).is_empty(), "nothing shown");
}
