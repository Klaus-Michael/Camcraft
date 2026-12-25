//! #8342: a `.mch` that states its length unit or its arc tolerance in a
//! form the reader does not know is refused by name - it is never read as
//! mm or as "no arc tolerance stated".
//! Provenance: our own test over our own machine-file grammar
//! (`assets/machines/AGENTS.md`).
//!
//! Gate map (M4.4): covers camcraft_post::machine (parse, tree).

use camcraft_post::machine::{parse_mch, parse_mch_tree};

fn with_units(units: &str) -> String {
    format!(
        r#"{{ "kinematics": {{ "default": {{ "units": {units}, "parts": [ {{ "id": "x", "name": "X", "type": "linear", "travel": [0, 10] }} ] }} }} }}"#
    )
}

/// The known words and the unstated forms read as before.
#[test]
fn a_known_or_unstated_length_unit_reads_as_before() {
    for (units, inch) in [
        (r#"{"length":"mm"}"#, false),
        (r#"{"length":"inch"}"#, true),
        (r#"{"length":"inches"}"#, true),
        (r#"{"length":null}"#, false),
        (r#"{"angle":"degrees"}"#, false),
        ("null", false),
    ] {
        let text = with_units(units);
        let m = parse_mch(&text).unwrap_or_else(|e| panic!("{units}: {e}"));
        assert_eq!(m.units.as_deref() == Some("inch"), inch, "{units}");
        parse_mch_tree(&text).unwrap_or_else(|e| panic!("{units}: {e}"));
    }
    let no_units = r#"{ "kinematics": { "default": { "parts": [] } } }"#;
    assert!(parse_mch(no_units).is_ok() && parse_mch_tree(no_units).is_ok());
}

/// An unknown length word, a length that is not text, and a `units` that
/// is not an object refuse at `parse_mch` and at `parse_mch_tree`.
#[test]
fn an_unknown_length_unit_refuses_by_name() {
    for (units, error) in [
        (r#"{"length":"in"}"#, r#"kinematics.default.units.length must be mm or inch, not "in""#),
        (r#"{"length":"Inch"}"#, r#"kinematics.default.units.length must be mm or inch, not "Inch""#),
        (r#"{"length":"INCHES"}"#, r#"kinematics.default.units.length must be mm or inch, not "INCHES""#),
        (r#"{"length":"furlongs"}"#, r#"kinematics.default.units.length must be mm or inch, not "furlongs""#),
        (r#"{"length":25.4}"#, "kinematics.default.units.length must be mm or inch, not 25.4"),
        (r#"{"length":["inch"]}"#, r#"kinematics.default.units.length must be mm or inch, not ["inch"]"#),
        (r#""inch""#, r#"kinematics.default.units must be an object, not "inch""#),
    ] {
        let text = with_units(units);
        assert_eq!(parse_mch(&text).unwrap_err(), format!("machine file: {error}"), "{units}");
        assert_eq!(parse_mch_tree(&text).unwrap_err(), format!("machine file: {error}"), "{units}");
    }
    // The tree reader refuses also when the file states no part tree.
    let mirror = r#"{ "kinematics": { "default": { "units": { "length": "in" } } } }"#;
    assert!(parse_mch_tree(mirror).unwrap_err().contains("units.length must be mm or inch"));
}

/// Each alias of the arc tolerance refuses a value that is not a number by
/// name; a number reads (scaled to mm) and null reads as unstated.
#[test]
fn an_arc_tolerance_that_is_not_a_number_refuses_by_name() {
    for (key, text) in [
        ("controller.arc_tolerance", r#"{"controller":{"arc_tolerance":BAD}}"#),
        ("controller.arcTolerance", r#"{"controller":{"arcTolerance":BAD}}"#),
        ("arc_tolerance", r#"{"arc_tolerance":BAD}"#),
        ("arcTolerance", r#"{"arcTolerance":BAD}"#),
    ] {
        for bad in [r#""0.01""#, r#""bad""#, "[0.01]", "true", "{}"] {
            let err = parse_mch(&text.replace("BAD", bad)).unwrap_err();
            assert_eq!(err, format!("machine file: {key} must be a length, not {bad}"));
        }
        assert_eq!(parse_mch(&text.replace("BAD", "0.01")).unwrap().arc_tolerance, Some(0.01), "{key}");
        assert_eq!(parse_mch(&text.replace("BAD", "null")).unwrap().arc_tolerance, None, "{key}");
    }
    // A bad first alias is not skipped for a good later one.
    let both = r#"{"controller":{"arc_tolerance":"0.01","arcTolerance":0.01}}"#;
    assert!(parse_mch(both).unwrap_err().contains("controller.arc_tolerance must be a length"));
    // A null first alias still falls through to the next one.
    let fall = r#"{"controller":{"arc_tolerance":null},"arcTolerance":0.02}"#;
    assert_eq!(parse_mch(fall).unwrap().arc_tolerance, Some(0.02));
    let inch = r#"{"kinematics":{"default":{"units":{"length":"inch"}}},"controller":{"arc_tolerance":0.001}}"#;
    let tol = parse_mch(inch).unwrap().arc_tolerance.unwrap();
    assert!((tol - 0.0254).abs() < 1e-12, "{tol}");
    // The top-level aliases are scaled by the unit as well.
    let inch_top = r#"{"kinematics":{"default":{"units":{"length":"inch"}}},"arcTolerance":0.001}"#;
    let tol = parse_mch(inch_top).unwrap().arc_tolerance.unwrap();
    assert!((tol - 0.0254).abs() < 1e-12, "{tol}");
    // The controller.* aliases are read before the top-level ones.
    let order = r#"{"controller":{"arc_tolerance":0.01},"arcTolerance":0.05}"#;
    assert_eq!(parse_mch(order).unwrap().arc_tolerance, Some(0.01));
}
