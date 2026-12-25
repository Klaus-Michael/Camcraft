//! The citation a finding prints in the fold-in crate (CamCraftLabs#91, owner scope
//! 2026-12-06): `<document> <edition> p.<printed_page or page>`. Mirrors the Labs
//! crate's `tests/citation.rs`; the edition is left out when the rule names none,
//! the printed page when the rule knows none. Folded in from CamCraftLabs
//! crates/camcraft-nclint (#6873).

use std::sync::atomic::{AtomicUsize, Ordering};

use camcraft_nclint::{Finding, RuleSet, lint};

static SEQ: AtomicUsize = AtomicUsize::new(0);

fn findings_with(source: &str) -> Vec<Finding> {
    let text = format!(
        r#"{{"control":"demo","title":"Demo","rule":[{{"id":"DEMO-01","fact":"Demo fact.","source":{source},"kind":"max_per_block","letter":"G","max":0}}]}}"#
    );
    let n = SEQ.fetch_add(1, Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!(
        "camcraft-nclint-citation-{}-{n}.json",
        std::process::id()
    ));
    std::fs::write(&path, &text).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let set = RuleSet::load(&path).unwrap_or_else(|e| panic!("{e}"));
    let out = lint("G1 X1 Y1\n", &set);
    std::fs::remove_file(&path).ok();
    out
}

#[test]
fn citation_is_document_edition_and_printed_page() {
    let f = findings_with(
        r#"{"doc":"Demo manual 96-1234","edition":"Rev C","page":12,"printed_page":14}"#,
    );
    assert_eq!(f.len(), 1, "the seeded rule must fire");
    assert_eq!(f[0].source, "Demo manual 96-1234 Rev C p.14");
    // The doc and the PDF page stay as they are; only the printed form changes.
    assert_eq!(f[0].doc, "Demo manual 96-1234");
    assert_eq!(f[0].page, 12);
}

#[test]
fn citation_drops_unknown_edition_and_falls_back_to_page() {
    let f = findings_with(r#"{"doc":"Demo manual 96-1234","page":12}"#);
    assert_eq!(f[0].source, "Demo manual 96-1234 p.12");
    let f = findings_with(r#"{"doc":"Demo manual 96-1234","edition":"Rev C","page":12}"#);
    assert_eq!(f[0].source, "Demo manual 96-1234 Rev C p.12");
}
