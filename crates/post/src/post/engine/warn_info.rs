//! A post warning as data next to its text (#5859): the operation, the
//! kind of verify finding, the move, and whether it holds the post. The
//! data rides the `WARN` record in memory only; the CL text keeps
//! `WARN <text>` (docs/CNC-INTERMEDIATE.md). A warning that a post script
//! or the engine writes has no data: its text is all there is.
//! Provenance: our own post engine records; nothing from vendor posts.

use super::super::cnc::{self, CncError, Record};
use serde_json::{json, Value};

/// The data of one warning, in the terms of the verify tool's findings.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WarnInfo {
    /// The operation key, as the warning text names it.
    pub op: String,
    /// The stable kind name of the finding (`verify::kind_and_move`).
    pub kind: &'static str,
    /// The move index in the operation's toolpath; `None` for a finding
    /// of the whole program.
    pub at: Option<usize>,
    /// The finding's own blocking state (`Warning::blocks_post`).
    pub blocks_post: bool,
    /// The whole finding as the app's own verdict writes itself (its
    /// project-file form), for a reader that groups findings by what they
    /// measured. This crate and [`PostWarning::to_json`] do not read it.
    pub finding: Value,
}

/// One warning of a post: the text that the refusal shows, and its data
/// when the stream carried it (`None`: a script's or the engine's text).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PostWarning {
    pub text: String,
    pub info: Option<WarnInfo>,
}

impl PostWarning {
    /// A warning with its data.
    #[must_use]
    pub fn found(text: String, info: WarnInfo) -> Self {
        Self { text, info: Some(info) }
    }

    /// The `WARN` record that carries this warning in the stream.
    #[must_use]
    pub fn record(&self) -> Record {
        Record::Warn { text: self.text.clone(), info: self.info.clone() }
    }

    /// The shape of the verify tool's findings: `op`, `move`, `kind`,
    /// `message`, `blocks_post`. A warning without data has no op, move
    /// or kind; it holds the post, as each warning of the engine does.
    #[must_use]
    pub fn to_json(&self) -> Value {
        match &self.info {
            Some(i) => json!({ "op": i.op, "move": i.at, "kind": i.kind, "message": self.text, "blocks_post": i.blocks_post }),
            None => json!({ "op": null, "move": null, "kind": null, "message": self.text, "blocks_post": true }),
        }
    }
}

/// A warning with no data: the text is all there is.
impl From<String> for PostWarning {
    fn from(text: String) -> Self {
        Self { text, info: None }
    }
}

impl From<&str> for PostWarning {
    fn from(text: &str) -> Self {
        Self::from(text.to_owned())
    }
}

impl Record {
    /// A `WARN` record with no data.
    #[must_use]
    pub fn warn(text: impl Into<String>) -> Self {
        Record::Warn { text: text.into(), info: None }
    }
}

/// The stream that the engine posts: the CL text, or the records that the
/// app made. Records are read exactly as their CL text reads (the same
/// rounding), and each `WARN` record keeps its data.
#[derive(Clone, Copy, Debug)]
pub enum Stream<'a> {
    Text(&'a str),
    Records(&'a [Record]),
}

impl<'a> From<&'a str> for Stream<'a> {
    fn from(text: &'a str) -> Self {
        Stream::Text(text)
    }
}

impl<'a> From<&'a String> for Stream<'a> {
    fn from(text: &'a String) -> Self {
        Stream::Text(text)
    }
}

impl<'a> From<&'a [Record]> for Stream<'a> {
    fn from(records: &'a [Record]) -> Self {
        Stream::Records(records)
    }
}

impl<'a> From<&'a Vec<Record>> for Stream<'a> {
    fn from(records: &'a Vec<Record>) -> Self {
        Stream::Records(records)
    }
}

impl Stream<'_> {
    /// The records the engine reads. Records go through their CL text, so
    /// the program is the one the text posts; then the `n`-th `WARN` record
    /// read gets the data of the `n`-th `WARN` record given. The text
    /// writes one `WARN` line for each `WARN` record, in order. If the
    /// counts differ, no record gets data: each warning still holds the
    /// post by its text. A record whose text field holds a control character
    /// is refused (#7999).
    pub(in crate::post) fn records(self) -> Result<Vec<Record>, CncError> {
        match self {
            Stream::Text(text) => cnc::parse(text),
            Stream::Records(given) => {
                let mut read = cnc::parse(&super::super::cnc_line::text(given)?)?;
                let data: Vec<&Option<WarnInfo>> = given.iter().filter_map(warn_info).collect();
                let mut slots: Vec<&mut Option<WarnInfo>> = read.iter_mut().filter_map(warn_info_mut).collect();
                if slots.len() == data.len() {
                    for (slot, info) in slots.iter_mut().zip(data) {
                        (*slot).clone_from(info);
                    }
                }
                Ok(read)
            }
        }
    }
}

fn warn_info(r: &Record) -> Option<&Option<WarnInfo>> {
    match r {
        Record::Warn { info, .. } => Some(info),
        _ => None,
    }
}

fn warn_info_mut(r: &mut Record) -> Option<&mut Option<WarnInfo>> {
    match r {
        Record::Warn { info, .. } => Some(info),
        _ => None,
    }
}

/// The data of the engine's warnings, by their index in its list.
#[derive(Default)]
pub(in crate::post) struct Found(Vec<(usize, WarnInfo)>);

impl Found {
    /// Count the warning `text` as the engine does, and keep its data.
    pub(in crate::post) fn push(&mut self, warnings: &mut Vec<String>, text: &str, info: Option<&WarnInfo>) {
        if let Some(info) = info {
            self.0.push((warnings.len(), info.clone()));
        }
        warnings.push(text.to_owned());
    }

    /// Each warning of the engine's final list, with its data.
    pub(in crate::post) fn findings(self, warnings: &[String]) -> Vec<PostWarning> {
        let mut data = self.0.into_iter().peekable();
        warnings
            .iter()
            .enumerate()
            .map(|(k, text)| PostWarning { text: text.clone(), info: data.next_if(|(i, _)| *i == k).map(|(_, info)| info) })
            .collect()
    }
}
