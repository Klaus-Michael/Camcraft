//! #6884: the finite and range laws that decide whether a placement may
//! enter the history belong to the command constructors in `app`, never to
//! the page that called them. Each test here asks the constructor itself
//! for its refusal of NaN, for its refusal of an infinity, and (where the
//! value has a stated range) for its refusal of the value outside it, so a
//! page cannot lose the law by dropping its own copy of the check. This is
//! WP09 of #6875.
//!
//! The half that no constructor can see is the angle: the quaternion
//! builders in `camcraft-geometry` substitute the identity for a
//! non-finite angle, so the degrees and radians entry points ask
//! `commands::from_euler_degrees` and `commands::about_axis` first
//! (`angles.rs` in the lib holds their own tests).
//!
//! Provenance: our own command tests (Prime Directive, "validate early").

use flecs_ecs::prelude::World;

use camcraft_app::accessory::{self, Accessory};
use camcraft_app::commands::{
    AccessoryPlacement, CommandError, CreateSetup, History, ImportModel, InsertAccessory,
    InsertFixture, InsertPlate, InsertProfileFixture, InsertVise, MoveFixture, MoveModel,
    PlatePlacement, SetSheetJob, SetStock, SetWcsOrigin, TagFixture, TurnFixture, VisePlacement,
};
use camcraft_app::fixture_library::FixtureEntry;
use camcraft_app::fixture_profile::{FixtureProfile, SpunPoint};
use camcraft_app::geometry::{IDENTITY_Q, Mesh, Point3, cube};
use camcraft_app::plate;
use camcraft_app::schema::Location;
use camcraft_app::sheet_job::{MAX_ALLOWANCE, SheetCorner, SheetJob, SheetZero};
use camcraft_app::stock::StockShape;
use camcraft_app::world::new_world;

const NOT_A_NUMBER: f64 = f64::NAN;
const TOO_BIG: f64 = f64::INFINITY;

/// A placement the constructors accept, so a test changes one field only.
fn at(pos: [f64; 3]) -> Location {
    Location { pos: Point3::new(pos[0], pos[1], pos[2]), rot: IDENTITY_Q }
}

/// The refusal text of a command that must not be created.
fn refusal<T>(built: Result<T, CommandError>) -> String {
    match built {
        Ok(_) => panic!("the constructor accepted a value it must refuse"),
        Err(err) => err.to_string(),
    }
}

fn block() -> Mesh {
    cube(Point3::ZERO, Point3::new(10.0, 10.0, 10.0))
}

/// A world with one part (`block`) and one tagged fixture (`vise`).
fn part_and_fixture() -> World {
    let world = new_world();
    let mut history = History::default();
    history.execute(&world, ImportModel::from_mesh("block", block()));
    history.execute(&world, ImportModel::from_mesh("vise", block()));
    history.execute(&world, TagFixture::new(&world, "vise", None).expect("a taggable fixture"));
    world
}

fn sheet_job() -> SheetJob {
    SheetJob {
        length: 600.0,
        width: 400.0,
        thickness: 18.0,
        z_zero: SheetZero::Top,
        xy_zero: SheetCorner::FrontLeft,
        allowance: 0.5,
        clamp_clearance: 20.0,
    }
}

/// #6884, `state_wcs.rs` (the GUI's two WCS arms): a WCS origin of NaN or
/// infinity, or a rotation that is not a quaternion, never enters history.
/// The page kept this guard itself; the constructor is where it lives.
#[test]
fn set_wcs_refuses_a_non_finite_origin_or_rotation() {
    let world = new_world();
    for pos in [[NOT_A_NUMBER, 0.0, 0.0], [0.0, TOO_BIG, 0.0], [0.0, 0.0, f64::NEG_INFINITY]] {
        let why = refusal(SetWcsOrigin::new(&world, at(pos)));
        assert!(why.contains("origin must be finite"), "{why}");
    }
    let nan_rot = Location { pos: Point3::ZERO, rot: [NOT_A_NUMBER, 0.0, 0.0, 1.0] };
    let why = refusal(SetWcsOrigin::new(&world, nan_rot));
    assert!(why.contains("rotation must be finite"), "{why}");
    // The finite placement is the one it accepts: the refusals above are
    // about the values, not about the world.
    assert!(SetWcsOrigin::new(&world, at([1.0, 2.0, 3.0])).is_ok());
}

/// #6884, `state_move_by.rs` and `move_drag::document_target`: a drag
/// distance of NaN makes a NaN target, and `MoveModel` is what refuses it,
/// so the page needs no copy of the check.
#[test]
fn move_model_refuses_a_non_finite_placement() {
    let world = part_and_fixture();
    for pos in [[NOT_A_NUMBER, 0.0, 0.0], [TOO_BIG, 0.0, 0.0], [0.0, f64::NEG_INFINITY, 0.0]] {
        let why = refusal(MoveModel::new(&world, "block", at(pos)));
        assert!(why.contains("'block' placement must be finite"), "{why}");
    }
    let nan_rot = Location { pos: Point3::ZERO, rot: [0.0, NOT_A_NUMBER, 0.0, 1.0] };
    let why = refusal(MoveModel::new(&world, "block", nan_rot));
    assert!(why.contains("rotation is not a quaternion"), "{why}");
    assert!(MoveModel::new(&world, "block", at([1.0, 0.0, 0.0])).is_ok());
}

/// #6884, `state_fixture_turn.rs` (the place draft's Apply): the same law on
/// the fixture path, and the quarter-turn buttons' own angle.
#[test]
fn move_fixture_refuses_a_non_finite_placement() {
    let world = part_and_fixture();
    for pos in [[NOT_A_NUMBER, 0.0, 0.0], [TOO_BIG, 0.0, 0.0]] {
        let why = refusal(MoveFixture::new(&world, "vise", at(pos)));
        assert!(why.contains("'vise' placement must be finite"), "{why}");
    }
    let nan_rot = Location { pos: Point3::ZERO, rot: [NOT_A_NUMBER, 0.0, 0.0, 0.0] };
    let why = refusal(MoveFixture::new(&world, "vise", nan_rot));
    assert!(why.contains("rotation is not a quaternion"), "{why}");
    assert!(MoveFixture::new(&world, "vise", at([0.0, 0.0, 5.0])).is_ok());
}

/// #6884, `state_fixture_turn.rs` (a quarter-turn button has no page-side
/// check at all): the constructor refuses a non-finite angle by name, and
/// an axis that is not X, Y or Z.
#[test]
fn turn_fixture_refuses_a_non_finite_angle_or_a_fourth_axis() {
    let world = part_and_fixture();
    for bad in [NOT_A_NUMBER, TOO_BIG, f64::NEG_INFINITY] {
        let why = refusal(TurnFixture::new(&world, "vise", 2, bad));
        assert!(why.contains("turn angle must be a number of degrees"), "{why}");
    }
    let why = refusal(TurnFixture::new(&world, "vise", 3, 90.0));
    assert!(why.contains("about X, Y or Z"), "{why}");
    assert!(TurnFixture::new(&world, "vise", 2, 90.0).is_ok());
}

/// #6884, `state_fixture_library.rs`: the insert's datum pick is a
/// placement, so a non-finite pick is the constructor's refusal.
#[test]
fn insert_fixture_refuses_a_non_finite_datum_pick() {
    let world = new_world();
    let entry = FixtureEntry {
        name: "vise".into(),
        note: None,
        datum: at([0.0, 0.0, 0.0]),
        facets: block().facets.to_vec(),
        step_source: None,
        profile: None,
    };
    for pos in [[NOT_A_NUMBER, 0.0, 0.0], [0.0, TOO_BIG, 0.0]] {
        let why = refusal(InsertFixture::new(&world, &entry, None, at(pos)));
        assert!(why.contains("fixture datum placement must be finite"), "{why}");
    }
    assert!(InsertFixture::new(&world, &entry, None, at([5.0, 5.0, 0.0])).is_ok());
}

/// #6884, `state_sheet_job.rs`: the sheet job is the one site with a stated
/// range (a positive size, a through-cut allowance no deeper than the
/// spoilboard's skin). Both the finite and the range law are the
/// constructor's.
#[test]
fn set_sheet_job_refuses_a_non_finite_or_an_out_of_range_job() {
    let world = new_world();
    let mut history = History::default();
    history.execute(&world, CreateSetup::new(&world, Some("Setup1"), None).expect("a setup"));
    for (field, value, named) in [
        ("thickness", NOT_A_NUMBER, "sheet thickness"),
        ("length", TOO_BIG, "sheet length"),
        ("allowance", NOT_A_NUMBER, "through-cut allowance"),
        // Past the spoilboard's sacrificial skin: a stated range, not a NaN.
        ("allowance", MAX_ALLOWANCE + 0.1, "at most"),
        ("allowance", -1.0, "through-cut allowance"),
        ("clamp_clearance", f64::NEG_INFINITY, "clamp clearance"),
    ] {
        let job = match field {
            "length" => SheetJob { length: value, ..sheet_job() },
            "thickness" => SheetJob { thickness: value, ..sheet_job() },
            "allowance" => SheetJob { allowance: value, ..sheet_job() },
            _ => SheetJob { clamp_clearance: value, ..sheet_job() },
        };
        let why = refusal(SetSheetJob::new(&world, job));
        assert!(why.contains(named), "{field} = {value}: {why}");
    }
    assert!(SetSheetJob::new(&world, sheet_job()).is_ok());
}

/// #6884, the command boundary rather than the page: `MCP` reaches
/// `crate::commands` directly, so an agent can hand a pose to the same
/// command a pane builds. Each fixture-insert command therefore refuses a
/// non-finite pose itself - `check_location` (`commands/fixture.rs:51`)
/// behind `InsertFixture::new` (`commands/insert_fixture.rs:76`) for the
/// three that place a fixture, and its own call for the profile.
#[test]
fn each_fixture_insert_command_refuses_a_non_finite_pose() {
    let world = new_world();
    let vise = camcraft_app::vise::size("6 in").expect("the 6 in vise").half_open();
    let plate = plate::preset("300 x 300 mm").map(plate::PlatePreset::params).expect("a plate preset");
    let accessory = Accessory::default_of(accessory::KINDS[0]).expect("a default accessory");
    let profile = FixtureProfile::Spun {
        points: vec![SpunPoint::line(0.0, 0.0), SpunPoint::line(0.0, 10.0), SpunPoint::line(10.0, 10.0)],
    };
    let nan_rot = Location { pos: Point3::ZERO, rot: [NOT_A_NUMBER, 0.0, 0.0, 1.0] };
    for pos in [[NOT_A_NUMBER, 0.0, 0.0], [0.0, TOO_BIG, 0.0], [0.0, 0.0, f64::NEG_INFINITY]] {
        let why = refusal(InsertVise::new(&world, &vise, None, VisePlacement::At(at(pos))));
        assert!(why.contains("fixture datum placement must be finite"), "vise: {why}");
        let why = refusal(InsertPlate::new(&world, &plate, None, PlatePlacement::At(at(pos))));
        assert!(why.contains("fixture datum placement must be finite"), "plate: {why}");
        let why = refusal(InsertAccessory::new(&world, &accessory, None, AccessoryPlacement::At(at(pos))));
        assert!(why.contains("fixture datum placement must be finite"), "accessory: {why}");
        let why = refusal(InsertProfileFixture::new(&world, "Block", profile.clone(), None, at(pos)));
        assert!(why.contains("fixture placement must be finite"), "profile: {why}");
    }
    let why = refusal(InsertVise::new(&world, &vise, None, VisePlacement::At(nan_rot)));
    assert!(why.contains("fixture datum rotation is not a quaternion"), "vise: {why}");
    let why = refusal(InsertPlate::new(&world, &plate, None, PlatePlacement::At(nan_rot)));
    assert!(why.contains("fixture datum rotation is not a quaternion"), "plate: {why}");
    let why = refusal(InsertAccessory::new(&world, &accessory, None, AccessoryPlacement::At(nan_rot)));
    assert!(why.contains("fixture datum rotation is not a quaternion"), "accessory: {why}");
    let why = refusal(InsertProfileFixture::new(&world, "Block", profile, None, nan_rot));
    assert!(why.contains("fixture rotation is not a quaternion"), "profile: {why}");
    // The finite pose is the one each command accepts.
    assert!(InsertVise::new(&world, &vise, None, VisePlacement::At(at([0.0, 0.0, 0.0]))).is_ok());
}

/// #6884: the fit-stock turn is degrees, and the identity substitution
/// would land an unturned vise. `vise::quarter_turn` refuses it first
/// (`crates/app/src/vise.rs:188-200`), before any quaternion is built.
#[test]
fn a_non_finite_vise_fit_turn_is_refused_before_it_can_unturn_the_vise() {
    let world = new_world();
    let mut history = History::default();
    let stock = SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, Location::default());
    history.execute(&world, stock.expect("box stock"));
    let vise = camcraft_app::vise::size("6 in").expect("the 6 in vise").half_open();
    for bad in [NOT_A_NUMBER, TOO_BIG, f64::NEG_INFINITY] {
        let why = refusal(InsertVise::new(&world, &vise, None, VisePlacement::FitStockTurned(bad)));
        assert!(why.contains("vise fit turn must be 0, 90, 180 or 270 degrees"), "{why}");
    }
    assert!(InsertVise::new(&world, &vise, None, VisePlacement::FitStockTurned(90.0)).is_ok());
}
