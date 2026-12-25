//! #5371: the 2D Chamfer's three sources (a model's closed loops, picked
//! open edge runs, a DXF sketch) all answer to "Do not touch"; without a
//! protected item each keeps its toolpath bit for bit; a retype to a 2D
//! Chamfer keeps only the protected items.
//! Provenance: original synthetic plate, guard and tool dimensions and
//! our own ASCII DXF; no vendor material consulted.

use super::{WALL_Y, chamfer_params, least_gap, move_guard, no_avoid_hit, protect, saved_path, setup};
use crate::do_not_touch_support::Client;
use camcraft_app::cl::{MoveKind, Toolpath};
use camcraft_app::commands::{ChangeOperationKind, History};
use camcraft_app::operation::{AreaControls, OpType};
use camcraft_app::{model, project, world::new_world};
use serde_json::{Value, json};
use std::path::Path;

/// The plate's outline as a closed DXF polyline on layer `rim`.
const RIM_DXF: &str = "0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n\
     0\nLWPOLYLINE\n8\nrim\n90\n4\n70\n1\n10\n-30\n20\n-20\n10\n30\n20\n-20\n\
     10\n30\n20\n20\n10\n-30\n20\n20\n0\nENDSEC\n0\nEOF\n";

#[derive(Clone, Copy, Debug)]
enum Source {
    /// The plate model: its top outline, one closed loop.
    Loop,
    /// The plate's top edge along the wall y = -20, one open run.
    Run,
    /// The same outline drawn in a DXF sketch.
    Sketch,
}

fn add(c: &mut Client, dir: &Path, source: Source) -> String {
    let op = |c: &mut Client, src: &str| {
        let added = c.ok("add_operation", json!({ "kind": "2D Chamfer", "tool": "Cone", "source": src, "params": chamfer_params() }));
        added["operation"].as_str().expect("2D Chamfer name").to_owned()
    };
    match source {
        Source::Loop => op(c, "plate"),
        Source::Run => {
            let name = op(c, "plate");
            let feats = c.ok("list_features", json!({ "model": "plate", "kinds": ["chains"] }));
            let on = |f: &Value, axis: usize, v: f64| ["min", "max"].iter().all(|k| f["bounds"][k][axis].as_f64().is_some_and(|x| (x - v).abs() < 1e-6));
            let edge = feats["chains"].as_array().expect("plate chains").iter()
                .find(|f| on(f, 2, 10.0) && on(f, 1, WALL_Y))
                .and_then(|f| f["id"].as_str()).expect("the top edge on the wall").to_owned();
            c.ok("set_operation_geometry", json!({ "operation": name, "picks": [{ "model": "plate", "id": edge }] }));
            name
        }
        Source::Sketch => {
            let dxf = dir.join("rim.dxf");
            std::fs::write(&dxf, RIM_DXF).expect("write the DXF");
            c.ok("import_dxf", json!({ "path": dxf.display().to_string() }));
            op(c, "rim")
        }
    }
}

#[test]
fn every_source_keeps_clear_or_is_refused_by_name() {
    for source in [Source::Loop, Source::Run, Source::Sketch] {
        // As in the suite's first tests: 16 mm outside the wall the holder
        // passes the tower at 2 mm, 14.5 mm outside it at 0.5 mm.
        let (dir, mut c, picks) = setup("chamfer-sources", 24.0, 16.0);
        let name = add(&mut c, &dir, source);
        // #4649: a drawn chain has no bevel credit on the finished plate,
        // so that plate is the blank here. The guard stays a judged model.
        if matches!(source, Source::Sketch) {
            c.ok("set_raw_stock_only", json!({ "on": true }));
        }
        c.ok("generate", json!({ "name": name }));
        let plain = saved_path(&mut c, &dir, &name);
        assert!(!plain.moves.is_empty(), "{source:?}");
        protect(&mut c, &name, 1.0, &picks);
        let generated = c.ok("generate", json!({ "name": name }));
        assert_eq!(generated["generated"][0]["status"], json!("ok"), "{source:?}: {generated}");
        let clear = saved_path(&mut c, &dir, &name);
        assert_eq!(clear.moves, plain.moves, "{source:?}: a clear 2D Chamfer keeps its ride");
        let least = least_gap(&clear, 24.0, 16.0);
        assert!((least - 2.0).abs() < 1e-6, "{source:?}: by hand the holder passes at 2 mm: {least}");
        no_avoid_hit(&mut c, &name);
        move_guard(&mut c, 14.5);
        let problem = c.refused("generate", json!({ "name": name }));
        assert!(problem.contains("2D Chamfer: violates 'Do not touch' guard face"), "{source:?}: {problem}");
        assert!(problem.contains("(Holder, 0.500 mm short of 1.00 mm clearance)"), "{source:?}: {problem}");
        let file = dir.join("unsafe.nc");
        c.refused("post", json!({ "output": file, "post": "Fanuc" }));
        assert!(!file.exists(), "{source:?}: a refused 2D Chamfer must never post");
        std::fs::remove_dir_all(dir).expect("remove test files");
    }
}

#[test]
fn chamfer_without_protection_keeps_its_toolpath() {
    // Pinned on main before #5371: the same moves, bit for bit, with the
    // guard where a protected chamfer would be refused.
    // The sketch draws the plate's outline, so its ride is the loop's.
    let (closed, open) = (8_949_157_949_754_151_629_u64, 199_524_494_894_182_799_u64);
    for (source, want) in [(Source::Loop, closed), (Source::Run, open), (Source::Sketch, closed)] {
        let (dir, mut c, _) = setup("chamfer-golden", 24.0, 14.5);
        let name = add(&mut c, &dir, source);
        c.ok("generate", json!({ "name": name }));
        let path = without_retract_rapid(saved_path(&mut c, &dir, &name));
        assert_eq!(digest(&path), want, "{source:?}: {} moves", path.moves.len());
        std::fs::remove_dir_all(dir).expect("remove test files");
    }
}

/// The ride as it was before #7442, which added one move: the vertical
/// rapid from clearance (Z50) to the retract plane (Z45) over the entry.
/// Everything else must still be the pinned ride.
fn without_retract_rapid(mut path: Toolpath) -> Toolpath {
    let down = path.moves.remove(1);
    assert_eq!((down.kind, down.from.z, down.to.z), (MoveKind::Rapid, 50.0, 45.0), "the rapid to the retract plane");
    assert_eq!((down.from.x, down.from.y), (down.to.x, down.to.y), "it is vertical");
    let plunge = &mut path.moves[1];
    assert_eq!((plunge.kind, plunge.from), (MoveKind::Plunge, down.to), "the feed down starts at the retract plane");
    plunge.from = down.from;
    path
}

/// FNV-1a over each move's kind, endpoints, feed and arc.
fn digest(path: &Toolpath) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for m in &path.moves {
        let s = format!("{:?}|{:?}|{:?}|{:?}|{:?};", m.kind, m.from, m.to, m.feed, m.arc);
        for b in s.bytes() {
            h ^= u64::from(b);
            h = h.wrapping_mul(0x0100_0000_01b3);
        }
    }
    h
}

#[test]
fn retyping_to_a_chamfer_keeps_the_protected_items() {
    let (dir, mut c, picks) = setup("chamfer-retype", 24.0, 16.0);
    // A Trace takes the cone, an area and the protected items.
    let name = c.ok("add_operation", json!({ "kind": "Trace", "tool": "Cone", "source": "plate" }))["operation"]
        .as_str().expect("Trace name").to_owned();
    c.ok("set_operation_area", json!({ "operation": name, "area": { "offset": 1.5 } }));
    protect(&mut c, &name, 1.0, &picks);
    let file = dir.join("retype.camproj");
    c.ok("save_project", json!({ "path": file }));
    let w = new_world();
    project::load(&w, &file).expect("reload the protected Trace");
    let op = |w: &flecs_ecs::prelude::World| model::operation_of(w, &model::find_by_name(w, &name).expect("op")).expect("op");
    let before = op(&w).area.do_not_touch;
    assert!(!before.is_default());
    assert_eq!(op(&w).area.offset, 1.5, "the Trace has a Boundary offset too");
    let mut h = History::default();
    h.execute(&w, ChangeOperationKind::new(&w, &name, OpType::Chamfer2D.ordinal()).expect("a protected op retypes to a 2D Chamfer"));
    let chamfer = op(&w);
    assert_eq!(chamfer.params.kind(), OpType::Chamfer2D);
    assert_eq!(chamfer.area, AreaControls { do_not_touch: before.clone(), ..AreaControls::default() }, "only the protection rides");
    let why = ChangeOperationKind::new(&w, &name, OpType::VCarve.ordinal()).err().expect("a V-Carve takes no protection");
    assert!(why.to_string().contains("clear it on"), "{why}");
    std::fs::remove_dir_all(dir).expect("remove test files");
}
