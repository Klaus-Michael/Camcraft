//! #6571: the post library's entries, typed: one entry for each shipped post
//! whose file is in the post folder, for each other `.cps` file of that
//! folder and for each post of this session. An entry is made from the same
//! row that the MCP tool `list_posts` serialises (`post_store::builtin_row`,
//! `post_store::user_row`), so the page and the tool state one truth. A post
//! that does not load is an entry with a `problem` and no guessed facts.
//! Reading an entry runs its script's manifest: callers keep the list and
//! build it again only after a re-scan. The types and the row reader are
//! pure post-domain values; the list itself is built in app
//! (`post_store::library`), which holds the shipped-post registry.
//! Provenance: our own view over the manifest row; no HSMWorks material involved.

use std::path::PathBuf;

use serde_json::Value;

use crate::machine::Kind;

/// Where a post comes from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PostSource {
    /// A shipped post, by its registry name.
    Builtin,
    /// A `.cps` file of the post folder, or one the person loaded.
    File(PathBuf),
    /// A post that only this session holds (a browser pick or drop).
    Session,
}

/// One declared option of a post, as its manifest states it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PostOption {
    pub title: String,
    pub key: String,
    pub description: String,
}

/// One post of the library.
#[derive(Clone, Debug, PartialEq)]
pub struct PostEntry {
    /// What a document names: the registry name, or the file path as
    /// `PostRef::File` and the preferences keep it.
    pub id: String,
    /// What the list shows: the registry name, or the file label.
    pub name: String,
    pub source: PostSource,
    /// The machine kinds that the manifest states; `None`: it states none
    /// (a user script is then judged by its dialect at post time).
    pub serves: Option<Vec<String>>,
    pub extension: String,
    pub units: String,
    pub description: String,
    pub options: Vec<PostOption>,
    /// Why the script did not load, if it did not.
    pub problem: Option<String>,
}

impl PostEntry {
    /// Whether the entry states that it serves `kind`. `None`: it does not
    /// say, and nothing here guesses. A shipped post is judged by the
    /// registry rule that the caller passes in (`posting::post_serves`).
    #[must_use]
    pub fn serves_kind(&self, kind: Kind, builtin_serves: impl Fn(&str, Kind) -> bool) -> Option<bool> {
        match (&self.source, &self.serves) {
            (PostSource::Builtin, _) => Some(builtin_serves(&self.id, kind)),
            (_, Some(kinds)) => Some(kinds.iter().any(|k| k == kind.word())),
            (_, None) => None,
        }
    }

    /// The entry of a manifest row (`post_store::builtin_row` / `user_row` in app).
    #[must_use]
    pub fn from_row(row: &Value, id: String, name: String, source: PostSource) -> Self {
        let text = |k: &str| row.get(k).and_then(Value::as_str).unwrap_or_default().to_owned();
        let serves = row.get("serves").and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_str).map(str::to_owned).collect());
        let options = row
            .get("options")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .map(|o| {
                        let s = |k: &str| o.get(k).and_then(Value::as_str).unwrap_or_default().to_owned();
                        PostOption { title: s("title"), key: s("key"), description: s("description") }
                    })
                    .collect()
            })
            .unwrap_or_default();
        let problem = match row.get("problem") {
            Some(Value::String(s)) => Some(s.clone()),
            _ => row.get("serves").and_then(|s| s.get("problem")).and_then(Value::as_str).map(str::to_owned),
        };
        Self { id, name, source, serves, extension: text("extension"), units: text("program_units"), description: text("description"), options, problem }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_row_that_does_not_load_is_an_entry_with_its_reason_and_no_facts() {
        let e = PostEntry::from_row(&json!({ "problem": "no manifest", "file": "x.cps" }), "x".into(), "x".into(), PostSource::Session);
        assert_eq!(e.problem.as_deref(), Some("no manifest"));
        assert!((e.extension.as_str(), e.units.as_str(), e.description.as_str()) == ("", "", "") && e.options.is_empty() && e.serves.is_none());
        let bad = PostEntry::from_row(&json!({ "serves": { "problem": "dialect unreadable" } }), "y".into(), "y".into(), PostSource::Session);
        assert_eq!(bad.problem.as_deref(), Some("dialect unreadable"), "a refused dialect is a refusal too");
    }

    #[test]
    fn a_user_script_that_states_no_kind_serves_none_and_says_nothing() {
        let e = PostEntry::from_row(&json!({ "extension": ".nc" }), "a.cps".into(), "a.cps".into(), PostSource::File("a.cps".into()));
        assert_eq!(e.serves_kind(Kind::Mill, |_, _| false), None);
        let mill = Kind::Mill;
        let s = PostEntry::from_row(&json!({ "serves": [mill.word()] }), "a.cps".into(), "a.cps".into(), PostSource::File("a.cps".into()));
        assert_eq!(s.serves_kind(mill, |_, _| false), Some(true));
        assert_eq!(s.serves_kind(Kind::Lathe, |_, _| false), Some(false));
    }
}
