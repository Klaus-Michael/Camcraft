//! Import mode and summary report types for [`super::ImportTools`]
//! (#300, #889, #899); extracted from `tool_import` to keep each source
//! module focused and under 400 lines.

/// What an import does with a library tool whose name the document has.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ImportMode {
    /// Skip an identical tool, rename a different one (the original law).
    #[default]
    Add,
    /// Take the imported definition in place; add the unmatched.
    Update,
    /// Update, then remove document tools the library lacks (refused if used).
    Replace,
}

impl ImportMode {
    /// `add` / `update` / `replace`, case-blind, for scripts and MCP.
    pub fn parse(text: &str) -> Result<Self, String> {
        match text.trim().to_ascii_lowercase().as_str() {
            "add" => Ok(Self::Add),
            "update" => Ok(Self::Update),
            "replace" => Ok(Self::Replace),
            other => Err(format!("unknown import mode '{other}' (use add, update or replace)")),
        }
    }

    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Add => "add",
            Self::Update => "update",
            Self::Replace => "replace",
        }
    }
}

/// #7045: the tool number a library entry carried and the number it
/// landed with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NumberAssignment {
    /// Tool name in the document after the import.
    pub name: String,
    /// Number carried by the library file, if any.
    pub old_number: Option<u32>,
    /// Number assigned in the document.
    pub new_number: u32,
    /// `true` when the number changed from `old_number`.
    pub changed: bool,
}

/// What an import did with each library tool, for the status line.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ImportReport {
    /// Tools added under their own name.
    pub added: Vec<String>,
    /// `(library name, name it was added as)` for a name already taken.
    pub renamed: Vec<(String, String)>,
    /// Library names skipped: the document holds that exact tool already.
    pub skipped: Vec<String>,
    /// Update mode: tools that took the imported definition in place.
    pub updated: Vec<String>,
    /// Replace mode: tools that took the imported definition in place.
    pub replaced: Vec<String>,
    /// Replace mode: document tools the library lacked, removed.
    pub removed: Vec<String>,
    /// #889: tools that landed (added or changed) with their file's holder body.
    pub holders: usize,
    /// #889: bodies the file carried that the import left out (holders off).
    pub holders_left_out: usize,
    /// #3645: tool components the import added to the document (sorted).
    pub components_added: Vec<String>,
    /// #3645: tool components the document held already with the same
    /// content, which the imported stacks name (sorted).
    pub components_reused: Vec<String>,
    /// #7045: per-tool old-to-new number assignments for imported tools.
    pub numbers: Vec<NumberAssignment>,
}

fn list(names: &[String]) -> String {
    names.join(", ")
}

impl ImportReport {
    /// #7045: record the number `name` carried in the file and the number
    /// it has in the document after the import.
    pub(super) fn number(&mut self, name: &str, old_number: Option<u32>, new_number: u32) {
        let changed = old_number.is_some_and(|old| old != new_number);
        self.numbers.push(NumberAssignment { name: name.to_owned(), old_number, new_number, changed });
    }

    /// One line: "imported 3 tools; 1 renamed (A -> A (2)); 2 already in the document (B, C)".
    #[must_use]
    pub fn summary(&self) -> String {
        let n = self.added.len().saturating_add(self.renamed.len());
        let mut parts: Vec<String> = Vec::new();
        let in_place = self
            .updated
            .len()
            .saturating_add(self.replaced.len())
            .saturating_add(self.removed.len());
        if n > 0 || in_place == 0 {
            parts.push(format!("imported {n} tool{}", if n == 1 { "" } else { "s" }));
        }
        if !self.renamed.is_empty() {
            let l: Vec<String> = self.renamed.iter().map(|(a, b)| format!("{a} -> {b}")).collect();
            parts.push(format!("{} renamed ({})", self.renamed.len(), l.join(", ")));
        }
        for (what, names) in [
            ("updated", &self.updated),
            ("replaced", &self.replaced),
            ("removed", &self.removed),
        ] {
            if !names.is_empty() {
                parts.push(format!("{} {what} ({})", names.len(), list(names)));
            }
        }
        if !self.skipped.is_empty() {
            parts.push(format!("{} already in the document ({})", self.skipped.len(), list(&self.skipped)));
        }
        if self.holders > 0 {
            parts.push(format!(
                "{} with {} holder",
                self.holders,
                if self.holders == 1 { "its" } else { "their" }
            ));
        }
        if self.holders_left_out > 0 {
            let s = if self.holders_left_out == 1 { "" } else { "s" };
            parts.push(format!("{} holder{s} in the file not imported", self.holders_left_out));
        }
        if !self.components_added.is_empty() {
            let s = if self.components_added.len() == 1 { "" } else { "s" };
            parts.push(format!(
                "{} tool component{s} added ({})",
                self.components_added.len(),
                list(&self.components_added)
            ));
        }
        if !self.numbers.is_empty() {
            let l: Vec<String> = self
                .numbers
                .iter()
                .map(|a| {
                    let old = a.old_number.map_or_else(|| "-".into(), |n| format!("T{n}"));
                    let mark = if a.changed { " (changed)" } else { "" };
                    format!("{}: {old} -> T{}{mark}", a.name, a.new_number)
                })
                .collect();
            parts.push(format!("numbers ({})", l.join(", ")));
        }
        parts.join("; ")
    }
}
