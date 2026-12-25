//! #8342: a `units` value of a tool library that is not text is refused by
//! name; it is never read as mm. Absent, null and `"mm"` read as before.
//!
//! Gate map (#8342): covers camcraft_app::tool_library.
//!
//! Provenance: our own tests over our own format. A submodule of the
//! `tool_library` suite (#3187).

use super::*;

fn library(units: &str) -> String {
    format!(r#"{{"format":"camcraft-tools","version":1,"units":{units},"tools":[]}}"#)
}

#[test]
fn a_units_value_that_is_not_text_refuses_by_name() {
    for units in ["25.4", r#"{"length":"inch"}"#, r#"["inch"]"#, "true"] {
        let err = parse_tool_library(&library(units)).expect_err(units);
        assert!(err.contains(&format!("units {units} ")), "{units} -> {err}");
    }
    let word = parse_tool_library(&library(r#""inch""#)).expect_err("inch");
    assert!(word.contains("units 'inch'"), "{word}");
    // The mm forms pass the units check (this empty library then refuses for its tools).
    for units in ["null", r#""mm""#] {
        let err = parse_tool_library(&library(units)).expect_err(units);
        assert!(!err.contains("units"), "{units} -> {err}");
    }
}
