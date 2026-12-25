//! #5120: `camcraft-sim check --indexed-a +X` judges the sections cut at an A index against
//! the stock (turned into the part frame, with the tool along `Move::axis`) and the machine
//! travel (the program's own X, Y and Z). The fixtures and the machine model stay named as
//! not judged for those sections.
//!
//! The two-slot program: the slot of [`program`] at A0 (lines 8-11), a retract (line 12), an
//! index to A90 (line 13), a 2 mm slot along X in the face that A90 turns up (lines 14-18),
//! and A0 again (line 19). At A90 the part frame is `Rx(90)` of the work frame: a work point
//! (x, y, z) is the part point (x, -z, y), and the tool points along -Y of the part, so the
//! part's -Y face (Y-20) is under the tool at work Z20.
//!
//! Gate map: covers camcraft-simview src/check.
//!
//! Provenance: our own fixtures; RS-274 / ISO 841 for the A axis; `vmc-tree.mch` is our own
//! machine file.

use super::{check, program, text, tmp, tree_mch, STOCK, TOOLS};

/// The A90 slot: lines 14-18, with `approach` (line 15) and `plunge` (line 16) given.
fn two_slot(approach: &str, plunge: &str) -> String {
    program(&format!("G0 Z50.\nG0 A90.\nG0 X-30. Y-5. Z30.\n{approach}\n{plunge}\nG1 X30. F600.\nG0 Z50.\nG0 A0.\n"))
}

fn run(name: &str, nc: &str, extra: &[&str]) -> (Option<i32>, String) {
    let nc = tmp(name, nc);
    let mut args = vec![nc.as_str(), "--dialect", "fanuc", "--stock", STOCK, "--tools", TOOLS, "--wcs", "G54=0,0,50", "--start", "-30,0,100", "--indexed-a", "+X"];
    args.extend_from_slice(extra);
    let o = check(&args);
    (o.status.code(), text(&o))
}

/// #7967: the entry check names a feed along the turned tool axis as not judged, and an
/// indexed section with no such feed has nothing to name.
#[test]
fn check_entry_is_not_judged_at_an_index_only_where_the_tool_feeds_down() {
    let (_, out) = run("judge-entry-feed.nc", &two_slot("G0 Z22.", "G1 Z18. F300."), &[]);
    assert!(out.contains("NOT JUDGED  entry: lines 16-16: a plunge at an indexed A"), "{out}");
    assert!(!out.contains("PASS        entry"), "{out}");
    let (_, out) = run("judge-entry-rapid.nc", &two_slot("G0 Z25.", "G0 Z24."), &[]);
    assert!(!out.contains("NOT JUDGED  entry"), "{out}");
    assert!(out.contains("PASS        entry: each straight plunge into material (1)"), "{out}");
}

#[test]
fn check_passes_a_clean_indexed_program_on_the_turned_stock() {
    // Line 15 stops 2 mm over the turned face, line 16 feeds 2 mm in, line 18 retracts
    // through the slot that lines 16-17 cut along the tool axis.
    let (code, out) = run("judge-clean.nc", &two_slot("G0 Z22.", "G1 Z18. F300."), &[]);
    assert!(out.contains("PASS        stock: "), "{out}");
    assert!(out.contains("PASS        holder law: "), "{out}");
    assert!(!out.contains("FAIL"), "{out}");
    // Only the fixtures and the machine model are named as not judged on the indexed lines.
    let line = out.lines().find(|l| l.starts_with("NOT JUDGED  indexed A: lines 14-18: cut at A90")).unwrap_or_default();
    assert!(line.contains("fixtures") && line.contains("machine model"), "{out}");
    assert!(!line.contains("stock") && !line.contains("limits") && !line.contains("no check here"), "{out}");
    assert_eq!(code, Some(3), "{out}");
}

#[test]
fn check_finds_a_rapid_through_the_turned_stock_by_line() {
    // Line 15 rapids to work Z5: over the stock in the machine frame, 15 mm into the turned
    // face (part Y-5) in the part frame.
    let (code, out) = run("judge-rapid.nc", &two_slot("G0 Z5.", "G1 Z18. F300."), &[]);
    assert!(out.contains("FAIL        stock: line 15: the rapid runs T1 through material"), "{out}");
    assert!(!out.contains("stock: line 14") && !out.contains("stock: line 18"), "only line 15 runs through material:\n{out}");
    assert_eq!(code, Some(2), "{out}");
}

#[test]
fn check_finds_a_holder_that_meets_the_turned_stock_by_line() {
    // Line 16 feeds to work Z-5: 5 mm deep in the machine frame (the holder over the 20 mm
    // flute stays clear), 25 mm into the turned face in the part frame: the holder (40 mm)
    // meets the face.
    let (code, out) = run("judge-holder.nc", &two_slot("G0 Z22.", "G1 Z-5. F300."), &[]);
    assert!(out.contains("FAIL        holder law: line 16: the holder of T1 meets material"), "{out}");
    assert!(!out.contains("FAIL        stock: "), "no rapid runs through material:\n{out}");
    assert_eq!(code, Some(2), "{out}");
}

#[test]
fn check_judges_an_a0_rapid_on_the_cuts_made_at_a90() {
    // At A90 a 12 mm deep slot from X-50 to X30 at work Y-10 clears part Y-20..-8 over
    // part Z-15..-5. Back at A0, line 22 rapids along X at work Y-14 Z-8: the tip and its
    // disc are in that cleared channel, and the flute above them (part Z-5..0) is in
    // material. Line 21 comes down beside the stock.
    let nc = program(
        "G0 Z50.\nG0 A90.\nG0 X-50. Y-10. Z30.\nG0 Z22.\nG1 Z8. F300.\nG1 X30. F600.\nG0 Z50.\nG0 A0.\n\
G0 X-50. Y-14.\nG0 Z-8.\nG0 X0.\nG0 X-50.\nG0 Z50.\n",
    );
    let (code, out) = run("judge-a0-after.nc", &nc, &[]);
    assert!(out.contains("FAIL        stock: line 22: the rapid runs T1 through material"), "{out}");
    assert!(!out.contains("stock: line 21:"), "{out}");
    assert_eq!(code, Some(2), "{out}");
}

#[test]
fn check_refuses_a_travel_past_the_stroke_inside_an_indexed_section_by_line() {
    // At A90, line 14 rapids to X350 (the X stroke is -300..300) and line 16 to work Z450
    // (the Z stroke is -100..400). In the part frame Z450 is Y-450: the travel is the machine's
    // own, so it is judged in Z.
    let nc = program("G0 Z50.\nG0 A90.\nG0 X350.\nG0 X0.\nG0 Z450.\nG0 Z50.\nG0 A0.\n");
    let (code, out) = run("judge-travel.nc", &nc, &["--machine", &tree_mch()]);
    assert!(out.contains("FAIL        machine limits: line 14: the move reaches 350.000 in X, the stroke is -300.000..300.000"), "{out}");
    assert!(out.contains("FAIL        machine limits: line 16: the move reaches 450.000 in Z, the stroke is -100.000..400.000"), "{out}");
    assert!(!out.contains(" in Y,"), "the part-frame Y is not a machine position:\n{out}");
    assert_eq!(code, Some(2), "{out}");
}

/// The review of #5128, blocker 1: an A word on a G4 block is refused by line (the reader's
/// allow-list from #5094), so the next moves are never judged at the old index.
#[test]
fn check_refuses_an_a_word_on_a_dwell_by_line() {
    let nc = program("G0 Z50.\nG4 P1 A90.\nG0 X-30. Y-5. Z30.\nG0 Z5.\nG0 Z50.\nG0 A0.\n");
    let (code, out) = run("judge-dwell-a.nc", &nc, &[]);
    assert_eq!(code, Some(1), "{out}");
    assert!(out.contains("line 13") && out.contains("A word beside"), "{out}");
    assert!(!out.contains("PASS        stock"), "{out}");
}

/// The review of #5128, blocker 2: the tip parks over the stock at work Y-5 Z15, then the part
/// turns to A180 and back. At A90 the tip is inside the stock box in the part frame, while
/// both ends of the turn are clear. The turn is named by its line as not judged, and the run
/// never passes.
#[test]
fn check_names_a_turn_that_sweeps_the_stock_past_the_parked_tool() {
    let nc = program("G0 Z15.\nG0 X0. Y-5.\nG0 A180.\nG0 Z50.\nG0 A0.\n");
    let (code, out) = run("judge-turn-sweep.nc", &nc, &[]);
    assert!(out.contains("NOT JUDGED  indexed A: line 14: A0 to A180"), "{out}");
    assert!(out.contains("the turn of the part is not judged"), "{out}");
    assert_ne!(code, Some(0), "{out}");
    assert!(!out.contains("result: ok"), "{out}");
}
