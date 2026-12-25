//! What a person reads of a refused or warned post: one function for each place of
//! the window that shows such a text (the Post window, the Issues card, the toast,
//! the Details notice). The gate and the engine put their own words round the
//! reason; those stay in the text that MCP, scripts and the log get, and in the
//! folded "Gate report" of the Details notice.
//!
//! The mark of a script's message (#8383) stays: it says that the text is not
//! CamCraft's own.
//! Provenance: our own wording over our own gate and engine text.

use camcraft_app::post::engine::SCRIPT_MESSAGE_PREFIX;

/// The heads that the gates put before a reason: at its start and nowhere else.
const HEADS: [&str; 2] = ["Agie Wire EDM post blocked - ", "post blocked - "];
/// What stands right before the text of a script error (`PostError::shown`).
const ENGINE: &str = "post engine: post script: ";
/// The end of the line that counts swallowed records; a list can follow it.
const SWALLOWED: &str = "the program is incomplete and was not written; ";

/// `why` without the words of the gate and the engine: the "post blocked" head,
/// the count of the warnings, and the place and the call stack of a script error.
///
/// Nothing else goes. CamCraft's own part ends at the first script mark; a script
/// error is read only where that part ends with the engine's words, so no words in
/// a name or in a script's message can take a finding away. What stands after the
/// first mark is the script's and is not touched otherwise.
pub(crate) fn shop_text(why: &str) -> String {
    let (own, said) = why.split_at(why.find(SCRIPT_MESSAGE_PREFIX).unwrap_or(why.len()));
    let (own, said) = match own.strip_suffix(ENGINE) {
        Some(own) => (own, script_reason(said)),
        None => (own, said.into()),
    };
    format!("{}{said}", own_words(own, said.matches("; ").count())).trim().to_owned()
}

/// CamCraft's own part `own` without its head and its count. `more`: how many
/// more parts of the list stand after it.
fn own_words(own: &str, more: usize) -> String {
    let Some(body) = HEADS.iter().find_map(|head| own.strip_prefix(head)) else { return own.to_owned() };
    match count_in(body, more) {
        Some((from, to)) => format!("{}{}", &body[..from], &body[to..]),
        None => body.to_owned(),
    }
}

/// Where the count of the warnings stands in `body`: "3 warning(s): " or
/// "813 warning(s) in 6 group(s), ...: " (`post_refusal_groups::warning_list`), at
/// its start, after the name of a mount or an operation, or after the swallowed
/// records. A name can have such words too. So it is `None` when two places can be
/// the count, or when the list is shorter than the number: then all stays.
fn count_in(body: &str, more: usize) -> Option<(usize, usize)> {
    const WORD: &str = " warning(s)";
    let mut found = None;
    for (at, _) in body.match_indices(WORD) {
        let before = &body[..at];
        let from = before.trim_end_matches(|c: char| c.is_ascii_digit()).len();
        let after = &body[at + WORD.len()..];
        let Some(list) = after.strip_prefix(": ").or_else(|| groups_head(after)) else { continue };
        let Ok(count) = before[from..].parse::<usize>() else { continue };
        let place = from == 0 || body[..from].ends_with(": ") || body[..from].ends_with(SWALLOWED);
        let grouped = !after.starts_with(": ");
        if !place || (!grouped && list.matches("; ").count() + more + 1 < count) {
            continue;
        }
        if found.is_some() {
            return None;
        }
        found = Some((from, body.len() - list.len()));
    }
    found
}

/// `after` behind " in 6 group(s), the largest first (...): ", when it starts so.
fn groups_head(after: &str) -> Option<&str> {
    let rest = after.strip_prefix(" in ")?;
    let rest = rest.trim_start_matches(|c: char| c.is_ascii_digit());
    rest.strip_prefix(" group(s), the largest first (preview_post lists each warning, verify each finding): ")
}

/// The text of a script error without the word "Error", the script's place and its
/// call stack. The mark stays. The engine writes the stack behind the words, on one
/// line since #8341. Only the engine's own part goes (#8732): the first
/// `(<file>.cps:<line>:<column>)` that the end of the text or a stack line (a new line, or
/// four or more spaces and "at ") follows. The script's own words stay, also when they have such
/// brackets or such words in the middle of a sentence.
fn script_reason(why: &str) -> std::borrow::Cow<'_, str> {
    let said = why.strip_prefix(SCRIPT_MESSAGE_PREFIX).unwrap_or(why);
    let said = said.strip_prefix("Error: ").unwrap_or(said);
    let place = said.match_indices(" (").find_map(|(i, _)| {
        let open = &said[i + 2..];
        let close = open.find(')')?;
        let tail = &open[close + 1..];
        (is_place(&open[..close]) && ends_in_stack(tail)).then_some(i)
    });
    let place = place.or_else(|| cut_place(said));
    format!("{SCRIPT_MESSAGE_PREFIX}{}", said[..place.unwrap_or(said.len())].trim_end()).into()
}

/// The end of a text that `sanitize_script_text` cut at its limit.
const CUT: &str = "...";

/// What stands behind the engine's place: nothing, or the call stack. The engine's text
/// has no new line (`sanitize_script_text`), so a stack line is four or more spaces
/// (the line break and its indent), then `at <name> (<place>)`. A long text is cut anywhere:
/// then the stack ends with [`CUT`], also inside the word "at" or inside the spaces.
fn ends_in_stack(tail: &str) -> bool {
    let rest = tail.trim_start();
    let line = tail.len() - rest.len() >= 4;
    match rest.strip_suffix(CUT) {
        Some(left) => left.is_empty() || (line && (left.starts_with("at ") || "at".starts_with(left))),
        None => rest.is_empty() || (line && rest.starts_with("at ") && rest.ends_with(')')),
    }
}

/// Where the engine's place starts, when the text was cut inside it behind the file name:
/// ` (<file>.cps`, then a part of `:<line>:<column>`, then [`CUT`].
fn cut_place(said: &str) -> Option<usize> {
    let i = said.rfind(" (")?;
    let (file, numbers) = said[i + 2..].strip_suffix(CUT)?.split_once(".cps")?;
    let digits = |c: char| c.is_ascii_digit() || c == ':';
    (!file.is_empty() && !file.contains(')') && numbers.chars().all(digits)).then_some(i)
}

/// `<file>.cps:<line>:<column>`, as the engine writes a place.
fn is_place(s: &str) -> bool {
    let mut parts = s.rsplitn(3, ':');
    let digits = |p: Option<&str>| p.is_some_and(|d| !d.is_empty() && d.bytes().all(|b| b.is_ascii_digit()));
    digits(parts.next()) && digits(parts.next()) && parts.next().is_some_and(|f| f.ends_with(".cps") && f.len() > 4)
}

#[cfg(test)]
#[path = "words_tests.rs"]
mod tests;
