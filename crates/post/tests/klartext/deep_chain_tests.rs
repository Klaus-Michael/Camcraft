//! #4095: the Klartext post lets a drill feed straight down its own axis with no
//! drilling cycle open only in a section that the dump marks `DeepPeckChain` (the
//! plain-move chain of a deep-hole pecking hole). Anywhere else the axial feed is
//! refused by name as it always was, and the chain keeps its own limits: down only,
//! never sideways.

use super::*;

const HEADER: &str = include_str!("cycles.cnc");

/// A drill section of plain moves over one XY: R at 11, one feed to `bottom`.
fn stream(marked: bool, body: &str) -> String {
    let head = &HEADER[..HEADER.find("\nSECTION\n").expect("the header")];
    let head = if marked { head.replacen("PARAM Coolant off", "PARAM Coolant off\nPARAM DeepPeckChain true", 1) } else { head.to_string() };
    format!("{head}\nSECTION\nRapid X 105000 Y 30000 Z 15000\nRapid X 105000 Y 30000 Z 11000\n{body}Rapid X 105000 Y 30000 Z 15000\nENDSECTION\n")
}

const DOWN: &str = "Plunge X 105000 Y 30000 Z 5000 F 100000\nRapid X 105000 Y 30000 Z 11000\n";

#[test]
fn the_chain_posts_inside_a_marked_section() {
    let nc = post(MCH, &stream(true, DOWN), &Value::Null).expect("the chain posts");
    assert!(nc.contains("L X+5 Y+5 Z+0 R0 F100"), "{nc}");
}

#[test]
fn the_same_axial_feed_outside_a_chain_is_refused_by_name() {
    let why = post(MCH, &stream(false, DOWN), &Value::Null).expect_err("no chain, no axial feed");
    assert!(why.contains("a drill tool cuts only inside its drilling cycle (feed)"), "{why}");
}

#[test]
fn a_marked_section_still_refuses_an_upward_feed_and_a_lateral_one() {
    let up = "Plunge X 105000 Y 30000 Z 5000 F 100000\nFeed X 105000 Y 30000 Z 9000 F 100000\n";
    let why = post(MCH, &stream(true, up), &Value::Null).expect_err("upward feed");
    assert!(why.contains("a drill tool cuts only inside its drilling cycle (feed)"), "{why}");
    // A lateral feed is refused whether it goes down, stays level or goes up, in X and in Y (one
    // axis check alone must not carry the refusal).
    for (x, y, z) in [(106000, 30000, 9000), (105000, 31000, 9000), (106000, 30000, 11000), (105000, 31000, 11000), (106000, 31000, 9000)] {
        let side = format!("Feed X {x} Y {y} Z {z} F 100000\n");
        let why = post(MCH, &stream(true, &side), &Value::Null).expect_err("lateral feed");
        assert!(why.contains("a drill tool cuts only inside its drilling cycle (feed)"), "X{x} Y{y} Z{z}: {why}");
    }
}
