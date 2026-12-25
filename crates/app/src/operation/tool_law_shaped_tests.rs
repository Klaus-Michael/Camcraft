//! #7523: no setting of Rotary Parallel is dropped for a flat tool.
//! Provenance: our own settings contract; no vendor material.

use serde_json::json;

use super::*;
use crate::project::params_from_stored_json;

const NONE: ShapedOptions = ShapedOptions { wrap: false, leave: 0.0, avoid: false, stepdown: false, pass_lead: false };

/// A program with every setting of today stated, as a file writes it.
fn full() -> Value {
    let z = json!({"reference": "fixed", "offset": 9.0});
    let r = json!({"source": "absolute", "offset": 9.0});
    json!({"rotary_parallel": {
        "tolerance": 0.1, "chord_tolerance": 0.01, "stepover": 2.0,
        "clearance_z": z, "retract_z": z, "top_z": z, "bottom_z": z,
        "clearance_r": r, "retract_r": r, "top_r": r, "bottom_r": r,
        "feed": 500.0, "plunge_feed": 100.0, "climb": true,
        "lead_deg": 1.0, "lag_deg": 1.0, "max_tilt_deg": 60.0,
        "stated_axis": [1.0, 0.0, 0.0], "picks": {}, "stock_to_leave": 0.2,
    }})
}

fn with(key: &str, v: Value) -> Value {
    let mut j = full();
    j["rotary_parallel"][key] = v;
    j
}

#[test]
fn every_setting_of_today_is_known_and_handed_on() {
    assert!(stated(&full(), NONE).is_ok());
    let p = params_from_stored_json(&full()).expect("params");
    let o = shaped_options(&p, true, true).expect("known settings");
    assert_eq!((o.wrap, o.avoid, o.leave, o.stepdown, o.pass_lead), (true, true, 0.2, false, false));
    let o = shaped_options(&p, false, false).expect("known settings");
    assert_eq!((o.wrap, o.avoid), (false, false));
}

#[test]
fn a_stepdown_or_a_pass_lead_reaches_the_refusal() {
    for (key, v, want) in [
        ("stepdown", json!(0.5), (true, false)),
        ("max_passes", json!(2), (true, false)),
        ("pass_lead", json!({"tangential": {"radius": 2.0}}), (false, true)),
    ] {
        let o = stated(&with(key, v), NONE).expect("a known key");
        assert_eq!((o.stepdown, o.pass_lead), want, "{key}");
    }
}

#[test]
fn a_setting_nobody_proved_is_refused_by_name() {
    let e = format!("{:?}", stated(&with("spring_passes", json!(1)), NONE).expect_err("unknown"));
    assert!(e.contains("the setting 'spring_passes' is not proved"), "{e}");
    let e = format!("{:?}", stated(&Value::Null, NONE).expect_err("unreadable"));
    assert!(e.contains("could not be read"), "{e}");
}

/// A key nested in a setting is read like a setting: a field a height or
/// the picks may gain is refused by name until someone proves it.
#[test]
fn a_nested_setting_nobody_proved_is_refused_by_name() {
    for (key, v, name) in [
        ("clearance_r", json!({"source": "absolute", "offset": 9.0, "axis": 1}), "'clearance_r.axis'"),
        ("top_z", json!({"reference": "fixed", "offset": 9.0, "scale": 2.0}), "'top_z.scale'"),
        ("picks", json!({"start": [[0.0, 0.0]], "lanes": []}), "'picks.lanes'"),
        ("stepover", json!({"value": 2.0}), "'stepover.value'"),
    ] {
        let e = format!("{:?}", stated(&with(key, v), NONE).expect_err("unknown"));
        assert!(e.contains(&format!("the setting {name} is not proved")), "{e}");
    }
}
