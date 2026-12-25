//! The one rule for the characters of a tool name (#8000), and of a setup
//! or an operation name (#8065), for each door that such a name enters by:
//! the add, the rename, the create, the paste, a library or a machine table
//! import, and the project load. A name reaches the post as the text of one
//! record, so a line break in it would add records.
//! Provenance: our own naming law; the rule and the words are those of the
//! tool rename (#4370).

/// What a name names: the word the refusal says for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Named {
    Tool,
    Setup,
    Operation,
}

/// Whether `name` has a character that no name can have: a control character
/// (Unicode Cc: a line break, a tab, a bell), or U+2028 LINE SEPARATOR or
/// U+2029 PARAGRAPH SEPARATOR, which end a line too (#8065).
#[must_use]
pub fn has_refused_character(name: &str) -> bool {
    name.chars().any(|c| c.is_control() || matches!(c, '\u{2028}' | '\u{2029}'))
}

/// Why `name` cannot be the name of a `what`: it
/// [`has_refused_character`]. The text calls each one a control character and
/// shows the name with it escaped. `None` when the name has none.
#[must_use]
pub fn refusal_of(what: Named, name: &str) -> Option<String> {
    let word = match what {
        Named::Tool => "tool",
        Named::Setup => "setup",
        Named::Operation => "operation",
    };
    has_refused_character(name)
        .then(|| format!("{word} name '{}' has a control character", name.escape_debug()))
}

/// Why a stored entity cannot have the name `name`: no name, or the
/// [`refusal_of`] with what to change in the file.
#[must_use]
pub fn stored_refusal_of(what: Named, name: &str) -> Option<String> {
    let (unnamed, places) = match what {
        Named::Tool => ("a tool entity must be named", "in the tool and in each operation that uses it"),
        Named::Setup => ("a setup entity must be named", "in the setup and in each place that names it"),
        Named::Operation => ("an operation entity must be named", "in the operation and in each place that names it"),
    };
    if name.is_empty() {
        return Some(unnamed.into());
    }
    refusal_of(what, name).map(|why| format!("{why}: remove it from the name, {places}"))
}

/// The [`refusal_of`] a tool name.
#[must_use]
pub fn refusal(name: &str) -> Option<String> {
    refusal_of(Named::Tool, name)
}

/// The [`stored_refusal_of`] a tool entity.
#[must_use]
pub fn stored_refusal(name: &str) -> Option<String> {
    stored_refusal_of(Named::Tool, name)
}
