//! The one-file offset clause (#196) on an A B trunnion whose post indexes
//! each setup's part turn (the Haas post's `trunnionSetups` "index"): the
//! machine turns the part about the one zero, so a turned setup's offset
//! is that zero's image through its part turn, and setups sharing the word
//! are judged on their offsets carried back through each turn. An offset
//! that is not the image, or a post that does not index, refuses as before.
//!
//! Provenance: our own tests over a made-up A B trunnion (round numbers,
//! no real machine's data) and a made-up block.

use std::collections::BTreeMap;

use camcraft_app::commands::{
    AddTool, AlignPartToSetup, CreateOperation, CreateSetup, GenerateOperation, History, ImportModel, LoadMachine,
    SelectPost, SetPostScriptOptions, SetSetupWcsFromPivot, SetSetupWorkOffset, SetStock, SetWcsOrigin,
};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{Mesh, Point3, Triangle, quat_rotate_point};
use camcraft_app::machine::parse_mch;
use camcraft_app::machining3d::Entry3D;
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::post::options::OptionValue;
use camcraft_app::posting;
use camcraft_app::schema::{Location, PostRef, PostScriptOptions};
use camcraft_app::setup_align;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use flecs_ecs::prelude::World;

/// A made-up trunnion: A about X carrying B about Z.
const MILL: &str = r#"{
  "general": { "model": "EXAMPLE TRUNNION MILL", "vendor": "test", "kind": "mill" },
  "kinematics": { "default": {
    "units": { "length": "mm", "angle": "degrees" },
    "parts": [
      { "id": "base", "name": "table", "type": "table", "parts": [
        { "id": "col", "name": "Z", "type": "linear", "travel": { "min": -500.0, "max": 500.0 }, "safe_retract": 0.0, "parts": [
          { "id": "sld", "name": "X", "type": "linear", "travel": { "min": -600.0, "max": 600.0 }, "parts": [
            { "id": "ram", "name": "Y", "type": "linear", "travel": { "min": -300.0, "max": 300.0 } }
          ] }
        ] },
        { "id": "cradle", "name": "A", "type": "rotary", "axis": [1.0, 0.0, 0.0],
          "travel": { "min": -120.0, "max": 120.0 }, "nose_to_axis": 400.0, "axis_to_table": 300.0, "parts": [
          { "id": "platter", "name": "B", "type": "rotary", "axis": [0.0, 0.0, 1.0] }
        ] },
        { "id": "head", "name": "head", "type": "head",
          "spindle": { "max_speed": 15000.0 },
          "tool_station": { "max_tool_length": 300.0 } }
      ] }
    ] } },
  "controller": { "post": "Haas" }
}"#;

/// The one zero, in the block's own frame: 20 under its base.
const PIVOT: [f64; 3] = [0.0, 0.0, -20.0];

fn ok<T, E: std::fmt::Debug>(r: Result<T, E>, what: &str) -> T {
    r.unwrap_or_else(|e| panic!("{what}: {e:?}"))
}

/// An axis-aligned block's facets, wound outward.
fn block(lo: [f64; 3], hi: [f64; 3]) -> Vec<Triangle> {
    let p = |i: usize, j: usize, k: usize| Point3::new([lo[0], hi[0]][i], [lo[1], hi[1]][j], [lo[2], hi[2]][k]);
    let quad = |a: Point3, b: Point3, c: Point3, d: Point3| [Triangle::new(a, b, c), Triangle::new(a, c, d)];
    [
        quad(p(0, 0, 0), p(0, 1, 0), p(1, 1, 0), p(1, 0, 0)),
        quad(p(0, 0, 1), p(1, 0, 1), p(1, 1, 1), p(0, 1, 1)),
        quad(p(0, 0, 0), p(1, 0, 0), p(1, 0, 1), p(0, 0, 1)),
        quad(p(0, 1, 0), p(0, 1, 1), p(1, 1, 1), p(1, 1, 0)),
        quad(p(0, 0, 0), p(0, 0, 1), p(0, 1, 1), p(0, 1, 0)),
        quad(p(1, 0, 0), p(1, 1, 0), p(1, 1, 1), p(1, 0, 1)),
    ]
    .concat()
}

/// A 40 x 20 x 10 block in two setups that both post at G54: Setup1 as
/// modelled, Setup2 turned 90 degrees about X, a slot in the 2 mm of each
/// one's stock over the block.
/// Setup1's offset sits on the pivot; Setup2's on the pivot's image through
/// its turn (`image`), else where Setup1's is in its own frame. `index`:
/// the document's Haas options say the trunnion indexes each turn.
fn doc(index: bool, image: bool) -> World {
    let world = camcraft_app::world::new_world();
    let mut h = History::default();
    h.execute(&world, ok(LoadMachine::new(&world, "test".into(), Some(ok(parse_mch(MILL), "mill"))), "machine"));
    h.execute(&world, ok(SelectPost::new(&world, PostRef::Named("Haas".into())), "post"));
    if index {
        let ov = BTreeMap::from([("trunnionSetups".to_owned(), OptionValue::Str("index".into()))]);
        let map = PostScriptOptions { by_post: BTreeMap::from([("builtin:Haas".to_owned(), ov)]) };
        h.execute(&world, ok(SetPostScriptOptions::new(&world, map), "options"));
    }
    h.execute(&world, ImportModel::from_mesh("part", Mesh::from_facets(block([-20.0, -10.0, 0.0], [20.0, 10.0, 10.0]))));
    let mut t = catalog().into_iter().find(|(n, _)| *n == "EM-0600-4FL").map(|(_, t)| t).expect("catalog");
    (t.diameter, t.shank_d, t.flute_len, t.shank_len, t.holder_len) = (10.0, 10.0, 15.0, 15.0, 30.0);
    h.execute(&world, ok(AddTool::new(&world, "EM", t), "tool"));
    let pivot = Point3::new(PIVOT[0], PIVOT[1], PIVOT[2]);
    // (setup, turn, stock box (dx, dy, dz) on its base centre, stock top)
    for (s, turn, (dx, dy, dz, base), top) in [
        ("Setup1", None, (40.0, 20.0, 12.0, 0.0), 12.0),
        ("Setup2", Some([90.0, 0.0, 0.0]), (40.0, 10.0, 22.0, -5.0), 17.0),
    ] {
        h.execute(&world, ok(CreateSetup::new(&world, None, None), "setup"));
        h.execute(&world, ok(SetSetupWorkOffset::new(&world, s, Some(0)), "G54"));
        let mut at = pivot;
        if let Some(deg) = turn {
            h.execute(&world, ok(AlignPartToSetup::angles(&world, s, deg), "turn"));
            let a = setup_align::stored(&world, s).expect("the turn is stored");
            if image {
                let r = quat_rotate_point(a.rot, pivot);
                at = Point3::new(r.x + a.pos.x, r.y + a.pos.y, r.z + a.pos.z);
            }
        }
        h.execute(&world, ok(SetWcsOrigin::for_setup(&world, Some(s), Location { pos: at, ..Location::default() }), "wcs"));
        // #5455: an origin on the pivot (or its image) states so.
        if turn.is_none() || image {
            h.execute(&world, ok(SetSetupWcsFromPivot::new(&world, s, Some([0.0; 3])), "pivot"));
        }
        let stock = Location { pos: Point3::new(0.0, 0.0, base), ..Location::default() };
        h.execute(&world, ok(SetStock::new(&world, StockShape::Box { dx, dy, dz }, stock), "stock"));
        let slot = OpParams::Slot {
            a: Point2::new(-10.0, 0.0),
            b: Point2::new(10.0, 0.0),
            width: 10.0,
            stock_to_leave: 0.0,
            clearance_z: Height::fixed(top + 20.0),
            retract_z: Some(Height::fixed(top + 3.0)),
            top_z: Height::fixed(top),
            bottom_z: Height::fixed(top - 1.0),
            stepdown: 1.0,
            stepover: 3.0,
            feed: 500.0,
            plunge_feed: 200.0,
            climb: true,
            entry: Entry3D::Plunge,
            helix_radius: 1.0,
            blend_turns: false,
            blend_radius: None,
            links: camcraft_app::links::Links::PLANAR,
            tilt: None,
            extend_start: 0.0,
            extend_end: 0.0,
            floor_radius: 0.0,
            picks: Default::default(),
        };
        let op = format!("Slot {s}");
        h.execute(&world, ok(CreateOperation::new(&world, &op, "EM", SrcRef::Stock, slot), "op"));
        h.execute(&world, ok(GenerateOperation::new(&world, &op), "generate"));
    }
    world
}

/// The program gate's refusal of the one-file Haas post, if any. #8606: verify
/// says the same.
fn refusal(world: &World) -> Option<String> {
    let cps = ok(posting::builtin_post_text("Haas"), "the Haas post");
    let why = posting::program_context(world, cps, None).err();
    let gate = posting::verify_report(world);
    let shared = gate.problems.iter().any(|p| p.contains("both post at G54"));
    assert_eq!(shared, why.is_some(), "{:?}", gate.problems);
    why
}

#[test]
fn setups_sharing_g54_on_an_indexing_trunnion_are_judged_at_the_pivot() {
    // Indexed, each offset the pivot's image: one zero, though Setup2's
    // offset stands elsewhere in its own frame.
    assert_eq!(refusal(&doc(true, true)), None);
    // Indexed, Setup2's offset where Setup1's is: not the pivot's image.
    let r = refusal(&doc(true, false)).expect("an offset off the pivot's image is refused");
    assert!(r.contains("setups Setup1 and Setup2 both post at G54"), "{r}");
    assert!(r.contains("carried back through its part turn"), "{r}");
    // Not indexed: the placements compare as they stand, as before.
    let r = refusal(&doc(false, true)).expect("a shared G54 from different placements is refused");
    assert!(r.contains("setups Setup1 and Setup2 both post at G54") && !r.contains("carried back"), "{r}");
}
