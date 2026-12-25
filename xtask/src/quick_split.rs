//! The rows of the steps of one grouped quick process (#7764): each step gets its own tests, failure
//! blocks and result line from the group log, and is green only when libtest's result line agrees.
//! Provenance: our own build law (AGENTS.md "Three gate tiers"); libtest's pretty output format
//! (`test <name> ... ok|FAILED|ignored`, `test result: ...`, the `failures:` blocks).

use crate::roots::PREFIX;

/// One planned step's share of a group's run: its row and the text of its own log.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Part {
    pub ok: bool,
    pub stall: bool,
    pub code: i32,
    pub text: String,
}

fn owner(name: &str, stems: &[String]) -> Option<usize> {
    stems.iter().position(|s| name.strip_prefix(PREFIX).and_then(|r| r.strip_prefix(s.as_str())).is_some_and(|r| r.starts_with("::")))
}

/// One libtest result in a log line, also when uncaptured output with no newline is in front of it.
fn result_of(line: &str) -> Option<(&str, &str)> {
    let at = line.find("test ")?;
    let (name, result) = line[at + 5..].split_once(" ... ")?;
    let result = ["ok", "FAILED", "ignored"].into_iter().find(|r| result.starts_with(r))?;
    (!name.contains(' ') && !name.is_empty()).then_some((name, result))
}

/// The (passed, failed, ignored) sums of the `test result:` lines of a log; `None` when it has none.
fn totals(text: &str) -> Option<(usize, usize, usize)> {
    let mut sum: Option<(usize, usize, usize)> = None;
    for line in text.lines() {
        let Some(at) = line.find("test result: ") else { continue };
        let n = |word: &str| -> Option<usize> {
            let end = line.find(word)?;
            line[at..end].trim_end().rsplit(' ').next()?.parse().ok()
        };
        let (Some(p), Some(f), Some(i)) = (n(" passed;"), n(" failed;"), n(" ignored;")) else { return None };
        let t = sum.get_or_insert((0, 0, 0));
        *t = (t.0 + p, t.1 + f, t.2 + i);
    }
    sum
}

/// The share of each member (`stems`, in order) of a group run with log `text`, exit `code`. A member
/// is green only when the log has its libtest `test result:` line, the results of the members add up
/// to that line, and none of its own tests failed. A member with a failed test is red with its own
/// tests. Each other case (a compile error, a crash, an early `exit`, a stall, counts that do not add
/// up) makes each member red, and its log holds the whole output. `head` is the first line of each log.
pub fn split(text: &str, code: i32, stalled: bool, head: &str, stems: &[String]) -> Vec<Part> {
    let mut own: Vec<Vec<String>> = vec![Vec::new(); stems.len()];
    let mut counts = vec![(0usize, 0usize, 0usize); stems.len()];
    let mut stray = false;
    for (name, result) in text.lines().filter_map(result_of) {
        let Some(k) = owner(name, stems) else {
            stray = true;
            continue;
        };
        own[k].push(format!("test {name} ... {result}"));
        let c = &mut counts[k];
        match result {
            "ok" => c.0 += 1,
            "FAILED" => c.1 += 1,
            _ => c.2 += 1,
        }
    }
    let summed = counts.iter().fold((0, 0, 0), |t, c| (t.0 + c.0, t.1 + c.1, t.2 + c.2));
    let total = totals(text);
    let whole = !stalled && !stray && total == Some(summed) && (code == 0) == (summed.1 == 0);
    let running: Vec<&str> = text.lines().filter(|l| l.trim_start().starts_with("Running ")).collect();
    (0..stems.len())
        .map(|k| {
            let (p, f, i) = counts[k];
            let summary = |word: &str| format!("test result: {word}. {p} passed; {f} failed; {i} ignored; 0 measured; 0 filtered out");
            if whole && f == 0 {
                let mut t = vec![head.to_string()];
                t.extend(running.iter().map(|l| l.to_string()));
                t.push(format!("running {} tests", p + f + i));
                t.extend(own[k].iter().cloned());
                t.push(summary("ok"));
                Part { ok: true, stall: false, code: 0, text: t.join("\n") + "\n" }
            } else if whole {
                Part { ok: false, stall: false, code: code.max(1), text: format!("{head}\n{}", only(text, k, stems, &summary("FAILED"))) }
            } else {
                let why = match total {
                    _ if stalled => "the process stalled".to_string(),
                    Some(t) if t == summed && !stray && code != 0 && summed.1 == 0 => "after a complete result line".to_string(),
                    None => "the log has no complete libtest result line (a crash, an early exit or a build error)".to_string(),
                    Some(t) if t != summed => format!("the libtest result line ({} passed, {} failed, {} ignored) does not match the test lines of the steps ({} passed, {} failed, {} ignored)", t.0, t.1, t.2, summed.0, summed.1, summed.2),
                    Some(_) => "its result is not of one step".to_string(),
                };
                let sep = if why.starts_with("after ") { " " } else { ", " };
                let why = format!("error: gate group: exit code {code}{sep}{why}: each step of the group is red");
                Part { ok: false, stall: stalled, code: code.max(1), text: format!("{head}\n{text}\n{why}\n") }
            }
        })
        .collect()
}

/// `text` without the test lines and failure blocks of the other members, with `summary` in place of
/// the libtest result line.
fn only(text: &str, k: usize, stems: &[String], summary: &str) -> String {
    let (mut out, mut block, mut mine) = (Vec::new(), false, false);
    for line in text.lines() {
        if let Some(name) = line.strip_prefix("---- ").and_then(|r| r.strip_suffix(" stdout ----")) {
            (block, mine) = (true, owner(name, stems).is_none_or(|o| o == k));
        } else if block && (line == "failures:" || line.contains("test result:")) {
            block = false;
        }
        if block && !mine {
            continue;
        }
        if line.contains("test result:") {
            out.push(summary.to_string());
        } else if let Some((name, result)) = result_of(line) {
            if owner(name, stems) == Some(k) {
                out.push(format!("test {name} ... {result}"));
            }
        } else if line.strip_prefix("    ").or_else(|| line.strip_prefix("test ")).and_then(|r| owner(r.split(' ').next().unwrap_or(""), stems)).is_none_or(|o| o == k) {
            out.push(line.to_string());
        }
    }
    out.join("\n") + "\n"
}

