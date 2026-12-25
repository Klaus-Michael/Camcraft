//! The quick tier's rule for the commands and the post gate of `camcraft-app` (#8915): they are the
//! rules that each app suite and the UI lib tests go through. A Gate map names what a suite is about,
//! not each rule that its documents pass, so a changed rule turned suites red that no map named.
//! Provenance: our own build law (AGENTS.md "Test the change, not everything"); the red main #8897
//! (from #8726); the `Maintainer:` line on #8915.

use std::path::Path;

use super::Picks;
use crate::scan;

/// Below these paths a file of `crates/app/src/` holds a rule that each document passes.
const RULES: [&str; 3] = ["crates/app/src/commands/", "crates/app/src/posting", "crates/app/src/post_"];

/// Selects each suite of `camcraft-app` whole, its lib tests and the UI lib tests, when the diff touches
/// one of [`RULES`]. A suite that has a reason of its own keeps it.
pub(super) fn map(root: &Path, changed: &[String], p: &mut Picks) {
    let Some(hit) = changed.iter().find(|f| RULES.iter().any(|r| f.starts_with(r))) else { return };
    p.libs.insert("app".into());
    if root.join("crates/ui/src/lib.rs").is_file() {
        p.libs.insert("ui".into());
    }
    for bin in scan::binaries(root, "app") {
        let key = format!("app:{bin}");
        p.why.entry(key.clone()).or_insert_with(|| format!("{hit} holds a rule of each document (#8915)"));
        p.whole.insert(key);
    }
}

#[cfg(test)]
#[path = "quick_app_rules_tests.rs"]
mod tests;
