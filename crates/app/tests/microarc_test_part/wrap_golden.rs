//! The wrap golden's bounded platform-rounding allowance (moved out of
//! `microarc_test_part.rs` by the 400-line law; a pure move).
//!
//! Provenance: our own test over our own commands, machine file and post.

use super::compare_wrap_golden;

#[test]
fn wrap_golden_allows_only_bounded_platform_rounding() {
    let windows = "G93 G1 X0 Y0 Z0 A-41.921 F116.959\nG1 X0 Y0 Z0 A-45 F116.921";
    let linux = "G93 G1 X0 Y0 Z0 A-41.922 F116.921\nG1 X0 Y0 Z0 A-45 F116.959";
    assert!(compare_wrap_golden(linux, windows).is_ok());
    // The exact Windows pair from the parent review, plus representative
    // rate-capped pairs reproducing its other reported absolute spreads.
    for (actual, expected) in [
        ("209.668", "209.79"),
        ("132.109", "132.158"),
        ("385.852", "386.266"),
        ("518.731", "519.48"),
    ] {
        let actual = format!("G93 G1 X0 A1 F{actual}");
        let expected = format!("G93 G1 X0 A1 F{expected}");
        assert!(compare_wrap_golden(&actual, &expected).is_ok());
        assert!(compare_wrap_golden(&expected, &actual).is_ok());
    }
    // A relative allowance stays tight at low F and rejects larger
    // timing changes at high F, in either comparison direction.
    for (actual, expected) in [("5.35", "5.335"), ("520.52", "519.48")] {
        let actual = format!("G93 G1 X0 A1 F{actual}");
        let expected = format!("G93 G1 X0 A1 F{expected}");
        assert!(compare_wrap_golden(&actual, &expected).is_err());
        assert!(compare_wrap_golden(&expected, &actual).is_err());
    }
    for changed in [
        linux.replace("A-41.922", "A-41.923"),
        linux.replace("F116.921", "F116.65"),
        linux.replace("X0", "X0.0001"),
        linux.replace("G93", "G94"),
        linux.replace("G1", "G0"),
        linux.replace(" A-45", ""),
        format!("{linux}\nM5"),
        linux.replace("F116.921", "FNaN"),
    ] {
        assert!(compare_wrap_golden(&changed, windows).is_err(), "accepted {changed}");
    }
    assert!(compare_wrap_golden("G0 X0 Y0 Z0.8746 A-42.718", "G0 X0 Y0 Z0.8746 A-42.717").is_ok());
    assert!(compare_wrap_golden("G0 X0 Y0 Z0.8746 A-42.719", "G0 X0 Y0 Z0.8746 A-42.717").is_err());
    assert!(compare_wrap_golden("G94 G1 A3 F359.999", "G94 G1 A3 F360").is_err());
    assert!(compare_wrap_golden("G1 X0 F1.001", "G1 X0 F1").is_err());
}
