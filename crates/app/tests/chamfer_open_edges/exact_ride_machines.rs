//! #6594 S3a: the machines that an exact ride may run on. A lathe or a
//! mill-turn is refused (its posts write X as a diameter), and so is a setup
//! that turns the part on a machine with a rotary axis: a post can turn the
//! table there, and the rounding of its A and B words is in no budget.
//!
//! Provenance: a made-up trunnion with round numbers, our own shipped
//! mill-turn; no vendor material.

use camcraft_app::commands::{AlignPartToSetup, CreateSetup, LoadMachine};
use camcraft_app::geometry::{quat_from_euler, Point3};
use camcraft_app::machine::parse_mch;
use camcraft_app::posting;
use camcraft_app::schema::Location;

use super::exact_ride::{chamfered, Doc};

/// A made-up mill; `{TABLE}` is its table.
const MILL: &str = r#"{
  "general": { "model": "EXAMPLE MILL", "vendor": "test", "kind": "mill" },
  "kinematics": { "default": {
    "units": { "length": "mm", "angle": "degrees" },
    "parts": [
      { "id": "base", "name": "table", "type": "table", "parts": [
        { "id": "col", "name": "Z", "type": "linear", "travel": { "min": -500.0, "max": 500.0 }, "parts": [
          { "id": "sld", "name": "X", "type": "linear", "travel": { "min": -600.0, "max": 600.0 }, "parts": [
            { "id": "ram", "name": "Y", "type": "linear", "travel": { "min": -300.0, "max": 300.0 } }
          ] }
        ] },
        {TABLE}
        { "id": "head", "name": "head", "type": "head", "spindle": { "max_speed": 15000.0 } }
      ] }
    ] } }
}"#;
const TRUNNION: &str = r#"{ "id": "cradle", "name": "A", "type": "rotary", "axis": [1.0, 0.0, 0.0], "travel": { "min": -120.0, "max": 120.0 }, "parts": [
          { "id": "platter", "name": "B", "type": "rotary", "axis": [0.0, 0.0, 1.0] } ] },"#;

/// The proved chamfer in setup S1 on the machine `mch`, the part turned half
/// round the spindle when `turned`.
fn on(mch: &str, turned: bool) -> Doc {
    let mut d = chamfered(|_| ());
    d.h.execute(&d.w, LoadMachine::new(&d.w, "test".into(), Some(parse_mch(mch).expect("the machine reads"))).expect("load"));
    d.h.execute(&d.w, CreateSetup::new(&d.w, Some("S1"), None).expect("setup"));
    if turned {
        let at = Location { pos: Point3::ZERO, rot: quat_from_euler(0.0, 0.0, std::f64::consts::PI) };
        d.h.execute(&d.w, AlignPartToSetup::new(&d.w, "S1", Some(at)).expect("turn"));
    }
    d.generate();
    d
}

#[test]
fn a_mill_turn_keeps_the_refusal() {
    let d = on(posting::builtin_machine_text("Mill-turn").expect("shipped"), false);
    assert_eq!(d.why(), Err("the machine is not a mill"));
    d.keeps("a mill-turn");
}

#[test]
fn a_setup_that_turns_the_part_on_a_trunnion_keeps_the_refusal() {
    let (plain, trunnion) = (MILL.replace("{TABLE}", ""), MILL.replace("{TABLE}", TRUNNION));
    for (mch, turned) in [(&plain, false), (&plain, true), (&trunnion, false)] {
        assert_eq!(on(mch, turned).why().map(|r| r.edges), Ok(4), "turned {turned} on\n{mch}");
    }
    let d = on(&trunnion, true);
    assert_eq!(d.why(), Err("the setup turns the part on a machine with a rotary axis"));
    d.keeps("a turned setup on a trunnion");
}
