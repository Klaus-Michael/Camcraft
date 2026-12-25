//! #5371: the frames and the moves a protected 2D Chamfer is judged in.
//! The guard is read where it stands whatever turns the job: a WCS turned
//! about Z (at the origin or about a point off it), a setup that turns
//! its parts, a tilted (3+2) tool axis. Every move is judged, not only
//! the cut: the plunge, the lead-out and the rapid link between two runs,
//! which rises over a tower it cannot pass. The shank is judged on its
//! own, between the flutes and the holder.
//! Provenance: original synthetic plate, guard and tool dimensions; our
//! own hand arithmetic below; no vendor material consulted.

use super::{BANDS, CONE_TOP, WALL_Y, chamfer_params, move_guard, no_avoid_hit, protect, saved_path, setup};
use crate::do_not_touch_support::Client;
use camcraft_app::cl::{Move, MoveKind};
use camcraft_app::geometry::Point3;
use serde_json::{Value, json};
use std::path::Path;

/// A box as `[x0, y0, z0, x1, y1, z1]`.
type Box6 = [f64; 6];

/// The guard as modelled, `height` tall, its near side `gap` mm outside
/// the wall y = -20.
fn guard_box(height: f64, gap: f64) -> Box6 {
    [-6.0, WALL_Y - gap - 12.0, 0.0, 6.0, WALL_Y - gap, height]
}

/// By hand: the least 3D distance from the whole tool to the box `b` over
/// `moves`, sampled each 0.1 mm. `up` puts a tip point of the path into
/// the frame where the box is as written and the tool stands along +Z.
/// The bands are cylinders above the tip; the cone is read as discs of
/// radius h at height h above the tip, each 0.01 mm. 0 is a collision.
fn least_gap_to(moves: &[Move], up: &dyn Fn(Point3) -> [f64; 3], b: Box6) -> f64 {
    let mut least = f64::INFINITY;
    for m in moves {
        assert!(m.arc.is_none(), "the rides of these tests are straight");
        let (from, to) = (up(m.from), up(m.to));
        let d = [to[0] - from[0], to[1] - from[1], to[2] - from[2]];
        let n = (d[0].hypot(d[1]).hypot(d[2]) / 0.1).ceil().max(1.0) as usize;
        for k in 0..=n {
            let t = k as f64 / n as f64;
            let (x, y, z) = (from[0] + d[0] * t, from[1] + d[1] * t, from[2] + d[2] * t);
            let xy = (b[0] - x).max(x - b[3]).max(0.0).hypot((b[1] - y).max(y - b[4]).max(0.0));
            let band = |r: f64, lo: f64, hi: f64| (xy - r).max(0.0).hypot((z + lo - b[5]).max(b[2] - (z + hi)).max(0.0));
            for (r, lo, hi) in BANDS {
                least = least.min(band(r, lo, hi));
            }
            for i in 0..=300 {
                let h = CONE_TOP * f64::from(i) / 300.0;
                least = least.min(band(h, h, h));
            }
        }
    }
    least
}

/// A path point as it is: the job is upright and nothing is turned.
fn as_is(p: Point3) -> [f64; 3] {
    [p.x, p.y, p.z]
}

/// A path point turned back by `deg` about Z through the origin.
fn unturned(deg: f64) -> impl Fn(Point3) -> [f64; 3] {
    let (s, c) = deg.to_radians().sin_cos();
    move |p| [p.x * c + p.y * s, p.y * c - p.x * s, p.z]
}

fn add_chamfer(c: &mut Client, params: Value) -> String {
    let added = c.ok("add_operation", json!({ "kind": "2D Chamfer", "tool": "Cone", "source": "plate", "params": params }));
    added["operation"].as_str().expect("2D Chamfer name").to_owned()
}

/// Ride only the plate's top edges that lie on `axis` = `at` (0: X, 1: Y).
fn ride_edges(c: &mut Client, name: &str, edges: &[(usize, f64)]) {
    let feats = c.ok("list_features", json!({ "model": "plate", "kinds": ["chains"] }));
    let on = |f: &Value, axis: usize, v: f64| ["min", "max"].iter().all(|k| f["bounds"][k][axis].as_f64().is_some_and(|x| (x - v).abs() < 1e-6));
    let picks: Vec<Value> = edges.iter().map(|&(axis, at)| {
        let id = feats["chains"].as_array().expect("plate chains").iter()
            .find(|f| on(f, 2, 10.0) && on(f, axis, at))
            .and_then(|f| f["id"].as_str()).expect("a top edge of the plate");
        json!({ "model": "plate", "id": id })
    }).collect();
    c.ok("set_operation_geometry", json!({ "operation": name, "picks": picks }));
}

/// The suite's holder pair on a job whose frame is already set: 14.5 mm
/// outside the wall the holder passes the 24 mm tower at 0.5 mm and the
/// chamfer is refused at 1 mm; 16 mm outside it passes at 2 mm, is cut
/// as before and posts. `up` reads the saved path where the guard is as
/// modelled.
fn holder_pair(c: &mut Client, dir: &Path, picks: &Value, up: &dyn Fn(Point3) -> [f64; 3], what: &str) {
    let name = add_chamfer(c, chamfer_params());
    c.ok("generate", json!({ "name": name }));
    let plain = saved_path(c, dir, &name);
    let near = least_gap_to(&plain.moves, up, guard_box(24.0, 14.5));
    assert!((near - 0.5).abs() < 1e-6, "{what}: by hand the holder passes at 0.5 mm: {near}");
    protect(c, &name, 1.0, picks);
    let problem = c.refused("generate", json!({ "name": name }));
    assert!(problem.contains("2D Chamfer: violates 'Do not touch' guard face"), "{what}: {problem}");
    assert!(problem.contains("(Holder, 0.500 mm short of 1.00 mm clearance)"), "{what}: {problem}");
    let file = dir.join("unsafe.nc");
    c.refused("post", json!({ "output": file, "post": "Fanuc" }));
    assert!(!file.exists(), "{what}: a refused 2D Chamfer must never post");
    move_guard(c, 16.0);
    let generated = c.ok("generate", json!({ "name": name }));
    assert_eq!(generated["generated"][0]["status"], json!("ok"), "{what}: {generated}");
    let clear = saved_path(c, dir, &name);
    assert_eq!(clear.moves, plain.moves, "{what}: a clear 2D Chamfer keeps its ride");
    let far = least_gap_to(&clear.moves, up, guard_box(24.0, 16.0));
    assert!((far - 2.0).abs() < 1e-6, "{what}: by hand the holder passes at 2 mm: {far}");
    no_avoid_hit(c, &name);
    let nc = dir.join("clear.nc");
    c.ok("post", json!({ "output": nc, "post": "Fanuc" }));
    assert!(nc.exists(), "{what}: a clear 2D Chamfer posts");
}

#[test]
fn a_turned_wcs_judges_the_ride_where_the_guard_stands() {
    // The WCS turned 30 degrees about Z at the origin, and -30 about a
    // point off it. The ride is generated in the turned frame and judged
    // back in the setup's, where the guard is: read in the turned frame
    // the tower would stand clear of the ride at 14.5 mm too.
    let half = 15.0_f64.to_radians();
    for (sign, origin) in [(1.0, [0.0, 0.0, 0.0]), (-1.0, [25.0, -10.0, 0.0])] {
        let what = format!("WCS turned {} about {origin:?}", 30.0 * sign);
        let (dir, mut c, picks) = setup("chamfer-yaw", 24.0, 14.5);
        c.ok("set_wcs", json!({ "origin": origin, "rotation": [0.0, 0.0, sign * half.sin(), half.cos()] }));
        holder_pair(&mut c, &dir, &picks, &as_is, &what);
        std::fs::remove_dir_all(dir).expect("remove test files");
    }
}

#[test]
fn a_setup_that_turns_its_parts_carries_the_guard_with_the_plate() {
    // The setup turns plate and guard 30 degrees about Z. The saved ride
    // is the turned plate's outline; turned back by hand it passes the
    // guard as modelled at the same 0.5 and 2 mm.
    let (dir, mut c, picks) = setup("chamfer-turned", 24.0, 14.5);
    c.ok("add_setup", json!({}));
    c.ok("turn_part", json!({ "deg": [0.0, 0.0, 30.0] }));
    holder_pair(&mut c, &dir, &picks, &unturned(30.0), "parts turned 30");
    let name = "2D Chamfer1";
    let ride = saved_path(&mut c, &dir, name);
    let off = ride.moves.iter().map(|m| m.to.y.abs()).fold(0.0, f64::max);
    // The plate's corner (30, 20) turned by 30 degrees stands at y 32.32.
    assert!((off - (30.0 * 0.5 + 20.0 * 30.0_f64.to_radians().cos())).abs() < 1e-3, "the ride is the turned outline: {off}");
    std::fs::remove_dir_all(dir).expect("remove test files");
}

#[test]
fn a_tilted_chamfer_judges_the_holder_along_its_own_axis() {
    // Tilted 90 degrees about X the tool lies along -Y and chamfers the
    // outline of the wall y = -20 with its tip at y -19. The ride along
    // the plate's bottom edge is at z 0, so the 14 mm holder, y -33 to
    // -53, reaches down to z -14. An 11 mm guard under it, y -47 to -35:
    // top at z -14.5 it is 0.5 mm from the holder, at z -16 it is 2 mm.
    let (dir, mut c, picks) = setup("chamfer-tilt", 11.0, 15.0);
    let under = |c: &mut Client, top: f64| {
        c.ok("move_model", json!({ "name": "guard", "position": [0.0, -35.0, top - 11.0] }));
    };
    // The tool's +Z is the job's -Y: (x, y, z) reads as (x, z, -y).
    let up = |p: Point3| [p.x, p.z, -p.y];
    let boxed = |top: f64| [-6.0, top - 11.0, 35.0, 6.0, top, 47.0];
    let mut params = chamfer_params();
    params["top_z"]["offset"] = json!(20.0);
    params["tilt"] = json!({ "a_deg": 90.0, "b_deg": 0.0, "origin": [0.0, 0.0, 0.0] });
    under(&mut c, -14.5);
    let name = add_chamfer(&mut c, params);
    c.ok("generate", json!({ "name": name }));
    let plain = saved_path(&mut c, &dir, &name);
    let low = |p: Point3| p.z.abs() < 1e-9 && (p.y + 19.0).abs() < 1e-9;
    assert!(plain.moves.iter().any(|m| m.kind == MoveKind::Feed && low(m.from) && low(m.to)), "the ride along the bottom edge");
    let near = least_gap_to(&plain.moves, &up, boxed(-14.5));
    assert!((near - 0.5).abs() < 1e-6, "by hand the holder passes at 0.5 mm: {near}");
    protect(&mut c, &name, 1.0, &picks);
    let problem = c.refused("generate", json!({ "name": name }));
    assert!(problem.contains("2D Chamfer: violates 'Do not touch' guard face"), "{problem}");
    assert!(problem.contains("(Holder, 0.500 mm short of 1.00 mm clearance)"), "{problem}");
    under(&mut c, -16.0);
    let generated = c.ok("generate", json!({ "name": name }));
    assert_eq!(generated["generated"][0]["status"], json!("ok"), "{generated}");
    let clear = saved_path(&mut c, &dir, &name);
    assert_eq!(clear.moves, plain.moves, "a clear tilted 2D Chamfer keeps its ride");
    let far = least_gap_to(&clear.moves, &up, boxed(-16.0));
    assert!((far - 2.0).abs() < 1e-6, "by hand the holder passes at 2 mm: {far}");
    no_avoid_hit(&mut c, &name);
    std::fs::remove_dir_all(dir).expect("remove test files");
}

#[test]
fn a_plunge_and_a_lead_out_are_judged_as_the_cut_is() {
    // One open run along the wall y = -20: the tool plunges at (30, -21),
    // leads in 1 mm, cuts to x -30 and leads out to (-30, -21). A step
    // 11 mm tall whose side is 2.5 mm outside the wall is 0.354 mm from
    // the cone on the cut (clear of 0.2 mm) but the lead stands the cone,
    // 2 mm wide at Z11, 0.5 mm inside it: 0.5 + 0.2 * sqrt(2) = 0.783 mm
    // short. Only the plunge and the leads reach it.
    let (dir, mut c, picks) = setup("chamfer-leads", 11.0, 2.5);
    let name = add_chamfer(&mut c, chamfer_params());
    ride_edges(&mut c, &name, &[(1, WALL_Y)]);
    let step = |x: f64| [x - 6.0, WALL_Y - 14.5, 0.0, x + 6.0, WALL_Y - 2.5, 11.0];
    let stand = |c: &mut Client, x: f64| {
        c.ok("move_model", json!({ "name": "guard", "position": [x, WALL_Y - 2.5, 0.0] }));
    };
    stand(&mut c, 30.0);
    c.ok("generate", json!({ "name": name }));
    let plain = saved_path(&mut c, &dir, &name);
    let kinds: Vec<MoveKind> = plain.moves.iter().map(|m| m.kind).collect();
    // Move 2 is the rapid to the retract plane (#7442).
    assert_eq!(kinds, [MoveKind::Rapid, MoveKind::Rapid, MoveKind::Plunge, MoveKind::Feed, MoveKind::Feed, MoveKind::Feed, MoveKind::Rapid]);
    let by_hand = |i: usize, x: f64| least_gap_to(&plain.moves[i..=i], &as_is, step(x));
    // By the run's start: the plunge (move 3) goes into the step, the cut
    // (move 5) passes it at 0.5 / sqrt(2).
    assert!(by_hand(2, 30.0) < 1e-9, "by hand the plunge strikes the step: {}", by_hand(2, 30.0));
    assert!((by_hand(4, 30.0) - 0.5 / 2.0_f64.sqrt()).abs() < 0.01, "by hand the cut is clear: {}", by_hand(4, 30.0));
    protect(&mut c, &name, 0.2, &picks);
    let problem = c.refused("generate", json!({ "name": name }));
    assert!(problem.contains("guard face") && problem.contains(" at move 3 (Flute, 0.783 mm short of 0.20 mm clearance)"), "{problem}");
    // By its end: the cut still passes; the lead-out (move 6) strikes.
    stand(&mut c, -30.0);
    assert!((by_hand(4, -30.0) - 0.5 / 2.0_f64.sqrt()).abs() < 0.01, "by hand the cut is clear: {}", by_hand(4, -30.0));
    assert!(by_hand(5, -30.0) < 1e-9, "by hand the lead-out strikes the step: {}", by_hand(5, -30.0));
    let problem = c.refused("generate", json!({ "name": name }));
    assert!(problem.contains("guard face") && problem.contains(" at move 6 (Flute, 0.783 mm short of 0.20 mm clearance)"), "{problem}");
    // Beside the middle of the run no move reaches it.
    stand(&mut c, 0.0);
    c.ok("generate", json!({ "name": name }));
    assert_eq!(saved_path(&mut c, &dir, &name).moves, plain.moves);
    std::fs::remove_dir_all(dir).expect("remove test files");
}

#[test]
fn a_link_over_a_protected_tower_rises_to_clear_it() {
    // Two open runs, the walls x = 30 and x = -30, joined by a rapid at
    // Z45 along y = -20. A 60 mm tower 10 mm outside that wall stands
    // under the 14 mm holder, whose base travels at Z59: a collision.
    let (dir, mut c, picks) = setup("chamfer-link", 60.0, 10.0);
    let name = add_chamfer(&mut c, chamfer_params());
    ride_edges(&mut c, &name, &[(0, 30.0), (0, -30.0)]);
    c.ok("generate", json!({ "name": name }));
    let plain = saved_path(&mut c, &dir, &name);
    let tower = guard_box(60.0, 10.0);
    let is_link = |m: &Move| m.kind == MoveKind::Rapid && m.from.x == 31.0 && m.to.x == -31.0;
    let link = plain.moves.iter().find(|m| is_link(m)).expect("the rapid between the runs");
    assert_eq!((link.from.z, link.to.z), (45.0, 45.0));
    let struck = least_gap_to(&plain.moves, &as_is, tower);
    assert!(struck < 1e-9, "by hand the plain link strikes the tower: {struck}");
    protect(&mut c, &name, 1.0, &picks);
    let generated = c.ok("generate", json!({ "name": name }));
    assert_eq!(generated["generated"][0]["status"], json!("ok"), "{generated}");
    let raised = saved_path(&mut c, &dir, &name);
    let link = raised.moves.iter().find(|m| is_link(m)).expect("the raised rapid between the runs");
    // The holder's base, 14 mm over the tip, must pass 1 mm over Z60: the
    // tip at Z47 or higher. The router adds its own 0.52 mm margin.
    assert!((link.from.z - 47.52).abs() < 1e-6 && (link.to.z - 47.52).abs() < 1e-6, "the link rises to Z47.52: {link:?}");
    let least = least_gap_to(&raised.moves, &as_is, tower);
    assert!((least - 1.52).abs() < 1e-6, "by hand the holder passes 1.52 mm over the tower: {least}");
    // Nothing but the link moved: the cuts are the plain ones.
    let cuts = |moves: &[Move]| moves.iter().filter(|m| m.kind != MoveKind::Rapid).cloned().collect::<Vec<_>>();
    assert_eq!(cuts(&raised.moves), cuts(&plain.moves));
    assert_eq!(raised.moves.len(), plain.moves.len() + 2, "a rise and a drop were added");
    no_avoid_hit(&mut c, &name);
    std::fs::remove_dir_all(dir).expect("remove test files");
}

#[test]
fn the_shank_alone_can_be_short() {
    // A 22.5 mm tower 4.2 mm outside the wall: the 4 mm shank (Z19..23)
    // passes it at 0.2 mm; the 3 mm flutes and the cone at 1.2 mm; the
    // holder's base at Z23 is 0.5 mm over it. At 0.3 mm only the shank is
    // short, by 0.1 mm.
    let (dir, mut c, picks) = setup("chamfer-shank", 22.5, 4.2);
    let name = add_chamfer(&mut c, chamfer_params());
    c.ok("generate", json!({ "name": name }));
    let plain = saved_path(&mut c, &dir, &name);
    let near = least_gap_to(&plain.moves, &as_is, guard_box(22.5, 4.2));
    assert!((near - 0.2).abs() < 1e-6, "by hand the shank passes at 0.2 mm: {near}");
    protect(&mut c, &name, 0.3, &picks);
    let problem = c.refused("generate", json!({ "name": name }));
    assert!(problem.contains("2D Chamfer: violates 'Do not touch' guard face"), "{problem}");
    assert!(problem.contains("(Shank, 0.100 mm short of 0.30 mm clearance)"), "{problem}");
    // 4.4 mm outside the wall the shank passes at 0.4 mm and it is cut.
    move_guard(&mut c, 4.4);
    c.ok("generate", json!({ "name": name }));
    let clear = saved_path(&mut c, &dir, &name);
    assert_eq!(clear.moves, plain.moves);
    let far = least_gap_to(&clear.moves, &as_is, guard_box(22.5, 4.4));
    assert!((far - 0.4).abs() < 1e-6, "by hand the shank passes at 0.4 mm: {far}");
    no_avoid_hit(&mut c, &name);
    std::fs::remove_dir_all(dir).expect("remove test files");
}
