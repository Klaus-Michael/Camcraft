//! The Browser's row data (#5952, moved out of `painted`): what each row
//! says and what it is. The rows are pure data; the SolidCraft kit's
//! `browser::Browser` draws them (`browser_kit`), so the tree's shape and
//! words stay testable without a harness.
//! Provenance: our own tree model (issue #343, the maintainer's node list).

use super::icons::Icon;
use super::tree_state::RowState;

/// One browser row: what it says, what it is, how it must read.
pub struct Row {
    pub label: String,
    /// Dim text after the name: tool sizes, warnings, the fixture marker.
    pub suffix: String,
    pub kind: Kind,
    /// The bundled glyph for this row; `None` for section headers and the
    /// placeholder rows.
    pub icon: Option<Icon>,
    /// The state of an operation (#5498) or a missing machine: the word,
    /// its weight and the hover reason.
    pub state: Option<RowState>,
    /// #6955: the words of a generation in work for this operation
    /// ("42 %", "busy", "wait"). They take the place of
    /// the state word and bring a Cancel action.
    pub live: Option<String>,
    /// #8179: a word where the row has no state word (a refused row) and
    /// no generation is in work: "V2" on an operation whose path V2
    /// planned. A stale or blocked row keeps its word.
    pub mark: Option<&'static str>,
    /// Selection band: the world's selection mirrored, never a local flag.
    pub selected: bool,
    pub hidden: bool,
    /// Indent level (sections 0, children 1).
    pub depth: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Section,
    /// A browser parent; true is open.
    Parent(bool),
    Model,
    /// A persistent model group; true means its member rows are shown.
    ModelGroup(bool),
    /// A model wearing the fixture marker (M3.2 B): the vise row, not
    /// the part row - same hideability, different noun.
    Fixture,
    Stock,
    Wcs,
    Op,
    /// A setup node (#343): its radio, filled when it is the active setup.
    Setup(bool),
}

/// Rows whose viewport visibility the user can toggle get the eye.
pub(crate) fn has_eye(kind: Kind) -> bool {
    matches!(kind, Kind::Model | Kind::ModelGroup(_) | Kind::Fixture | Kind::Stock | Kind::Wcs | Kind::Op | Kind::Setup(_))
}
