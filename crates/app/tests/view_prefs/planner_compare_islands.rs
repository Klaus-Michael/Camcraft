//! #7791: islands and several pockets on the V2 path planner, for 2D Pocket
//! and 2D Offset, read against the walls, the island and the floor of the
//! part. Provenance: our own tests, specced from the issue's "Done means".
//!
//! Gate map (#7791): covers app::operation (generate/v2, generate/v2/pocket),
//! motion::machining2d (pocket_v2, pocket_v2_islands, pocket_v2_pieces).

use super::*;

/// The radius of the island: 15 - 3 - 4 = 8 mm to the near wall, for a tool
/// of 6 mm.
const ISLE: f64 = 4.0;

/// The laws of a path round the island, for each level.
fn check_island(path: &Toolpath, levels: &[f64]) {
    let sag = (std::f64::consts::PI / FACETS as f64).cos();
    let wall = |p: &Point3| p.x.hypot(p.y);
    let isle = |p: &Point3| (p.x - ISLE_X).hypot(p.y);
    for m in &path.moves {
        if m.kind == MoveKind::Rapid {
            let up = m.to.z >= m.from.z && (m.to.x - m.from.x).hypot(m.to.y - m.from.y) < 1e-9;
            assert!(up || (m.from.z >= TOP && m.to.z >= TOP), "a rapid in the stock: {m:?}");
            continue;
        }
        for p in sampled(m).iter().filter(|p| p.z < TOP - 1e-9) {
            assert!(wall(p) <= POCKET_R * sag - R + 0.01, "gouge of the wall at {p:?}");
            assert!(isle(p) >= ISLE * sag + R - 0.01, "gouge of the island at {p:?}");
        }
    }
    for &z in levels {
        let cuts: Vec<Point3> = path.moves.iter().filter(|m| m.kind == MoveKind::Feed && (m.to.z - z).abs() < 1e-9).flat_map(sampled).collect();
        assert!(!cuts.is_empty(), "a level at Z{z}");
        // Each place where the tool can stand, and the floor under its edge.
        for i in -24..=24 {
            for k in -24..=24 {
                let c = Point3::new(0.5 * f64::from(i), 0.5 * f64::from(k), z);
                if wall(&c) > POCKET_R * sag - R || isle(&c) < ISLE + R {
                    continue;
                }
                for a in 0..8 {
                    let a = std::f64::consts::FRAC_PI_4 * f64::from(a);
                    let (x, y) = (c.x + 0.98 * R * a.cos(), c.y + 0.98 * R * a.sin());
                    let near = cuts.iter().map(|p| (p.x - x).hypot(p.y - y)).fold(f64::INFINITY, f64::min);
                    assert!(near <= R + 0.03, "uncut stock at X{x} Y{y} Z{z}: {near}");
                }
            }
        }
    }
}

#[test]
fn v2_cuts_round_an_island() {
    assert_eq!(planner_env_override(), None, "CAMCRAFT_PLANNER is set: unset it to run this pin");
    for offset in [false, true] {
        let (world, mut h) = job(ISLE, TOP, |p| {
            if offset {
                *p = operation::retype_params(p, OpType::Offset2D.ordinal());
            }
        });
        let path = v2(&world, &mut h).unwrap_or_else(|e| panic!("offset {offset}: {e}"));
        check_island(&path, &[5.5, FLOOR]);
        let said = |t: &str| path.notes.iter().any(|n| n.contains(t));
        assert!(said("circles a level along the centre line"), "{:?}", path.notes);
        // Shown and simulated, never posted; the existing checks pass the path.
        let held = verification_gate(&world);
        assert!(held.iter().any(|p| p.contains("experimental (DEBUGGING V2 PATHS)") && p.contains(OP)), "{held:?}");
        let blocking: Vec<_> = held.iter().filter(|p| !p.contains("experimental")).collect();
        assert!(blocking.is_empty(), "the existing checks pass the V2 path: {blocking:?}");
        v1(&world, &mut h);
    }
}

/// Two blocks of the round pocket, [`APART`] mm from each other.
const APART: f64 = 50.0;

#[test]
fn v2_cuts_two_picked_pockets_with_one_entry_each() {
    let world = new_world();
    let mut h = History::default();
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog");
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
    let one = block(0.0);
    let far = |p: Point3| Point3::new(p.x + APART, p.y, p.z);
    let facets: Vec<Triangle> = one.facets.iter().flat_map(|t| [*t, Triangle::new(far(t.a), far(t.b), far(t.c))]).collect();
    h.execute(&world, ImportModel::from_mesh("part", Mesh::from_facets(facets)));
    let at = Location { pos: Point3::new(-20.0, -20.0, 0.0), ..Location::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 40.0 + APART, dy: 40.0, dz: TOP }, at).expect("stock"));
    let mut p = operation::seed_params(OpType::Pocket.ordinal());
    if let OpParams::Pocket { clearance_z, top_z, bottom_z, stepdown, stepover, helix_radius, .. } = &mut p {
        (*clearance_z, *top_z, *bottom_z) = (Height::fixed(20.0), Height::fixed(TOP), Height::fixed(FLOOR));
        (*stepdown, *stepover, *helix_radius) = (2.5, 2.0, 1.5);
    }
    let part = model::find_by_name(&world, "part").expect("part");
    let floors: Vec<GeoSel> = model::features_of(&world, &part)
        .expect("features")
        .faces
        .iter()
        .filter(|f| f.normal[2] > 0.5 && (f.offset - FLOOR).abs() < 1e-6)
        .map(|f| GeoSel { entity: "part".into(), feature: FeatureSel::Face(f.id) })
        .collect();
    assert_eq!(floors.len(), 2, "one floor for each pocket");
    h.execute(&world, CreateOperation::new(&world, OP, TOOL, SrcRef::Selection(floors), p).expect("pocket"));
    let path = v2(&world, &mut h).expect("v2 generates");
    for (name, from) in [("the first", 0.0), ("the second", APART)] {
        let mut own = path.clone();
        own.moves.retain(|m| [m.from, m.to].iter().all(|p| (p.x - from).abs() < 0.5 * APART));
        for m in &mut own.moves {
            m.from.x -= from;
            m.to.x -= from;
            if let Some(a) = &mut m.arc {
                a.center.x -= from;
            }
        }
        assert!(!own.moves.is_empty(), "{name} pocket is cut");
        check_cut(&own, &[5.5, FLOOR]);
    }
    let low = |p: &Point3| p.z < TOP - 1e-9;
    let between = |p: &Point3| (p.x - 0.5 * APART).abs() < 0.5 * APART - POCKET_R;
    assert!(!path.moves.iter().flat_map(sampled).any(|p| low(&p) && between(&p)), "nothing is cut between the pockets");
}
