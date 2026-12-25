//! #7647: the Doosan DNM post turns the tool length offset on in a block
//! that carries its Z word - `G00 G43 H<n> Z<clearance>` - and never as a
//! bare `G43 H<n>`, as the Fanuc mill post does since #6320. The DNM runs a
//! FANUC 0i-MF / 31i-B control: G43 adds the H value to the end point of
//! its own block, and with no axis word there a control with parameter
//! 5006 bit 6 (TOS) = 0 moves Z by the offset itself, a move the program
//! never states (B-63614EN 14.1.1; B-64604EN-2, 6.1 and 6.2). A stream
//! that states no plane is refused at its tool change, by name.
//! Provenance: our own tests over our own post and stream format.
//!
//! Gate map (M4.4): covers assets/posts/doosan-dnm.cps.

use camcraft_post::post::engine;
use serde_json::Value;
use std::path::{Path, PathBuf};

fn repo(rel: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../").join(rel)
}

fn read(rel: &str) -> String {
    std::fs::read_to_string(repo(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"))
}

fn post(stream: &str) -> engine::PostOutput {
    engine::run(&read("assets/posts/doosan-dnm.cps"), &Value::Null, stream).unwrap_or_else(|e| panic!("doosan-dnm: {e}"))
}

/// A G43 block (not G43.4, which is the TCPM arm) with no Z word.
fn bare_g43(line: &str) -> bool {
    let w: Vec<&str> = line.split_whitespace().collect();
    w.contains(&"G43") && !w.iter().any(|w| w.starts_with('Z'))
}

/// Two tools, each section's first move a rapid down to 2 mm at X20 Y10.
fn two_tools(planes: &str) -> String {
    format!(
        "PARAM SpindleSpeed 6000
{planes}TOOL 1 6MM END MILL
SECTION
Rapid 20000 10000 2000
Feed 20000 10000 -1000 F500000
ENDSECTION
PARAM SpindleSpeed 6000
{planes}TOOL 2 3MM END MILL
SECTION
Rapid 20000 10000 2000
Feed 20000 10000 -1000 F500000
ENDSECTION
"
    )
}

/// The block after each `T.. M6`, and the first two motion blocks after it.
fn after_changes(program: &str) -> Vec<(String, Vec<String>)> {
    let ls: Vec<&str> = program.lines().collect();
    ls.iter()
        .enumerate()
        .filter(|(_, l)| l.split_whitespace().any(|w| w == "M6"))
        .map(|(i, _)| {
            let next = ls.get(i + 1).map_or(String::new(), |l| l.to_string());
            let motions = ls[i + 2..]
                .iter()
                .filter(|l| l.split_whitespace().any(|w| matches!(w, "G00" | "G01" | "G02" | "G03")))
                .take(2)
                .map(|l| l.to_string())
                .collect();
            (next, motions)
        })
        .collect()
}

#[test]
fn the_length_offset_comes_on_with_the_clearance_z_in_one_rapid_block() {
    let out = post(&two_tools("PARAM ClearancePlane 25.4\nPARAM RetractPlane 12.7\n"));
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    let changes = after_changes(&out.program);
    assert_eq!(changes.len(), 2, "{}", out.program);
    for (i, (g43, motions)) in changes.iter().enumerate() {
        assert_eq!(g43, &format!("G00 G43 H{:02} Z25.4", i + 1), "{}", out.program);
        // The height is stated once: the next motion is the X/Y traverse.
        assert_eq!(motions, &["G00 X20. Y10.", "G00 X20. Y10. Z2."], "{}", out.program);
    }
}

#[test]
fn the_retract_plane_serves_the_g43_block_when_no_clearance_is_stated() {
    let out = post(&two_tools("PARAM RetractPlane 12.7\n"));
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    for (i, (g43, motions)) in after_changes(&out.program).iter().enumerate() {
        assert_eq!(g43, &format!("G00 G43 H{:02} Z12.7", i + 1), "{}", out.program);
        assert_eq!(motions.first().map(String::as_str), Some("G00 X20. Y10."), "{}", out.program);
    }
}

#[test]
fn a_first_rapid_above_the_clearance_still_rises_to_its_own_height() {
    let s = "PARAM SpindleSpeed 6000
PARAM ClearancePlane 25.4
TOOL 2 6MM END MILL
SECTION
Rapid 0 0 50800
Feed 10000 0 -1000 F500000
ENDSECTION
";
    let out = post(s);
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    let (g43, motions) = &after_changes(&out.program)[0];
    assert_eq!(g43, "G00 G43 H02 Z25.4", "{}", out.program);
    assert_eq!(motions, &["G00 Z50.8", "G00 X0. Y0. Z50.8"], "{}", out.program);
}

/// No plane: no height to put in the block. The tool change is refused
/// by name, so no program carries a bare `G43 H` - also for a section
/// that writes no X/Y traverse (whose #1633 refusal would not fire).
#[test]
fn with_no_stated_plane_the_tool_change_is_refused_by_name() {
    let out = post(&two_tools(""));
    assert!(out.warnings.iter().any(|w| w.contains("first X/Y traverse")), "{:?}", out.warnings);
    let empty = post("PARAM SpindleSpeed 6000\nTOOL 1 6MM END MILL\nSECTION\nENDSECTION\n");
    for out in [&out, &empty] {
        assert!(
            out.warnings.iter().any(|w| w.contains("no clearance height stated") && w.contains("G43 H01")),
            "{:?}\n{}",
            out.warnings,
            out.program
        );
        assert!(!out.program.lines().any(bare_g43), "{}", out.program);
    }
}

/// A touch probe's spindle stop comes before the G43 block, which now
/// moves Z: no axis moves before the M5 (#6510 review, for Fanuc).
#[test]
fn a_probe_stops_its_spindle_before_the_g43_block() {
    let s = "PARAM ClearancePlane 25.4
PARAM SpindleSpeed 0
PARAM ToolKind touch probe
TOOL 1 PROBE
SECTION
Rapid 20000 10000 2000
ENDSECTION
";
    let out = post(s);
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    let ls: Vec<&str> = out.program.lines().collect();
    let m6 = ls.iter().position(|l| l.split_whitespace().any(|w| w == "M6")).unwrap_or_else(|| panic!("{}", out.program));
    assert_eq!(ls.get(m6 + 1..m6 + 3), Some(&["M5", "G00 G43 H01 Z25.4"][..]), "{}", out.program);
    let first_xy = ls.iter().position(|l| l.starts_with("G00 X")).unwrap_or_else(|| panic!("{}", out.program));
    assert_eq!(ls[m6..first_xy].iter().filter(|l| **l == "M5").count(), 1, "one stop\n{}", out.program);
}

/// A block that moves Z outside the first traverse (here a probe retreat,
/// `G91 G01`, which does not pass through `xyFirst`; a hand-written
/// stream) spends the G43 height (`spendG43`, #7855): the X/Y traverse
/// after it states the clearance again, never at the retreat's Z.
#[test]
fn a_probe_retreat_first_spends_the_g43_height() {
    let s = "PARAM ClearancePlane 25.4
PARAM RetractPlane 12.7
TOOL 1 PROBE
SECTION
RETREAT 0 0 -20000 EXPECT 0 0 5400 F 300000
Rapid 20000 10000 2000
ENDSECTION
";
    let out = post(s);
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    let ls: Vec<&str> = out.program.lines().collect();
    let g43 = ls.iter().position(|l| *l == "G00 G43 H01 Z25.4").unwrap_or_else(|| panic!("{}", out.program));
    let retreat = ls.iter().position(|l| l.starts_with("G91 G01")).unwrap_or_else(|| panic!("{}", out.program));
    let first_xy = ls.iter().position(|l| *l == "G00 X20. Y10.").unwrap_or_else(|| panic!("{}", out.program));
    assert!(g43 < retreat && retreat < first_xy, "{}", out.program);
    assert_eq!(ls[first_xy - 1], "G00 Z25.4", "{}", out.program);
}

/// A section that moves nothing leaves its G43 height unused. The next
/// section states the clearance again before its first traverse. (A
/// hand-written stream: its second section has no tool record, which the
/// generator never writes.)
#[test]
fn a_section_after_an_empty_one_states_its_height_again() {
    let s = "PARAM SpindleSpeed 6000
PARAM ClearancePlane 25.4
TOOL 1 6MM END MILL
SECTION
ENDSECTION
PARAM SpindleSpeed 6000
PARAM ClearancePlane 25.4
SECTION
Rapid 20000 10000 2000
Feed 20000 10000 -1000 F500000
ENDSECTION
";
    let out = post(s);
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    let ls: Vec<&str> = out.program.lines().collect();
    let first_xy = ls.iter().position(|l| l.starts_with("G00 X")).unwrap_or_else(|| panic!("{}", out.program));
    assert_eq!(ls[first_xy - 1], "G00 Z25.4", "{}", out.program);
}

/// The committed programs of the Doosan DNM post: the app's mill, inch and
/// synthetic goldens, the post's recorded goldens, its Explain golden and
/// its flipped-X golden.
fn doosan_programs() -> Vec<PathBuf> {
    let mut files = Vec::new();
    let mut add_dir = |rel: &str| {
        let dir = repo(rel);
        for e in std::fs::read_dir(&dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display())) {
            let p = e.unwrap_or_else(|e| panic!("{e}")).path();
            if p.extension().is_some_and(|x| x == "nc") {
                files.push(p);
            }
        }
    };
    add_dir("crates/app/tests/golden/nc/doosan-dnm");
    add_dir("crates/app/tests/golden/nc/inch/doosan-dnm");
    add_dir("crates/post/tests/recorded/golden/doosan-dnm");
    files.push(repo("crates/app/tests/golden/nc/synth_doosan-dnm.nc"));
    files.push(repo("crates/post/tests/golden/explain/doosan-dnm.nc"));
    files.push(repo("crates/post/tests/golden/wcs_flip/doosan-dnm_x.nc"));
    files
}

#[test]
fn no_doosan_program_has_a_g43_block_without_a_z_word() {
    let files = doosan_programs();
    assert!(files.len() > 20, "the Doosan programs are found: {}", files.len());
    let mut seen = 0;
    for f in &files {
        let text = std::fs::read_to_string(f).unwrap_or_else(|e| panic!("{}: {e}", f.display()));
        for (n, line) in text.lines().enumerate() {
            if line.split_whitespace().any(|w| w == "G43") {
                seen += 1;
            }
            assert!(!bare_g43(line), "{}:{}: `{line}` has no Z word", f.display(), n + 1);
        }
    }
    assert!(seen > 20, "the programs hold G43 blocks: {seen}");
}
