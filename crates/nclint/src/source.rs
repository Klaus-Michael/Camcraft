//! The rule's source citation: `<document> <edition> p.<printed_page or page>`, the
//! form a finding prints (CamCraftLabs#91, owner scope 2026-12-06). Our own design;
//! moved out of `rules` to keep that file under the AGENTS.md line limit.
//! Folded in from CamCraftLabs crates/camcraft-nclint (#6873).

use serde::Deserialize;

/// Where the fact comes from.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Source {
    /// Manual document number.
    pub doc: String,
    /// PDF page of the manual.
    pub page: u32,
    /// Edition or revision of the manual, when the rule knows it.
    #[serde(default)]
    pub edition: Option<String>,
    /// The page number printed on the cited page, when it differs from `page`.
    #[serde(default)]
    pub printed_page: Option<u32>,
}

impl Source {
    /// The citation as `<document> <edition> p.<printed_page or page>`, the form a
    /// finding prints (CamCraftLabs#2, owner scope 2026-12-06). The edition is left
    /// out when the rule does not name one.
    pub fn citation(&self) -> String {
        match &self.edition {
            Some(e) => format!(
                "{} {e} p.{}",
                self.doc,
                self.printed_page.unwrap_or(self.page)
            ),
            None => format!("{} p.{}", self.doc, self.printed_page.unwrap_or(self.page)),
        }
    }
}
