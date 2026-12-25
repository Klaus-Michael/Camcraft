//! #7523 slice 3: no setting of Rotary Guided is dropped for a flat tool,
//! and the door takes a ball, a flat end mill and a bull nose only (one
//! whose flute reaches its corner, #8210).
//! Provenance: our own settings contract; no vendor material.

use serde_json::json;

use super::*;
use crate::project::params_from_stored_json;

/// A program with every setting of today stated, as a file writes it.
fn full() -> Value {
    let z = json!({"reference": "fixed", "offset": 9.0});
    json!({"rotary_guided": {
        "tolerance": 0.1, "stepover": 2.0, "clearance_z": z, "retract_z": z,
        "feed": 500.0, "plunge_feed": 100.0, "climb": true, "lateral_shift": 1.0,
        "axial_window": [0.0, 10.0], "lead_deg": 1.0, "lag_deg": 1.0, "max_tilt_deg": 60.0,
        "pass_lead": {"tangential": {"radius": 2.0}}, "stated_axis": [1.0, 0.0, 0.0],
        "stock_to_leave": 0.2, "stepdown": 0.5, "max_passes": 2,
    }})
}

#[test]
fn every_setting_of_today_is_known_and_handed_on() {
    assert!(stated(&full()).is_ok());
    let p = params_from_stored_json(&full()).expect("params");
    // The file of today round-trips with no key left over or added.
    assert_eq!(crate::project::params_to_json(&p), full());
    let o = guided_options(&p, true).expect("known settings");
    assert_eq!((o.leave, o.avoid, o.stepdown), (0.2, true, true));
    let mut j = full();
    for k in ["stepdown", "stock_to_leave"] {
        j["rotary_guided"].as_object_mut().expect("keys").remove(k);
    }
    let o = guided_options(&params_from_stored_json(&j).expect("params"), false).expect("known settings");
    assert_eq!((o.leave, o.avoid, o.stepdown), (0.0, false, true), "a level cap alone is a stepdown setting");
}

#[test]
fn a_setting_nobody_proved_is_refused_by_name() {
    let mut j = full();
    j["rotary_guided"]["spring_passes"] = json!(1);
    let e = format!("{:?}", stated(&j).expect_err("unknown"));
    assert!(e.contains("Rotary Guided with a flat or bull-nose tool: the setting 'spring_passes' is not proved"), "{e}");
    let e = format!("{:?}", stated(&Value::Null).expect_err("unreadable"));
    assert!(e.contains("could not be read"), "{e}");
}

/// A key nested in a setting is read like a setting: a field a height may
/// gain is refused by name until someone proves it.
#[test]
fn a_nested_setting_nobody_proved_is_refused_by_name() {
    for (key, v, name) in [
        ("clearance_z", json!({"reference": "fixed", "offset": 9.0, "scale": 2.0}), "'clearance_z.scale'"),
        ("retract_z", json!({"reference": "fixed", "offset": 9.0, "axis": 1}), "'retract_z.axis'"),
        ("stepover", json!({"value": 2.0}), "'stepover.value'"),
    ] {
        let mut j = full();
        j["rotary_guided"][key] = v;
        let e = format!("{:?}", stated(&j).expect_err("unknown"));
        assert!(e.contains(&format!("the setting {name} is not proved")), "{e}");
    }
}

fn tool(name: &str) -> Tool {
    crate::tools::catalog().into_iter().find(|(n, _)| *n == name).map(|(_, t)| t).expect("catalog")
}

/// #8210: the bull nose is taken again (#8190 reads its corner on a
/// turning pass on its core); one whose flute ends inside its corner keeps
/// the radial reading there and is refused by name.
#[test]
fn the_door_takes_a_ball_a_flat_end_mill_and_a_bull_nose_whose_flute_reaches_its_corner() {
    assert_eq!(guided_cutter(&tool("BN-0600"), "b").ok(), Some(None));
    assert!(guided_cutter(&tool("EM-0600-4FL"), "f").is_ok_and(|c| c.is_some()));
    let bull = tool("BB-0600-R1");
    assert!(bull.flute_len > bull.corner_r, "the catalog bull's flute reaches its corner");
    let cut = guided_cutter(&bull, "BB-0600-R1").expect("a bull nose").expect("seated, not the ball path");
    assert_eq!((cut.radius, cut.corner, cut.flute_len), (bull.diameter * 0.5, bull.corner_r, bull.flute_len));
    // A flute that ends exactly at the corner's top is read on its core (#8190).
    let mut flush = bull.clone();
    flush.flute_len = flush.corner_r;
    assert!(guided_cutter(&flush, "flush").is_ok_and(|c| c.is_some()), "flute == corner");
    let mut short = bull.clone();
    short.flute_len = short.corner_r * 0.9;
    let e = guided_cutter(&short, "short").expect_err("a flute inside its corner");
    assert!(
        e.to_string().contains("Rotary Guided with a bull-nose tool ('short') whose flute length 0.900 is shorter than its corner radius 1.000: the verifier cannot read its corner"),
        "{e}"
    );
    let mut drill = tool("EM-0600-4FL");
    drill.kind = ToolKind::Drill;
    let e = guided_cutter(&drill, "d").expect_err("a drill");
    assert!(e.to_string().contains("Rotary Guided needs a ball-nose, flat end mill or bull-nose tool, 'd' is a"), "{e}");
}
