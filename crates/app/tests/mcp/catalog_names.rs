//! The catalog and job tool-name reads, moved verbatim out of `mcp.rs` (the 400-line
//! law).
//!
//! Provenance: our own test fixture; no vendor material.

use super::*;

/// The first two catalog names, read through the server itself.
pub(super) fn two_catalog_tools(c: &mut Client) -> (String, String) {
    let cat = c.ok("list_tool_catalog", json!({}));
    let names: Vec<String> =
        cat["tools"].as_array().map(|t| t.iter().filter_map(|t| t["name"].as_str().map(str::to_owned)).collect()).unwrap_or_default();
    assert!(names.len() >= 2, "the catalog has at least two tools: {cat}");
    (names[0].clone(), names[1].clone())
}

pub(super) fn job_tool_names(c: &mut Client) -> Vec<String> {
    let job = c.ok("get_job", json!({}));
    job["tools"].as_array().map(|t| t.iter().filter_map(|t| t["name"].as_str().map(str::to_owned)).collect()).unwrap_or_default()
}
