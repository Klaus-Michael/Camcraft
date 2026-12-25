//! #1844: a closed cavity must refuse a tool whose shank or holder cannot reach.
//! #4739: a ball reaches the round floor of a slot a little wider than itself.
//! #4976: the same ball with a flute under its radius stops where its body meets the floor.
//! The holder judge: where the depth rule cannot prove the reach, the path is judged against the part.
//! Gate map: covers app::operation::generate.
//! Provenance: hand-built 40 mm block with a 20 mm square cavity, 30 mm deep; made-up block
//! 40 x 30 x 20 with a 6.2 mm through slot, round floor R3.1, lowest at Z14 (closed form by hand).
//! The holder judge's own tests (two towers beside the cut) are in `pocket3d_reach/towers.rs`.

mod area_support;
#[path = "pocket3d_reach/towers.rs"]
mod towers;

use area_support::*;
use camcraft_app::geometry::{Mesh, Triangle};
use camcraft_app::tools::Tool;

const NAME: &str = "reach-tool";

fn cavity() -> Mesh {
    let p = Point3::new;
    let outer = cube(p(-20.0, -20.0, 0.0), p(20.0, 20.0, 40.0));
    let inner = cube(p(-10.0, -10.0, 10.0), p(10.0, 10.0, 40.0));
    let floor = cube(p(-10.0, -10.0, 0.0), p(10.0, 10.0, 10.0));
    let mut facets = outer.facets[0..2].to_vec();
    facets.extend_from_slice(&outer.facets[4..12]);
    facets.extend_from_slice(&floor.facets[2..4]);
    facets.extend(inner.facets[4..12].iter().map(|t| Triangle::new(t.a, t.c, t.b)));
    let outer = [(-20.0, -20.0), (20.0, -20.0), (20.0, 20.0), (-20.0, 20.0)];
    let inner = [(-10.0, -10.0), (10.0, -10.0), (10.0, 10.0), (-10.0, 10.0)];
    for k in 0..4 {
        let n = (k + 1) % 4;
        let at = |(x, y)| p(x, y, 40.0);
        facets.push(Triangle::new(at(outer[k]), at(outer[n]), at(inner[n])));
        facets.push(Triangle::new(at(outer[k]), at(inner[n]), at(inner[k])));
    }
    Mesh::from_facets(facets)
}

fn tool() -> Tool {
    catalog().into_iter().find(|(n, _)| *n == "EM-0600-4FL").map(|(_, t)| t).expect("catalog tool")
}

fn generate(tool: Tool, bottom: f64) -> Result<(Toolpath, Vec<camcraft_app::verify::Warning>), String> {
    let world = new_world();
    let mut history = History::default();
    history.execute(&world, ImportModel::from_mesh("cavity", cavity()));
    history.execute(&world, SetStock::new(&world, StockShape::Box { dx: 40.0, dy: 40.0, dz: 40.0 }, Location::default()).expect("stock"));
    history.execute(&world, AddTool::new(&world, NAME, tool).expect("tool"));
    let params = OpParams::Pocket3D {
        pass_start: Default::default(),
        links: camcraft_app::links::Links::ROUGH3D,
        stepover: 2.0,
        stock_to_leave: 0.0,
        clearance_z: Height::fixed(45.0),
        retract_z: None,
        top_z: Height::fixed(40.0),
        bottom_z: Height::fixed(bottom),
        stepdown: 5.0,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        strategy: PocketStrategy::OffsetRings,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        rest_rough: false,
        optimal_load: camcraft_app::load::DEFAULT_OPTIMAL_LOAD,
        feed_opt: false,
        shell: false,
        method: camcraft_app::machining2d::AdaptiveMethod::Spiral,
        picks: Default::default(),
    };
    let mut operation = op(SrcRef::Entity("cavity".into()), params, AreaControls::default());
    operation.tool = NAME.into();
    operation::generate(&world, &operation, "R1").map_err(|e| e.to_string())
}

fn refusal(tool: Tool, band: &str) {
    let error = generate(tool, 10.0)
        .map(|(path, warnings)| format!("{} moves and {} warnings", path.moves.len(), warnings.len()))
        .expect_err("the unreachable cavity must refuse before returning a path");
    assert!(error.contains("3D Pocket") && error.contains(band), "name the operation and obstruction: {error}");
    assert!(error.contains("Bottom") && error.contains(NAME), "name the tool and remedy: {error}");
}

#[test]
fn a_closed_cavity_refuses_the_wider_shank_by_name() {
    refusal(tool(), "shank");
}

#[test]
fn a_closed_cavity_refuses_the_holder_with_a_flute_width_shank() {
    refusal(Tool { shank_d: 6.0, shank_len: 10.0, ..tool() }, "holder");
}

#[test]
fn a_shallower_bottom_keeps_the_wider_shank_above_the_wall() {
    let (path, warnings) = generate(tool(), 30.0).expect("10 mm depth is within the 15 mm flutes");
    assert!(path.moves.iter().any(|m| m.kind == MoveKind::Feed));
    assert!(!warnings.iter().any(|w| w.blocks_post()), "the shallow cut verifies clean: {warnings:?}");
}

#[test]
fn longer_flutes_reach_the_closed_cavity_floor() {
    let (path, warnings) = generate(Tool { flute_len: 35.0, ..tool() }, 10.0).expect("flutes reach the 30 mm cavity");
    assert!(path.moves.iter().any(|m| m.kind == MoveKind::Feed && (m.to.z - 10.0).abs() < 1e-6));
    assert!(!warnings.iter().any(|w| w.blocks_post()), "the reaching tool verifies clean: {warnings:?}");
}

#[test]
fn a_wider_shank_touching_the_wall_top_is_refused() {
    let error = generate(tool(), 25.0)
        .map(|(path, warnings)| format!("{} moves and {} warnings", path.moves.len(), warnings.len()))
        .expect_err("the wider shank touches the top at exactly the flute length");
    assert!(error.contains("shank") && error.contains("Bottom"), "{error}");
    let (_, warnings) = generate(tool(), 25.001).expect("a positive gap clears the wall top");
    assert!(!warnings.iter().any(|w| w.blocks_post()), "the gap verifies clean: {warnings:?}");
}

#[test]
fn a_flute_width_shank_can_extend_below_the_wall_top() {
    let (_, warnings) = generate(Tool { shank_d: 6.0, ..tool() }, 10.0).expect("the equal-width shank fits and the holder stays above the wall");
    assert!(!warnings.iter().any(|w| w.blocks_post()), "the flute-width shank verifies clean: {warnings:?}");
}

/// The #4739 block: a through slot along Y, half width 3.1, a half-cylinder floor about the axis
/// x = 0, z = 17.1 (lowest at Z14) and walls up to the top Z20. The end caps are cut in strips
/// under each floor point, so no vertex lies on the edge of another triangle.
fn slot_block() -> Mesh {
    let (w, axis, n) = (3.1, 17.1, 90);
    let mut a: Vec<(f64, f64)> = (0..=n)
        .map(|k| {
            let th = std::f64::consts::PI * (1.0 + k as f64 / n as f64);
            (w * th.cos(), axis + w * th.sin())
        })
        .collect();
    a[0] = (-w, axis);
    a[n] = (w, axis);
    let (l0, l1, r1, r0) = ((-20.0, 20.0), (-w, 20.0), (w, 20.0), (20.0, 20.0));
    let foot = |q: (f64, f64)| (q.0, 0.0);
    let mut ring = vec![(-20.0, 0.0)];
    ring.extend(a.iter().map(|&q| foot(q)));
    ring.extend([(20.0, 0.0), r0, r1]);
    ring.extend(a.iter().rev().copied());
    ring.extend([l1, l0]);
    let (y0, y1) = (-15.0, 15.0);
    let at = |(x, z): (f64, f64), y: f64| Point3::new(x, y, z);
    let mut t = Vec::new();
    for k in 0..ring.len() {
        let (q, r) = (ring[k], ring[(k + 1) % ring.len()]);
        t.push(Triangle::new(at(q, y0), at(r, y1), at(r, y0)));
        t.push(Triangle::new(at(q, y0), at(q, y1), at(r, y1)));
    }
    let mut cap = |poly: &[(f64, f64)]| {
        for k in 1..poly.len() - 1 {
            let (p, q, r) = (poly[0], poly[k], poly[k + 1]);
            t.push(Triangle::new(at(p, y0), at(q, y0), at(r, y0)));
            t.push(Triangle::new(at(p, y1), at(r, y1), at(q, y1)));
        }
    };
    cap(&[a[0], l1, l0, (-20.0, 0.0), foot(a[0])]);
    for k in 0..n {
        cap(&[foot(a[k]), foot(a[k + 1]), a[k + 1], a[k]]);
    }
    cap(&[a[n], foot(a[n]), (20.0, 0.0), r0, r1]);
    Mesh::from_facets(t)
}

/// The catalog's 6 mm ball.
fn ball() -> Tool {
    catalog().into_iter().find(|(n, _)| *n == "BN-0600").map(|(_, t)| t).expect("catalog ball")
}

/// A 3D Pocket of the slot block with `ball`, from Z20 down to Z14.1 in steps of 1.5.
fn slot_pocket(ball: Tool) -> (Toolpath, Vec<camcraft_app::verify::Warning>) {
    let world = new_world();
    let mut history = History::default();
    history.execute(&world, ImportModel::from_mesh("slot", slot_block()));
    history.execute(&world, SetStock::new(&world, StockShape::Box { dx: 40.0, dy: 30.0, dz: 20.0 }, Location::default()).expect("stock"));
    history.execute(&world, AddTool::new(&world, "ball-6", ball).expect("tool"));
    let params = OpParams::Pocket3D {
        pass_start: Default::default(),
        links: camcraft_app::links::Links::ROUGH3D,
        stepover: 1.0,
        stock_to_leave: 0.0,
        clearance_z: Height::fixed(30.0),
        retract_z: None,
        top_z: Height::fixed(20.0),
        bottom_z: Height::fixed(14.1),
        stepdown: 1.5,
        feed: 1000.0,
        plunge_feed: 300.0,
        climb: true,
        strategy: PocketStrategy::OffsetRings,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        rest_rough: false,
        optimal_load: camcraft_app::load::DEFAULT_OPTIMAL_LOAD,
        feed_opt: false,
        shell: false,
        method: camcraft_app::machining2d::AdaptiveMethod::Spiral,
        picks: Default::default(),
    };
    let mut operation = op(SrcRef::Entity("slot".into()), params, AreaControls::default());
    operation.tool = "ball-6".into();
    operation::generate(&world, &operation, "R1").expect("the ball fits the slot")
}

/// The moves in the slot under the block top.
fn in_slot(m: &&camcraft_app::cl::Move) -> bool {
    m.kind != MoveKind::Rapid && m.to.z < 20.0 - 1e-6 && m.to.x.abs() < 10.0
}

#[test]
fn a_ball_reaches_the_round_floor_of_a_slot_a_little_wider_than_itself() {
    // By hand: a ball R3 with its tip at z has its centre at z + 3. It stays clear of the walls
    // while |x| <= 3.1 - 3 = 0.1, and clear of the floor R3.1 while its centre is within 0.1 of
    // the axis. So the tip reaches Z14.1 with the centre on the axis. A flat 6 mm end stops at
    // Z17: the section at Z15.5 is only 2 x sqrt(3.1^2 - 1.6^2) = 5.31 mm wide.
    let (path, warnings) = slot_pocket(ball());
    assert!(!warnings.iter().any(|w| w.blocks_post()), "the ball path verifies clean: {warnings:?}");
    for m in path.moves.iter().filter(in_slot) {
        assert!(m.to.x.abs() <= 0.1 + 1e-6, "centre {:?} is within 0.1 of the slot axis", m.to);
    }
    let floor = path.moves.iter().filter(in_slot).any(|m| m.kind == MoveKind::Feed && (m.to.z - 14.1).abs() < 1e-6);
    assert!(floor, "the ball cuts the slot at Z14.1: {:?}", path.notes);
}

#[test]
fn a_ball_with_a_flute_under_its_radius_stops_where_its_body_meets_the_round_floor() {
    // By hand: with a flute of 1 mm the arc ends 1 mm over the tip, and the body of radius 3
    // stands from there up. The slot holds the body at the height h only while its section is
    // 6 mm wide: sqrt(3.1^2 - (17.1 - h)^2) >= 3, so h >= 16.32, and the tip z = h - 1 >= 15.32.
    // The levels are Z18.5, Z17, Z15.5 and Z14.1: Z15.5 cuts, Z14.1 does not and is named.
    // At Z15.5 the body sits at Z16.5, where the slot half-width is sqrt(3.1^2 - 0.6^2) = 3.041 mm,
    // so the 3 mm body keeps |x| <= 0.0414 mm.
    // The shank is as wide as the ball: a wider one is refused by the #1844 reach check.
    // #5448: the arc cuts only 2 x sqrt(3^2 - 2^2) = 4.47 mm wide at its 1 mm flute top, so the
    // stock between that and the 6 mm body stays at every level and the body meets it: the shank
    // law holds those moves, and nothing else blocks.
    let (path, warnings) = slot_pocket(Tool { flute_len: 1.0, shank_d: 6.0, ..ball() });
    let blocking: Vec<_> = warnings.iter().filter(|w| w.blocks_post()).collect();
    assert!(!blocking.is_empty(), "the body meets the stock its arc leaves: {warnings:?}");
    assert!(
        blocking.iter().all(|w| matches!(w, camcraft_app::verify::Warning::ShankHit { .. })),
        "only the body's rub blocks: {warnings:?}"
    );
    let cut = |z: f64| path.moves.iter().filter(in_slot).any(|m| m.kind == MoveKind::Feed && (m.to.z - z).abs() < 1e-6);
    assert!(cut(15.5), "the short ball cuts the slot at Z15.5: {:?}", path.notes);
    let z15_5_bound = (3.1f64 * 3.1 - 0.6 * 0.6).sqrt() - 3.0;
    for m in path.moves.iter().filter(in_slot) {
        assert!(m.to.z >= 15.5 - 1e-6, "no move under Z15.5: {:?}", m.to);
        if (m.to.z - 15.5).abs() < 1e-6 {
            assert!(
                m.to.x.abs() <= z15_5_bound + 1e-6,
                "centre {:?} keeps the body inside the slot at Z15.5 ({z15_5_bound})",
                m.to
            );
        }
    }
    let named = path.notes.iter().any(|n| n.starts_with(camcraft_app::machining3d::SKIPPED_LEVELS) && n.ends_with(": Z14.1"));
    assert!(named, "the note names the skipped level Z14.1: {:?}", path.notes);
}

/// The box one Face covers: x0, x1, y0, y1.
type FaceBox = (f64, f64, f64, f64);

fn faced_reach_world_custom(
    face_cut_z: Option<f64>,
    face_boxes: &[FaceBox],
    face_stepover: f64,
    stock_dy: f64,
    pocket_bottom_z: f64,
) -> (World, History) {
    use camcraft_app::commands::GenerateOperation;
    let world = new_world();
    let mut history = History::default();
    // 40 x 40 x 12 mm part inside a 44 x stock_dy x 13 mm stock (1 mm top allowance).
    history.execute(
        &world,
        ImportModel::from_mesh("block", cube(Point3::new(-20.0, -20.0, 0.0), Point3::new(20.0, 20.0, 12.0))),
    );
    history.execute(
        &world,
        SetStock::new(&world, StockShape::Box { dx: 44.0, dy: stock_dy, dz: 13.0 }, Location::default()).expect("stock"),
    );
    let facer = catalog().into_iter().find(|(n, _)| *n == "EM-1200-2FL").map(|(_, t)| t).expect("facer");
    let em3 = catalog().into_iter().find(|(n, _)| *n == "EM-0300-2FL").map(|(_, t)| t).expect("em3");
    history.execute(&world, AddTool::new(&world, "facer", facer).expect("facer"));
    history.execute(&world, AddTool::new(&world, NAME, em3).expect("em3"));
    if let Some(z) = face_cut_z {
        let f = OpParams::Face {
            holes: Default::default(),
            blend_turns: false,
            blend_radius: None,
            tilt: None,
            stepover: face_stepover,
            clearance_z: Height::fixed(25.0),
            cut_z: Height::fixed(z),
            top_z: None,
            stepdown: None,
            feed: 1200.0,
            plunge_feed: 300.0,
            climb: true,
            picks: Default::default(),
            floor_stock: 0.0,
        };
        // One Face for each box; no box faces the whole stock.
        let mut sources = Vec::new();
        for (i, &(x0, x1, y0, y1)) in face_boxes.iter().enumerate() {
            let name = format!("face_sub{i}");
            let sub = cube(Point3::new(x0, y0, 0.0), Point3::new(x1, y1, 12.0));
            history.execute(&world, ImportModel::from_mesh(&name, sub));
            sources.push(SrcRef::Entity(name));
        }
        if sources.is_empty() {
            sources.push(SrcRef::Stock);
        }
        for (i, src) in sources.into_iter().enumerate() {
            let name = format!("Face_Top{i}");
            history.execute(&world, CreateOperation::new(&world, &name, "facer", src, f.clone()).expect("create"));
            history.execute(&world, GenerateOperation::new(&world, &name).expect("gen face"));
        }
    }
    let p3d = OpParams::Pocket3D {
        pass_start: Default::default(),
        links: camcraft_app::links::Links::ROUGH3D,
        stepover: 1.2,
        stock_to_leave: 0.03,
        clearance_z: Height::fixed(25.0),
        retract_z: None,
        top_z: Height::fixed(12.0),
        bottom_z: Height::fixed(pocket_bottom_z),
        stepdown: 0.6,
        feed: 1000.0,
        plunge_feed: 300.0,
        climb: true,
        strategy: PocketStrategy::OffsetRings,
        entry: Entry3D::Plunge,
        helix_radius: 0.45,
        rest_rough: false,
        optimal_load: camcraft_app::load::DEFAULT_OPTIMAL_LOAD,
        feed_opt: false,
        shell: false,
        method: camcraft_app::machining2d::AdaptiveMethod::Spiral,
        picks: Default::default(),
    };
    let cmd = CreateOperation::new(&world, "Pocket3D_0300", NAME, SrcRef::Entity("block".into()), p3d).expect("create p3d");
    history.execute(&world, cmd);
    (world, history)
}

#[test]
fn a_faced_stock_allowance_credits_reach_for_a_wider_shank() {
    // 44.0 x 44.0 (grid-aligned) and 44.0 x 44.1 (ceil-overhang edge row past +Y):
    // bottom Z3.5 is 8.5 mm below faced Z12.0 (< 9.0 mm flute) and 9.5 mm below raw Z13.0.
    for dy in [44.0, 44.1] {
        let (world, _history) = faced_reach_world_custom(Some(12.0), &[], 7.8, dy, 3.5);
        let e = model::find_by_name(&world, "Pocket3D_0300").expect("op");
        let operation = model::operation_of(&world, &e).expect("operation");
        let (path, warnings) = operation::generate(&world, &operation, "Pocket3D_0300")
            .expect("8.5 mm below the faced top clears the 9.0 mm flutes");
        assert!(path.moves.iter().any(|m| m.kind == MoveKind::Feed), "pocket cuts after face (dy={dy})");
        assert!(!warnings.iter().any(|w| w.blocks_post()), "faced reach verifies clean (dy={dy}): {warnings:?}");
    }
}

#[test]
fn unfaced_shallow_and_tall_part_still_refuse_a_wider_shank() {
    for face_cut in [None, Some(12.6)] {
        let (world, _history) = faced_reach_world_custom(face_cut, &[], 7.8, 44.0, 3.5);
        let e = model::find_by_name(&world, "Pocket3D_0300").expect("op");
        let operation = model::operation_of(&world, &e).expect("operation");
        let err = operation::generate(&world, &operation, "Pocket3D_0300")
            .map(|(p, w)| format!("{} moves, {} warns", p.moves.len(), w.len()))
            .map_err(|e| e.to_string())
            .expect_err("unfaced or shallow-faced allowance leaves depth >= 9.0 mm");
        assert!(err.contains("3D Pocket") && err.contains("shank") && err.contains(NAME), "{err}");
    }
    // Part itself deeper than flute length (bottom Z2.5 -> 9.5 mm below faced Z12.0):
    // still refuses, and reports the faced 9.500 mm depth rather than raw 10.500 mm.
    let (world, _history) = faced_reach_world_custom(Some(12.0), &[], 7.8, 44.0, 2.5);
    let e = model::find_by_name(&world, "Pocket3D_0300").expect("op");
    let operation = model::operation_of(&world, &e).expect("operation");
    let err = operation::generate(&world, &operation, "Pocket3D_0300")
        .map(|(p, w)| format!("{} moves, {} warns", p.moves.len(), w.len()))
        .map_err(|e| e.to_string())
        .expect_err("tall part deeper than flute must still refuse");
    assert!(err.contains("9.500 mm") && err.contains("shank"), "faced guidance: {err}");
    // The proved facing leaves the part as the only obstacle, so the path judge (#5628) names the touch.
    assert!(err.contains("touches the part"), "the path judge answers after the credit: {err}");
}

#[test]
fn partial_gapped_and_edge_sliver_faces_do_not_credit_reach() {
    let cases: [(&str, &[FaceBox], f64); 3] = [
        ("partial", &[(-22.0, -8.0, -22.0, 22.0)], 44.0),
        // Two Faces, a 0.4 mm ridge left between them.
        ("gapped ridge", &[(-22.0, 22.0, -22.0, -0.2), (-22.0, 22.0, 0.2, 22.0)], 44.0),
        // Overhang box dy=44.1 ([-22.05, +22.05]): sub-cell 0.10 mm sliver left at +Y edge.
        ("edge sliver", &[(-22.0, 22.0, -22.05, 21.95)], 44.1),
    ];
    for (label, face_boxes, dy) in cases {
        let (world, _history) = faced_reach_world_custom(Some(12.0), face_boxes, 7.8, dy, 3.5);
        let e = model::find_by_name(&world, "Pocket3D_0300").expect("op");
        let operation = model::operation_of(&world, &e).expect("operation");
        let err = operation::generate(&world, &operation, "Pocket3D_0300")
            .map(|(p, w)| format!("{} moves, {} warns", p.moves.len(), w.len()))
            .map_err(|e| e.to_string())
            .unwrap_or_else(|e| e);
        assert!(
            err.contains("3D Pocket")
                && err.contains("shank")
                && err.contains(NAME)
                && err.contains("prior stock removal"),
            "{label} must refuse shank reach and note uncredited prior removal: {err}"
        );
    }
}
