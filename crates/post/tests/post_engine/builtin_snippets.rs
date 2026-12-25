//! Provenance: issue #2072 slice 1 (built-in snippets run through the preview samples) and RS-274 word forms.
//! Gate map: covers camcraft_post::post::snippets, camcraft_post::post::engine, camcraft_post::post::preview.

use camcraft_post::post::{self, preview::{PreviewSample, DEFAULT_VMC_JSON, SAMPLES}, snippets::{self, BuiltinSnippet, BUILTIN_SNIPPETS}};
use std::collections::BTreeSet;

/// The preview VMC with its spindle maximum and coolant codes also stated
/// at the top level, where `post::post` reads them: its raw-file door does
/// not read them from `kinematics.default` (#2072 decision file).
fn machine() -> serde_json::Value {
    let mut m: serde_json::Value = serde_json::from_str(DEFAULT_VMC_JSON).expect("embedded preview machine is JSON");
    m["spindleMax"] = serde_json::json!(12000.0);
    m["coolants"] = serde_json::json!([{ "name": "Flood", "mCode": "M8" }, { "name": "Mist", "mCode": "M7" }]);
    m
}

fn machine_with(key: &str, value: serde_json::Value) -> serde_json::Value {
    let mut m = machine();
    m[key] = value;
    m
}

fn snippet(id: &str) -> &'static BuiltinSnippet {
    snippets::find(id).unwrap_or_else(|| panic!("no built-in snippet {id}"))
}

fn all() -> String {
    snippets::compose(&BUILTIN_SNIPPETS.iter().collect::<Vec<_>>())
}

fn post_sample(cps: &str, mch: &serde_json::Value, sample: &PreviewSample) -> Result<post::PostOutput, post::PostError> {
    post::post(cps, mch, &sample.stream().unwrap())
}

fn sample(name: &str) -> &'static PreviewSample {
    SAMPLES.iter().find(|s| s.name == name).unwrap()
}

/// A program mark, a `( )` comment, or address words (a letter and a number).
fn is_rs274_block(line: &str) -> bool {
    if line == "%" {
        return true;
    }
    if line.starts_with('(') {
        return line.ends_with(')') && !line[1..line.len() - 1].contains(['(', ')']);
    }
    !line.is_empty()
        && line.split(' ').all(|w| {
            let mut c = w.chars();
            c.next().is_some_and(|l| l.is_ascii_uppercase())
                && w.len() > 1
                && c.as_str().trim_start_matches('-').parse::<f64>().is_ok_and(f64::is_finite)
        })
}

fn word(line: &str, letter: char) -> Option<f64> {
    line.split(' ').find(|w| w.starts_with(letter)).and_then(|w| w[1..].parse().ok())
}

#[test]
fn every_builtin_snippet_has_a_unique_id_and_nonempty_fields() {
    assert!(BUILTIN_SNIPPETS.len() >= 8);
    let mut ids = BTreeSet::new();
    for s in BUILTIN_SNIPPETS {
        assert!(ids.insert(s.id), "duplicate id {}", s.id);
        assert!(s.id.chars().all(|c| c.is_ascii_lowercase() || c == '-'), "{}", s.id);
        for field in [s.name, s.category, s.description, s.code] {
            assert!(!field.trim().is_empty(), "{}: empty field", s.id);
        }
        assert!(["Program", "Tool", "Motion", "Cycle", "Setup"].contains(&s.category), "{}: {}", s.id, s.category);
        assert_eq!(snippets::find(s.id), Some(s));
    }
    assert_eq!(snippets::find("no-such-snippet"), None);
}

#[test]
fn builtin_snippets_define_disjoint_hooks_and_helpers() {
    let mut seen = BTreeSet::new();
    for s in BUILTIN_SNIPPETS {
        let mut names = Vec::new();
        for line in s.code.lines().filter(|l| !l.is_empty() && !l.starts_with([' ', '}'])) {
            let name = if let Some(rest) = line.strip_prefix("function ") {
                &rest[..rest.find('(').unwrap()]
            } else if let Some(rest) = line.strip_prefix("var ") {
                assert!(rest.starts_with("snippet"), "{}: top-level state {line:?} is not named snippet...", s.id);
                &rest[..rest.find(' ').unwrap()]
            } else {
                panic!("{}: top-level line is not a declaration: {line:?}", s.id);
            };
            names.push(name);
        }
        assert!(!names.is_empty(), "{}", s.id);
        for name in names {
            assert!(name.starts_with("on") || name.starts_with("snippet"), "{}: {name} would shadow a host helper", s.id);
            assert!(seen.insert(name), "{}: {name} is defined by two snippets", s.id);
        }
    }
}

#[test]
fn builtin_snippets_compile_on_every_preview_sample() {
    for s in BUILTIN_SNIPPETS {
        let cps = snippets::compose(&[s]);
        for sample in SAMPLES {
            let out = post_sample(&cps, &machine(), sample).unwrap_or_else(|e| panic!("{} on {}: {e}", s.id, sample.name));
            assert!(out.warnings.is_empty(), "{} on {}: {:?}", s.id, sample.name, out.warnings);
        }
    }
}

#[test]
fn builtin_snippets_together_emit_only_rs274_word_blocks() {
    let cps = all();
    for sample in SAMPLES {
        let out = post_sample(&cps, &machine(), sample).unwrap_or_else(|e| panic!("{}: {e}", sample.name));
        assert!(out.warnings.is_empty(), "{}: {:?}", sample.name, out.warnings);
        let lines: Vec<&str> = out.program.lines().collect();
        assert_eq!(lines.first(), Some(&"%"), "{}", sample.name);
        assert_eq!(lines.last(), Some(&"%"), "{}", sample.name);
        for line in &lines {
            assert!(is_rs274_block(line), "{}: not an RS-274 block: {line:?}", sample.name);
        }
        assert!(lines.contains(&"T1 M6"), "{}", sample.name);
        assert!(lines.contains(&format!("S{} M3", sample.rpm).as_str()), "{}", sample.name);
        assert_eq!(out.program, post_sample(&cps, &machine(), sample).unwrap().program, "{}: deterministic", sample.name);
    }
}

#[test]
fn spindle_snippet_refuses_rpm_above_spindle_max() {
    let cps = snippets::compose(&[snippet("spindle-speed")]);
    let low = machine_with("spindleMax", serde_json::json!(3000.0));
    let err = post_sample(&cps, &low, sample("Facing")).expect_err("4500 rpm on a 3000 rpm spindle is refused");
    assert!(err.to_string().contains("above the machine's spindle maximum of 3000 rpm"), "{err}");
    let ok = post_sample(&cps, &low, sample("Drilling")).expect("1500 rpm fits a 3000 rpm spindle");
    assert_eq!(ok.program.lines().collect::<Vec<_>>(), ["S1500 M3"]);
}

#[test]
fn program_start_snippet_emits_units_before_first_motion() {
    for sample in SAMPLES {
        let out = post_sample(&all(), &machine(), sample).unwrap();
        let lines: Vec<&str> = out.program.lines().collect();
        let units = lines.iter().position(|l| *l == "G21").unwrap_or_else(|| panic!("{}: no G21", sample.name));
        let motion = lines.iter().position(|l| l.split(' ').any(|w| ["G0", "G1", "G2", "G3", "G81", "G82", "G83"].contains(&w))).unwrap();
        assert!(units < motion, "{}: units at {units}, first motion at {motion}", sample.name);
        assert_eq!(lines[units + 1], "G90 G17 G40 G49 G80 G94", "{}", sample.name);
        assert!(lines[1].starts_with('O') && lines[1].len() == 5, "{}: {}", sample.name, lines[1]);
    }
}

#[test]
fn arc_snippet_writes_centre_less_start_for_xy_arcs() {
    let out = post_sample(&all(), &machine(), sample("Contour")).unwrap();
    let (mut x, mut y, mut arcs) = (0.0, 0.0, 0);
    for line in out.program.lines() {
        if line.starts_with("G17 G2 ") || line.starts_with("G17 G3 ") {
            arcs += 1;
            let (cx, cy) = (x + word(line, 'I').unwrap(), y + word(line, 'J').unwrap());
            let (ex, ey) = (word(line, 'X').unwrap(), word(line, 'Y').unwrap());
            let (r0, r1) = (f64::hypot(x - cx, y - cy), f64::hypot(ex - cx, ey - cy));
            assert!((r0 - r1).abs() < 0.002, "{line}: start radius {r0}, end radius {r1}");
        }
        if line.starts_with('G') && !line.starts_with("G53")
            && let (Some(lx), Some(ly)) = (word(line, 'X'), word(line, 'Y'))
        {
            (x, y) = (lx, ly);
        }
    }
    assert!(arcs > 0, "the Contour sample carries arcs");
}

#[test]
fn drill_cycle_snippet_closes_every_cycle_with_g80() {
    let out = post_sample(&snippets::compose(&[snippet("drill-cycle")]), &machine(), sample("Drilling")).unwrap();
    let lines: Vec<&str> = out.program.lines().collect();
    let holes = lines.iter().filter(|l| ["G99 G81 ", "G99 G82 ", "G99 G83 "].iter().any(|g| l.starts_with(g))).count();
    assert!(holes > 0, "{lines:?}");
    assert_eq!(lines.last(), Some(&"G80"), "{lines:?}");
    for line in lines.iter().filter(|l| **l != "G80") {
        assert!(word(line, 'R').is_some() && word(line, 'Z').is_some(), "{line}");
    }
}

#[test]
fn coolant_snippet_uses_the_machine_flood_code_and_refuses_none() {
    let cps = snippets::compose(&[snippet("coolant")]);
    let out = post_sample(&cps, &machine(), sample("Pocket")).unwrap();
    let lines: Vec<&str> = out.program.lines().collect();
    assert_eq!(lines, ["M8"], "one flood code, before the first move");
    let dry = machine_with("coolants", serde_json::json!([{ "name": "Mist", "mCode": "M7" }]));
    let err = post_sample(&cps, &dry, sample("Pocket")).expect_err("no flood code is a refusal");
    assert!(err.to_string().contains("states no flood coolant code"), "{err}");
}

#[test]
fn tool_change_snippet_names_the_tool_before_t_m6() {
    let s = sample("Facing");
    let out = post_sample(&snippets::compose(&[snippet("tool-change")]), &machine(), s).unwrap();
    assert_eq!(out.program.lines().collect::<Vec<_>>(), [format!("(T1 {})", s.tool_name).as_str(), "T1 M6", "G43 H1"]);
}

/// Review of #7663: `program-start` cancels the length offset with G49, so
/// the tool change must activate it again before the first Z move.
#[test]
fn composed_library_activates_the_tool_length_offset_before_any_z_move() {
    for sample in SAMPLES {
        let out = post_sample(&all(), &machine(), sample).unwrap();
        let lines: Vec<&str> = out.program.lines().collect();
        let change = lines.iter().position(|l| *l == "T1 M6").unwrap_or_else(|| panic!("{}: no T1 M6", sample.name));
        assert_eq!(lines.get(change + 1), Some(&"G43 H1"), "{}: {lines:?}", sample.name);
        let first_z = lines.iter().position(|l| !l.starts_with("G53") && word(l, 'Z').is_some()).unwrap();
        assert!(change + 1 < first_z, "{}: first Z move at {first_z} before G43 at {}", sample.name, change + 1);
    }
}

/// Review of #7663: with `linear-motion` in the post, the hole's expanded
/// chain (its XY, at or below R) must not be fed again after the cycle.
#[test]
fn composed_library_posts_each_hole_once_as_its_cycle() {
    let out = post_sample(&all(), &machine(), sample("Drilling")).unwrap();
    let lines: Vec<&str> = out.program.lines().collect();
    let mut holes = 0;
    for (i, line) in lines.iter().enumerate() {
        if [" G81 ", " G82 ", " G83 "].iter().any(|g| format!(" {line}").contains(g)) {
            holes += 1;
            assert!(line.starts_with("G99 "), "the cycle states its return to R: {line}");
            assert_eq!(lines.get(i + 1), Some(&"G80"), "{lines:?}");
            let (hx, hy, hr) = (word(line, 'X').unwrap(), word(line, 'Y').unwrap(), word(line, 'R').unwrap());
            // The first move after the cycle leaves the hole: above R or away from its XY.
            let next = lines[i + 2..].iter().find(|l| l.starts_with("G0 ") || l.starts_with("G1 ")).unwrap();
            assert!(next.starts_with("G0 "), "a feed follows the cycle: {next} ({lines:?})");
            let (x, y, z) = (word(next, 'X').unwrap(), word(next, 'Y').unwrap(), word(next, 'Z').unwrap());
            let on_hole = (x - hx).abs() < 1e-6 && (y - hy).abs() < 1e-6 && z <= hr + 1e-6;
            assert!(!on_hole, "the hole's own chain is posted again: {next} ({lines:?})");
        }
    }
    assert!(holes >= 2, "{lines:?}");
    assert!(!lines.iter().any(|l| l.starts_with("G1 ")), "a drilling program feeds only in its cycles: {lines:?}");
}

/// A cut that leaves the hole before a rapid ends the cycle's chain is no
/// chain the cycle replaces: refused by name, never left out or posted.
#[test]
fn composed_library_refuses_a_cut_that_leaves_the_hole_inside_its_chain() {
    let stream = sample("Drilling").stream().unwrap();
    let chain = "Plunge X 10000 Y 10000 Z -5000 F 60000\nRapid X 10000 Y 10000 Z 0\n";
    assert!(stream.contains(chain), "{stream}");
    let stream = stream.replacen(chain, "Plunge X 10000 Y 10000 Z -5000 F 60000\nFeed X 20000 Y 10000 Z -5000 F 60000\n", 1);
    let err = post::post(&all(), &machine(), &stream).expect_err("a cut out of the hole inside its chain is refused");
    assert!(err.to_string().contains("drill-cycle snippet: a cutting move leaves the hole at X10 Y10"), "{err}");
}

#[test]
fn work_offset_snippet_writes_the_setup_offset_word() {
    let s = sample("Facing");
    let stream = s.stream().unwrap();
    let (head, rest) = stream.split_once('\n').unwrap();
    let stream = format!("{head}\nPARAM WorkOffset 2\n{rest}");
    let out = post::post(&snippets::compose(&[snippet("work-offset")]), &machine(), &stream).unwrap();
    assert_eq!(out.program.lines().collect::<Vec<_>>(), ["G55"]);
}
