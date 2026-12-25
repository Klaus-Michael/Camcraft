//! #7522: the A travel (-45..+225 deg) and the endless B of the horizontal
//! A-swivel / B-rotary machine (`horizontal-ab-5axis-g550style.mch`).
//!
//! - A word outside -45..225 is refused by name, in the post and in the
//!   machine check; no tool axis on the sphere posts an A outside it.
//! - B (no travel, `rollover: false`) takes the nearest whole turn of the
//!   held B: a cut across B 180 steps on to 190, it does not turn back.
//!   At A90 the held B is kept. A cut that would spin B half a turn at
//!   the pole is refused by name.
//! - The same file with no `rollover` on B posts the stream's B as before:
//!   only a machine that states an endless multi-turn B is unwound.
//!
//! Provenance: our own streams over the travel that the game's player
//! stated in #7522; the pose law of `cl::pose`.
//!
//! Gate map: covers cl::tilt_chain (unwound, travel_refusal),
//! machine::tilt_chain, machine::check, assets/posts/fanuc.cps.

use super::horizontal_ab_kit::{axis, head, mounted, pose, post, read, section, MCH};
use camcraft_post::cl::{Move, MoveKind, Toolpath};
use camcraft_post::geometry::Point3;
use camcraft_post::machine::{parse_mch, tilt_chain, MachineCheck};
use camcraft_post::post::{engine, machine::mirror};
use serde_json::Value;

fn one_pose(a: f64, b: f64) -> String {
    let n = axis(a, b);
    let tip = n.map(|v| v * 150.0);
    let far = n.map(|v| v * 250.0);
    head() + &section("POSE", &format!("Rapid {}\nFeed {} F 500000\n", pose(far, a, b), pose(tip, a, b)))
}

fn a_words(program: &str) -> Vec<f64> {
    program
        .lines()
        .flat_map(|l| l.split_whitespace().filter_map(|w| w.strip_prefix('A').and_then(|r| r.parse::<f64>().ok())))
        .collect()
}

#[test]
fn a_at_its_minus_45_limit_posts_and_one_degree_past_it_is_refused_by_name() {
    // The A letter +45 is the A word -45 on this table_rh swivel (the
    // underside at 45 deg below the spindle line).
    let out = post(&one_pose(45.0, 30.0)).expect("A-45 is inside the travel");
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    assert!(a_words(&out.program).contains(&-45.0), "{}", out.program);
    let err = post(&one_pose(46.0, 30.0)).expect_err("A-46 is outside");
    assert!(err.contains("outside rotary travel -45..225"), "{err}");
}

#[test]
fn no_tool_axis_posts_an_a_word_outside_the_travel() {
    let mch = parse_mch(&read(MCH)).expect("parses");
    let chain = tilt_chain::of_machine(&mch);
    assert!(chain.has_pair(), "the file states the A/B pair");
    let mut inside = 0;
    for ia in -18..=18 {
        for ib in -35..=36 {
            let (a, b) = (f64::from(ia) * 5.0, f64::from(ib) * 5.0);
            let j = tilt_chain::joint_angles(&mch, [a, b, 0.0]).expect("solves");
            let word = -j[0];
            match chain.travel_refusal(j) {
                None => {
                    assert!((-45.0..=225.0).contains(&word), "A{a} B{b} passes with A word {word}");
                    inside += 1;
                }
                Some(why) => assert!(!(-45.0..=225.0).contains(&word) && why.contains("-45..225"), "{why}"),
            }
        }
    }
    assert!(inside > 1500, "{inside} poses inside");
}

#[test]
fn the_machine_check_refuses_an_a_past_its_limit_by_name() {
    let mch = parse_mch(&read(MCH)).expect("parses");
    let path = |a: f64| {
        Toolpath::new(vec![Move::new(
            MoveKind::Feed,
            Point3 { x: 0.0, y: 150.0, z: 0.0 },
            Point3 { x: 10.0, y: 150.0, z: 0.0 },
            Some(500.0),
        )
        .with_axis(axis(a, 0.0))])
    };
    let mut ok = MachineCheck::default();
    ok.check_path(&mch, None, &path(-80.0), [0.0; 3], [false; 3], false);
    assert!(ok.is_ok(), "{:?}", ok.problems);
    let mut past = MachineCheck::default();
    past.check_path(&mch, None, &path(60.0), [0.0; 3], [false; 3], false);
    assert!(
        past.problems.iter().any(|p| p.contains("commands A -60.000 deg, the travel is -45.000..225.000")),
        "{:?}",
        past.problems
    );
}

#[test]
fn a_cut_across_b_180_steps_on_and_does_not_turn_back() {
    let body = format!(
        "Rapid {}\nFeed {} F 500000\nFeed {} F 500000\nFeed {} F 500000\n",
        pose([0.0, 150.0, 0.0], -60.0, 170.0),
        pose([0.0, 140.0, 0.0], -60.0, 170.0),
        pose([0.0, 140.0, 0.0], -60.0, 180.0),
        pose([0.0, 140.0, 0.0], -60.0, -170.0),
    );
    let out = post(&(head() + &section("ACROSS 180", &body))).expect("posts");
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    assert!(out.program.contains("B190."), "B unwinds to 190: {}", out.program);
    assert!(!out.program.contains("B-170."), "no turn back to -170: {}", out.program);
}

#[test]
fn at_a90_the_held_b_is_kept_and_a_spin_through_the_pole_is_refused() {
    // The stream's B at the pole carries no axis: the held B stays.
    let body = format!(
        "Rapid {}\nFeed {} F 500000\nFeed {} F 500000\n",
        pose([0.0, 150.0, 0.0], -80.0, 40.0),
        pose([0.0, 140.0, 0.0], -80.0, 40.0),
        pose([0.0, 140.0, 0.0], -90.0, 0.0),
    );
    let out = post(&(head() + &section("POLE", &body))).expect("posts");
    assert!(out.program.lines().any(|l| l.contains("A90.") && !l.contains(" B")), "B held at 40: {}", out.program);
    // Over the pole to the far side: B would turn 180 inside the cut.
    let over = format!("{body}Feed {} F 500000\n", pose([0.0, 140.0, 0.0], -80.0, -140.0));
    let err = post(&(head() + &section("OVER THE POLE", &over))).expect_err("refused");
    assert!(err.contains("no continuous A/B joint branch"), "{err}");
}

#[test]
fn a_b_without_rollover_false_posts_the_stream_angle_as_before() {
    let mut v: Value = serde_json::from_str(&read(MCH)).expect("JSON");
    let b = v.pointer_mut("/kinematics/default/parts/0/parts/0/parts/0").expect("the B part");
    assert_eq!(b["name"], "B");
    b.as_object_mut().expect("object").remove("rollover");
    let mch = mirror(&parse_mch(&v.to_string()).expect("parses"));
    let body = format!(
        "Rapid {}\nFeed {} F 500000\nFeed {} F 500000\n",
        pose([0.0, 150.0, 0.0], -60.0, 170.0),
        pose([0.0, 140.0, 0.0], -60.0, 170.0),
        pose([0.0, 140.0, 0.0], -60.0, -170.0),
    );
    let out = engine::run_with(&read("assets/posts/fanuc.cps"), &mch, &(head() + &section("OLD", &body)), &mounted())
        .expect("posts");
    assert!(out.program.contains("B-170."), "{}", out.program);
}
