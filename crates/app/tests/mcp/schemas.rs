//! #4445: `camcraft-cli mcp --schemas` prints every MCP tool with its input
//! schema and, where the answer has a fixed shape, its output schema; the
//! output schemas describe what the tools really answer.

use super::Client;
use serde_json::{json, Map, Value};
use std::collections::BTreeSet;
use std::process::Command;

/// The JSON Schema keywords the registry may use (the validator's set in
/// `mcp::schema_validation`). A schema with another keyword is not one a
/// client can rely on.
const KEYWORDS: &[&str] = &[
    "type", "properties", "required", "additionalProperties", "items", "enum", "minimum", "maximum", "minItems",
    "maxItems", "anyOf", "allOf", "oneOf", "description", "title", "default", "$schema", "$comment", "examples",
];
const TYPES: &[&str] = &["object", "array", "string", "number", "integer", "boolean", "null"];

/// A structural JSON Schema check: each keyword is known and has the type
/// that the JSON Schema vocabulary gives it, and each subschema is valid.
fn check_schema(s: &Value, path: &str) -> Result<(), String> {
    let fields = match s {
        Value::Bool(_) => return Ok(()),
        Value::Object(m) => m,
        _ => return Err(format!("{path}: a schema is an object or a boolean")),
    };
    for (k, v) in fields {
        let at = format!("{path}.{k}");
        match k.as_str() {
            "type" => {
                let ok = |t: &Value| t.as_str().is_some_and(|t| TYPES.contains(&t));
                let valid = match v {
                    Value::Array(a) => !a.is_empty() && a.iter().all(ok),
                    other => ok(other),
                };
                if !valid {
                    return Err(format!("{at}: not a JSON Schema type: {v}"));
                }
            }
            "properties" => {
                let props = v.as_object().ok_or(format!("{at}: not an object"))?;
                for (name, sub) in props {
                    check_schema(sub, &format!("{at}.{name}"))?;
                }
            }
            "required" => {
                let req = v.as_array().ok_or(format!("{at}: not an array"))?;
                let names = fields.get("properties").and_then(Value::as_object);
                for r in req {
                    let r = r.as_str().ok_or(format!("{at}: not a string"))?;
                    if names.is_some_and(|n| !n.contains_key(r)) {
                        return Err(format!("{at}: \"{r}\" is not a listed property"));
                    }
                }
            }
            "additionalProperties" | "items" => check_schema(v, &at)?,
            "anyOf" | "allOf" | "oneOf" => {
                let subs = v.as_array().filter(|a| !a.is_empty()).ok_or(format!("{at}: not a non-empty array"))?;
                for (i, sub) in subs.iter().enumerate() {
                    check_schema(sub, &format!("{at}[{i}]"))?;
                }
            }
            "enum" | "examples" => {
                v.as_array().ok_or(format!("{at}: not an array"))?;
            }
            "minimum" | "maximum" => {
                v.as_f64().ok_or(format!("{at}: not a number"))?;
            }
            "minItems" | "maxItems" => {
                v.as_u64().ok_or(format!("{at}: not a non-negative integer"))?;
            }
            "description" | "title" | "$schema" | "$comment" => {
                v.as_str().ok_or(format!("{at}: not a string"))?;
            }
            "default" => {}
            other => {
                if !KEYWORDS.contains(&other) {
                    return Err(format!("{at}: unknown keyword"));
                }
            }
        }
    }
    Ok(())
}

/// Does `value` match `schema` for the keywords the output schemas use?
fn conforms(schema: &Value, value: &Value, path: &str) -> Result<(), String> {
    let Some(fields) = schema.as_object() else { return Ok(()) };
    if let Some(types) = fields.get("type") {
        let kinds: Vec<&str> = match types {
            Value::Array(a) => a.iter().filter_map(Value::as_str).collect(),
            t => t.as_str().into_iter().collect(),
        };
        let is = |k: &str| match k {
            "object" => value.is_object(),
            "array" => value.is_array(),
            "string" => value.is_string(),
            "number" => value.is_number(),
            "integer" => value.is_i64() || value.is_u64(),
            "boolean" => value.is_boolean(),
            "null" => value.is_null(),
            _ => false,
        };
        if !kinds.iter().any(|k| is(k)) {
            return Err(format!("{path}: {value} is not {types}"));
        }
    }
    if let Some(options) = fields.get("enum").and_then(Value::as_array).filter(|o| !o.contains(value)) {
        return Err(format!("{path}: {value} is not one of {options:?}"));
    }
    let empty = Map::new();
    let obj = value.as_object().unwrap_or(&empty);
    for r in fields.get("required").and_then(Value::as_array).into_iter().flatten() {
        let r = r.as_str().unwrap_or_default();
        if !obj.contains_key(r) {
            return Err(format!("{path}: \"{r}\" is missing"));
        }
    }
    let props = fields.get("properties").and_then(Value::as_object);
    for (k, v) in obj {
        match props.and_then(|p| p.get(k)) {
            Some(sub) => conforms(sub, v, &format!("{path}.{k}"))?,
            None if fields.get("additionalProperties") == Some(&json!(false)) => {
                return Err(format!("{path}: \"{k}\" is not in the output schema"));
            }
            None => {}
        }
    }
    if let (Some(items), Some(arr)) = (fields.get("items"), value.as_array()) {
        for (i, v) in arr.iter().enumerate() {
            conforms(items, v, &format!("{path}[{i}]"))?;
        }
    }
    Ok(())
}

fn schemas_document() -> Value {
    let out = Command::new(env!("CARGO_BIN_EXE_camcraft-cli"))
        .args(["mcp", "--schemas"])
        .output()
        .expect("the CLI binary runs");
    assert_eq!(out.status.code(), Some(0), "mcp --schemas exits 0; stderr: {}", String::from_utf8_lossy(&out.stderr));
    serde_json::from_slice(&out.stdout).expect("mcp --schemas prints one JSON document")
}

#[test]
fn mcp_schemas_lists_every_registered_tool_with_valid_schemas() {
    let doc = schemas_document();
    let printed = doc["tools"].as_array().expect("the document has a tools array");
    let listed = Client::new().request("tools/list", json!({}))["result"]["tools"].clone();
    let listed = listed.as_array().expect("tools/list answers with tools");
    let names = |rows: &[Value]| rows.iter().filter_map(|t| t["name"].as_str().map(str::to_owned)).collect::<BTreeSet<_>>();
    assert_eq!(printed.len(), listed.len(), "one row for each registered tool");
    assert_eq!(names(printed), names(listed), "the same tools as tools/list");
    assert_eq!(printed, listed, "the same rows as tools/list");
    for t in printed {
        let name = t["name"].as_str().unwrap_or_default();
        assert!(t["description"].as_str().is_some_and(|d| !d.is_empty()), "{name} has a description");
        assert_eq!(t["inputSchema"]["type"], json!("object"), "{name}: the input schema is an object");
        if let Err(e) = check_schema(&t["inputSchema"], &format!("{name}.inputSchema")) {
            panic!("{e}");
        }
        if let Some(out) = t.get("outputSchema") {
            // MCP: structuredContent is a JSON object, so its schema is one.
            assert_eq!(out["type"], json!("object"), "{name}: the output schema is an object");
            if let Err(e) = check_schema(out, &format!("{name}.outputSchema")) {
                panic!("{e}");
            }
        }
    }
    for name in ["undo", "redo", "get_selection"] {
        let row = printed.iter().find(|t| t["name"] == json!(name)).expect("the tool is listed");
        assert!(row.get("outputSchema").is_some(), "{name} has a fixed answer and an output schema");
    }
}

#[test]
fn output_schemas_describe_the_real_answers() {
    let mut c = Client::new();
    let listed = c.request("tools/list", json!({}))["result"]["tools"].clone();
    let schema = |name: &str| {
        listed.as_array().and_then(|t| t.iter().find(|t| t["name"] == json!(name))).map(|t| t["outputSchema"].clone())
    };
    let check = |name: &str, answer: &Value| {
        let s = schema(name).filter(|s| s.is_object()).unwrap_or_else(|| panic!("{name} has an output schema"));
        if let Err(e) = conforms(&s, answer, name) {
            panic!("{e}");
        }
    };
    check("get_selection", &c.ok("get_selection", json!({})));
    c.ok("add_tool", json!({ "catalog": "EM-0400-2FL" }));
    check("undo", &c.ok("undo", json!({})));
    check("redo", &c.ok("redo", json!({})));
}

#[test]
fn live_document_tools_are_listed_with_schemas_and_refuse_headless_calls() {
    let mut c = Client::new();
    let rows = c.request("tools/list", json!({}))["result"]["tools"].clone();
    let rows = rows.as_array().expect("tool rows");
    for name in ["list_documents", "activate_document", "close_document"] {
        let row = rows.iter().find(|row| row["name"] == json!(name)).expect("document tool");
        assert_eq!(row["outputSchema"]["type"], json!("object"));
        assert!(row["description"].as_str().expect("description").contains("live"));
        let args = if name == "list_documents" { json!({}) } else { json!({ "id": 1 }) };
        assert!(c.refused(name, args).contains("live CamCraft window"));
    }
    assert_eq!(rows.iter().filter(|row| row["name"] == json!("list_documents")).count(), 1);
}
