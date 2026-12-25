//! #5053: the corner rule's dwell through the CL, the stream and the
//! Tormach PathPilot plasma post - a `DWELL <ms>` record after the lit
//! move that ends at each ruled corner, round-tripping the stream and
//! the `.cl` dump; the post writes `G4 P<seconds>` there, inside the lit
//! span and the THC lock (golden); a post with no `onTorchDwell` refuses
//! the dwell by name; a rule with no dwell posts no `G4`.
//! Provenance: our own tests over our own fixtures; G4 P is seconds per
//! the LinuxCNC G-code reference, as `assets/posts/tormach-plasma.cps`
//! cites it.

use super::*;
use camcraft_app::plasma::{CornerRule, PathRules};

/// A 60 x 40 plate, no hole: four 90 degree corners, cut clockwise.
fn plate(dwell: Option<f64>) -> Toolpath {
    let loops = vec![rect(0.0, 0.0, 60.0, 40.0)];
    let part = Region::new(loops.clone()).unwrap();
    let corner = CornerRule { angle: 100.0, feed: 0.5, before: 2.0, after: 2.0, thc_lock: true, dwell };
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
        rules: PathRules { corner: Some(corner), ..PathRules::default() },
        tabs: None,
        leads: Default::default(),
        finish: Default::default(),
    };
    plasma_profile(&loops, &[], &part, &p).unwrap()
}

fn options() -> Value {
    serde_json::json!({ "Units": "mm", "thcOffCode": "M64 P2", "thcOnCode": "M65 P2" })
}

#[test]
fn the_dwell_records_round_trip_the_stream_and_the_cl_dump() {
    let t = plate(Some(0.5));
    assert_eq!(t.plasma.as_ref().unwrap().dwells.len(), 4);
    let recs = post::dump(&t, &Dump { op_name: "Plasma1", ..Dump::default() });
    let dwells = recs.iter().filter(|r| matches!(r, cnc::Record::TorchDwell(s) if *s == 0.5)).count();
    assert_eq!(dwells, 4, "one dwell record at each corner");
    let text = cnc::serialize(&recs);
    assert_eq!(text.matches("\nDWELL 500\n").count(), 4, "{text}");
    assert_eq!(cnc::serialize(&cnc::parse(&text).expect("parses")), text);
    let cl = camcraft_app::cl::text::to_text(&t).unwrap();
    write_golden("plasma_corner_dwell.cl", &cl);
    let pick = |rs: &[cnc::Record]| -> Vec<cnc::Record> {
        rs.iter().filter(|r| matches!(r, cnc::Record::Torch(_) | cnc::Record::Signal(_) | cnc::Record::TorchDwell(_))).cloned().collect()
    };
    assert_eq!(pick(&cnc::parse(&cl).expect("the .cl parses")), pick(&recs), "the `.cl` form reads as the same records");
    for bad in ["DWELL", "DWELL 0", "DWELL 1.5", "DWELL 500 P"] {
        assert!(cnc::parse(&format!("; HSMW-CNC v1\n{bad}\n")).is_err(), "{bad} must refuse");
    }
}

#[test]
fn the_tormach_post_writes_g4_p_seconds_at_each_corner_inside_the_lit_lock() {
    let out = engine::run_with(cps(), &pl1300(true), &stream_of(&plate(Some(0.5))), &options()).expect("posts");
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    let lines: Vec<&str> = out.program.lines().collect();
    let g4: Vec<usize> = lines.iter().enumerate().filter(|(_, l)| l.starts_with("G4 ")).map(|(i, _)| i).collect();
    assert_eq!(g4.len(), 4, "{}", out.program);
    for &i in &g4 {
        assert_eq!(lines[i], "G4 P0.5", "seconds, not ms");
        let lit = lines[..i].iter().rposition(|l| *l == "G16").expect("struck before");
        assert!(!lines[lit..i].iter().any(|l| l.starts_with("M205")), "the dwell is lit");
        let lock = lines[..i].iter().rposition(|l| l.starts_with("M64 P2")).expect("locked before");
        assert!(!lines[lock..i].iter().any(|l| l.starts_with("M65 P2")), "the dwell sits inside the corner's THC lock");
        assert!(lines[i - 1].starts_with("G1 ") || lines[i - 1].starts_with("G2 ") || lines[i - 1].starts_with("G3 "));
    }
    write_golden("nc/tormach-plasma/plasma_corner_dwell_mm.nc", &out.program);
}

#[test]
fn a_post_without_on_torch_dwell_refuses_the_dwell_by_name() {
    // The PathPilot plasma post without its hook: every other hook stays.
    let script = cps().replace("function onTorchDwell(", "function notTheDwellHook(");
    let out = engine::run_with(&script, &pl1300(true), &stream_of(&plate(Some(0.5))), &options()).expect("runs");
    assert!(
        out.warnings.iter().any(|w| w.contains("does not define onTorchDwell") && w.contains("corner rule asks for a dwell")),
        "{:?}",
        out.warnings
    );
    assert!(!out.program.contains("G4 "), "no dwell is guessed: {}", out.program);
}

#[test]
fn a_corner_rule_with_no_dwell_posts_no_g4() {
    let out = engine::run_with(cps(), &pl1300(true), &stream_of(&plate(None)), &options()).expect("posts");
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    assert!(!out.program.contains("G4 ") && out.program.contains("M64 P2"), "{}", out.program);
    // The same script without the hook posts it unchanged: no dwell asked.
    let script = cps().replace("function onTorchDwell(", "function notTheDwellHook(");
    let bare = engine::run_with(&script, &pl1300(true), &stream_of(&plate(None)), &options()).expect("posts");
    assert_eq!(bare.program, out.program);
}
