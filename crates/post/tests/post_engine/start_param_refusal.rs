//! Regressions for malformed `StartX` / `StartY` / `StartZ` stream parameters (#7821).
//!
//! Provenance: original regression tests for the post engine and bundled `fanuc.cps`.

use camcraft_post::post::{engine, PostError};
use serde_json::json;

const FANUC_CPS: &str = include_str!("../../../../assets/posts/fanuc.cps");

const ECHO_START_CPS: &str = r#"
function onLinear() {
  writeln("START " + formatUnit(properties.StartX) + " " + formatUnit(properties.StartY) + " " + formatUnit(properties.StartZ));
}
"#;

fn fanuc_feed_stream(start_z_line: &str) -> String {
    format!(
        "; HSMW-CNC v1\n\
         PARAM StartX 0.000000\n\
         PARAM StartY 0.000000\n\
         {start_z_line}\
         PARAM OperationName Op1\n\
         PARAM ToolDiameter 10.000000\n\
         PARAM SpindleSpeed 6000.000000\n\
         PARAM WorkOffset 1\n\
         PARAM ClearancePlane 50.000000\n\
         PARAM RetractPlane 5.000000\n\
         PARAM TopOfStock 0.000000\n\
         TOOL 1 10mm Endmill\n\
         SECTION\n\
         Feed X 10000 Y 0 Z -1000 F 500000\n\
         ENDSECTION\n"
    )
}

#[test]
fn engine_refuses_malformed_and_non_finite_start_z() {
    for raw in ["abc", "NaN", "inf", "-inf", "1e999", "true", "false", "null"] {
        let stream = format!(
            "; HSMW-CNC v1\n\
             PARAM StartX 0\n\
             PARAM StartY 0\n\
             PARAM StartZ {raw}\n\
             SECTION\n\
             Feed X 10000 Y 0 Z -1000 F 500000\n\
             ENDSECTION\n"
        );
        let err = engine::run(ECHO_START_CPS, &json!(null), &stream)
            .expect_err(&format!("StartZ {raw:?} must be refused"));
        assert!(
            matches!(err, PostError::Refused(ref msg) if msg.contains("stream parameter StartZ must be a finite number")),
            "StartZ {raw:?}: expected finite-number refusal, got {err:?}"
        );
    }
}

#[test]
fn engine_refuses_malformed_start_x_and_start_y() {
    for param in ["StartX", "StartY"] {
        for raw in ["abc", "NaN", "inf", "-inf", "1e999", "true", "null"] {
            let stream = format!(
                "; HSMW-CNC v1\n\
                 PARAM {param} {raw}\n\
                 SECTION\n\
                 Feed X 10000 Y 0 Z -1000 F 500000\n\
                 ENDSECTION\n"
            );
            let err = engine::run(ECHO_START_CPS, &json!(null), &stream)
                .expect_err(&format!("{param} {raw:?} must be refused"));
            let want = format!("stream parameter {param} must be a finite number");
            assert!(
                matches!(err, PostError::Refused(ref msg) if msg.contains(&want)),
                "{param} {raw:?}: expected {want:?}, got {err:?}"
            );
        }
    }
}

#[test]
fn fanuc_refuses_malformed_start_z_and_keeps_valid_start_z() {
    for raw in ["abc", "NaN", "inf", "-inf", "1e999"] {
        let stream = fanuc_feed_stream(&format!("PARAM StartZ {raw}\n"));
        let err = engine::run(FANUC_CPS, &json!(null), &stream)
            .expect_err(&format!("fanuc.cps must refuse StartZ {raw:?} instead of emitting G00 Z0."));
        assert!(
            matches!(err, PostError::Refused(ref msg) if msg.contains("stream parameter StartZ must be a finite number")),
            "StartZ {raw:?}: expected finite-number refusal, got {err:?}"
        );
    }

    let valid = engine::run(FANUC_CPS, &json!(null), &fanuc_feed_stream("PARAM StartZ 30\n"))
        .expect("valid StartZ 30 must post");
    assert!(
        valid.program.contains("G00 Z30."),
        "valid StartZ 30 must still emit G00 Z30.:\n{}",
        valid.program
    );
}

#[test]
fn missing_start_params_still_default_to_nominal_zero() {
    let stream = "; HSMW-CNC v1\n\
                  SECTION\n\
                  Feed X 10000 Y 0 Z -1000 F 500000\n\
                  ENDSECTION\n";
    let out = engine::run(ECHO_START_CPS, &json!(null), stream)
        .expect("missing StartX/StartY/StartZ must still succeed with nominal zero (#4680)");
    assert!(
        out.program.contains("START 0 0 0\n"),
        "missing start params must default to nominal 0, got:\n{}",
        out.program
    );

    let fanuc_missing = engine::run(FANUC_CPS, &json!(null), &fanuc_feed_stream(""))
        .expect("fanuc.cps with omitted StartZ must still succeed (#4680)");
    assert!(
        fanuc_missing.program.contains("G00 Z0."),
        "omitted StartZ keeps nominal Z0:\n{}",
        fanuc_missing.program
    );
}
