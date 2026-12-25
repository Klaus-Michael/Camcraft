//! #6374: the bore that a callout states reaches the solid law and nothing
//! else. The toolpath is the same with and without it.
//!
//! Provenance: our own pins over `testdata/models/plate/thread_plate.step`.

use std::path::Path;

use crate::commands::{History, ImportModel};
use crate::drilling::Hole;
use crate::geo2d::Point2;
use crate::modeled_threads::{self, Read};
use crate::operation::{Height, OpParams, SrcRef, collect_job, run_job};
use crate::thread_callout_ops::{ThreadWalls, take_thread_radii};
use crate::thread_callouts_cmd::EditThreadCallouts;
use crate::verify::ThreadBore;
use crate::{model, world::new_world};
use flecs_ecs::prelude::World;
use serde_json::{Value, json};

/// M8x1.25: the basic minor radius and the radius of its 6.8 mm bore.
const MINOR: f64 = 3.323_437_5;
const BORE: f64 = 3.4;

fn src() -> SrcRef {
    SrcRef::Entity("part".to_owned())
}

/// The plate with both modeled threads replaced (M6 at x 10, M8 at x 26).
fn plate() -> (World, History) {
    let (world, mut h) = (new_world(), History::default());
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/models/plate/thread_plate.step");
    h.execute(&world, ImportModel::new(&path).expect("the plate reads").renamed("part"));
    let e = model::find_by_name(&world, "part").expect("the model");
    let Read::Record { record, .. } = modeled_threads::read(&world, &e) else { panic!("a record") };
    let ids: Vec<u32> = record.threads.iter().map(|t| t.id).collect();
    EditThreadCallouts::replace(&world, "part", &ids).expect("replaced").run(&mut h, &world);
    (world, h)
}

fn hole(x: f64, radius: f64) -> Hole {
    Hole { xy: Point2::new(x, 12.0), radius, entry_z: 5.0, floor_z: 0.0, through: true, stepped: false }
}

fn thread(holes: Vec<Hole>) -> OpParams {
    OpParams::Thread {
        break_through: None,
        clearance_z: Height::fixed(15.0),
        retract_z: None,
        top_z: Height::fixed(7.0),
        bottom_z: None,
        infeed: 0.25,
        feed: 300.0,
        plunge_feed: 150.0,
        climb: true,
        holes,
        pitch: None,
        hand: crate::cl::ThreadHand::Right,
        external: false,
        passes: crate::machining2d::ThreadPasses::default(),
        insert: None,
        picks: Default::default(),
    }
}

fn bore(h: &Hole) -> ThreadBore {
    ThreadBore { xy: h.xy, minor: h.radius, major: h.radius + 0.676_562_5, top: h.entry_z, exit: Some(h.floor_z), opening_floor: None, wall: None, insert: None }
}

/// The bore that the callouts state for one hole.
fn stated(world: &World, h: Hole) -> Option<f64> {
    ThreadWalls::of(world, &src(), None, &thread(vec![h])).on(vec![bore(&h)])[0].wall
}

#[test]
fn only_the_thread_of_the_callout_gets_the_bore_of_the_callout() {
    let (world, mut h) = plate();
    assert!(stated(&world, hole(26.0, MINOR)).is_some_and(|w| (w - BORE).abs() < 1e-12));
    for typed in [3.3, MINOR - 0.001, MINOR + 0.001, BORE, 3.45, f64::NAN] {
        assert_eq!(stated(&world, hole(26.0, typed)), None, "a typed radius {typed}");
    }
    assert_eq!(stated(&world, hole(42.0, MINOR)), None, "the plain hole has no callout");
    assert_eq!(stated(&world, hole(26.2, MINOR)), None, "off the axis");
    assert_eq!(stated(&world, Hole { entry_z: 12.0, floor_z: 5.0, ..hole(26.0, MINOR) }), None, "above the thread");
    let mut boss = thread(vec![hole(26.0, MINOR)]);
    if let OpParams::Thread { external, .. } = &mut boss {
        *external = true;
    }
    assert_eq!(ThreadWalls::of(&world, &src(), None, &boss), ThreadWalls::default(), "a boss");
    // Each hole gets its own bore, whatever the order; another place, size or floor gets none.
    let mut params = thread(vec![hole(26.0, BORE), hole(42.0, BORE), hole(10.0, 2.5)]);
    take_thread_radii(&world, &src(), None, &mut params);
    let OpParams::Thread { holes, .. } = &params else { panic!("a Thread") };
    let walls = ThreadWalls::of(&world, &src(), None, &params);
    let at = |bores: Vec<ThreadBore>| walls.on(bores).iter().map(|b| b.wall.map(|w| (w * 1e6).round() / 1e6)).collect::<Vec<_>>();
    assert_eq!(at(holes.iter().rev().map(bore).collect()), [Some(2.5), None, Some(3.4)]);
    let m8 = bore(&holes[0]);
    let moved = ThreadBore { xy: Point2::new(26.0, 12.5), ..m8 };
    assert_eq!(at(vec![moved, ThreadBore { minor: 3.3, ..m8 }, ThreadBore { exit: Some(1.0), ..m8 }, ThreadBore { top: 4.0, ..m8 }]), [None, None, None, Some(3.4)]);
    // Restored, there is no bore to state.
    let e = model::find_by_name(&world, "part").expect("the model");
    let ids: Vec<u32> = crate::thread_callouts::of(&world, &e).expect("callouts").callouts.iter().map(|c| c.id).collect();
    EditThreadCallouts::restore(&world, "part", &ids).expect("restored").run(&mut h, &world);
    assert_eq!(stated(&world, hole(26.0, MINOR)), None);
}

#[test]
fn the_path_is_the_same_with_and_without_the_stated_bore() {
    let (world, mut h) = plate();
    let mut call = |name: &str, args: Value| {
        let line = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": name, "arguments": args } }).to_string();
        let reply: Value = serde_json::from_str(&crate::mcp::answer_live(&world, &mut h, None, &line).reply.expect("a reply")).expect("json");
        assert_eq!(reply["result"]["isError"].as_bool(), Some(false), "{name}: {reply}");
    };
    call("set_stock", json!({ "from_model": "part" }));
    for (kind, tool, name) in [("Drill", "DR-0680", "Open"), ("Thread", "TM-0600-P125", "Mill")] {
        call("add_tool", json!({ "catalog": tool }));
        call("add_operation", json!({ "kind": kind, "tool": tool, "source": "part", "name": name }));
        call("add_picked_hole", json!({ "name": name, "at": [26.0 + BORE, 12.0, 2.5] }));
    }
    call("generate", json!({})); // the thread mill needs the drill ahead of it
    let op = model::operation_of(&world, &model::find_by_name(&world, "Mill").expect("the operation")).expect("the operation");
    let with = collect_job(&world, &op, "Mill").expect("a job");
    let mut without = collect_job(&world, &op, "Mill").expect("a job");
    assert_ne!(with.thread_walls, ThreadWalls::default());
    without.thread_walls = ThreadWalls::default();
    let ((a, told), (b, untold)) = (run_job(with).expect("a path"), run_job(without).expect("a path"));
    assert!(!a.moves.is_empty());
    assert_eq!(format!("{a:?}"), format!("{b:?}"), "the bore is for the law only");
    let blocking = |w: &[crate::verify::Warning]| w.iter().filter(|w| w.blocks_post()).count();
    assert!(blocking(&told) < blocking(&untold), "the mouth is proved on the bore: {told:?} / {untold:?}");
    // A thread whose bore stands 0.15 mm off its minor circle, as 9/16-12 UNC does: the crest law
    // finds the rim on the stated bore only, so the generator must hand the bores to it too.
    let mut wide = op.clone();
    let OpParams::Thread { holes, .. } = &mut wide.params else { panic!("a Thread") };
    holes[0].radius = 3.25;
    let listed = holes[0];
    let mut job = collect_job(&world, &wide, "Mill").expect("a job");
    assert_eq!(job.thread_walls, ThreadWalls::default(), "a typed radius states no bore");
    job.thread_walls = ThreadWalls(vec![(listed, BORE)]);
    let (_, found) = run_job(job).expect("a path");
    assert_eq!(blocking(&found), 0, "the rim and the wall are read on the stated bore: {found:?}");
}

/// 9/16-12 UNC: the bore stands 0.153 mm outside the declared minor circle, past
/// the 0.12 mm that the rim reading forgives. The stated bore is that rim.
#[test]
fn the_crest_region_takes_the_stated_bore_for_the_rim_of_the_hole() {
    use super::super::material_source::disk_loop;
    use crate::geo2d::{Loop, Region};
    const UNC: (f64, f64, f64) = (5.998_1, 6.151_6, 7.143_75);
    let h = hole(26.0, UNC.0);
    let square = Loop::new([(0.0, -20.0), (52.0, -20.0), (52.0, 40.0), (0.0, 40.0)].map(|(x, y)| Point2::new(x, y)).to_vec()).expect("a loop");
    let radii = |rim: Loop, walls: &ThreadWalls| -> Vec<f64> {
        let region = Region::new(vec![square.clone(), rim]).expect("a region");
        let out = super::major_rims(region, &[h], UNC.2 - UNC.0, None, walls).expect("rims");
        let far = |l: &Loop| l.points().iter().map(|p| (p.x - 26.0).hypot(p.y - 12.0)).fold(0.0, f64::max);
        let mut r: Vec<f64> = out.loops().iter().map(far).filter(|r| *r < 20.0).map(|r| (r * 1e3).round() / 1e3).collect();
        r.sort_by(f64::total_cmp);
        r
    };
    let bore = |r: f64| disk_loop(Point2::new(26.0, 12.0), r).expect("a rim");
    let stated = ThreadWalls(vec![(h, UNC.1)]);
    assert_eq!(radii(bore(UNC.1), &stated), [7.144], "the rim gives way to the declared major circle");
    assert_eq!(radii(bore(UNC.1), &ThreadWalls::default()).len(), 2, "not stated, it stays a wall");
    assert_eq!(radii(bore(UNC.1 + 0.02), &stated).len(), 2, "another bore stays a wall");
    assert_eq!(radii(bore(UNC.1), &ThreadWalls(vec![(hole(10.0, UNC.0), UNC.1)])).len(), 2, "the bore of another hole");
    assert_eq!(radii(bore(UNC.1), &ThreadWalls(vec![(hole(26.0, UNC.0 - 0.5), UNC.1)])).len(), 2, "a hole of another radius on the same axis");
    // A rim 0.005 mm inside the stated bore moves the major circle in by as much.
    assert_eq!(radii(bore(UNC.1 - 0.005), &stated), [7.139]);
}

/// M8x1.25 with a wire insert declared on the same hole: the rim, 0.005 mm inside the stated
/// 3.4 mm bore, also stands in the band of the nominal. The stated bore is read first.
#[test]
fn a_rim_on_a_stated_bore_is_read_before_the_nominal_of_a_wire_insert() {
    use super::super::material_source::disk_loop;
    use crate::geo2d::Region;
    let h = hole(26.0, 3.323_437_5);
    let crest = |walls: &ThreadWalls| {
        let region = Region::new(vec![disk_loop(h.xy, 3.395).expect("a rim")]).expect("a region");
        let out = super::major_rims(region, &[h], 0.676_562_5, Some(h.radius), walls).expect("rims");
        let far = out.loops().iter().flat_map(|l| l.points().iter().map(|p| (p.x - 26.0).hypot(p.y - 12.0))).fold(0.0, f64::max);
        (far * 1e3).round() as i64
    };
    assert_eq!(crest(&ThreadWalls(vec![(h, 3.4)])), 3995, "microns: the major circle moves in with the rim");
    assert_eq!(crest(&ThreadWalls::default()), 4000, "not stated: the insert reads the nominal");
}

/// A WCS yaw of 90 degrees turns the hole of the job and the stated bore with it: the 9/16-12
/// rim still gives way to the major circle (it did not: the bore stayed at the old place).
#[test]
fn the_stated_bore_turns_with_the_hole_in_a_wcs_yaw() {
    use super::super::material_source::disk_loop;
    use super::super::wcs_yaw::WcsYaw;
    use crate::geo2d::{Loop, Region};
    const UNC: (f64, f64, f64) = (5.998_1, 6.151_6, 7.143_75);
    let yaw = WcsYaw { origin: [0.0, 0.0], yaw_rad: std::f64::consts::FRAC_PI_2 };
    let (s, g) = (hole(26.0, UNC.0), Hole { xy: yaw.enter_xy(Point2::new(26.0, 12.0)), ..hole(26.0, UNC.0) });
    assert!((g.xy.x - 12.0).abs() < 1e-9 && (g.xy.y + 26.0).abs() < 1e-9, "{:?}", g.xy);
    let square = Loop::new([(-30.0, -60.0), (52.0, -60.0), (52.0, 40.0), (-30.0, 40.0)].map(|(x, y)| Point2::new(x, y)).to_vec()).expect("a loop");
    let stated = ThreadWalls(vec![(s, UNC.1)]);
    let loops = |yaw: Option<WcsYaw>| {
        let region = Region::new(vec![square.clone(), disk_loop(g.xy, UNC.1).expect("a rim")]).expect("a region");
        super::major_rims_in_gen(region, &[g], UNC.2 - UNC.0, None, &stated, yaw).expect("rims").loops().len()
    };
    assert_eq!(loops(Some(yaw)), 2, "the outer square and the major circle: the rim gave way");
    assert_eq!(loops(None), 3, "the bore at the old place states nothing for the turned hole: the rim stays a wall");
}
