//! The MCP tool that writes the setup sheets as a PDF (#5911): the same
//! sheets as the text export, in the program's own PDF writer, with the
//! numbered steps for a new operator as an option.
//! Provenance: our own tool surface over `setup_sheet::pdf`.

use serde_json::{json, Map, Value};

use super::setup_tools::obj;
use super::tools::{req_str, Tool};
use crate::script::Env;

pub(super) const TOOLS: &[Tool] = &[Tool {
    name: "export_setup_sheet_pdf",
    description: "Write the setup sheets (one section for each setup, the text of the setup sheet export) to a PDF file. detailed_steps (default false) adds numbered steps for a new operator to each setup: tools to load, the work offset and zero point, and the operations in program order with their time (adjacent operations with the same tool are one step; a suppressed operation gets no step). A step that the project data cannot support is left out. A file write, not a document change. Refused by name: an unwriteable path.",
    schema: s_export,
    run: export_setup_sheet_pdf,
}];

fn s_export() -> Value {
    obj(
        json!({
            "path": { "type": "string", "description": "The PDF file to write." },
            "detailed_steps": { "type": "boolean", "description": "Add the numbered steps for a new operator (default false)." },
        }),
        &["path"],
    )
}

fn export_setup_sheet_pdf(env: &mut Env, a: &Map<String, Value>) -> Result<Value, String> {
    let path = req_str(a, "path")?.trim();
    let steps = match a.get("detailed_steps") {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(_) => return Err("\"detailed_steps\" must be true or false".to_string()),
    };
    let bytes = crate::setup_sheet::pdf::render_pdf(env.session.world(), steps);
    std::fs::write(path, &bytes).map_err(|e| format!("setup sheet PDF not written to {path}: {e}"))?;
    Ok(json!({ "path": path, "bytes": bytes.len(), "detailed_steps": steps }))
}
