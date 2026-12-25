//! #7523 slice 2: no setting of Rotary Flow is dropped for a flat tool.
//! Provenance: our own settings contract; no vendor material.

use super::*;
use crate::operation::Height;

const NONE: ShapedOptions = ShapedOptions { wrap: false, leave: 0.0, avoid: false, stepdown: false, pass_lead: false };

/// A Rotary Flow with every setting of today stated, `stepdown` as given.
fn full(stepdown: Option<f64>, max_passes: Option<u32>) -> OpParams {
    OpParams::RotaryFlow {
        tolerance: 0.05,
        stepover: Some(1.0),
        clearance_z: Height::fixed(30.0),
        retract_z: Some(Height::fixed(20.0)),
        feed: 500.0,
        plunge_feed: 100.0,
        climb: false,
        link_style: crate::multiaxis::RotaryLinkStyle::Spiral,
        lateral_shift: 1.0,
        lead_deg: 1.0,
        lag_deg: 1.0,
        max_tilt_deg: 60.0,
        pass_lead: crate::multiaxis::RotaryLead::None,
        stated_axis: Some([1.0, 0.0, 0.0]),
        stock_to_leave: 0.2,
        stepdown,
        max_passes,
    }
}

#[test]
fn every_flow_setting_of_today_is_known_and_handed_on() {
    let o = flow_options(&full(None, None)).expect("known settings");
    assert_eq!((o.wrap, o.avoid, o.leave, o.stepdown, o.pass_lead), (false, false, 0.2, false, false));
    let written = crate::project::params_to_json(&full(None, None));
    let keys = written.get("rotary_flow").and_then(Value::as_object).expect("the kind's settings");
    for k in ["stepover", "retract_z", "link_style", "lateral_shift", "stock_to_leave", "stated_axis"] {
        assert!(keys.contains_key(k), "the fixture states '{k}': {keys:?}");
    }
}

#[test]
fn a_flow_stepdown_or_a_pass_lead_reaches_the_refusal() {
    assert!(flow_options(&full(Some(0.5), None)).expect("known").stepdown);
    assert!(flow_options(&full(None, Some(2))).expect("known").stepdown);
    let mut written = crate::project::params_to_json(&full(None, None));
    written["rotary_flow"]["pass_lead"] = serde_json::json!({"tangential": {"radius": 2.0}});
    assert!(stated_as(FLOW, &written, NONE).expect("a known key").pass_lead);
}

#[test]
fn a_flow_setting_nobody_proved_is_refused_by_name() {
    let mut written = crate::project::params_to_json(&full(None, None));
    written["rotary_flow"]["spring_passes"] = serde_json::json!(1);
    let e = format!("{:?}", stated_as(FLOW, &written, NONE).expect_err("unknown"));
    assert!(e.contains("Rotary Flow with a flat or bull-nose tool: the setting 'spring_passes' is not proved"), "{e}");
    let e = format!("{:?}", stated_as(FLOW, &serde_json::json!({"rotary_parallel": {}}), NONE).expect_err("not this kind"));
    assert!(e.contains("Rotary Flow") && e.contains("could not be read"), "{e}");
    let mut written = crate::project::params_to_json(&full(None, None));
    written["rotary_flow"]["clearance_z"]["ramp"] = serde_json::json!(1);
    let e = format!("{:?}", stated_as(FLOW, &written, NONE).expect_err("unknown nested"));
    assert!(e.contains("Rotary Flow with a flat or bull-nose tool: the setting 'clearance_z.ramp' is not proved"), "{e}");
}
