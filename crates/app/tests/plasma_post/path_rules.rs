//! #4583: the path rules' THC lock and named signals through the stream
//! and the Tormach PathPilot plasma post - the `THC` / `SIGNAL` records
//! round-trip the stream, the post writes the user's stated lock and
//! release blocks around the slowed corner moves, and it refuses by name
//! a lock with no stated block and a named signal it cannot voice.

use super::*;
use camcraft_app::plasma::{ActionPoint, CornerRule, PathRules};

fn ruled(rules: PathRules) -> Toolpath {
    let loops = vec![rect(0.0, 0.0, 120.0, 80.0), circle(Point2::new(35.0, 40.0), 20.0, 64)];
    let part = Region::new(loops.clone()).unwrap();
    let p = PlasmaParams {
        kerf: 1.5,
        control_comp: false,
        reversed: false,
        lead_in: 4.0,
        lead_out: 3.0,
        small_hole_dia: 32.0,
        small_hole_feed: 0.65,
        overburn: 1.5,
        thickness: 6.0,
        feed: Some(2500.0),
        clearance_z: 15.0,
        cut_z: 6.0,
        pierce_height: None,
        cut_height: None,
        pierce_delay: None,
        model_excess: 0.0,
        file_tolerance: false,
        rules,
        tabs: None,
        leads: Default::default(),
        finish: Default::default(),
    };
    plasma_profile(&loops, &[], &part, &p).unwrap()
}

fn corners() -> PathRules {
    PathRules {
        corner: Some(CornerRule { angle: 100.0, feed: 0.5, before: 2.0, after: 2.0, thc_lock: true, dwell: None }),
        ..PathRules::default()
    }
}

fn run(t: &Toolpath, options: Value) -> engine::PostOutput {
    engine::run_with(cps(), &pl1300(true), &stream_of(t), &options).expect("posts")
}

#[test]
fn the_thc_records_round_trip_the_stream() {
    let t = ruled(corners());
    let recs = post::dump(&t, &Dump { op_name: "Plasma1", ..Dump::default() });
    let locks = recs.iter().filter(|r| matches!(r, cnc::Record::Signal(_))).count();
    assert_eq!(locks, 2 * t.plasma.as_ref().unwrap().signals.len());
    assert_eq!(locks, 8, "a lock and a release round each of the 4 corners");
    let text = cnc::serialize(&recs);
    assert!(text.contains("\nTHC OFF\n") && text.contains("\nTHC ON\n"), "{text}");
    let back = cnc::parse(&text).expect("parses");
    assert_eq!(cnc::serialize(&back), text);
    // The `.cl` comment form reads as the same records.
    let cl = cnc::parse(&camcraft_app::cl::text::to_text(&t).unwrap()).expect("parses");
    let pick = |rs: &[cnc::Record]| -> Vec<cnc::Record> {
        rs.iter().filter(|r| matches!(r, cnc::Record::Torch(_) | cnc::Record::Signal(_))).cloned().collect()
    };
    assert_eq!(pick(&cl), pick(&recs));
    for bad in ["THC LOCK", "SIGNAL ON", "SIGNAL ON mark", "SIGNAL ON THC"] {
        assert!(cnc::parse(&format!("; HSMW-CNC v1\n{bad}\n")).is_err(), "{bad} must refuse");
    }
}

#[test]
fn the_tormach_post_writes_the_stated_thc_blocks_round_the_slowed_corners() {
    let t = ruled(corners());
    let out = run(&t, serde_json::json!({ "Units": "mm", "thcOffCode": "M64 P2", "thcOnCode": "M65 P2" }));
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    let lines: Vec<&str> = out.program.lines().collect();
    let offs: Vec<usize> = lines.iter().enumerate().filter(|(_, l)| l.starts_with("M64 P2")).map(|(i, _)| i).collect();
    let ons: Vec<usize> = lines.iter().enumerate().filter(|(_, l)| l.starts_with("M65 P2")).map(|(i, _)| i).collect();
    assert_eq!((offs.len(), ons.len()), (4, 4), "{}", out.program);
    for (a, b) in offs.iter().zip(&ons) {
        assert!(a < b);
        let inside = &lines[*a + 1..*b];
        assert!(inside.iter().any(|l| l.contains("F1250")), "the lock spans the half-feed corner: {inside:?}");
        assert!(!inside.iter().any(|l| l.starts_with("M205") || l.starts_with("G0")), "the lock never outlives its torch: {inside:?}");
    }
    let plain = run(&ruled(PathRules::default()), serde_json::json!({ "Units": "mm", "thcOffCode": "M64 P2", "thcOnCode": "M65 P2" }));
    assert!(!plain.program.contains("M64 P2"), "no rule, no lock block");
}

#[test]
fn the_tormach_post_refuses_a_lock_with_no_stated_block_and_a_named_signal() {
    let t = ruled(corners());
    for opts in [
        serde_json::json!({ "Units": "mm" }),
        serde_json::json!({ "Units": "mm", "thcOffCode": "M64 P2", "thcOnCode": "(LOCK)" }),
    ] {
        let out = run(&t, opts);
        assert!(out.warnings.iter().any(|w| w.contains("thcOffCode and thcOnCode")), "{:?}", out.warnings);
        assert!(!out.program.contains("M64"), "no half-stated lock is written");
    }
    let mark = ActionPoint { at: Point2::new(60.0, 0.0), length: 8.0, feed: 1.0, thc_lock: false, signal: Some("MARK".into()) };
    let out = run(&ruled(PathRules { actions: vec![mark], ..PathRules::default() }), serde_json::json!({ "Units": "mm" }));
    assert!(
        out.warnings.iter().any(|w| w.contains("does not define onSignalOn / onSignalOff") && w.contains("signal MARK")),
        "{:?}",
        out.warnings
    );
}
