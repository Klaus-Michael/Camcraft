//! The engine's result: the program and the evidence a reviewer needs.
//! Moved out of `engine.rs` to keep that file from growing (#5859).
//! Provenance: our own post engine output.

use super::super::js::Script;
use super::super::{line_ending, PostError};
use super::warn_info::Found;
use super::{LineInfo, PostWarning, TraceBlock};
use std::ops::Range;

/// Prefix placed on untrusted post script text surfaced in refusals and MCP responses.
pub const SCRIPT_MESSAGE_PREFIX: &str = "[script message] ";
/// Maximum byte length kept when surfacing untrusted script text.
pub const SCRIPT_TEXT_MAX_BYTES: usize = 512;

/// Strip control characters and bound length for untrusted script strings.
#[must_use]
pub fn sanitize_script_text(raw: &str) -> String {
    let mut clean = String::with_capacity(raw.len().min(SCRIPT_TEXT_MAX_BYTES));
    for c in raw.chars() {
        let ch = if matches!(c, '\n' | '\r' | '\t') {
            ' '
        } else if c.is_control() {
            continue;
        } else {
            c
        };
        if clean.len() + ch.len_utf8() > SCRIPT_TEXT_MAX_BYTES {
            clean.push_str("...");
            break;
        }
        clean.push(ch);
    }
    clean.trim().to_owned()
}

/// Mark, strip control chars from, and length-bound text that originated from a post script.
#[must_use]
pub fn format_script_text(raw: &str) -> String {
    let clean = sanitize_script_text(raw);
    if clean.starts_with(SCRIPT_MESSAGE_PREFIX) {
        clean
    } else {
        format!("{SCRIPT_MESSAGE_PREFIX}{clean}")
    }
}

impl PostError {
    /// The error for a refusal or a client: the text of a script error is
    /// marked, cleaned and bounded, as a `message()` is (#8341).
    #[must_use]
    pub fn shown(&self) -> String {
        match self {
            Self::Script(text) => format!("post script: {}", format_script_text(text)),
            other => other.to_string(),
        }
    }
}

/// Read `extension` from an already-loaded [`Script`] (`nc` when undeclared).
pub fn extension_from(s: &mut Script) -> Result<String, PostError> {
    Ok(s.string_global("extension")?.filter(|e| !e.is_empty()).unwrap_or_else(|| "nc".to_owned()))
}

/// The finished program plus the evidence a reviewer needs.
#[derive(Clone, Debug)]
pub struct PostOutput {
    /// The G-code, one line per entry, each ended by the script's
    /// `lineEnding` (`\n`, or `\r\n` for `"crlf"`, #1882).
    pub program: String,
    /// Program line -> stream record, the viewer's sync map (the
    /// record's index doubles as the move index for motion records).
    pub line_map: Vec<LineInfo>,
    /// Block-by-block trace: every record that wrote lines (and every
    /// motion record `onCommand` swallowed, which writes none - loss
    /// stays visible, never silent). Records that legitimately emit
    /// nothing (a `PARAM` a post only stores) are absent, so the
    /// trace reads as program, not as the stream echoed back.
    pub blocks: Vec<TraceBlock>,
    /// `WARN` records plus every `message()` the script logged - the
    /// validation gate's counted warnings, in file order.
    pub warnings: Vec<String>,
    /// Half-open index range inside [`PostOutput::warnings`] that came from script `message()`.
    pub script_warning_range: Range<usize>,
    /// #5859: each of `warnings`, in the same order, with the data its
    /// `WARN` record carried; a warning of the script or the engine has none.
    pub findings: Vec<PostWarning>,
    /// Diagnostics that do not block the post (#3596): the app shows
    /// them with the program. Never counted with `warnings`.
    pub notices: Vec<String>,
    /// Records the script swallowed by returning false from
    /// `onCommand` (a post filtering coolant-only records is legal;
    /// silent loss is not - so it is counted).
    pub swallowed: usize,
}

impl PostOutput {
    /// True when `warnings[index]` originated from a script `message()` call.
    #[must_use]
    pub fn is_script_warning(&self, index: usize) -> bool {
        self.script_warning_range.contains(&index)
    }

    /// Format `warnings[index]` safely for display/refusals, marking script messages.
    #[must_use]
    pub fn format_warning(&self, index: usize) -> String {
        let text = &self.warnings[index];
        if self.is_script_warning(index) {
            format_script_text(text)
        } else {
            text.clone()
        }
    }

    /// All [`PostOutput::warnings`] formatted with script messages marked and sanitized.
    #[must_use]
    pub fn formatted_warnings(&self) -> Vec<String> {
        (0..self.warnings.len()).map(|i| self.format_warning(i)).collect()
    }
}

pub(super) struct FinishTrace {
    pub(super) line_map: Vec<LineInfo>,
    pub(super) blocks: Vec<TraceBlock>,
    pub(super) notices: Vec<String>,
    pub(super) swallowed: usize,
    pub(super) found: Found,
}

pub(super) fn finish_output(
    mut s: Script,
    mut warnings: Vec<String>,
    upright: Option<String>,
    mount: Option<String>,
    fail_on_warning: bool,
    trace: FinishTrace,
) -> Result<PostOutput, PostError> {
    let FinishTrace { line_map, blocks, notices, swallowed, found } = trace;
    let eol = line_ending::read(&mut s)?;
    let (out, msgs) = s.drain()?;
    let script_start = warnings.len();
    warnings.extend(msgs);
    let script_warning_range = script_start..warnings.len();
    warnings.extend(upright);
    warnings.extend(mount);
    if fail_on_warning && !warnings.is_empty() {
        let shown: Vec<String> = (0..warnings.len())
            .map(|i| {
                if script_warning_range.contains(&i) {
                    format_script_text(&warnings[i])
                } else {
                    warnings[i].clone()
                }
            })
            .collect();
        return Err(PostError::Refused(shown.join("; ")));
    }
    let mut program = String::new();
    for l in &out {
        program.push_str(l);
        program.push_str(eol);
    }
    Ok(PostOutput {
        program,
        line_map,
        blocks,
        findings: found.findings(&warnings),
        warnings,
        script_warning_range,
        notices,
        swallowed,
    })
}
