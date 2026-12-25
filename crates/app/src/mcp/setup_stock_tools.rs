//! MCP tool for `SetSetupStockSource` (#320, #5772): choose whether a declared
//! setup (other than the first) starts from its own stock or from what the
//! preceding setup leaves behind; and (#7379) read what reaches a setup,
//! measured, as JSON - the numbers the setup sheet prints.
//!
//! Provenance: our own tool surface over `commands::SetSetupStockSource`
//! and `setup_stock::incoming`.

use serde_json::{json, Map, Value};

use super::setup_tools::{cmd_err, obj, setup_or_active};
use super::tools::{req_str, Tool};
use crate::commands::SetSetupStockSource;
use crate::script::{fnum, Env};
use crate::setup_stock::{self, StockSource};

pub(super) const TOOLS: &[Tool] = &[
    Tool {
        name: "set_setup_stock_source",
        description: "Pick whether a declared setup (not the first) starts from its own stock (\"own\") or from what the preceding setup leaves behind (\"from_previous\"). One undo step. Refused by name on the first setup, an uncarryable setup transition, or when already using that source.",
        schema: s_set_setup_stock_source,
        run: set_setup_stock_source,
    },
    Tool {
        name: "get_setup_incoming_stock",
        description: "Read what a setup starts from, measured by the program sim run up to it: the box the incoming body fills (\"min\", \"max\", mm, in the setup's frame - where the part sits as that setup holds it) and its \"volume_mm3\", with the setup's \"stock_source\" - the numbers the setup sheet prints as its incoming stock. Unlike get_job's stock_bounds (the stock box the setup declares), this is the material that reaches it. A setup with no operation yet reads what the setups before it leave, carried into its frame (the same box once it has one). Defaults to the active setup. Refused by name: an unknown setup, every refusal of the program sim, and a body with no material left.",
        schema: s_get_setup_incoming_stock,
        run: get_setup_incoming_stock,
    },
];

fn s_get_setup_incoming_stock() -> Value {
    obj(json!({ "setup": { "type": "string", "description": "A declared setup; defaults to the active one." } }), &[])
}

fn get_setup_incoming_stock(env: &mut Env, a: &Map<String, Value>) -> Result<Value, String> {
    let name = setup_or_active(env, a)?.ok_or("no setup is declared - add_setup first")?;
    let i = setup_stock::incoming(env.session.world(), &name)?;
    Ok(json!({
        "setup": name,
        "stock_source": setup_stock::effective(env.session.world(), &name).map(StockSource::word),
        "min": i.min.map(fnum),
        "max": i.max.map(fnum),
        "volume_mm3": fnum(i.volume),
    }))
}

fn s_set_setup_stock_source() -> Value {
    obj(
        json!({
            "setup": { "type": "string", "description": "A declared setup (not the first setup)." },
            "source": { "type": "string", "enum": ["own", "from_previous"], "description": "\"own\" for the setup's own stock, or \"from_previous\" for what the preceding setup leaves behind." }
        }),
        &["setup", "source"],
    )
}

fn set_setup_stock_source(env: &mut Env, a: &Map<String, Value>) -> Result<Value, String> {
    let name = req_str(a, "setup")?;
    let word = req_str(a, "source")?;
    let source = StockSource::from_word(word)
        .ok_or_else(|| format!("\"source\" must be \"own\" or \"from_previous\", got {word:?}"))?;
    let cmd = SetSetupStockSource::new(env.session.world(), name, source).map_err(cmd_err)?;
    env.session.execute(cmd);
    Ok(json!({
        "setup": name,
        "stock_source": source.word(),
        "stock_source_description": setup_stock::describe(env.session.world(), name),
    }))
}
