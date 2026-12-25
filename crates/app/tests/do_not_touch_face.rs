//! #3343: "Do not touch" on a Face operation - the rows keep the full tool
//! clear of each protected item, an impossible cut is refused by name, and
//! the post is blocked. #3527: the swept whole tool is read by hand through
//! blended turns, in a rotated setup and under a 3+2 frame.
//! #6549: `staged` faces by a stepdown beside real 3D items.
//! Gate map (M4.4): covers app::operation, app::commands::operation::do_not_touch,
//! app::mcp, app::posting, motion::machining2d::face, sim::verify::avoid.

mod do_not_touch_support;
#[path = "do_not_touch_face/staged.rs"]
mod staged;

use camcraft_app::cl::{Move, MoveKind};
use camcraft_app::world::new_world;
use camcraft_app::{model, project};
use do_not_touch_support::{Client, setup_plate_and_tower};
use serde_json::json;

/// A Face of the plate at Cut Z 20: without protection the rows run through the tower [-6..6].
fn add_face(c: &mut Client) -> String {
    let added = c.ok("add_operation", json!({
        "kind": "Face",
        "tool": "SteppedMill",
        "source": "plate",
        "params": {
            "stepover": 4.0,
            "cut_z": { "reference": "fixed", "offset": 20.0 },
            "clearance_z": { "reference": "fixed", "offset": 35.0 }
        }
    }));
    added["operation"].as_str().expect("op name").to_owned()
}

/// The cached moves of `op`, read back through a saved project.
fn moves(c: &mut Client, dir: &std::path::Path, op: &str) -> Vec<Move> {
    let path = dir.join("read.camproj");
    c.ok("save_project", json!({ "path": path.display().to_string() }));
    let w = new_world();
    project::load(&w, &path).expect("reload saved project");
    let e = model::find_by_name(&w, op).expect("op entity");
    model::toolpath_of(&w, &e).expect("cached toolpath").path.moves
}

#[test]
fn face_do_not_touch_keeps_full_tool_clear_of_protected_face() {
    let (dir, mut c, _plate_top, tower_top_face, _edge, _vert) = setup_plate_and_tower("face_clear");
    let op = add_face(&mut c);

    // The UI and the command accept protection on a Face operation.
    c.ok("set_operation_do_not_touch", json!({
        "operation": op,
        "clearance": 1.5,
        "picks": [{ "model": "tower", "id": tower_top_face }]
    }));
    let generated = c.ok("generate", json!({ "name": op }));
    assert_eq!(generated["generated"][0]["status"], json!("ok"), "{generated}");
    let ver = c.ok("verify", json!({ "name": op }));
    assert_eq!(ver["ok"], json!(true), "{ver}");
    assert!(
        !ver["findings"].as_array().is_some_and(|fs| fs.iter().any(|f| f["kind"] == json!("avoid_hit"))),
        "Face must have no avoid_hit finding: {ver}"
    );

    // Flute radius 3 + clearance 1.5 = 4.5 mm from the tower footprint [-6..6] for every move below its top.
    let ms = moves(&mut c, &dir, &op);
    assert!(!ms.is_empty(), "Face made no moves");
    let mut cut = 0;
    for m in &ms {
        // Sample each move, so that a row that crosses the tower between its ends is caught.
        for k in 0..=20 {
            let t = f64::from(k) / 20.0;
            let lerp = |a: f64, b: f64| a + (b - a) * t;
            let (x, y, z) = (lerp(m.from.x, m.to.x), lerp(m.from.y, m.to.y), lerp(m.from.z, m.to.z));
            if z >= 24.0 + 4.5 {
                continue;
            }
            let dist = (x.abs() - 6.0).max(0.0).hypot((y.abs() - 6.0).max(0.0));
            assert!(dist >= 4.5 - 1e-2, "move {m:?} came {dist:.3} mm near the tower, not 4.5 mm");
        }
        if m.kind != MoveKind::Rapid {
            cut += 1;
        }
    }
    assert!(cut > 0, "Face cut nothing");
    let nc = dir.join("face.nc");
    let posted = c.ok("post", json!({ "output": nc.display().to_string(), "post": "Fanuc" }));
    assert!(posted["lines"].as_u64().is_some_and(|n| n > 0));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn face_do_not_touch_refuses_an_impossible_cut_by_name_and_blocks_the_post() {
    let (dir, mut c, plate_top, _tower_top_face, _edge, _vert) = setup_plate_and_tower("face_block");
    let op = add_face(&mut c);
    // The plate top under the whole face, with a clearance wider than the cut leaves room for.
    c.ok("set_operation_do_not_touch", json!({
        "operation": op,
        "clearance": 16.0,
        "picks": [{ "model": "plate", "id": plate_top }]
    }));
    let blocked = c.refused("generate", json!({ "name": op }));
    assert!(blocked.contains("plate") && blocked.contains("Do not touch"), "refusal must name the item: {blocked}");
    let nc = dir.join("blocked.nc");
    let _ = c.refused("post", json!({ "output": nc.display().to_string(), "post": "Fanuc" }));
    assert!(!nc.exists(), "a blocked post must write no NC output");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn face_without_protection_keeps_its_toolpath() {
    let (dir, mut c, _plate_top, tower_top_face, _edge, _vert) = setup_plate_and_tower("face_same");
    let op = add_face(&mut c);
    c.ok("generate", json!({ "name": op }));
    let before = moves(&mut c, &dir, &op);
    // Set protection, then clear it again: the path is the unprotected path, move for move.
    c.ok("set_operation_do_not_touch", json!({
        "operation": op,
        "clearance": 1.5,
        "picks": [{ "model": "tower", "id": tower_top_face }]
    }));
    c.ok("generate", json!({ "name": op }));
    let guarded = moves(&mut c, &dir, &op);
    assert_ne!(before, guarded, "protection must change a Face that runs through the tower");
    // Undo the generate and the protection: the operation has no protected item again.
    c.ok("undo", json!({}));
    c.ok("undo", json!({}));
    let cleared = c.ok("get_operation_do_not_touch", json!({ "operation": op }));
    assert_eq!(cleared["picks"].as_array().map(Vec::len), Some(0), "{cleared}");
    c.ok("generate", json!({ "name": op }));
    assert_eq!(before, moves(&mut c, &dir, &op), "a Face without protected items must keep its toolpath");
    let _ = std::fs::remove_dir_all(&dir);
}

/// The SteppedMill by bands along its axis from the tip: (from, to, radius).
const BANDS: [(f64, f64, f64); 3] = [(0.0, 15.0, 3.0), (15.0, 27.0, 6.0), (27.0, 47.0, 14.0)];

/// By hand, whole tool: the least distance from the tool (flutes, shank and
/// holder, along each move's own axis) to the tower's top face (Z 24, 6 mm
/// about the origin, read on a 0.1 mm grid). Each move is sampled every
/// 0.25 mm, an arc on its own curve.
fn least_gap(ms: &[Move]) -> f64 {
    let grid: Vec<[f64; 3]> =
        (0..=120).flat_map(|i| (0..=120).map(move |j| [-6.0 + 0.1 * f64::from(i), -6.0 + 0.1 * f64::from(j), 24.0])).collect();
    let mut least = f64::INFINITY;
    for m in ms {
        let ax = m.axis.unwrap_or([0.0, 0.0, 1.0]);
        for (a, b) in m.segments3(0.005) {
            let d = b - a;
            let n = (d.dot(d).sqrt() / 0.25).ceil().max(1.0) as usize;
            for k in 0..=n {
                let t = k as f64 / n as f64;
                let tip = [a.x + d.x * t, a.y + d.y * t, a.z + d.z * t];
                for (h0, h1, r) in BANDS {
                    // Skip a band whose bounding ball is far from the face's.
                    let mid = (h0 + h1) * 0.5;
                    let c = [tip[0] + ax[0] * mid, tip[1] + ax[1] * mid, tip[2] + ax[2] * mid - 24.0];
                    let far = (c[0] * c[0] + c[1] * c[1] + c[2] * c[2]).sqrt() - (h1 - mid).hypot(r) - 8.5;
                    if far > least {
                        continue;
                    }
                    for q in &grid {
                        let v = [q[0] - tip[0], q[1] - tip[1], q[2] - tip[2]];
                        let h = v[0] * ax[0] + v[1] * ax[1] + v[2] * ax[2];
                        let rho = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2] - h * h).max(0.0).sqrt();
                        let gap = (rho - r).max(0.0).hypot((h0 - h).max(h - h1).max(0.0));
                        least = least.min(gap);
                    }
                }
            }
        }
    }
    least
}

/// A Face as [`add_face`] with blended turns and `extra` params, the tower's
/// top protected at 1.5 mm. Generated, read by hand
/// ([`assert_clear_and_close`]) and verified with no 'Do not touch'
/// finding. Returns its moves.
fn protected_face(c: &mut Client, dir: &std::path::Path, tower_top: &str, extra: serde_json::Value) -> Vec<Move> {
    let mut params = json!({
        "stepover": 4.0,
        "blend_turns": true,
        "cut_z": { "reference": "fixed", "offset": 20.0 },
        "clearance_z": { "reference": "fixed", "offset": 35.0 }
    });
    for (k, v) in extra.as_object().expect("extra params") {
        params[k] = v.clone();
    }
    let added = c.ok("add_operation", json!({ "kind": "Face", "tool": "SteppedMill", "source": "plate", "params": params }));
    let op = added["operation"].as_str().expect("op name").to_owned();
    c.ok("set_operation_do_not_touch", json!({ "operation": op, "clearance": 1.5, "picks": [{ "model": "tower", "id": tower_top }] }));
    let generated = c.ok("generate", json!({ "name": op }));
    assert_eq!(generated["generated"][0]["status"], json!("ok"), "{generated}");
    let ms = moves(c, dir, &op);
    assert_clear_and_close(&ms);
    assert!(!generated.to_string().contains("violated"), "the Face must not report a violated item: {generated}");
    let ver = c.ok("verify", json!({ "name": op }));
    assert!(
        !ver["findings"].as_array().is_some_and(|fs| fs.iter().any(|f| f["kind"] == json!("avoid_hit"))),
        "Face must have no avoid_hit finding: {ver}"
    );
    ms
}

/// The whole tool keeps the 1.5 mm, and the rows are cut short at the
/// keep-out, not far from it (the generator's pad is 0.02 mm). Where the
/// tool stands beside the face, the face's nearest edge is on the grid and
/// the reading is high by less than 0.001 mm.
fn assert_clear_and_close(ms: &[Move]) {
    let gap = least_gap(ms);
    assert!((1.5..1.6).contains(&gap), "the tool comes {gap:.4} mm near the protected face, not 1.5 mm");
}

/// #3527 item 1: the upright Face, read as the swept whole tool with each
/// blended turn on its own arc.
#[test]
fn face_do_not_touch_keeps_the_swept_tool_clear_through_blended_turns() {
    let (dir, mut c, _plate_top, tower_top, _edge, _vert) = setup_plate_and_tower("face_swept");
    let ms = protected_face(&mut c, &dir, &tower_top, json!({}));
    assert!(ms.iter().any(|m| m.arc.is_some()), "the blended turns ride arcs");
    let _ = std::fs::remove_dir_all(&dir);
}

/// #3527 item 2: a setup whose WCS is turned 30 degrees about Z. The rows
/// run along the turned X, and the keep-out of the protected face turns
/// with them into the frame that the facer works in.
#[test]
fn face_do_not_touch_in_a_rotated_setup_keeps_the_swept_tool_clear() {
    // The second case turns the other way about an origin off the tower,
    // so a keep-out turned about the wrong point is caught.
    for (name, deg, origin) in [("face_yaw", 30.0_f64, [0.0, 0.0, 0.0]), ("face_yaw_off", -30.0, [25.0, -15.0, 0.0])] {
        let (dir, mut c, _plate_top, tower_top, _edge, _vert) = setup_plate_and_tower(name);
        let half = (deg * 0.5).to_radians();
        c.ok("set_wcs", json!({ "origin": origin, "rotation": [0.0, 0.0, half.sin(), half.cos()] }));
        let ms = protected_face(&mut c, &dir, &tower_top, json!({}));
        let row = ms.iter().find(|m| m.kind == MoveKind::Feed && m.arc.is_none()).expect("a row");
        let turn = (row.to.y - row.from.y).atan2(row.to.x - row.from.x).to_degrees();
        let off = (turn - deg).rem_euclid(180.0);
        assert!(off < 1e-6 || off > 180.0 - 1e-6, "{name}: the rows run along the turned X: {turn}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

/// #3527 item 2: a 3+2 frame, A 5 about the origin. Each move carries the
/// tilted axis, and the tool is read along it.
#[test]
fn face_do_not_touch_under_a_tilted_frame_keeps_the_swept_tool_clear() {
    let (dir, mut c, _plate_top, tower_top, _edge, _vert) = setup_plate_and_tower("face_tilt");
    let tilt = json!({ "tilt": { "a_deg": 5.0, "b_deg": 0.0, "origin": [0.0, 0.0, 0.0] } });
    let ms = protected_face(&mut c, &dir, &tower_top, tilt);
    let a = 5.0_f64.to_radians();
    for m in &ms {
        let ax = m.axis.expect("a tilted move carries its axis");
        assert!(ax[0].abs() < 1e-12 && (ax[1] + a.sin()).abs() < 1e-12 && (ax[2] - a.cos()).abs() < 1e-12, "{ax:?}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}
