//! #7441: a project saved with the old counterbore credit cannot post its cached low rapid.
//! Provenance: our own stock, drill fixtures, and operation stamp design.

use super::{Forced, OVERRIDE, model};
use crate::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, SetStock};
use crate::drilling::{CycleChoice, Hole};
use crate::geo2d::Point2;
use crate::geometry::{Point3, cube};
use crate::operation::{Height, OpParams, OpStatus, SrcRef, op_stamp, status_of};
use crate::schema::Location;
use crate::stock::StockShape;
use crate::tools::{Tool, catalog};
use crate::{posting, project, rest, world::new_world};
use flecs_ecs::prelude::{Entity, World};

const STOCK_TOP: f64 = 20.0;
const FACE: f64 = 16.0;
const TIP: f64 = 8.0;
const DEPENDENT: &str = "Low drill";

fn hole(radius: f64, floor: f64, r_plane: f64, counterbore_face: Option<f64>) -> OpParams {
    OpParams::Drill {
        break_through: None,
        break_through_from: Default::default(),
        clearance_z: Height::fixed(35.0),
        retract_z: None,
        top_z: Height::fixed(r_plane),
        bottom_z: counterbore_face.map(Height::fixed),
        cycle: CycleChoice::Auto,
        peck: 0.0,
        dwell: 0.0,
        feed: 100.0,
        plunge_feed: 50.0,
        holes: vec![Hole {
            xy: Point2::new(0.0, 0.0),
            radius,
            entry_z: STOCK_TOP,
            floor_z: floor,
            through: false,
            stepped: counterbore_face.is_some(),
        }],
        cross: vec![],
        picks: Default::default(), deep_peck: None,
    }
}

fn tool(name: &str) -> Tool {
    catalog().into_iter().find(|(n, _)| *n == name).map(|(_, t)| t).expect("catalog tool")
}

fn entity(world: &World, name: &str) -> Entity {
    model::find_by_name(world, name).unwrap_or_else(|| panic!("missing {name}"))
}

/// With a pilot, only the D3 starter bore is open below Z16. Without it, the
/// D8 tool cuts the full column down to Z8, the opening that the old credit assumed.
fn counterbored(piloted: bool) -> (World, History) {
    let world = new_world();
    let mut history = History::default();
    let part = cube(Point3::new(-20.0, -20.0, 0.0), Point3::new(20.0, 20.0, 4.0));
    history.execute(&world, ImportModel::from_mesh("Part", part));
    let stock = StockShape::Box { dx: 40.0, dy: 40.0, dz: STOCK_TOP };
    history.execute(&world, SetStock::new(&world, stock, Location::default()).expect("stock"));
    let (pilot_diameter, pilot_length) = if piloted { (3.0, FACE - TIP) } else { (0.0, 0.0) };
    for (name, cutter) in [
        ("D3", Tool { shank_d: 3.0, flute_len: 20.0, ..tool("DR-0300") }),
        ("CB", Tool { diameter: 8.0, shank_d: 8.0, tip_diameter: pilot_diameter, width: pilot_length, ..tool("CB-1100") }),
        ("D6", Tool { shank_d: 6.0, flute_len: 20.0, ..tool("DR-0600") }),
    ] {
        history.execute(&world, AddTool::new(&world, name, cutter).expect("add tool"));
    }
    let counterbore = if piloted { hole(1.5, 5.0, STOCK_TOP, Some(FACE)) } else { hole(4.0, TIP, STOCK_TOP, None) };
    for (name, tool, params) in [
        ("Starter", "D3", hole(1.5, 5.0, STOCK_TOP, None)),
        ("Counterbore", "CB", counterbore),
        (DEPENDENT, "D6", hole(3.0, 5.0, TIP, None)),
    ] {
        history.execute(&world, CreateOperation::new(&world, name, tool, SrcRef::Entity("Part".into()), params).expect("create operation"));
    }
    for name in ["Starter", "Counterbore"] {
        history.execute(&world, GenerateOperation::new(&world, name).expect("generate predecessor"));
    }
    (world, history)
}

#[test]
fn a_saved_drill_with_unlifted_counterbore_credit_is_stale_and_cannot_post() {
    let (world, _) = counterbored(true);
    let (old_view, mut history) = counterbored(false);
    history.execute(&old_view, GenerateOperation::new(&old_view, DEPENDENT).expect("the old opening accepts the low rapid"));
    let unsafe_cache = model::toolpath_of(&old_view, &entity(&old_view, DEPENDENT)).expect("the old path");
    assert_eq!(unsafe_cache.path.cycles[0].r_z, TIP);

    // Keep the actual predecessor's path signature. The old law used the
    // CB body radius at that path's tip, as an unpiloted counterbore does.
    let counterbore = model::toolpath_of(&world, &entity(&world, "Counterbore")).expect("the actual path");
    assert_eq!(counterbore.path.cycles[0].bottom_z, TIP);
    entity(&old_view, "Counterbore").entity_view(&old_view).set(counterbore);
    let old_digest = rest::prior_digest(&old_view, DEPENDENT, None).expect("old credit digest");
    assert_ne!(rest::prior_digest(&world, DEPENDENT, None), Some(old_digest));

    let drill = entity(&world, DEPENDENT);
    let mut op = model::operation_of(&world, &drill).expect("the dependent operation");
    let current_stamp = op_stamp(&world, &op, DEPENDENT).expect("current stamp");
    let old_stamp = {
        let _restore = Forced(OVERRIDE.with(|o| o.replace(Some(Some(old_digest)))));
        op_stamp(&world, &op, DEPENDENT).expect("stamp with the old credit digest")
    };
    assert_ne!(current_stamp, old_stamp);
    op.stamp = Some(current_stamp);
    drill.entity_view(&world).set(op).set(unsafe_cache.clone());

    let dir = tempfile::tempdir().expect("temporary project folder");
    let path = dir.path().join("unlifted-counterbore-credit.camproj");
    project::save(&world, &path).expect("save the project");
    let text = std::fs::read_to_string(&path).expect("read project text");
    let from = format!("\"stamp\": {}", current_stamp.0);
    assert_eq!(text.matches(&from).count(), 1, "one stamp on the low drill");
    let text = text.replace(&from, &format!("\"stamp\": {}", old_stamp.0));
    std::fs::write(&path, text).expect("write the old stamp into the project");

    let reopened = new_world();
    project::load(&reopened, &path).expect("reopen the saved project");
    for name in ["Starter", "Counterbore"] {
        assert_eq!(status_of(&reopened, &entity(&reopened, name)), OpStatus::Ok, "{name}");
    }
    let drill = entity(&reopened, DEPENDENT);
    let op = model::operation_of(&reopened, &drill).expect("reopened drill");
    assert_eq!(op.stamp, Some(old_stamp));
    assert_eq!(op_stamp(&reopened, &op, DEPENDENT), Some(current_stamp), "reopening preserves the live inputs");
    assert_eq!(model::toolpath_of(&reopened, &drill).expect("reopened cache").path, unsafe_cache.path);
    assert_eq!(status_of(&reopened, &drill), OpStatus::Stale);
    let why = posting::post_setup_unwritten(&reopened).map(|_| ()).expect_err("the old path must not post");
    assert!(why.contains("Low drill: inputs moved since generation"), "{why}");

    let why = GenerateOperation::new(&reopened, DEPENDENT).err().expect("generation must refuse the unchanged low R plane").to_string();
    assert!(why.contains("Low drill:") && why.contains("R plane Z 8.000") && why.contains("top Z 16.000") && why.contains("cross uncut stock"), "{why}");
    assert!(posting::post_setup_unwritten(&reopened).is_err(), "a refused regeneration must leave the old path unpostable");
}
