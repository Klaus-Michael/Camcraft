//! Provenance: #7648, original tests of our stream and the Siemens 810M post's coolant contract
//! (`assets/posts/AGENTS.md`, "The machine is truth": Off asks for no coolant and needs no machine code).
//! Gate map: covers assets/posts/sinumerik-810m.cps (`coolantFor`), camcraft_post::post::engine.

use camcraft_post::post::{engine, PostOutput};
use serde_json::Value;
use std::path::Path;

fn read(path: &str) -> String {
    std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").join(path))
        .expect("fixture")
}

fn section(op: &str, coolant: &str) -> String {
    format!(
        "PARAM OperationName {op}\nPARAM SpindleSpeed 8000\n{coolant}TOOL 1 6MM END MILL\nPARAM ClearancePlane 25\nPARAM RetractPlane 10\nSECTION\nRapid 0 0 10\nFeed 0 0 -1 F500\nFeed 20 0 -1 F500\nRapid 20 0 10\nENDSECTION\n"
    )
}

fn post(mch: &Value, stream: &str) -> PostOutput {
    engine::run(&read("assets/posts/sinumerik-810m.cps"), mch, stream).expect("post")
}

/// The shipped `VMC 3-axis` file, raw as the engine takes it (Flood M8, Mist M7, safe retract stated).
fn vmc() -> Value {
    serde_json::from_str(&read("assets/machines/3axis-vmc.mch")).expect("machine")
}

fn coolant_words(program: &str) -> Vec<&str> {
    program.split_whitespace().filter(|w| matches!(*w, "M7" | "M8" | "M9")).collect()
}

/// #7648: Off on `VMC 3-axis` posts clean with no coolant word at all.
#[test]
fn off_section_on_a_machine_posts_with_no_coolant_word() {
    let out = post(&vmc(), &section("A", "PARAM Coolant off\n"));
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    assert!(coolant_words(&out.program).is_empty(), "{}", out.program);
}

/// #7648: with no machine at all, Off posts the same way.
#[test]
fn off_section_with_no_machine_posts_with_no_coolant_word() {
    let out = post(&Value::Null, &section("A", "PARAM Coolant off\n"));
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    assert!(coolant_words(&out.program).is_empty(), "{}", out.program);
}

/// #7648: Off, Flood, Off: M8 only in the Flood section and M9 right after it.
#[test]
fn off_flood_off_programs_m8_and_m9_only_around_the_flood_section() {
    let stream = section("A", "PARAM Coolant off\n") + &section("B", "PARAM Coolant flood\n") + &section("C", "PARAM Coolant off\n");
    let out = post(&vmc(), &stream);
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    assert_eq!(coolant_words(&out.program), ["M8", "M9"], "{}", out.program);
    let p = &out.program;
    let (m8, m9) = (p.find("M8").unwrap(), p.find("M9").unwrap());
    assert!(m8 < m9);
    // the Off section before M8 and the one after M9 each hold their own feed moves, none a coolant word
    assert!(p[..m8].contains("G1") && p[m9..].contains("G1"), "{p}");
}

/// #7648: a coolant the machine really does not state is still refused by name.
#[test]
fn a_coolant_the_machine_does_not_state_is_still_refused_by_name() {
    let out = post(&vmc(), &section("A", "PARAM Coolant air\n"));
    assert!(out.warnings.iter().any(|w| w.contains("does not state coolant \"air\"")), "{:?}", out.warnings);
    let none = post(&Value::Null, &section("A", "PARAM Coolant mist\n"));
    assert!(none.warnings.iter().any(|w| w.contains("does not state coolant \"mist\"")), "{:?}", none.warnings);
}
