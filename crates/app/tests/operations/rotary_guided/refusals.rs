//! Rotary Guided's refusals at generate (#6462), each by its words:
//! the gates the Rotary Flow arm runs, run for this kind too.
//!
//! - A pass whose own C span no whole-turn shift fits in a limited C
//!   travel is refused by the C unwind law (`cl::unwind_c`, through
//!   `rotary_gate::stamp_spindle_c`): the standing screw bar winds
//!   about 440 degrees per pass, past a 400-degree travel. A whole-turn
//!   rewind holds every pass of C span S only on a travel of at least
//!   S + 360 (#6703): 720 degrees still refuses the pass whose start
//!   falls outside its window, by name; the control at 840 degrees
//!   unwinds every pass at its links.
//! - On the microARC's A table, a stated A travel the passes turn past
//!   blocks the post by name (the machine check), never posted.
//! - Lead or lag is refused (the radial pose, until #6467's shank sweep).
//! - A flat tool, a lateral shift on a fitted axis, and a line the
//!   machine states no rotary on are refused by name.
//! - On a mill-turn's spindle C, the first rapid from the turret's
//!   index position (#3096, `rotary_traverse::judge_about`) is judged:
//!   a fixed steady on the station line refuses it by name; the same
//!   steady opposite the station leaves the program standing.

use camcraft_app::commands::{History, LoadMachine, SetFixtureFixed, TagFixture};
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::machine::{AxisLimits, Machine};
use camcraft_app::operation::OpParams;
use flecs_ecs::prelude::World;

use super::{MICROARC, generate};
use crate::common::twisted_bar::{self, guided, hand_change, screw};

/// A mill-turn bench whose spindle C about Z states `travel` (None:
/// continuous) and a rate.
fn bench(travel: Option<(f64, f64)>) -> Machine {
    let lin = |n: &str| AxisLimits { name: n.into(), feed: Some(4000.0), ..Default::default() };
    Machine {
        model: "Bench mill-turn".into(),
        kind: Some("mill-turn".into()),
        axes: vec![
            lin("X"),
            lin("Y"),
            lin("Z"),
            AxisLimits {
                name: "C".into(),
                rotary: true,
                axis: Some([0.0, 0.0, 1.0]),
                travel,
                feed: Some(3600.0),
                rapid: Some(7200.0),
                ..Default::default()
            },
        ],
        ..Default::default()
    }
}

/// The standing screw bar on the bench. The passes link at clearance
/// (no retract radius): the unwind law reads its clear links on the
/// path's largest radius, as for Rotary Flow (#2828).
fn screw_on(travel: (f64, f64)) -> World {
    let mut p = guided(0.0, None);
    if let OpParams::RotaryGuided { retract_z, .. } = &mut p {
        *retract_z = None;
    }
    twisted_bar::world(2, screw, p, |w, h: &mut History| {
        h.execute(w, LoadMachine::new(w, "millturn.mch".into(), Some(bench(Some(travel)))).expect("bench"));
    })
}

#[test]
fn a_pass_that_spans_past_a_limited_c_travel_is_refused_by_the_unwind_law() {
    let why = generate(&screw_on((-200.0, 200.0))).map(|_| ()).expect_err("a 440-degree pass held on a 400-degree C");
    assert!(why.contains("Rotary Guided"), "the refusal names the kind: {why}");
    assert!(why.contains("C travel -200.000..200.000 cannot hold it"), "the unwind law's words: {why}");
}

/// The control: the same passes unwind at their clearance links on a
/// travel that holds every pass. A rewind shifts C by whole turns, so
/// a pass of C span S fits at any start angle only when the travel is
/// at least S + 360 (#6703): 440.03 + 360 = 800.03 deg, rounded up to
/// -420..420 (840 deg).
#[test]
fn an_840_degree_c_unwinds_each_guided_pass_at_its_links() {
    let r = generate(&screw_on((-420.0, 420.0)));
    assert!(r.is_ok(), "an 840-degree C holds each pass: {:?}", r.as_ref().err());
    let (path, _) = r.expect("checked");
    let (lo, hi) = path.moves.iter().filter_map(|m| m.rotary).fold((f64::INFINITY, f64::NEG_INFINITY), |(l, h), c| (l.min(c), h.max(c)));
    assert!(lo >= -420.0 - 1e-9 && hi <= 420.0 + 1e-9, "every C inside the travel: {lo}..{hi}");
}

/// #6703: 720 degrees is less than S + 360, so it holds only the passes
/// whose start angle lands in its 280-degree window. The links are
/// clear (the refusal names a pass between links, not a missing link):
/// the first pass that starts outside the window is refused by name,
/// with its own span and the travel.
#[test]
fn a_720_degree_c_refuses_the_guided_pass_its_window_cannot_hold() {
    let why = generate(&screw_on((-360.0, 360.0))).map(|_| ()).expect_err("a 440-degree pass outside the 720-degree window");
    assert!(why.contains("Rotary Guided"), "the refusal names the kind: {why}");
    assert!(why.contains("deg (440.0"), "the refusal names the pass's own span: {why}");
    assert!(why.contains("C travel -360.000..360.000 cannot hold it"), "the unwind law's words: {why}");
}

#[test]
fn lead_or_lag_is_refused_until_the_shank_is_swept() {
    let world = twisted_bar::world_on(0, hand_change, guided(5.0, None), MICROARC);
    let why = generate(&world).map(|_| ()).expect_err("a lead held");
    assert!(why.contains("Rotary Guided poses the tool on the radial only"), "{why}");
}

/// #7523: a flat end mill is taken (`rotary_guided_flat_tool`), a bull nose
/// too since #8210, and any other tool is refused by name here.
#[test]
fn a_tool_that_is_no_ball_flat_end_mill_or_bull_nose_is_refused_by_name() {
    let world = twisted_bar::world_on(0, hand_change, guided(0.0, None), MICROARC);
    let mut h = History::default();
    let tool = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == "DR-0600").map(|(_, t)| t).expect("drill");
    h.execute(&world, camcraft_app::commands::AddTool::new(&world, "DR-0600", tool).expect("tool"));
    let e = camcraft_app::model::find_by_name(&world, "OP").expect("op");
    let mut op = camcraft_app::model::operation_of(&world, &e).expect("operation");
    op.tool = "DR-0600".into();
    let why = camcraft_app::operation::generate(&world, &op, "OP").map(|_| ()).expect_err("a drill held").to_string();
    assert!(why.contains("Rotary Guided needs a ball-nose, flat end mill or bull-nose tool"), "{why}");
}

#[test]
fn a_lateral_shift_on_a_fitted_axis_is_refused_by_name() {
    // No machine and no stated axis: the fit states no front or back.
    let mut p = guided(0.0, None);
    if let OpParams::RotaryGuided { lateral_shift, .. } = &mut p {
        *lateral_shift = 1.0;
    }
    let world = twisted_bar::world(0, hand_change, p, |_, _| {});
    let why = generate(&world).map(|_| ()).expect_err("a shift on a fitted axis held");
    assert!(why.contains("Rotary Guided: a lateral shift needs a stated rotation axis"), "{why}");
}

#[test]
fn a_line_the_machine_states_no_rotary_on_is_refused_by_name() {
    // The standing bar states its own Z line; the microARC's only
    // rotary is the A about X - the letter gate refuses the turn.
    let mut p = guided(0.0, None);
    if let OpParams::RotaryGuided { stated_axis, .. } = &mut p {
        *stated_axis = Some([0.0, 0.0, 1.0]);
    }
    let world = twisted_bar::world_on(2, hand_change, p, MICROARC);
    let why = generate(&world).map(|_| ()).expect_err("a line with no rotary held");
    assert!(why.contains("Rotary Guided turns the part about") && why.contains("states no rotary on that line"), "{why}");
}

#[test]
fn a_limited_a_travel_on_the_microarc_blocks_the_post_by_name() {
    // The microARC states no A travel (continuous). Stated at
    // -30..30, the passes that turn A past it never post: the machine
    // check names each move and the travel.
    let text = camcraft_app::posting::builtin_machine_text(MICROARC).expect("shipped");
    let mut m = camcraft_app::machine::parse_mch(text).expect("parses");
    for a in m.axes.iter_mut().filter(|a| a.name == "A") {
        a.travel = Some((-30.0, 30.0));
    }
    let world = twisted_bar::world(0, hand_change, guided(0.0, None), |w, h: &mut History| {
        h.execute(w, LoadMachine::new(w, "arc4".into(), Some(m)).expect("machine"));
    });
    twisted_bar::state_pivot(&world);
    let mut h = History::default();
    h.execute(&world, camcraft_app::commands::GenerateOperation::new(&world, "OP").expect("generate"));
    let out = std::env::temp_dir().join(format!("camcraft_guided_a_travel_{}.nc", std::process::id()));
    let posted = camcraft_app::posting::post_setup(&world, &out).map(|_| ()).map_err(|e| e.to_string());
    let _ = std::fs::remove_file(&out);
    let why = posted.expect_err("a pass past the A travel posted");
    assert!(why.contains("post blocked") && why.contains("the travel is -30.000..30.000"), "{why}");
}

/// The standing hand-change bar on the bench's continuous C.
fn standing_on_bench() -> World {
    twisted_bar::world(2, hand_change, guided(0.0, None), |w, h: &mut History| {
        h.execute(w, LoadMachine::new(w, "millturn.mch".into(), Some(bench(None))).expect("bench"));
    })
}

/// The standing bar on the bench with a fixed 4 mm steady at machine
/// X `x`, on Y0, 80 mm long along Z (any first point's height).
fn steady_at(x: f64) -> World {
    let world = standing_on_bench();
    let mut h = History::default();
    let e = camcraft_app::model::spawn(&world, "Steady1");
    let (lo, hi) = (Point3::new(x - 2.0, -2.0, -40.0), Point3::new(x + 2.0, 2.0, 40.0));
    camcraft_app::model::set_facets(&world, &e, cube(lo, hi).facets.to_vec().into());
    camcraft_app::model::set_rev(&world, &e, 1);
    h.execute(&world, TagFixture::new(&world, "Steady1", None).expect("tagged"));
    h.execute(&world, SetFixtureFixed::new(&world, "Steady1", true).expect("declared fixed"));
    world
}

#[test]
fn a_steady_on_the_turret_station_line_refuses_the_first_rapid_by_name() {
    // #3096 for this kind: on the spindle C the lathe post turns C to
    // the first point with the turret at its index position, then
    // rapids X and Z in along the +X station line. A fixed steady out
    // on that line, 150 mm past the clearance radius and long enough
    // along Z to stand at any first point's height, is in that rapid.
    // One generate each keeps these in the quick lane.
    let world = steady_at(175.0);
    let why = generate(&world).map(|_| ()).expect_err("the steady holds the first rapid");
    for text in ["Rotary Guided: the first rapid comes from the turret's index position", "a fixed fixture"] {
        assert!(why.contains(text), "{text}: {why}");
    }
}

/// The control: the same steady opposite the station (machine -X)
/// never stands in the rapid - fixed steel is read where it stands.
#[test]
fn the_same_steady_opposite_the_station_leaves_the_program_standing() {
    let world = steady_at(-175.0);
    let (path, _) = generate(&world).unwrap_or_else(|e| panic!("off the station the rapid is clear: {e}"));
    assert!(path.moves[0].rotary.is_some(), "the path states the spindle C");
}
