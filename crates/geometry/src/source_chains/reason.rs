//! The few-word reasons of a lost chain pick, for the re-import report (#4215).
//!
//! Provenance: our own design (#4215), moved out of `source_chains.rs`.

use super::ChainLost;

impl ChainLost {
    /// The reason in a few words, for the re-import report.
    #[must_use]
    pub fn reason(&self) -> String {
        match self {
            ChainLost::NotPickable => {
                "it ran along the mesh's own triangles, not a model edge".into()
            }
            ChainLost::Unnamed => "part of it does not lie between two named faces".into(),
            ChainLost::InsideFace => "part of it lies inside one SolidCraft face".into(),
            ChainLost::Unverified(name) => format!("SolidCraft did not verify the name '{name}'"),
            ChainLost::NameTwice => "two of the faces it joins have the same name".into(),
            ChainLost::TwinNames => "another edge joined the same faces".into(),
            ChainLost::NoMatch => "no edge joins these faces now".into(),
            ChainLost::Many(n) => format!("{n} edges join these faces now"),
            ChainLost::ClosedChanged => {
                "the edge that joins these faces changed between open and closed".into()
            }
            ChainLost::UnitChanged => {
                "the edge that joins these faces was joined to its neighbours or split from them"
                    .into()
            }
            ChainLost::NotNew => "the edge that joins these faces was in the model before".into(),
            ChainLost::Shared => {
                "the edge that joins these faces also carries another edge's names".into()
            }
            ChainLost::NewUnverified => "SolidCraft did not verify a name of the new edge".into(),
        }
    }
}
