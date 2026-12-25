//! Lathe post options and runner helper for `conformance.rs` (#6331).
//! Split from `conformance.rs` to keep `conformance.rs` within its line budget.

use camcraft_app::post::engine;
use serde_json::{Value, json};

pub(super) const NOT_NC: &[(&str, &str)] = &[
    ("agie-native", "agie"),
    ("heidenhain", "I"),
    ("heidenhain-klartext", "H"),
    ("linuxcnc", "ngc"),
    // #1907: the program a Laguna Swift's A11 runs is a .mmg file.
    ("richauto", "mmg"),
    ("sinumerik-810m", "mpf"),
    ("sinumerik-lathe", "mpf"),
    ("tinyg", "gcode"),
];

pub(super) fn run(
    cps: &str,
    cps_stem: &str,
    mch: &Value,
    stream: &str,
) -> Result<engine::PostOutput, String> {
    if cps_stem == "doosan-puma-lathe" {
        let opts = json!({
            "gcodeSystem": "A",
            "machineUnits": "mm",
            "dpiMode": "0",
            "leastInputIncrement": "0.001mm",
            "tWordDigits": "4",
            "spindlePWord": "none",
            "extendedOffsets": "0",
            "rigidTapOption": "disabled",
            "g76Format": "two-block"
        });
        engine::run_with(cps, mch, stream, &opts).map_err(|e| e.to_string())
    } else {
        engine::run(cps, mch, stream).map_err(|e| e.to_string())
    }
}
