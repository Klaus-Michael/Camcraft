//! Pins of the EXAMPLE condition notice (#3596): each operation names its
//! own EXAMPLE rows, and only those. Provenance: our own synthetic streams.
use super::*;
use crate::post::cnc;
use serde_json::json;

fn machine() -> Value {
    json!({ "edm": { "conditions": [
        { "id": "C110", "notes": "EXAMPLE - invented" },
        { "id": "C210", "notes": "my own row" },
        { "id": "S31", "notes": " example skim" }
    ] } })
}

fn section(op: &str, rough: &str, skim: Option<&str>) -> String {
    let skim = skim.map(|s| format!("PARAM EdmCondition {s}\n")).unwrap_or_default();
    format!("PARAM OperationName {op}\nPARAM EdmCondition {rough}\nSECTION\n{skim}ENDSECTION\n")
}

fn of(stream: &str, mch: &Value) -> Vec<String> {
    notices(&cnc::parse(stream).expect("the stream parses"), mch)
}

/// Each section's rows are named by that section's operation: the rough's
/// condition rides before SECTION, the skim's inside it.
#[test]
fn each_operation_names_its_own_example_rows() {
    let stream = [section("Die1", "C110", None), section("Die2", "C210", None), section("Die3", "C210", Some("S31"))].concat();
    let got = of(&stream, &machine());
    let heads: Vec<&str> = got.iter().map(|n| n.split(" of the machine file").next().unwrap_or_default()).collect();
    assert_eq!(heads, ["operation Die1: uses EXAMPLE condition C110", "operation Die3: uses EXAMPLE condition S31"], "{got:?}");
}

/// No table, an id the table does not hold, and a row selected twice by
/// one operation: no notice, no notice, one notice.
#[test]
fn no_table_and_unknown_ids_give_none_and_a_repeat_gives_one() {
    assert!(of(&section("Die1", "C110", None), &json!({})).is_empty());
    assert!(of(&section("Die1", "C999", None), &machine()).is_empty());
    assert_eq!(of(&section("Die1", "C110", Some("C110")), &machine()).len(), 1);
}
