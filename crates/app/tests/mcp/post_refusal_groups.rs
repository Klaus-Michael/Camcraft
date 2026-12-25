//! #6126: a post blocked by thousands of findings gave one message with a
//! line per move (225 KB in the report). A long list is now grouped by
//! operation and finding, the largest group first, with the move ranges and
//! the counts; it stays under a set size, every warning stays counted, and
//! the post stays blocked. A short list keeps one line per warning.
//! Provenance: our own wording over the post engine's warning lines.
//!
//! Gate map: covers app::post_refusal_groups (warning_list), app::posting
//! (the single-file refusal), app::mcp::post_tools (post).

// #5859 I4: the findings of a refused post, and of a written one, as data.
#[path = "post_findings.rs"]
mod findings;

use crate::Client;
use camcraft_app::post_refusal_groups::{warning_list, LIST_MAX};
use serde_json::{json, Value};
use std::fmt::Write as _;
use std::path::Path;

/// Room for `post blocked - `, a rotary hint and the "nothing was written"
/// clause around the list.
const AROUND_THE_LIST: usize = 1024;

/// A prism of `sides` flat faces on a circle of `r` mm, `z` mm tall, from
/// z 0, as ASCII STL wound outward. Flat faces give one move per face at
/// each level, so a deep contour makes many moves.
fn write_prism_stl(path: &Path, sides: usize, r: f64, z: f64) {
    let at = |i: usize, h: f64| {
        let a = std::f64::consts::TAU * (i % sides) as f64 / sides as f64;
        [r * a.cos(), r * a.sin(), h]
    };
    let mut s = String::from("solid prism\n");
    let mut facet = |tri: [[f64; 3]; 3]| {
        s.push_str(" facet normal 0 0 0\n  outer loop\n");
        for p in tri {
            let _ = writeln!(s, "   vertex {} {} {}", p[0], p[1], p[2]);
        }
        s.push_str("  endloop\n endfacet\n");
    };
    for i in 0..sides {
        let (b0, b1, t0, t1) = (at(i, 0.0), at(i + 1, 0.0), at(i, z), at(i + 1, z));
        facet([b0, b1, t1]);
        facet([b0, t1, t0]);
        facet([[0.0, 0.0, z], t0, t1]);
        facet([[0.0, 0.0, 0.0], b1, b0]);
    }
    s.push_str("endsolid prism\n");
    std::fs::write(path, s).expect("write stl");
}

/// A 40 mm wall contoured with `EM-0400-2FL` (12 mm of flute on a 6 mm
/// shank): the shank rubs the wall at each move below the flutes, and each
/// rub holds the post.
fn deep_contour(dir: &Path) -> Client {
    let part = dir.join("part.stl");
    write_prism_stl(&part, 48, 30.0, 40.0);
    let mut c = Client::new();
    c.ok("import_model", json!({ "path": part.display().to_string() }));
    c.ok("set_stock", json!({ "box": { "dx": 80.0, "dy": 80.0, "dz": 40.0 } }));
    c.ok("add_tool", json!({ "catalog": "EM-0400-2FL" }));
    c.ok("add_operation", json!({ "kind": "contour", "tool": "EM-0400-2FL", "name": "C1", "source": "part" }));
    let generated = c.ok("generate", json!({}));
    let row = &generated["generated"][0];
    assert_eq!(row["status"], json!("unsafe"), "{generated}");
    assert!(row["blocking"].as_u64().is_some_and(|count| count > 0), "{generated}");
    c
}

/// The repro of #6126 over MCP: `verify` lists each finding, and the
/// refused `post` gives them grouped, under the size, still refused.
#[test]
fn a_post_held_by_many_shank_hits_groups_them_under_the_size() {
    let dir = tempfile::tempdir().expect("temp dir");
    let mut c = deep_contour(dir.path());

    let ver = c.ok("verify", json!({}));
    let findings = ver["findings"].as_array().cloned().unwrap_or_default();
    let held: Vec<&Value> = findings.iter().filter(|f| f["blocks_post"] == json!(true)).collect();
    let shank = held.iter().filter(|f| f["kind"] == json!("shank_hit")).count();
    let one_per_line: usize = held
        .iter()
        .map(|f| "C1: ".len() + f["message"].as_str().map_or(0, str::len) + "; ".len())
        .sum();
    assert!(
        one_per_line > LIST_MAX + AROUND_THE_LIST,
        "the fixture must hold the post with more than a short list ({one_per_line} bytes, {} findings): {ver}",
        held.len()
    );

    let target = dir.path().join("held.nc");
    let why = c.refused("post", json!({ "post": "Fanuc", "output": target.display().to_string() }));
    assert!(
        why.len() <= LIST_MAX + AROUND_THE_LIST,
        "the refusal stays short: {} bytes for {} findings: {}",
        why.len(),
        held.len(),
        &why[..why.len().min(2000)]
    );
    // The MCP error names its tool first.
    let reason = why.strip_prefix("post: ").unwrap_or(&why);
    assert!(reason.starts_with("post blocked - "), "{why}");
    let (count, _) = reason["post blocked - ".len()..].split_once(" warning(s) in ").expect("the grouped header");
    let count: usize = count.parse().expect("the warning count");
    assert!(count >= shank, "every shank hit stays counted: {count} < {shank}: {why}");
    assert!(why.contains("C1: shank/holder at moves "), "the shank hits form one group with ranges: {why}");
    assert!(why.contains(" moves)") || why.contains(" findings)"), "the group gives its count: {why}");
    assert!(why.contains("nothing was written"), "{why}");
    assert!(!target.exists(), "the post stays blocked: no file");
}

fn lines(op: &str, text: impl Fn(usize) -> String, moves: impl Iterator<Item = usize>) -> Vec<String> {
    moves.map(|at| format!("{op}: {}", text(at))).collect()
}

/// The sum of the counts in a grouped list: each group's `(N moves)`,
/// `(N move(s), M findings)` or `(N times)`, a line without one is 1, and the
/// tail's `with N warning(s)`.
fn counted(list: &str) -> usize {
    let (_, groups) = list.split_once("): ").expect("the grouped header");
    groups
        .split("; ")
        .map(|group| {
            if let Some(rest) = group.strip_prefix("and ") {
                let n = rest.split(" with ").nth(1).and_then(|w| w.split(' ').next());
                return n.and_then(|n| n.parse().ok()).expect("the tail count");
            }
            let Some(open) = group.rfind(" (") else { return 1 };
            let inner = group[open + 2..].trim_end_matches(')');
            let last = inner.rsplit(", ").next().unwrap_or(inner);
            match last.split_once(' ') {
                Some((n, "moves" | "findings" | "times")) => n.parse().expect("a count"),
                _ => 1,
            }
        })
        .sum()
}

#[test]
fn a_short_list_keeps_one_line_per_warning() {
    let warnings = lines("C1", |at| format!("shank/holder at move {at} collides with the part or an island"), 1..=5);
    assert_eq!(warning_list(&warnings), format!("5 warning(s): {}", warnings.join("; ")));
}

#[test]
fn a_long_list_groups_by_operation_and_finding_and_keeps_every_count() {
    let mut warnings = lines("Rough", |at| format!("flute at move {at} strikes a fixture"), (100..2968).chain(3000..3010));
    warnings.extend(lines("Rough", |at| format!("tool meets the part on rapid move {at}"), [59, 74, 89, 104].into_iter()));
    warnings.extend(lines("Finish", |at| format!("flute at move {at} strikes a fixture"), 7..9));
    warnings.extend(lines("Finish", |at| format!("move {at} has a non-finite coordinate or tool axis"), 3..4));
    warnings.push("Rough: feed moves 3 and 5 cross in XY at shared depth".into());
    warnings.push("Rough: feed moves 3 and 5 cross in XY at shared depth".into());
    let list = warning_list(&warnings);
    assert!(list.len() <= LIST_MAX + AROUND_THE_LIST, "{} bytes", list.len());
    assert!(list.starts_with(&format!("{} warning(s) in 5 group(s), the largest first", warnings.len())), "{list}");
    assert_eq!(counted(&list), warnings.len(), "the counts add up to the total: {list}");
    let (_, groups) = list.split_once("): ").expect("header");
    let groups: Vec<&str> = groups.split("; ").collect();
    assert_eq!(
        groups,
        [
            "Rough: flute at moves 100-2967, 3000-3009 strikes a fixture (2878 moves)",
            "Rough: tool meets the part on rapid moves 59, 74, 89, 104 (4 moves)",
            "Finish: flute at moves 7-8 strikes a fixture (2 moves)",
            "Rough: feed moves 3 and 5 cross in XY at shared depth (2 times)",
            "Finish: move 3 has a non-finite coordinate or tool axis",
        ],
        "one group per operation and finding, the largest first; a crossing is not one move"
    );
}

#[test]
fn shank_hits_of_one_cause_group_through_their_named_spots() {
    // #6716: each move's finding names its own spot and shortfall - a
    // measurement of where the band struck, not what it is. The long list
    // groups them as the one cause they are, not one group per spot.
    let warnings: Vec<String> = (4..=2000)
        .map(|at| {
            format!(
                "C1: shank/holder at move {at} collides with the uncut stock at X{at}.5 Y2.000 Z3.000 \
                  - the flute's reach ends 0.1{at:03} mm short of the standing stock: rough it below \
                  flute reach first, or use a tool with a longer flute"
            )
        })
        .collect();
    let list = warning_list(&warnings);
    assert!(
        list.starts_with(&format!("{} warning(s) in 1 group(s)", warnings.len())),
        "one cause, one group: {list}"
    );
    assert!(
        list.contains("C1: shank/holder at moves 4-2000 collides with the uncut stock (1997 moves)"),
        "the group names the range and the count: {list}"
    );
}

#[test]
fn two_findings_on_one_move_count_both_and_many_ranges_are_counted() {
    let mut warnings = Vec::new();
    for at in (0..400).map(|i| i * 3) {
        warnings.push(format!("C1: shank/holder at move {at} collides with the part or an island"));
        warnings.push(format!("C1: shank/holder at move {at} collides with the part or an island"));
    }
    let list = warning_list(&warnings);
    assert!(
        list.ends_with(
            "C1: shank/holder at moves 0, 3, 6, 9, 12, 15 and 394 more range(s) collides with the part or an island (400 move(s), 800 findings)"
        ),
        "{list}"
    );
    assert_eq!(counted(&list), 800, "{list}");
}

#[test]
fn groups_past_the_size_are_named_with_their_count() {
    // 900 different findings that name no move: none groups with another.
    let warnings: Vec<String> =
        (0..900).map(|i| format!("Op{i}: the machine check {i} holds the post for a reason of its own")).collect();
    let list = warning_list(&warnings);
    assert!(list.len() <= LIST_MAX + AROUND_THE_LIST, "{} bytes", list.len());
    assert!(list.contains("; and ") && list.contains(" more group(s) with "), "the tail names the rest: {list}");
    assert!(list.contains("Op0: the machine check 0"), "the first finding shows: {list}");
    assert_eq!(counted(&list), 900, "no warning is dropped from the count: {list}");
}
