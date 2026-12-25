//! MCP tools for importing a controller's probe log (#7729).
//! Provenance: clean-room MCP surface over `ImportProbeResults` and the
//! FN 16 parser of `post::probe_log`; the design note of #7729.

use std::path::Path;

use serde_json::{json, Map, Value};

use super::setup_tools::{cmd_err, obj};
use super::tools::{Tool, opt_str, req_str};
use crate::commands::ImportProbeResults;
use crate::script::Env;
use crate::units::{self, Unit};

pub(super) const TOOLS: &[Tool] = &[
    Tool {
        name: "import_probe_results",
        description: "Import the measurements of a probe cycle from a controller log (a Heidenhain FN 16 F-PRINT printout: lines of \"OP <cycle> K <measure> X <x> Y <y> Z <z>\"). The control prints the lines its format file states: the format file must print the OP/K/X/Y/Z lines, and the printout closes at END PGM or M_CLOSE, so a program that stopped early gives a partial log, which the K-set check refuses. The log must name the probe operation (op) and state the full cycle of one OP: every measuring touch K of the operation's generated toolpath joins its nominal trip, and the normal deviation stores in mm (positive: the measured surface stands outward of the nominal trip). The import note names the OP it joined, so the user can compare it with the cycle. units (mm or inch) states the unit the log was written in; the default is the document's unit; state the unit the control printed (its display-unit setting), because a wrong unit gives wrong numbers. An unknown K, a missing K, a malformed line, mixed cycle numbers (OP), a deviation beyond 100 ball radii from the nominal trip, a non-probe operation, a toolpath that is not generated yet, or a tilted or flipped WCS refuses by name and stores nothing. One undo step replaces the previous import of the operation; undo of it restores the measurements the operation carried before it (it removes them when it had none).",
        schema: s_import,
        run: import_probe_results,
    },
];

fn s_import() -> Value {
    obj(
        json!({
            "op": { "type": "string", "description": "The probe operation that measured the part (its document name)." },
            "file": { "type": "string", "description": "Path to the controller's FN 16 F-PRINT log (ASCII text)." },
            "units": { "type": "string", "enum": ["mm", "inch"], "description": "The unit the log was written in; state the unit the control printed (its display-unit setting). Defaults to the document's unit." }
        }),
        &["op", "file"],
    )
}

fn import_probe_results(env: &mut Env, a: &Map<String, Value>) -> Result<Value, String> {
    let op = req_str(a, "op")?;
    let file = req_str(a, "file")?;
    let units = match opt_str(a, "units")?.map(|u| u.trim().to_ascii_lowercase()).as_deref() {
        None => units::of(env.session.world()),
        Some("mm") => Unit::Millimeters,
        Some("in" | "inch") => Unit::Inches,
        Some(other) => return Err(format!("\"units\" must be \"mm\" or \"inch\", got \"{other}\"")),
    };
    let cmd = ImportProbeResults::new(env.session.world(), op, Path::new(file), units).map_err(cmd_err)?;
    let notes = cmd.notes().to_vec();
    let measurements = cmd.results().entries.len();
    let unit_word = match units {
        Unit::Millimeters => "mm",
        Unit::Inches => "inch",
    };
    env.session.execute(cmd);
    Ok(json!({
        "op": op,
        "file": file,
        "units": unit_word,
        "measurements": measurements,
        "notes": notes,
    }))
}