//! The MCP sheet job report tool (#4590): one setup's job report - the
//! sheet, the pierces, the cut and rapid lengths, the motion time, the
//! pierce delays and the cycle time, per operation and in total - as
//! JSON (the default, returned as the structured result) or as the CSV
//! or HTML text the GUI export writes. A pure read: no history step.
//!
//! Provenance: our own tool surface over this repo's report
//! (`crate::sheet_report`).

use super::setup_tools::obj;
use super::tools::{opt_str, Tool};
use crate::script::Env;
use crate::sheet_report::{self, Format};

use serde_json::{json, Map, Value};

pub(super) const TOOLS: &[Tool] = &[Tool {
    name: "get_sheet_report",
    description: "Read one setup's sheet job report (plasma, waterjet, laser or router): the sheet size and material, and per operation in program order the pierce count, cut and rapid length (mm), motion time, pierce delays and cycle time (s), with the totals. A pierce is each torch on, jet open, beam on or cutter entry. Times are estimates: each move's length over its feed, rapids at the rapid rate, plus the operation's pierce delay at each pierce. An operation with no generated path counts as zero and has \"generated\": false; a path generated before the operation's last edit is still counted but has \"stale\": true. A suppressed operation is not in the program and not in the report. \"format\": \"json\" (default) returns the report as the result; \"csv\" or \"html\" returns {\"format\", \"text\"} with the text the GUI export writes. No undo step.",
    schema: s_sheet_report,
    run: get_sheet_report,
}];

fn get_sheet_report(env: &mut Env, a: &Map<String, Value>) -> Result<Value, String> {
    let setup = opt_str(a, "setup")?;
    if let Some(name) = setup
        && !crate::setup::names(env.session.world()).iter().any(|n| n == name)
    {
        return Err(format!("no setup named '{name}'"));
    }
    let format = match opt_str(a, "format")? {
        None => Format::Json,
        Some(w) => Format::from_word(w).ok_or_else(|| format!("\"format\" is \"json\", \"csv\" or \"html\", not \"{w}\""))?,
    };
    let text = sheet_report::render(env.session.world(), setup, format);
    match format {
        Format::Json => serde_json::from_str(&text).map_err(|e| format!("the report is not valid JSON: {e}")),
        Format::Csv => Ok(json!({ "format": "csv", "text": text })),
        Format::Html => Ok(json!({ "format": "html", "text": text })),
    }
}

fn s_sheet_report() -> Value {
    obj(
        json!({
            "setup": { "type": "string", "description": "A setup's name; the first setup when absent." },
            "format": { "type": "string", "enum": ["json", "csv", "html"], "description": "The report format; json when absent." },
        }),
        &[],
    )
}
