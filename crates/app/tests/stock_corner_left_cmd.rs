//! #8438: command pins for a stock corner on carried stock.
//!
//! A machine change across setups is refused by name. A contour to the
//! stock floor moves the corner in by the brim, correcting the first
//! stock updates the carried corner, and a zero over a cut or hole at
//! the corner warns that no material stands there.
//!
//! Gate map (#8438): covers app::stock_corner (read, off_line),
//! app::stock_sim (the machine-change refusal), app::setup_stock
//! (StockSource) and app::setup_origin (place_setup_origin). The
//! command pins cover set_wcs, set_setup_machine, set_setup_stock_source,
//! set_stock and create_setup. The corner hole is pinned through
//! app::hole_pattern_op.

use camcraft_app::commands::{
    ActivateSetup, AddTool, BoxPoint, CreateOperation, CreateSetup, GenerateOperation, History,
    ImportModel, OriginAt, SetSetupMachine, SetSetupStockSource, SetStock, SetWcsOrigin,
    place_setup_origin,
};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{Point3, cube, cylinder};
use camcraft_app::hole_pattern_op::{self, HoleKind, HolePatternSpec};
use camcraft_app::machining2d::{Lead, Side};
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::schema::Location;
use camcraft_app::setup_origin;
use camcraft_app::setup_stock::StockSource;
use camcraft_app::stock::StockShape;
use camcraft_app::stock_corner::{Read, off_line, read};
use camcraft_app::stock_sim::CARRY_MACHINE_CHANGE_REFUSAL;
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;

/// A carry across different machines is refused by name. The raw block is not used.
#[test]
fn an_unknown_carry_refuses_the_stock_point_by_name() {
    let world = new_world();
    let mut h = History::default();
    h.execute(
        &world,
        ImportModel::from_mesh(
            "part",
            cube(Point3::new(0.0, 0.0, 0.0), Point3::new(20.0, 20.0, 10.0)),
        ),
    );
    h.execute(
        &world,
        SetStock::new(
            &world,
            StockShape::Box {
                dx: 40.0,
                dy: 40.0,
                dz: 20.0,
            },
            Location::default(),
        )
        .expect("stock"),
    );
    h.execute(
        &world,
        CreateSetup::new(&world, Some("Setup1"), None).expect("Setup1"),
    );
    let tool = catalog()
        .into_iter()
        .find(|(n, _)| *n == "EM-0800-4FL")
        .map(|(_, t)| t)
        .expect("tool");
    h.execute(
        &world,
        AddTool::new(&world, "EM-0800-4FL", tool).expect("add"),
    );
    h.execute(
        &world,
        CreateOperation::new(&world, "Face1", "EM-0800-4FL", SrcRef::Stock, face_at(18.0))
            .expect("face"),
    );
    h.execute(
        &world,
        GenerateOperation::new(&world, "Face1").expect("generate"),
    );
    h.execute(
        &world,
        CreateSetup::new(&world, Some("Setup2"), Some("Setup1")).expect("Setup2"),
    );
    h.execute(
        &world,
        SetSetupStockSource::new(&world, "Setup2", StockSource::FromPrevious)
            .expect("from previous"),
    );
    h.execute(
        &world,
        SetSetupMachine::builtin(&world, "Setup2", "Tormach 770M")
            .expect("machine change"),
    );
    let err = place_setup_origin(&world, "Setup2", &OriginAt::StockBox(BoxPoint::Corner))
        .expect_err("the carry is not known");
    let text = err.to_string();
    assert!(
        text.contains(CARRY_MACHINE_CHANGE_REFUSAL),
        "named, not the raw block: {text}"
    );
}

fn face_at(z: f64) -> OpParams {
    OpParams::Face {
        floor_stock: 0.0,
        holes: Default::default(),
        tilt: None,
        stepover: 8.0,
        clearance_z: Height::fixed(25.0),
        cut_z: Height::fixed(z),
        top_z: None,
        stepdown: None,
        feed: 800.0,
        plunge_feed: 200.0,
        climb: true,
        blend_turns: false,
        blend_radius: None,
        picks: Default::default(),
    }
}

fn contour_to_floor() -> OpParams {
    OpParams::Contour {
        floor_stock: 0.0,
        tilt: None,
        stock_to_leave: 0.0,
        clearance_z: Height::fixed(20.0),
        retract_z: Height::fixed(15.0),
        top_z: Height::fixed(10.0),
        bottom_z: Height::fixed(0.0),
        stepdown: 2.0,
        feed: 800.0,
        plunge_feed: 200.0,
        climb: true,
        side: Side::Auto,
        lead: Lead::None,
        tolerance: 0.01,
        tab_count: 0,
        tab_width: 0.0,
        tab_height: 0.0,
        entry: camcraft_app::machining3d::Entry3D::Plunge,
        helix_radius: 1.0,
        blend_turns: false,
        blend_radius: None,
        links: camcraft_app::links::Links::PLANAR,
        chain_overrides: Vec::new(),
        finish: None,
        finish_feed: None,
        picks: Default::default(),
    }
}

/// An 8 mm contour to the stock bottom cuts the 5 mm brim away, including
/// the corner. A skin of no thickness is not that corner.
#[test]
fn a_contour_to_the_floor_moves_the_stock_corner_in_by_the_brim() {
    let world = new_world();
    let mut h = History::default();
    // Part 50 x 50 inside a 60 x 60 block: the brim is 5 mm, and the stock
    // corner is 7.07 mm from the part corner. An 8 mm tool reaches it.
    h.execute(
        &world,
        ImportModel::from_mesh(
            "part",
            cube(
                Point3::new(-25.0, -25.0, 0.0),
                Point3::new(25.0, 25.0, 10.0),
            ),
        ),
    );
    h.execute(
        &world,
        SetStock::new(
            &world,
            StockShape::Box {
                dx: 60.0,
                dy: 60.0,
                dz: 10.0,
            },
            Location::default(),
        )
        .expect("stock"),
    );
    let tool = catalog()
        .into_iter()
        .find(|(n, _)| *n == "EM-0800-4FL")
        .map(|(_, t)| t)
        .expect("tool");
    h.execute(
        &world,
        AddTool::new(&world, "EM-0800-4FL", tool).expect("add tool"),
    );
    h.execute(
        &world,
        CreateSetup::new(&world, Some("Setup1"), None).expect("Setup1"),
    );
    h.execute(
        &world,
        CreateOperation::new(
            &world,
            "Sides",
            "EM-0800-4FL",
            SrcRef::Entity("part".into()),
            contour_to_floor(),
        )
        .expect("create"),
    );
    h.execute(
        &world,
        GenerateOperation::new(&world, "Sides").expect("generate"),
    );
    h.execute(
        &world,
        CreateSetup::new(&world, Some("Setup2"), Some("Setup1")).expect("Setup2"),
    );
    h.execute(
        &world,
        SetSetupStockSource::new(&world, "Setup2", StockSource::FromPrevious)
            .expect("from previous"),
    );
    let at = place_setup_origin(&world, "Setup2", &OriginAt::StockBox(BoxPoint::Corner))
        .expect("corner");
    assert!(
        (at.pos.x + 25.0).abs() < 1.5 && (at.pos.y + 25.0).abs() < 1.5,
        "the corner is the part's, about 5 mm in from the raw stock, not (-30, -30): {at:?}"
    );
    assert!(
        (at.pos.z).abs() < 1e-3,
        "the floor is still the stock bottom: {at:?}"
    );
    // A zero stored on the raw corner, which the contour cut away.
    let raw = Location {
        pos: Point3::new(-30.0, -30.0, 10.0),
        ..Location::default()
    };
    h.execute(
        &world,
        SetWcsOrigin::for_setup(&world, Some("Setup2"), raw).expect("store the raw corner"),
    );
    let words = setup_origin::origin_words(&world, Some("Setup2"), &|v| format!("{v:.2} mm"));
    assert!(
        words.contains("off the stock"),
        "the stored raw corner is off the material: {words}"
    );
    assert!(
        !words.contains("front-left corner"),
        "the raw corner was cut away, so it is not a stock corner: {words}"
    );
}

fn drill_at(world: &camcraft_app::world::World, h: &mut History, name: &str, xy: Point2, top: f64) {
    let drill = catalog().into_iter().find(|(n, _)| *n == "DR-0600").map(|(_, t)| t).expect("drill");
    if camcraft_app::model::find_by_name(world, "DR-0600").is_none() {
        h.execute(world, AddTool::new(world, "DR-0600", drill).expect("add drill"));
    }
    hole_pattern_op::add(
        world,
        h,
        HolePatternSpec {
            kind: HoleKind::Drill,
            tool: "DR-0600".into(),
            name: name.into(),
            points: vec![xy],
            diameter: 6.0,
            depth: 10.0,
            top,
            through: false,
            patch: Default::default(),
            spot: None,
        },
        &hole_pattern_op::apply_fields,
    )
    .expect("hole");
    h.execute(world, GenerateOperation::new(world, name).expect("generate"));
}

/// Correcting S1's stock after S2 was created updates S2's carried corner,
/// both without a hole and with a hole cut in the middle (never S2's old clone).
#[test]
fn correcting_the_first_stock_updates_the_carried_corner_with_and_without_a_hole() {
    let world = new_world();
    let mut h = History::default();
    let at = Location { pos: Point3::new(50.0, 30.0, 0.0), ..Location::default() };
    let box_20 = StockShape::Box { dx: 100.0, dy: 60.0, dz: 20.0 };
    let box_18 = StockShape::Box { dx: 100.0, dy: 60.0, dz: 18.0 };
    h.execute(&world, SetStock::new(&world, box_20, at).expect("stock 20"));
    h.execute(&world, CreateSetup::new(&world, Some("Setup1"), None).expect("Setup1"));
    // Setup2 copies the 20 mm block into Setup2/Stock via datum_from, then takes from Setup1.
    h.execute(&world, CreateSetup::new(&world, Some("Setup2"), Some("Setup1")).expect("Setup2"));
    h.execute(&world, SetSetupStockSource::new(&world, "Setup2", StockSource::FromPrevious).expect("from prev"));

    // Correct Setup1's stock to 18 mm after Setup2 already exists.
    h.execute(&world, ActivateSetup::new(&world, Some("Setup1")).expect("activate Setup1"));
    h.execute(&world, SetStock::new(&world, box_18, at).expect("stock 18"));

    let Read::Box(uncut) = read(&world, Some("Setup2")) else { panic!("expected Box") };
    assert!((uncut.max.z - 18.0).abs() < 1e-6, "uncut carry reads corrected Z18, not copied Z20: {uncut:?}");

    // Add a center hole in Setup1: outer box still matches uncut 18 mm, must stay Z18.
    drill_at(&world, &mut h, "CenterHole", Point2::new(50.0, 30.0), 18.0);
    let Read::Box(with_hole) = read(&world, Some("Setup2")) else { panic!("expected Box") };
    assert!((with_hole.max.z - 18.0).abs() < 1e-6, "hole carry reads corrected Z18, not copied Z20: {with_hole:?}");
}

/// A hole at (0, 0, 20) keeps the bounding box corner there, so origin_words
/// still names it, while off_line warns that no material stands at that zero.
#[test]
fn a_hole_at_the_corner_is_flagged_by_off_line() {
    let world = new_world();
    let mut h = History::default();
    let at = Location { pos: Point3::new(50.0, 30.0, 0.0), ..Location::default() };
    let box_20 = StockShape::Box { dx: 100.0, dy: 60.0, dz: 20.0 };
    h.execute(&world, SetStock::new(&world, box_20, at).expect("stock"));
    h.execute(&world, CreateSetup::new(&world, Some("Setup1"), None).expect("Setup1"));
    drill_at(&world, &mut h, "CornerHole", Point2::new(0.0, 0.0), 20.0);
    h.execute(&world, CreateSetup::new(&world, Some("Setup2"), Some("Setup1")).expect("Setup2"));
    h.execute(&world, SetSetupStockSource::new(&world, "Setup2", StockSource::FromPrevious).expect("from prev"));
    let zero = Location { pos: Point3::new(0.0, 0.0, 20.0), ..Location::default() };
    h.execute(&world, SetWcsOrigin::for_setup(&world, Some("Setup2"), zero).expect("store corner"));

    let found = read(&world, Some("Setup2"));
    let issue = off_line(&world, "Setup2", &found).expect("missing material at zero is flagged");
    assert!(
        issue.contains("off the material") && issue.contains("no material") && issue.contains("3.00"),
        "flag missing material and distance to hole wall: {issue}"
    );
    let words = setup_origin::origin_words_with(&world, Some("Setup2"), &found, &|v| format!("{v:.2} mm"));
    assert!(words.contains("off the stock"), "air corner is off the stock: {words}");
    assert!(!words.contains("corner"), "corner without material is not called a stock corner: {words}");
}

/// Contouring a 50 mm disc leaves a bounding box whose four corners sit
/// ~10.36 mm in air. Storing a corner of that box must not name it as a
/// stock corner, and off_line flags it with the distance to the disc.
#[test]
fn a_contoured_disc_corner_is_not_a_stock_corner_and_flags_the_distance() {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("disc", cylinder(50.0, 10.0, 64)));
    let box_60 = StockShape::Box { dx: 60.0, dy: 60.0, dz: 10.0 };
    h.execute(&world, SetStock::new(&world, box_60, Location::default()).expect("stock"));
    let tool = catalog().into_iter().find(|(n, _)| *n == "EM-0800-4FL").map(|(_, t)| t).expect("tool");
    h.execute(&world, AddTool::new(&world, "EM-0800-4FL", tool).expect("add tool"));
    h.execute(&world, CreateSetup::new(&world, Some("Setup1"), None).expect("Setup1"));
    h.execute(
        &world,
        CreateOperation::new(&world, "Sides", "EM-0800-4FL", SrcRef::Entity("disc".into()), contour_to_floor())
            .expect("create"),
    );
    h.execute(&world, GenerateOperation::new(&world, "Sides").expect("generate"));
    h.execute(&world, CreateSetup::new(&world, Some("Setup2"), Some("Setup1")).expect("Setup2"));
    h.execute(&world, SetSetupStockSource::new(&world, "Setup2", StockSource::FromPrevious).expect("from prev"));
    let at = place_setup_origin(&world, "Setup2", &OriginAt::StockBox(BoxPoint::Corner)).expect("corner");
    h.execute(&world, SetWcsOrigin::for_setup(&world, Some("Setup2"), at).expect("store corner"));

    let found = read(&world, Some("Setup2"));
    let issue = off_line(&world, "Setup2", &found).expect("air corner on disc is flagged");
    assert!(
        issue.contains("off the material") && issue.contains("10."),
        "disc corner is ~10.4 mm off material: {issue}"
    );
    let words = setup_origin::origin_words_with(&world, Some("Setup2"), &found, &|v| format!("{v:.2} mm"));
    assert!(words.contains("off the stock"), "{words}");
    assert!(!words.contains("corner"), "disc box corner is not a stock corner: {words}");
}

/// #8578: a zero in the centre of a bore keeps its place ("top of stock, centre")
/// while stating that no material stands there, without calling it a corner.
#[test]
fn a_zero_in_a_centre_bore_keeps_its_stock_place() {
    let world = new_world();
    let mut h = History::default();
    let at = Location { pos: Point3::new(50.0, 30.0, 0.0), ..Location::default() };
    let box_20 = StockShape::Box { dx: 100.0, dy: 60.0, dz: 20.0 };
    h.execute(&world, SetStock::new(&world, box_20, at).expect("stock"));
    h.execute(&world, CreateSetup::new(&world, Some("Setup1"), None).expect("Setup1"));
    drill_at(&world, &mut h, "CentreHole", Point2::new(50.0, 30.0), 20.0);
    h.execute(&world, CreateSetup::new(&world, Some("Setup2"), Some("Setup1")).expect("Setup2"));
    h.execute(&world, SetSetupStockSource::new(&world, "Setup2", StockSource::FromPrevious).expect("from prev"));
    let zero = Location { pos: Point3::new(50.0, 30.0, 20.0), ..Location::default() };
    h.execute(&world, SetWcsOrigin::for_setup(&world, Some("Setup2"), zero).expect("store centre"));

    let found = read(&world, Some("Setup2"));
    let words = setup_origin::origin_words_with(&world, Some("Setup2"), &found, &|v| format!("{v:.2} mm"));
    assert_eq!(words, "top of stock, centre: no material stands at that point", "{words}");
    assert!(!words.contains("corner"), "{words}");
}
