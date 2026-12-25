//! The warning list of a blocked post (#6126). A short list stays as the
//! engine gave it, one line per warning; the refusal window groups it. A
//! list longer than [`LIST_MAX`] is grouped here, by operation and finding
//! with the move index taken out, the largest group first, so that the
//! status line and the MCP error stay short. Every warning stays counted:
//! the group counts add up to the total, and the groups that do not fit
//! are named with their count. The post stays blocked in both forms.
//! Provenance: our own wording over the post engine's warning lines.

use crate::posting::Refusal;

/// The longest warning list, in bytes, that a refusal gives line by line.
/// A grouped list is cut at the same length (the first group always shows).
pub const LIST_MAX: usize = 8 * 1024;

/// How many move ranges one group names before it gives only their count.
const RANGES_SHOWN: usize = 6;

/// The text after `post blocked - ` (and a file or mount label) for these
/// warnings: `N warning(s): a; b; c` while it fits [`LIST_MAX`], else
/// `N warning(s) in G group(s), ...: <group>; <group>; ...`.
pub fn warning_list(warnings: &[String]) -> String {
    let count = warnings.len();
    let full = warnings.join("; ");
    if full.len() <= LIST_MAX {
        return format!("{count} warning(s): {full}");
    }
    let groups = groups(warnings);
    let mut shown = String::new();
    let mut rest = (0usize, 0usize);
    for group in &groups {
        let label = group.label();
        if rest.0 > 0 || (!shown.is_empty() && shown.len() + 2 + label.len() > LIST_MAX) {
            rest = (rest.0 + 1, rest.1 + group.findings);
            continue;
        }
        if !shown.is_empty() {
            shown.push_str("; ");
        }
        shown.push_str(&label);
    }
    if rest.0 > 0 {
        let (more, findings) = rest;
        shown.push_str(&format!("; and {more} more group(s) with {findings} warning(s)"));
    }
    format!(
        "{count} warning(s) in {} group(s), the largest first (preview_post lists each warning, verify each finding): {shown}",
        groups.len()
    )
}

/// One kind of warning on one operation: the line around its move index,
/// or the whole line when it names no move.
struct Group<'a> {
    first: &'a str,
    around: Option<(&'a str, &'a str)>,
    moves: Vec<usize>,
    findings: usize,
}

fn groups(warnings: &[String]) -> Vec<Group<'_>> {
    let mut groups: Vec<Group<'_>> = Vec::new();
    for line in warnings {
        let split = move_index(line);
        // #6716: a ShankHit's named tail (its spot and cause) measures
        // where this instance struck; it leaves the key so the moves of
        // one cause group together.
        let around = split.map(|(before, _, after)| (before, finding_core(after)));
        let found = groups.iter().position(|g| match (g.around, around) {
            (Some(a), Some(b)) => a == b,
            (None, None) => g.first == line.as_str(),
            _ => false,
        });
        let index = found.unwrap_or_else(|| {
            groups.push(Group { first: line, around, moves: Vec::new(), findings: 0 });
            groups.len() - 1
        });
        let group = &mut groups[index];
        group.findings += 1;
        if let Some((_, at, _)) = split {
            group.moves.push(at);
        }
    }
    // Stable: equal counts keep the order in which the post named them.
    groups.sort_by_key(|group| std::cmp::Reverse(group.findings));
    groups
}

/// `line` split at its first `move <index>`: the text up to `move`, the
/// index, and the text after the digits. `moves 3 and 5` is not one move.
fn move_index(line: &str) -> Option<(&str, usize, &str)> {
    let mut from = 0;
    while let Some(found) = line[from..].find("move ") {
        let start = from + found;
        let digits_at = start + "move ".len();
        let digits = line[digits_at..].bytes().take_while(u8::is_ascii_digit).count();
        let word_start = line[..start].chars().next_back().is_none_or(|c| !c.is_alphanumeric());
        if digits > 0 && word_start {
            let end = digits_at + digits;
            if let Ok(at) = line[digits_at..end].parse::<usize>() {
                return Some((&line[..start], at, &line[end..]));
            }
        }
        from = digits_at;
    }
    None
}

/// #6716: the ShankHit finding's named tail - the spot (` at X.. Y.. Z..`)
/// and the cause after it - measures where this instance struck; it is not
/// part of the finding's identity. Cut it from the grouping key at the
/// point's own ` at X` marker (followed by a coordinate digit or sign - the
/// one place a warning text renders it, the ShankHit spot), so the moves of
/// one cause group together. The verify report, the pane and the refusal
/// summary carry the name; this list stays the compact summary it is.
fn finding_core(after: &str) -> &str {
    let mut from = 0;
    while let Some(p) = after[from..].find(" at X") {
        let at = from + p + " at X".len();
        if after[at..].starts_with(|c: char| c.is_ascii_digit() || c == '-') {
            return &after[..from + p];
        }
        from = at;
    }
    after
}

impl Group<'_> {
    fn label(&self) -> String {
        if self.findings == 1 {
            return self.first.to_owned();
        }
        let Some((before, after)) = self.around else {
            return format!("{} ({} times)", self.first, self.findings);
        };
        let mut moves = self.moves.clone();
        moves.sort_unstable();
        moves.dedup();
        let count = if moves.len() == self.findings {
            format!("{} moves", moves.len())
        } else {
            format!("{} move(s), {} findings", moves.len(), self.findings)
        };
        let word = if moves.len() == 1 { "move" } else { "moves" };
        format!("{before}{word} {}{after} ({count})", ranges(&moves))
    }
}

/// The refusal for a run in which `onCommand` swallowed `n` records
/// (#7820). It states the count and lists each other warning of the
/// run (a `message()` of the post, a `WARN` record), so the reason the
/// post gave is not lost.
pub(crate) fn block_swallowed(scope: &str, out: &crate::post::engine::PostOutput) -> String {
    let where_ = if scope.is_empty() { String::new() } else { format!("{scope}: ") };
    let reasons: Vec<String> = (0..out.warnings.len())
        .filter(|&i| !crate::post::swallow::is_swallowed_warning(&out.warnings[i]))
        .map(|i| out.format_warning(i))
        .collect();
    let rest = if reasons.is_empty() {
        String::new()
    } else {
        format!("; {}", warning_list(&reasons))
    };
    format!(
        "post blocked - {where_}onCommand swallowed {} record(s): the program is incomplete and was not written{rest}",
        out.swallowed
    )
}

/// Run the post engine. A swallowed record refuses before a program is
/// returned (#7820). `scope` is a mount or operation name, or empty for
/// the one-file post.
pub(crate) fn run_refusing_swallowed<'a>(
    scope: &str,
    cps: &str,
    mch: &serde_json::Value,
    stream: impl Into<crate::post::engine::Stream<'a>>,
    options: &serde_json::Value,
    id: &crate::post::ProgramId,
) -> Result<crate::post::engine::PostOutput, Refusal> {
    let prefix = if scope.is_empty() { String::new() } else { format!("{scope}: ") };
    let out = crate::post::engine::run_program_with(cps, mch, stream, options, id)
        .map_err(|e| format!("{prefix}post engine: {}", e.shown()))?;
    if out.swallowed > 0 {
        return Err(Refusal::by_swallowed(scope, &out));
    }
    Ok(out)
}

fn ranges(moves: &[usize]) -> String {
    let runs: Vec<String> = moves
        .chunk_by(|a, b| a.checked_add(1) == Some(*b))
        .map(|run| match run {
            [one] => one.to_string(),
            [start, .., end] => format!("{start}-{end}"),
            [] => String::new(),
        })
        .collect();
    if runs.len() <= RANGES_SHOWN {
        return runs.join(", ");
    }
    format!("{} and {} more range(s)", runs[..RANGES_SHOWN].join(", "), runs.len() - RANGES_SHOWN)
}
