//! #6374 x #7645: a hole pick on a THREADED COUNTERBORED hole. The M8 bore
//! of the replaced thread (6.8 mm, tap drill) carries a D15 x 2 counterbore
//! above it. Both steps of `pick_hole` act on one pick: the ring step (a
//! Bore lists the ring, a pick on a ring wall, rim or step finds the stepped
//! hole) and the thread step (a Thread lists the basic minor radius of the
//! callout, a Drill the true bore). Neither step may give its radius to the
//! other kind, nor a pick on one wall the radius of the other.
//!
//! Provenance: our own pins; the callouts of `testdata/models/plate/thread_plate.step`
//! over a hand-made round plate that swaps its mesh.

use std::path::Path;
use std::sync::Arc;

use camcraft_geometry::geometry::{Point3, Triangle};
use flecs_ecs::prelude::World;
use serde_json::{Value, json};

use crate::commands::{History, ImportModel};
use crate::modeled_threads::{self, Read};
use crate::thread_callouts_cmd::EditThreadCallouts;
use crate::{model, world::new_world};

const N: usize = 64;
/// The basic minor radius of M8x1.25, the true bore of its 6.8 mm tap drill, the ring.
const MINOR: f64 = 3.323_437_5;
const BORE: f64 = 3.4;
const RING: f64 = 7.5;
/// The thread axis of the plate: the M8 of `thread_plate.step`.
const C: (f64, f64) = (26.0, 12.0);

fn circle(r: f64, cw: bool) -> Vec<(f64, f64)> {
    let mut p: Vec<(f64, f64)> = (0..N)
        .map(|i| {
            let a = std::f64::consts::TAU * (i as f64) / (N as f64);
            (C.0 + r * a.cos(), C.1 + r * a.sin())
        })
        .collect();
    if cw {
        p.reverse();
    }
    p
}

fn walls(f: &mut Vec<Triangle>, poly: &[(f64, f64)], z0: f64, z1: f64) {
    for i in 0..poly.len() {
        let ((x0, y0), (x1, y1)) = (poly[i], poly[(i + 1) % poly.len()]);
        let (a, b) = (Point3::new(x0, y0, z0), Point3::new(x1, y1, z0));
        let (c, d) = (Point3::new(x1, y1, z1), Point3::new(x0, y0, z1));
        f.push(Triangle::new(a, b, c));
        f.push(Triangle::new(a, c, d));
    }
}

fn annulus(f: &mut Vec<Triangle>, r0: f64, r1: f64, z: f64, up: bool) {
    let (a, b) = (circle(r0, false), circle(r1, false));
    let at = |p: (f64, f64)| Point3::new(p.0, p.1, z);
    for i in 0..N {
        let j = (i + 1) % N;
        for [p, q, r] in [[a[i], b[i], b[j]], [a[i], b[j], a[j]]] {
            f.push(if up { Triangle::new(at(p), at(q), at(r)) } else { Triangle::new(at(p), at(r), at(q)) });
        }
    }
}

/// A round plate of radius 20 and 5 mm: the 6.8 mm bore through it, a D15
/// counterbore 2 deep from the top. The bore carries the thread below the ring.
fn threaded_counterbore() -> Arc<[Triangle]> {
    let mut f = Vec::new();
    walls(&mut f, &circle(20.0, false), 0.0, 5.0);
    annulus(&mut f, RING, 20.0, 5.0, true);
    walls(&mut f, &circle(RING, true), 3.0, 5.0);
    annulus(&mut f, BORE, RING, 3.0, true);
    walls(&mut f, &circle(BORE, true), 0.0, 3.0);
    annulus(&mut f, BORE, 20.0, 0.0, false);
    f.into()
}

/// The plate with both threads replaced, its mesh then swapped for the counterbored plate.
fn world() -> (World, History) {
    let (world, mut h) = (new_world(), History::default());
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/models/plate/thread_plate.step");
    h.execute(&world, ImportModel::new(&path).expect("the plate reads").renamed("part"));
    let e = model::find_by_name(&world, "part").expect("the model");
    let Read::Record { record, .. } = modeled_threads::read(&world, &e) else { panic!("a record") };
    let ids: Vec<u32> = record.threads.iter().map(|t| t.id).collect();
    EditThreadCallouts::replace(&world, "part", &ids).expect("replaced").run(&mut h, &world);
    // The mesh changes, the callouts stay: restamp the record to the new facets, as a landing does.
    let old = modeled_threads::raw(&world, &e).expect("the record");
    let facets = threaded_counterbore();
    let len = facets.len();
    model::set_facets(&world, &e, facets);
    let stamp = modeled_threads::ModeledThreads { rev: model::rev_of(&world, &e), len, ..old };
    modeled_threads::put_raw(&world, &e, Some(&stamp));
    assert!(crate::thread_callouts::of(&world, &e).is_some(), "the callouts stand on the new facets");
    (world, h)
}

/// Each kind lists what its own rule says, whichever wall of the hole is picked.
#[test]
fn a_pick_on_a_threaded_counterbore_lists_the_radius_of_its_kind_and_no_other() {
    let (world, mut h) = world();
    let (world, h) = (&world, &mut h);
    rpc(world, h, "set_stock", json!({ "from_model": "part" }), false);
    for (kind, tool, name) in [("Drill", "DR-0680", "D"), ("Thread", "TM-0600-P125", "T"), ("Bore", "EM-1000-4FL", "B")] {
        rpc(world, h, "add_tool", json!({ "catalog": tool }), false);
        rpc(world, h, "add_operation", json!({ "kind": kind, "tool": tool, "source": "part", "name": name }), false);
    }
    let (x, y) = C;
    let picks = [
        ("the thread wall", [x + BORE, y, 1.5]),
        ("the ring wall", [x, y + RING, 4.0]),
        ("the step face", [x - 5.0, y, 3.0]),
        ("the ring rim", [x + RING, y, 5.0]),
    ];
    // (operation, key of its params, the radius that its rule lists)
    for (name, key, want) in [("D", "drill", BORE), ("T", "thread", MINOR), ("B", "bore", RING)] {
        for (what, at) in picks {
            let out = rpc(world, h, "add_picked_hole", json!({ "name": name, "at": at, "model": "part" }), false);
            assert_eq!(out["added"], json!(true), "{name} {what}: {out}");
            let job = rpc(world, h, "get_job", json!({}), false);
            let op = job["operations"].as_array().and_then(|o| o.iter().find(|o| o["name"] == name)).cloned().expect("the operation");
            let list = op["params"][key]["holes"].as_array().cloned().unwrap_or_default();
            assert_eq!(list.len(), 1, "{name} {what}: {list:?}");
            let r = list[0]["radius"].as_f64().expect("a radius");
            assert!((r - want).abs() < 1e-5, "{name} {what}: listed {r}, its rule lists {want}");
            if name == "B" {
                assert!(out.to_string().contains("bored as its own hole"), "{name} {what}: a Bore names its ring: {out}");
            }
            // The same hole from any wall is one hole: a second pick is refused, a removal on another wall takes it out.
            let again = rpc(world, h, "add_picked_hole", json!({ "name": name, "at": at }), true);
            assert!(again.to_string().contains("already in the list"), "{name} {what}: {again}");
            let gone = rpc(world, h, "remove_picked_hole", json!({ "name": name, "at": picks[(picks.len() + 1) % picks.len()].1, "model": "part" }), false);
            assert_eq!(gone["added"], json!(false), "{name} {what}: {gone}");
        }
    }
    // A flat face beyond the ring is no hole, for each kind.
    for name in ["D", "T", "B"] {
        let why = rpc(world, h, "add_picked_hole", json!({ "name": name, "at": [x + 12.0, y, 5.0] }), true);
        assert!(why.to_string().contains("on no round Z-axis hole"), "{name}: {why}");
    }
}

fn rpc(world: &World, h: &mut History, name: &str, args: Value, refused: bool) -> Value {
    let line = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": name, "arguments": args } }).to_string();
    let reply: Value = serde_json::from_str(&crate::mcp::answer_live(world, h, None, &line).reply.expect("a reply")).expect("json");
    assert_eq!(reply["result"]["isError"].as_bool(), Some(refused), "{name} {args}: {reply}");
    if refused { reply["result"]["content"][0]["text"].clone() } else { reply["result"]["structuredContent"].clone() }
}
