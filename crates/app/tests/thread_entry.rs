//! A thread mill's way in (#992): a thread mill is not centre-cutting
//! and the ride feeds it down the hole's axis, so a Thread operation
//! whose hole the program ahead has not opened - nothing drilled, a
//! drill too narrow or too shallow, or a Drill moved after it - is
//! refused by name at generate; the same thread after a tap drill
//! generates, verifies clean and posts.
//!
//! Provenance: public handbook thread milling (tap-drill first, to the
//! minor diameter, deeper than the thread); our own fixtures.
//!
//! Gate map (M4.4): covers app::operation (thread_entry, thread_op,
//! drill_prior, stamp), app::rest (prior_plan, prior_digest),
//! app::commands (GenerateOperation, ReorderOperation), app::posting,
//! sim::verify (#7461: the thread-wall grant, solid_index).
//! Lane shape (M4.4): all tests here run in seconds.

mod common;
mod thread_support;

use flecs_ecs::prelude::World;

use camcraft_app::cl::ThreadHand;
use camcraft_app::commands::{CreateOperation, GenerateOperation, History, ReorderOperation};
use camcraft_app::model;
use camcraft_app::operation::{self, OpStatus, SrcRef};
use camcraft_app::posting;

use thread_support::*;

fn multi_world() -> (World, History) {
    bare_world(R_M8, &[(MULTI, catalog_tool(MULTI))])
}

/// Create "Thread1" (M8 x 1.25, multi-form) and [`generate`] it.
fn try_thread(world: &World, history: &mut History) -> String {
    let params = thread(R_M8, None, ThreadHand::Right, true);
    let op = CreateOperation::new(world, "Thread1", MULTI, SrcRef::Entity("disc".into()), params);
    history.execute(world, op.expect("an undrilled thread is a valid operation to make"));
    regen_paired(world, history, "Drill1");
    generate(world, history)
}

/// Generate "Thread1": the refusal's words, or empty when it generated.
fn generate(world: &World, history: &mut History) -> String {
    match GenerateOperation::new(world, "Thread1") {
        Ok(cmd) => {
            history.execute(world, cmd);
            String::new()
        }
        Err(e) => e.to_string(),
    }
}

fn status(world: &World, name: &str) -> OpStatus {
    operation::status_of(world, &model::find_by_name(world, name).expect("op"))
}

#[test]
fn a_thread_with_nothing_drilled_ahead_is_refused_by_name() {
    let (world, mut history) = multi_world();
    let msg = try_thread(&world, &mut history);
    assert!(msg.contains("the hole at (0.000, 0.000) is not drilled yet"), "{msg}");
    assert!(msg.contains("add a drilling operation of at least the 6.647 mm minor diameter"), "{msg}");
    assert_eq!(status(&world, "Thread1"), OpStatus::Never, "no path is cached for a refused thread");
    assert!(!posting::verification_gate(&world).is_empty(), "nothing posts");
}

#[test]
fn a_tap_drill_ahead_opens_the_hole_and_the_thread_verifies_clean() {
    let (world, mut history) = multi_world();
    drill_ahead(&world, &mut history, tap_drill_for(R_M8), DRILL_FLOOR);
    assert_eq!(try_thread(&world, &mut history), "", "the drilled thread generates");
    assert_eq!(status(&world, "Thread1"), OpStatus::Ok);
    assert_clean(&world);
}

#[test]
fn a_drill_of_the_mills_own_diameter_opens_the_hole_too() {
    // The issue's lower bound: a Ø6 drill under a Ø6 mill in an M8 hole - the grid reads the mill's own
    // cylinder (the minor circle less one cell is narrower here), and it is air.
    let (world, mut history) = multi_world();
    drill_ahead(&world, &mut history, 6.0, DRILL_FLOOR);
    assert_eq!(try_thread(&world, &mut history), "");
}

#[test]
fn a_drill_too_narrow_or_too_shallow_is_refused() {
    // Ø5 under a Ø6 mill: the mill's rim lands on the ring the drill left.
    let (world, mut history) = multi_world();
    drill_ahead(&world, &mut history, 5.0, DRILL_FLOOR);
    let msg = try_thread(&world, &mut history);
    assert!(msg.contains("not drilled yet") && msg.contains("stands at z 20.000"), "{msg}");
    // The tap drill's point ends above the thread's floor: its cone stands in the mill's way.
    let (world, mut history) = multi_world();
    drill_ahead(&world, &mut history, tap_drill_for(R_M8), FLOOR + 1.0);
    let msg = try_thread(&world, &mut history);
    assert!(msg.contains("not drilled yet") && msg.contains("above the thread mill's lowest point at z 8.000"), "{msg}");
}

#[test]
fn moving_the_drill_after_the_thread_marks_it_stale_and_refuses_it() {
    let (world, mut history) = multi_world();
    drill_ahead(&world, &mut history, tap_drill_for(R_M8), DRILL_FLOOR);
    assert_eq!(try_thread(&world, &mut history), "");
    assert_eq!(status(&world, "Thread1"), OpStatus::Ok);
    history.execute(&world, ReorderOperation::new(&world, "Drill1", "Thread1", true).expect("reorder"));
    assert_eq!(status(&world, "Thread1"), OpStatus::Stale, "the program ahead of the thread changed");
    assert!(!posting::verification_gate(&world).is_empty(), "a stale thread does not post");
    let msg = generate(&world, &mut history);
    assert!(msg.contains("not drilled yet"), "{msg}");
    // Undo puts the drill back ahead: the cached thread is current again.
    assert!(history.undo(&world));
    assert_eq!(status(&world, "Thread1"), OpStatus::Ok);
}

/// #1212: the Thread operation's own R plane (`top_z`), as `params` with it moved to `r`.
fn with_r(mut params: camcraft_app::operation::OpParams, r: f64) -> camcraft_app::operation::OpParams {
    if let camcraft_app::operation::OpParams::Thread { top_z, .. } = &mut params {
        *top_z = camcraft_app::operation::Height::fixed(r);
    }
    params
}

#[test]
fn the_operations_r_plane_is_where_the_rapid_stops_and_the_feed_starts() {
    let (world, mut history) = multi_world();
    drill_ahead(&world, &mut history, tap_drill_for(R_M8), DRILL_FLOOR);
    let path = make(&world, &mut history, MULTI, with_r(thread(R_M8, None, ThreadHand::Right, true), TOP + 2.0));
    let first = path.moves.iter().position(|m| m.kind == camcraft_app::cl::MoveKind::Feed).expect("a feed");
    assert_eq!(path.moves[first - 1].to.z, TOP + 2.0, "the rapid stops on the stated R plane, not the hole's top");
    assert_eq!(path.moves[first].from.z, TOP + 2.0);
    assert_clean(&world);
}

#[test]
fn an_r_plane_under_the_holes_top_is_refused_when_the_operation_is_made() {
    let (world, _history) = multi_world();
    let params = with_r(thread(R_M8, None, ThreadHand::Right, true), TOP - 1.0);
    let msg = CreateOperation::new(&world, "Thread1", MULTI, SrcRef::Entity("disc".into()), params).err().map(|e| e.to_string()).unwrap_or_default();
    assert!(msg.contains("the R plane at z 19 is below the top of the hole at (0, 0) at z 20"), "{msg}");
}

#[test]
fn an_r_plane_that_ends_the_rapid_in_the_stock_left_ahead_is_refused_by_name() {
    // The block stands 2 mm over the hole's mouth and a Ø5 drill ahead opens only part of the Ø6 mill's
    // disc: the thread's R plane on the hole's top (z 20) would end its rapid in the ring left at z 22.
    let world = camcraft_app::world::new_world();
    let mut history = History::default();
    let at = camcraft_app::schema::Location { pos: camcraft_app::geometry::Point3::new(0.0, 0.0, BOTTOM), ..Default::default() };
    let stock = camcraft_app::commands::SetStock::new(&world, camcraft_app::stock::StockShape::Box { dx: 40.0, dy: 40.0, dz: TOP + 2.0 - BOTTOM }, at);
    history.execute(&world, stock.expect("box stock"));
    history.execute(&world, camcraft_app::commands::AddTool::new(&world, MULTI, catalog_tool(MULTI)).expect("tool"));
    history.execute(&world, camcraft_app::commands::ImportModel::from_mesh("disc", disc_with_hole(R_M8)));
    // The drill's own R plane on the stock top, so its cycle rapids over the stock, not into it.
    history.execute(&world, camcraft_app::commands::AddTool::new(&world, DRILL, tap_drill(5.0)).expect("drill"));
    let mut dr = drill(2.5, DRILL_FLOOR);
    if let camcraft_app::operation::OpParams::Drill { top_z, clearance_z, .. } = &mut dr {
        *top_z = camcraft_app::operation::Height::fixed(TOP + 2.0);
        *clearance_z = camcraft_app::operation::Height::fixed(TOP + 10.0);
    }
    let op = CreateOperation::new(&world, "Drill1", DRILL, SrcRef::Entity("disc".into()), dr).expect("create drill");
    history.execute(&world, op);
    history.execute(&world, GenerateOperation::new(&world, "Drill1").expect("generate drill"));
    let msg = try_thread(&world, &mut history);
    assert!(msg.contains("the rapid down to the R plane ends at z 20.000") && msg.contains("standing at z 22.000"), "{msg}");
    assert!(msg.contains("raise the R plane (feed starts here) to z 22.000"), "{msg}");
}

/// #5622: a thread mill in a side-on carried clevis (or single overhanging lug)
/// that runs out into the air gap after the near lug is drilled through is
/// accepted, while shallow drilling or entering the far lug is still refused.
fn clevis_thread_result(far_lug: bool, drill_offset: f64, thread_offset: f64) -> String {
    use camcraft_app::commands::{AddTool, AlignPartToSetup, CreateSetup, ImportModel, SetStock};
    use camcraft_app::drilling::{CycleChoice, Hole};
    use camcraft_app::geo2d::Point2;
    use camcraft_app::geometry::{Mesh, Point3, cube};
    use camcraft_app::links::Links;
    use camcraft_app::machining2d::PocketStrategy;
    use camcraft_app::machining3d::Entry3D;
    use camcraft_app::operation::{Height, OpParams};
    use camcraft_app::schema::Location;
    use camcraft_app::stock::StockShape;
    use camcraft_app::tools::Tool;

    let world = camcraft_app::world::new_world();
    let mut h = History::default();

    let mut facets = cube(Point3::new(-30.0, -35.0, 0.0), Point3::new(30.0, 35.0, 15.0)).facets.to_vec();
    facets.extend(cube(Point3::new(-30.0, 15.0, 15.0), Point3::new(30.0, 35.0, 50.0)).facets.iter().cloned());
    if far_lug {
        facets.extend(cube(Point3::new(-30.0, -35.0, 15.0), Point3::new(30.0, -15.0, 50.0)).facets.iter().cloned());
    }
    h.execute(&world, ImportModel::from_mesh("clevis", Mesh::from_facets(facets)));
    let stock = SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 70.0, dz: 50.0 }, Location::default());
    h.execute(&world, stock.expect("stock"));

    h.execute(&world, AddTool::new(&world, "EM-1000-4FL", catalog_tool("EM-1000-4FL")).expect("em"));
    let d14 = Tool { diameter: 14.0, shank_d: 14.0, flute_len: 80.0, shank_len: 30.0, ..catalog_tool("DR-0600") };
    h.execute(&world, AddTool::new(&world, "DR-1400", d14).expect("drill"));
    let tm = Tool { diameter: 10.0, shank_d: 10.0, flute_len: 70.0, shank_len: 30.0, pitch: 2.0, ..catalog_tool(MULTI) };
    h.execute(&world, AddTool::new(&world, "TM-M16", tm).expect("tm"));

    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
    let pocket = OpParams::Pocket3D {
        pass_start: Default::default(),
        links: Links::ROUGH3D,
        stepover: 6.0,
        stock_to_leave: 0.0,
        clearance_z: Height::fixed(60.0),
        retract_z: None,
        top_z: Height::fixed(50.0),
        bottom_z: Height::fixed(15.0),
        stepdown: 12.0,
        feed: 1500.0,
        plunge_feed: 400.0,
        climb: true,
        strategy: PocketStrategy::Zigzag,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        rest_rough: false,
        optimal_load: camcraft_app::load::load_of_degrees(60.0),
        feed_opt: false,
        shell: false,
        method: camcraft_app::machining2d::AdaptiveMethod::Spiral,
        picks: Default::default(),
    };
    h.execute(&world, CreateOperation::new(&world, "Slot1", "EM-1000-4FL", SrcRef::Entity("clevis".into()), pocket).expect("slot"));
    h.execute(&world, GenerateOperation::new(&world, "Slot1").expect("generate slot"));

    h.execute(&world, CreateSetup::new(&world, None, Some("Setup1")).expect("Setup2"));
    h.execute(&world, AlignPartToSetup::angles(&world, "Setup2", [90.0, 0.0, 0.0]).expect("turn +90 X"));
    let tris = camcraft_app::setup_align::parts_facets_in(&world, Some("Setup2"));
    let (mut lo, mut hi) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
    for t in &tris {
        for p in [t.a, t.b, t.c] {
            for (i, v) in [p.x, p.y, p.z].into_iter().enumerate() {
                lo[i] = lo[i].min(v);
                hi[i] = hi[i].max(v);
            }
        }
    }

    let hole_y = lo[1] + 15.0;
    let lug_top = hi[2];
    let lug_inner = hi[2] - 20.0;
    let dr_hole = Hole { xy: Point2::new(0.0, hole_y), radius: 7.0, entry_z: lug_top, floor_z: lug_inner, through: true, stepped: false };
    let dr_params = OpParams::Drill {
        break_through: Some(0.0),
        break_through_from: Default::default(),
        clearance_z: Height::fixed(lug_top + 20.0),
        retract_z: None,
        top_z: Height::fixed(lug_top + 1.0),
        bottom_z: Some(Height::fixed(lug_inner + drill_offset)),
        cycle: CycleChoice::Drill,
        peck: 0.0,
        dwell: 0.0,
        feed: 200.0,
        plunge_feed: 100.0,
        holes: vec![dr_hole],
        cross: vec![],
        picks: Default::default(), deep_peck: None,
    };
    h.execute(&world, CreateOperation::new(&world, "Drill1", "DR-1400", SrcRef::Stock, dr_params).expect("drill"));
    h.execute(&world, GenerateOperation::new(&world, "Drill1").expect("generate drill"));

    let th_hole = Hole { xy: Point2::new(0.0, hole_y), radius: 6.9175, entry_z: lug_top, floor_z: lug_inner + thread_offset, through: false, stepped: false };
    let mut th_params = thread(6.9175, Some(2.0), ThreadHand::Right, true);
    if let OpParams::Thread { clearance_z, top_z, bottom_z, holes, .. } = &mut th_params {
        *clearance_z = Height::fixed(lug_top + 20.0);
        *top_z = Height::fixed(lug_top + 1.0);
        *bottom_z = Some(Height::fixed(lug_inner + thread_offset));
        *holes = vec![th_hole];
    }
    h.execute(&world, CreateOperation::new(&world, "Thread1", "TM-M16", SrcRef::Stock, th_params).expect("thread"));
    generate(&world, &mut h)
}

#[test]
fn a_thread_mill_running_out_into_a_carried_clevis_gap_is_accepted_and_solid_stock_is_refused() {
    let two_lug = clevis_thread_result(true, -5.5, -10.0);
    assert_eq!(two_lug, "", "two-lug clevis thread mill into gap: {two_lug}");
    let one_lug = clevis_thread_result(false, -5.5, -10.0);
    assert_eq!(one_lug, "", "single-lug overhang thread mill into air: {one_lug}");
    let shallow = clevis_thread_result(true, 3.0, -10.0);
    assert!(shallow.contains("not drilled yet"), "shallow drill must be refused: {shallow}");
    let hits_far = clevis_thread_result(true, -5.5, -35.0);
    assert!(hits_far.contains("not drilled yet"), "thread mill entering far lug must be refused: {hits_far}");
}

/// #7461: teeth (3.75 mm) shorter than the 12 mm thread take the shank
/// down the thread orbit, 4.0 - 3.0 = 1.0 mm off the axis. A Ø4 shank
/// reaches 3.0, inside the 3.3235 minor wall, and posts. A Ø4.8 or Ø5
/// shank stands 0.077 or 0.177 mm in the wall, under the crests: the
/// thread-wall grant is the teeth's on their arc only, so it is refused.
#[test]
fn a_shank_down_the_thread_orbit_past_the_minor_wall_is_refused() {
    for (shank_d, posts) in [(4.0, true), (4.8, false), (5.0, false)] {
        let tool = camcraft_app::tools::Tool { flute_len: 3.75, shank_d, ..catalog_tool(MULTI) };
        let (world, mut history) = world_with(R_M8, &[(MULTI, tool)]);
        make(&world, &mut history, MULTI, thread(R_M8, None, ThreadHand::Right, true));
        if posts {
            assert_clean(&world);
            posting::post_setup_unwritten(&world).expect("the Ø4 shank posts");
        } else {
            let held = blocking(&world);
            assert!(held.iter().any(|w| w.contains("shank")), "the Ø{shank_d} shank in the wall is a finding: {held:?}");
            let why = posting::post_setup_unwritten(&world).expect_err("the shank in the wall holds the post");
            assert!(why.contains("Thread1"), "the post names the op: {why}");
        }
    }
}

/// The stamps of "Thread1" (M8 x 1.25, multi-form) and of the "Drill1"
/// ahead of it in [`world_with`], recorded on the code without the #7461
/// salt (main 1eec9d19c), again at generator-output version 8 (#6555).
const THREAD_STAMP_BEFORE_7461: u64 = 14_481_602_696_589_735_998;
const DRILL_STAMP_BEFORE_7461: u64 = 15_664_685_752_266_132_411;

/// #7461: a thread cached under the old thread-wall grant reads Stale
/// once (its verdict may have excused a shank in the wall); the drill
/// ahead, which carries no thread grant, keeps its stamp.
#[test]
fn a_thread_cached_before_the_edge_only_wall_grant_reads_stale() {
    let (world, mut history) = world_with(R_M8, &[(MULTI, catalog_tool(MULTI))]);
    make(&world, &mut history, MULTI, thread(R_M8, None, ThreadHand::Right, true));
    let stamp = |name: &str| {
        let e = model::find_by_name(&world, name).expect("op");
        let op = model::operation_of(&world, &e).expect("operation");
        operation::current_stamp(&world, &op.tool, &op.src, &op.params, name, op.setup.as_deref()).map(|g| g.0)
    };
    let (thread, drill) = (stamp("Thread1"), stamp("Drill1"));
    assert_ne!(thread, Some(THREAD_STAMP_BEFORE_7461), "a pre-#7461 thread cache reads Stale");
    assert_eq!(drill, Some(DRILL_STAMP_BEFORE_7461), "the drill ahead keeps its stamp");
}

/// #8212 (the review of #8703): a lying round bar has a finite floor in
/// its history (#8363), so the exact reads reach a record-free same-setup
/// prior where every box fixture of that PR returned `None`. Without the
/// guard the prior reads the bar as uncut (top z 20.000) and refuses a
/// drilled hole; with it, the column tops carry the drill and the mill
/// generates, as on main.
///
/// One setup: a D40 bar along X, its axis at z 0 (the top at the origin
/// is z 20), a tap drill of `diameter` to `floor`, then the M8 thread
/// mill to its floor z 8. The result is the thread generate's words, or
/// empty when it generated.
fn lying_bar_thread(diameter: f64, floor: f64) -> String {
    use camcraft_app::commands::{AddTool, SetStock};
    use camcraft_app::geometry::{Point3, quat_from_euler};
    use camcraft_app::schema::Location;
    use camcraft_app::stock::StockShape;

    let at = Location {
        pos: Point3::new(-30.0, 0.0, 0.0),
        rot: quat_from_euler(0.0, std::f64::consts::FRAC_PI_2, 0.0),
    };
    let world = camcraft_app::world::new_world();
    let mut history = History::default();
    history.execute(&world, SetStock::new(&world, StockShape::Cylinder { diameter: 40.0, height: 60.0 }, at).expect("lying bar stock"));
    history.execute(&world, AddTool::new(&world, DRILL, tap_drill(diameter)).expect("drill"));
    let op = CreateOperation::new(&world, "Drill1", DRILL, SrcRef::Stock, drill(diameter * 0.5, floor));
    history.execute(&world, op.expect("create drill"));
    history.execute(&world, GenerateOperation::new(&world, "Drill1").expect("generate drill"));
    history.execute(&world, AddTool::new(&world, MULTI, catalog_tool(MULTI)).expect("mill"));
    let op = CreateOperation::new(&world, "Thread1", MULTI, SrcRef::Stock, thread(R_M8, None, ThreadHand::Right, true));
    history.execute(&world, op.expect("create thread"));
    regen_paired(&world, &mut history, "Drill1");
    generate(&world, &mut history)
}

#[test]
fn a_thread_mill_in_a_tap_drilled_lying_bar_generates() {
    let msg = lying_bar_thread(tap_drill_for(R_M8), DRILL_FLOOR);
    assert_eq!(msg, "", "the drilled lying bar generates the thread mill: {msg}");
}

#[test]
fn a_shallow_drill_in_a_lying_bar_is_still_refused() {
    // The guard closes the wrong read only: a drill whose point stays
    // above the mill's lowest point (z 8) is still refused, and never by
    // the uncut bar top.
    let msg = lying_bar_thread(tap_drill_for(R_M8), FLOOR + 1.0);
    assert!(!msg.is_empty(), "the shallow drill is refused, got: {msg}");
    assert!(!msg.contains("20.000"), "the uncut bar top is not the reason: {msg}");
}
