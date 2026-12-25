//! #8085: which machines post a turn of the part about X the short way
//! round, read from the machine definition the way posting reads it
//! (`parse_mch`, then the post script's rotaries). The verify sweep
//! crosses the pose law's B seam (B -180 and B 180, one pose) the short
//! way only on these machines; on any other it keeps the canonical
//! letters, the long way through B 0 that a post writing B as it comes
//! turns.
//!
//! Gate map: covers machine::tilt_chain (posts_a_turn_short),
//! cl::tilt_chain (posts_a_turn_short).
//! Provenance: the shipped machine files and our own variants of them.

use camcraft_post::machine::{parse_mch, tilt_chain, tilt_chain::posts_a_turn_short};
use serde_json::{Value, json};

use super::tilt_chain_joints::read;

fn short(rel: &str) -> bool {
    posts_a_turn_short(&parse_mch(&read(rel)).unwrap_or_else(|e| panic!("{rel}: {e}")))
}

/// The microARC-right unit (a lone A along -X on the table) with a B
/// table along Y added: `nest` "b_on_a" puts B on the A (A carries B,
/// the pose law's `Letters` nest), "a_on_b" puts the A on the B.
fn table_table(nest: &str) -> String {
    let mut v: Value = serde_json::from_str(&read("assets/machines/tormach-770mx-microarc4-right.mch")).expect("JSON");
    let sld = v.pointer_mut("/kinematics/default/parts/0/parts/0/parts/0").expect("the X slide");
    let a = sld["parts"][0].clone();
    let b = json!({ "id": "tbl", "name": "B", "type": "rotary", "axis": [0.0, 1.0, 0.0] });
    sld["parts"][0] = match nest {
        "b_on_a" => {
            let mut a = a;
            a["parts"] = json!([b]);
            a
        }
        _ => {
            let mut b = b;
            b["parts"] = json!([a]);
            b
        }
    };
    v.to_string()
}

#[test]
fn a_lone_a_along_x_posts_the_turn_short() {
    for m in [
        "assets/machines/tormach-770mx-microarc4-right.mch",
        "assets/machines/tormach-770mx-microarc4.mch",
        "assets/machines/haas-vf2-hrt210.mch",
        "assets/machines/linuxcnc-4axis.mch",
    ] {
        assert!(short(m), "{m}");
    }
}

/// The microARC-right unit with its A moved from the table to the
/// spindle column (a lone A head, turning the tool), or with a B head
/// along Y over the spindle and the A table turned to +X (an A table
/// under a B head, `AOuter`, no travel on either).
fn on_the_column(with: &str) -> String {
    let mut v: Value = serde_json::from_str(&read("assets/machines/tormach-770mx-microarc4-right.mch")).expect("JSON");
    let col = v.pointer_mut("/kinematics/default/parts/0/parts/1").expect("the Z column");
    let head = col["parts"][0].clone();
    let rotary = match with {
        "a_head" => json!({ "id": "ahd", "name": "A", "type": "rotary", "axis": [1.0, 0.0, 0.0] }),
        _ => json!({ "id": "bhd", "name": "B", "type": "rotary", "axis": [0.0, 1.0, 0.0] }),
    };
    let mut rotary = rotary;
    rotary["parts"] = json!([head]);
    col["parts"] = json!([rotary]);
    let sld = v.pointer_mut("/kinematics/default/parts/0/parts/0/parts/0").expect("the X slide");
    if with == "a_head" {
        sld["parts"] = json!([]);
    } else {
        // A two-rotary chain turns its A along +X (`Chain::solve`).
        sld["parts"][0]["axis"] = json!([1.0, 0.0, 0.0]);
    }
    v.to_string()
}

/// #8225 pre-review B1: an `AOuter` pair is solved again with the
/// principal A in (-180, 180] and no wrap. At the bottom pole seam
/// (A -0.05 B -180 then A 0.05 B 180, one pose 0.1 deg on) the joints
/// go from A -179.95 to A 179.95: a rapid posts a full turn of the A
/// table. So every A/B pair keeps the long way, the tilt head too.
#[test]
fn an_a_outer_pair_keeps_the_long_way() {
    assert!(!short("assets/machines/tilthead.mch"), "the tilt head: A carries B");
    let m = parse_mch(&table_table("a_on_b")).expect("parses");
    assert!(!posts_a_turn_short(&m), "a B table carrying the A table");
    let m = parse_mch(&on_the_column("b_head")).expect("parses");
    let chain = tilt_chain::of_machine(&m);
    assert!(chain.has_pair(), "the A/B pair is read");
    let first = chain.solve([-0.05, -180.0, 0.0], None, false).expect("the first pose");
    let held = first.held;
    let next = chain.solve([0.05, 180.0, 0.0], held, false).expect("the rapid");
    let turn = (next.joints[0] - first.joints[0]).abs();
    assert!(turn > 359.0, "the A table turns {turn} deg: {:?} -> {:?}", first.joints, next.joints);
    assert!(!posts_a_turn_short(&m), "an A table along X with no travel under a B head");
}

/// #8225 pre-review SF1: the false arms of the rule, each one alone.
#[test]
fn a_lone_a_head_an_unstated_pair_or_a_second_rotary_keeps_the_long_way() {
    let m = parse_mch(&on_the_column("a_head")).expect("parses");
    assert!(!posts_a_turn_short(&m), "a lone A head turns the tool");
    // A and B with nothing stated about which turns the part.
    let unstated = json!([
        { "name": "A", "direction": [1.0, 0.0, 0.0] },
        { "name": "B", "direction": [0.0, 1.0, 0.0] },
    ]);
    let rs = unstated.as_array().expect("array").clone();
    let a = rs.iter().find(|r| r["name"] == "A").cloned().expect("A");
    assert!(cl_short(&json!([a])), "the lone A of the same rotaries");
    assert!(!cl_short(&unstated), "an unstated A/B pair");
    // A second rotary that is neither a B along Y nor a C.
    let two = json!([
        { "name": "A", "direction": [1.0, 0.0, 0.0] },
        { "name": "B", "direction": [0.0, 0.0, 1.0] },
    ]);
    assert!(!cl_short(&two), "an A with a second rotary along Z");
}

fn cl_short(rotaries: &Value) -> bool {
    camcraft_post::cl::tilt_chain::posts_a_turn_short(rotaries)
}

/// The review's case: an A table along X carrying a B table along Y,
/// both turning the part. `Chain::solve` posts the letters as they come
/// (B -180 then B 180), so the B table turns the long way.
#[test]
fn a_letters_table_table_pair_keeps_the_long_way() {
    let m = parse_mch(&table_table("b_on_a")).expect("parses");
    assert!(tilt_chain::of_machine(&m).has_pair(), "the A/B pair is read");
    assert!(!posts_a_turn_short(&m));
}

#[test]
fn no_rotary_a_c_rotary_or_a_lone_b_keeps_the_long_way() {
    for m in ["assets/machines/3axis-vmc.mch", "assets/machines/millturn.mch", "assets/machines/ac-trunnion-mach4.mch"] {
        assert!(!short(m), "{m}");
    }
    let mut v: Value = serde_json::from_str(&read("assets/machines/tormach-770mx-microarc4-right.mch")).expect("JSON");
    let a = v.pointer_mut("/kinematics/default/parts/0/parts/0/parts/0/parts/0").expect("the A");
    a["name"] = json!("B");
    a["axis"] = json!([0.0, 1.0, 0.0]);
    assert!(!posts_a_turn_short(&parse_mch(&v.to_string()).expect("parses")), "a lone B table");
    // The microARC's A (short alone) carrying a C table.
    let mut t: Value = serde_json::from_str(&read("assets/machines/tormach-770mx-microarc4-right.mch")).expect("JSON");
    let a = t.pointer_mut("/kinematics/default/parts/0/parts/0/parts/0/parts/0").expect("the A");
    a["parts"] = json!([{ "id": "ctbl", "name": "C", "type": "rotary", "axis": [0.0, 0.0, 1.0] }]);
    assert!(!posts_a_turn_short(&parse_mch(&t.to_string()).expect("parses")), "an A table carrying a C table");
}
