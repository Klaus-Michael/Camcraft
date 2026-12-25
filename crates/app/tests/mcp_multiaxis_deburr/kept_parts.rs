//! #5823: Multi-Axis Deburr judges other kept parts with the solid law
//! instead of refusing any second part.
//!
//! Case A (`drawn`): the brick with the picked corner already chamfered
//! 1.0 mm wide. The posed chamfer mill clears it during generation,
//! verification and live post re-judge.
//!
//! Case B (`riser`): a 0.5 mm cube placed 30 mm up the middle cut move's
//! posed axis from the tip and 3.5 mm to its side (inside the Ø8 shank,
//! missed if read upright). Generation convicts the shank hit and post
//! refuses by name, both when present at generation and when added after
//! caching.
//!
//! Case C (`link`): the same cube where no cutting move reaches. One is
//! entered only by the retract rapid, one only by the poses between the
//! two ends of the link rapid from corner to corner.

use super::*;
use camcraft_app::cl::{Move, MoveKind};
use std::f64::consts::FRAC_1_SQRT_2;

fn write_stl(path: &std::path::Path, solid: &str, tris: &[[Point3; 3]]) {
    let mut s = format!("solid {solid}\n");
    for tri in tris {
        s.push_str(" facet normal 0 0 0\n  outer loop\n");
        for p in tri {
            s.push_str(&format!("   vertex {} {} {}\n", p.x, p.y, p.z));
        }
        s.push_str("  endloop\n endfacet\n");
    }
    s.push_str(&format!("endsolid {solid}\n"));
    std::fs::write(path, s).expect("write stl");
}

/// Brick X -20..20, Y -20..20, Z 0..10 with the (+20, +20) vertical
/// corner chamfered 1.0 mm wide.
fn import_drawn(c: &mut Client, dir: &std::path::Path) {
    let c0 = 20.0 - FRAC_1_SQRT_2;
    let ring = [
        (-20.0, -20.0),
        (20.0, -20.0),
        (20.0, c0),
        (c0, 20.0),
        (-20.0, 20.0),
    ];
    let pt = |(x, y): (f64, f64), z: f64| Point3::new(x, y, z);
    let mut tris = Vec::new();
    for i in 1..(ring.len() - 1) {
        tris.push([pt(ring[0], 0.0), pt(ring[i + 1], 0.0), pt(ring[i], 0.0)]);
        tris.push([pt(ring[0], 10.0), pt(ring[i], 10.0), pt(ring[i + 1], 10.0)]);
    }
    for i in 0..ring.len() {
        let j = (i + 1) % ring.len();
        let (bi, bj) = (pt(ring[i], 0.0), pt(ring[j], 0.0));
        let (ti, tj) = (pt(ring[i], 10.0), pt(ring[j], 10.0));
        tris.push([bi, bj, tj]);
        tris.push([bi, tj, ti]);
    }
    let path = dir.join("drawn.stl");
    write_stl(&path, "drawn", &tris);
    c.ok("import_model", json!({ "name": "drawn", "path": path.display().to_string() }));
}

/// The moves of `M1` as generated on the clear source job.
fn generated_moves(c: &mut Client, dir: &std::path::Path) -> Vec<Move> {
    use camcraft_app::{commands, model, project, world};
    let saved = dir.join("pose_probe.camcraft");
    c.ok("save_project", json!({ "path": saved.display().to_string() }));
    let w = world::new_world();
    project::load(&w, &saved).expect("load probe project");
    let mut history = commands::History::default();
    history.execute(&w, commands::GenerateOperation::new(&w, "M1").expect("generate probe"));
    let e = model::find_by_name(&w, "M1").expect("M1");
    model::toolpath_of(&w, &e).expect("M1 toolpath").path.moves.clone()
}

/// Read the midpoint tip and posed tool axis of the first tilted cut move
/// of `M1` on the clear source job.
fn tilted_cut_pose(c: &mut Client, dir: &std::path::Path) -> (Point3, [f64; 3]) {
    let moves = generated_moves(c, dir);
    let m = moves
        .iter()
        .find(|m| m.kind != MoveKind::Rapid && m.axis.is_some_and(|a| a[2] < 0.99))
        .expect("a tilted cutting move on the vertical corner");
    let mid = Point3::new(
        0.5 * (m.from.x + m.to.x),
        0.5 * (m.from.y + m.to.y),
        0.5 * (m.from.z + m.to.z),
    );
    (mid, m.axis.expect("tilted axis"))
}

/// A 0.5 mm cube placed 30 mm up `axis` from `tip` and 3.5 mm to its side,
/// square to `axis` and level: inside the Ø8 shank, above the 10 mm flutes,
/// below the holder, and missed if the move were read upright.
fn import_riser(c: &mut Client, dir: &std::path::Path, tip: Point3, axis: [f64; 3]) {
    let horiz = axis[0].hypot(axis[1]);
    assert!(horiz > 0.1, "cut move must be tilted: {axis:?}");
    let side = [axis[1] / horiz, -axis[0] / horiz, 0.0];
    let center = Point3::new(
        tip.x + 30.0 * axis[0] + 3.5 * side[0],
        tip.y + 30.0 * axis[1] + 3.5 * side[1],
        tip.z + 30.0 * axis[2] + 3.5 * side[2],
    );
    // Upright shank radius is 4.0 mm; riser sits well outside it in XY.
    assert!(
        (center.x - tip.x).hypot(center.y - tip.y) > 10.0,
        "riser must miss the upright shank: tip={tip:?} center={center:?}"
    );
    import_riser_at(c, dir, center);
}

/// The 0.5 mm cube `riser` about `center`.
fn import_riser_at(c: &mut Client, dir: &std::path::Path, center: Point3) {
    let mesh = cube(
        Point3::new(center.x - 0.25, center.y - 0.25, center.z - 0.25),
        Point3::new(center.x + 0.25, center.y + 0.25, center.z + 0.25),
    );
    let tris: Vec<[Point3; 3]> = mesh.facets.iter().map(|t| [t.a, t.b, t.c]).collect();
    let path = dir.join("riser.stl");
    write_stl(&path, "riser", &tris);
    c.ok("import_model", json!({ "name": "riser", "path": path.display().to_string() }));
}

/// Pick the vertical corner chains of `part` at each (x, y) of `corners`.
fn pick_corners(c: &mut Client, corners: &[(f64, f64)]) {
    let features = c.ok("list_features", json!({ "model": "part", "kinds": ["chains"] }));
    let chains = features["chains"].as_array().expect("chains list");
    let picks: Vec<Value> = corners
        .iter()
        .map(|&(x, y)| {
            let chain = chains
                .iter()
                .find(|ch| {
                    let at = |k: &str| {
                        ch[k].as_array().is_some_and(|p| {
                            p.len() == 3
                                && p[0].as_f64().is_some_and(|v| (v - x).abs() < 0.1)
                                && p[1].as_f64().is_some_and(|v| (v - y).abs() < 0.1)
                        })
                    };
                    at("start") && at("end")
                })
                .unwrap_or_else(|| panic!("vertical corner chain at ({x}, {y})"));
            json!({ "model": "part", "id": chain["id"] })
        })
        .collect();
    c.ok("set_operation_geometry", json!({ "operation": "M1", "picks": picks }));
}

fn corner_params() -> Value {
    json!({
        "width": 1.0,
        "axis_mode": "axis5",
        "max_tilt_deg": 45.0,
        "clearance_z": 120.0,
        "top_z": 10.0,
        "bottom_z": 1.0,
    })
}

fn corner_job(tag: &str) -> (Client, PathBuf) {
    let (mut c, dir) = job(tag);
    c.ok("set_stock", json!({ "from_model": "part" }));
    c.ok("load_machine", json!({ "builtin": "Tilt-head 5-axis" }));
    c.ok("edit_operation", json!({
        "name": "M1",
        "params": corner_params(),
    }));
    pick_corners(&mut c, &[(20.0, 20.0)]);
    (c, dir)
}

/// [`corner_job`] at `corners` with the same tool and no holder, whose
/// wide sweep would cover the places that only a link move reaches.
fn bare_tool_job(tag: &str, corners: &[(f64, f64)]) -> (Client, PathBuf) {
    let (mut c, dir) = corner_job(tag);
    c.ok("edit_tool", json!({ "name": "CM-0600-90", "patch": { "holder_d": 0.0, "holder_len": 0.0 } }));
    pick_corners(&mut c, corners);
    (c, dir)
}

#[test]
fn clear_second_kept_part_generates_verifies_and_posts() {
    let (mut c, dir) = corner_job("5823-drawn-gen");
    import_drawn(&mut c, &dir);
    c.ok("generate", json!({ "name": "M1" }));
    let v = c.ok("verify", json!({ "name": "M1" }));
    assert_eq!(v["ok"], json!(true), "clear chamfered part verifies clean: {v}");
    assert_eq!(v["findings"], json!([]), "{v}");
    let out = dir.join("drawn.nc");
    let posted = c.ok("post", json!({ "output": out.display().to_string() }));
    assert_eq!(posted["ops"], json!(1), "{posted}");
    assert!(out.is_file());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn clear_second_kept_part_added_after_generation_posts() {
    let (mut c, dir) = corner_job("5823-drawn-cached");
    c.ok("generate", json!({ "name": "M1" }));
    import_drawn(&mut c, &dir);
    let out = dir.join("drawn_cached.nc");
    let posted = c.ok("post", json!({ "output": out.display().to_string() }));
    assert_eq!(posted["ops"], json!(1), "{posted}");
    assert!(out.is_file());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn posed_shank_hit_on_second_kept_part_convicts_and_refuses_post() {
    let (mut c, dir) = corner_job("5823-riser-gen");
    let (tip, axis) = tilted_cut_pose(&mut c, &dir);
    import_riser(&mut c, &dir, tip, axis);
    c.ok("generate", json!({ "name": "M1" }));
    let v = c.ok("verify", json!({ "name": "M1" }));
    assert_eq!(v["ok"], json!(false), "posed shank hit must fail verify: {v}");
    let findings = v["findings"].as_array().expect("findings array");
    assert!(
        findings.iter().any(|f| f["kind"] == json!("shank_hit") && f["blocks_post"] == json!(true)),
        "verify must convict the shank hit in riser: {v}"
    );
    let out = dir.join("riser.nc");
    let why = c.refused("post", json!({ "output": out.display().to_string() }));
    assert!(why.contains("M1"), "post refusal must name M1: {why}");
    assert!(!out.exists(), "convicted path must not write an NC file");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn posed_shank_hit_added_after_generation_refuses_cached_post_by_name() {
    let (mut c, dir) = corner_job("5823-riser-cached");
    let (tip, axis) = tilted_cut_pose(&mut c, &dir);
    c.ok("generate", json!({ "name": "M1" }));
    import_riser(&mut c, &dir, tip, axis);
    let out = dir.join("riser_cached.nc");
    let why = c.refused("post", json!({ "output": out.display().to_string() }));
    for want in ["M1", "now cuts part 'riser'", "shank"] {
        assert!(why.contains(want), "live re-judge refusal must name {want}: {why}");
    }
    assert!(!out.exists(), "cached path hitting riser must not write an NC file");
    let _ = std::fs::remove_dir_all(dir);
}

/// `riser` at `center` is entered by rapid `at` and by no other move: the
/// cached path and the regenerated one are both refused, for that move
/// alone.
fn assert_only_rapid_hits(c: &mut Client, dir: &std::path::Path, center: Point3, at: usize) {
    c.ok("generate", json!({ "name": "M1" }));
    let v = c.ok("verify", json!({ "name": "M1" }));
    assert_eq!(v["findings"], json!([]), "the path is clear without riser: {v}");

    import_riser_at(c, dir, center);
    let out = dir.join("link.nc");
    let why = c.refused("post", json!({ "output": out.display().to_string() }));
    for want in ["M1", "riser", "rapid"] {
        assert!(why.contains(want), "live re-judge refusal must name {want}: {why}");
    }

    c.ok("generate", json!({ "name": "M1" }));
    let v = c.ok("verify", json!({ "name": "M1" }));
    assert_eq!(v["ok"], json!(false), "the rapid through riser must fail verify: {v}");
    let findings = v["findings"].as_array().expect("findings array");
    assert_eq!(findings.len(), 1, "only the rapid enters riser: {v}");
    assert_eq!(findings[0]["kind"], json!("rapid_in_part"), "{v}");
    assert_eq!(findings[0]["move"], json!(at), "{v}");
    assert_eq!(findings[0]["blocks_post"], json!(true), "{v}");
    let why = c.refused("post", json!({ "output": out.display().to_string() }));
    assert!(why.contains("M1"), "post refusal must name M1: {why}");
    assert!(!out.exists(), "convicted path must not write an NC file");
}

/// The retract rapid runs beside the approach. The cube is past the end
/// of the tool where the last cut stops, and on the far side from the
/// approach, so only the rapid's shank sweeps it.
#[test]
fn second_kept_part_entered_only_by_a_rapid_is_refused() {
    let (mut c, dir) = bare_tool_job("5823-rapid-only", &[(20.0, 20.0)]);
    let moves = generated_moves(&mut c, &dir);
    let at = moves.len() - 1;
    let (first, last) = (&moves[0], &moves[at]);
    assert_eq!(last.kind, MoveKind::Rapid, "the path ends on its retract");
    let a = last.axis.expect("a posed retract");
    assert_eq!(first.axis, Some(a), "one corner holds one pose");
    // From the approach line to the retract line, square to the axis.
    let d = [last.to.x - first.to.x, last.to.y - first.to.y, last.to.z - first.to.z];
    let along = d[0] * a[0] + d[1] * a[1] + d[2] * a[2];
    let side = [d[0] - along * a[0], d[1] - along * a[1], d[2] - along * a[2]];
    let gap = (side[0] * side[0] + side[1] * side[1] + side[2] * side[2]).sqrt();
    // Clear of the approach by more than the 4 mm shank radius and the cube.
    assert!(gap + 2.5 > 5.0, "the retract must run beside the approach: {gap}");
    let k = 2.5 / gap;
    let center = Point3::new(
        last.from.x + 100.0 * a[0] + k * side[0],
        last.from.y + 100.0 * a[1] + k * side[1],
        last.from.z + 100.0 * a[2] + k * side[2],
    );
    assert_only_rapid_hits(&mut c, &dir, center, at);
    let _ = std::fs::remove_dir_all(dir);
}

/// The link rapid between opposite corners swings the tool through the
/// upright at clearance height. The cube is above the top of the tool in
/// both end poses and below it in the upright one.
#[test]
fn second_kept_part_entered_only_between_two_poses_is_refused() {
    let (mut c, dir) = bare_tool_job("5823-mid-pose", &[(20.0, 20.0), (-20.0, -20.0)]);
    let moves = generated_moves(&mut c, &dir);
    let at = (1..moves.len())
        .find(|&i| moves[i].kind == MoveKind::Rapid && moves[i].axis != moves[i - 1].axis)
        .expect("a link rapid that changes the pose");
    let m = &moves[at];
    let (from, to) = (moves[at - 1].axis.expect("posed"), m.axis.expect("posed"));
    assert!(from[0] * to[0] < 0.0 && from[2] < 0.7 && to[2] < 0.7, "opposite leans: {from:?} {to:?}");
    let center = Point3::new(0.5 * (m.from.x + m.to.x), 0.5 * (m.from.y + m.to.y), m.to.z + 42.0);
    assert_only_rapid_hits(&mut c, &dir, center, at);
    let _ = std::fs::remove_dir_all(dir);
}
