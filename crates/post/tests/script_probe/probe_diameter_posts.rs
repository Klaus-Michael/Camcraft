//! #6669 acceptance: the Fanuc, Haas, Mazak, Doosan DNM, Mach4 and Siemens
//! 840D posts keep the X and Y diameter error of a Probe Bore or Boss (#6143,
//! the stream's `Sizes`) after their centre deviations, in the program's
//! unit: the trip of measurement `High` minus the trip of measurement `Low`,
//! minus the nominal span. These controls show no message that does not stop
//! (#575), so the value is only kept, and the measure-only stop text names
//! it. Tormach and LinuxCNC (DEBUG reports) are pinned in `probe_diameter`.
//!
//! Provenance: Fanuc custom macro B conventions (`#100-#199` common
//! variables, `#3006` stop message of at most 26 characters); SINUMERIK
//! 840D sl Fundamentals (R parameters, `MSG`); touch-probe practice (the
//! size is the span of two opposite trips); our own fixtures.
//!
//! Gate map (M4.4): covers assets/posts (fanuc, haas, mazak, doosan-dnm,
//! mach4, sinumerik onProbeResult sizes).

use crate::recorded;

use camcraft_post::post::engine;
use serde_json::{json, Value};

const FANUC: &str = include_str!("../../../../assets/posts/fanuc.cps");
const HAAS: &str = include_str!("../../../../assets/posts/haas.cps");
const MAZAK: &str = include_str!("../../../../assets/posts/mazak.cps");
const DOOSAN: &str = include_str!("../../../../assets/posts/doosan-dnm.cps");
const MACH4: &str = include_str!("../../../../assets/posts/mach4.cps");
const SINUMERIK: &str = include_str!("../../../../assets/posts/sinumerik.cps");

/// A post, its X and Y size expressions with `{span}` for the nominal span,
/// and its measure-only stop text.
struct Post {
    name: &'static str,
    cps: &'static str,
    x: &'static str,
    y: &'static str,
    stop: &'static str,
}

/// Trip k is kept in #(100+3k).. (R(50+3k).. on the 840D). The recorded
/// streams measure +X (trip 0), -X (1), +Y (2), -Y (3): `High` is the plus
/// side's trip, `Low` the minus side's.
const POSTS: [Post; 6] = [
    Post { name: "fanuc", cps: FANUC, x: "#192=[#100-#103]-{span}", y: "#193=[#107-#110]-{span}", stop: "#3006=1(CHECK #190.. DIA #192 #193)" },
    Post { name: "haas", cps: HAAS, x: "#192=[#100-#103]-{span}", y: "#193=[#107-#110]-{span}", stop: "#3006=1(CHECK #190.. DIA #192 #193)" },
    Post { name: "mazak", cps: MAZAK, x: "#192=[#100-#103]-{span}", y: "#193=[#107-#110]-{span}", stop: "(CHECK PROBE RESULT #190.. DIA ERROR #192 #193)" },
    Post { name: "doosan-dnm", cps: DOOSAN, x: "#192=[#100-#103]-{span}", y: "#193=[#107-#110]-{span}", stop: "#3006=1(CHECK #190.. DIA #192 #193)" },
    Post { name: "mach4", cps: MACH4, x: "#192=[[#100-#103]-{span}]", y: "#193=[[#107-#110]-{span}]", stop: "#3006=1(CHECK #190.. DIA #192 #193)" },
    Post { name: "sinumerik", cps: SINUMERIK, x: "R92=(R50-R53)-{span}", y: "R93=(R57-R60)-{span}", stop: "MSG(\"CHECK PROBE RESULT R90.. DIA ERROR R92 R93\")" },
];

fn post(p: &Post, input: &str, units: &str) -> String {
    let out = engine::run_with(p.cps, &Value::Null, &recorded::input(input), &json!({ "Units": units }))
        .unwrap_or_else(|e| panic!("{} {input} {units}: {e}", p.name));
    assert!(out.warnings.is_empty(), "{} {input}: {:?}", p.name, out.warnings);
    out.program
}

/// A whole block, with or without a sequence number before it.
fn has_block(prog: &str, want: &str) -> bool {
    prog.lines().any(|l| l == want || l.ends_with(&format!(" {want}")))
}

#[test]
fn bore_and_boss_keep_the_diameter_error_after_the_centre_deviations() {
    // The bore's nominal trips stand a ball diameter inside the 20 mm walls
    // (16 mm apart), the boss's outside (24 mm); 16 mm is 0.6299 in.
    for p in &POSTS {
        for (input, units, span) in [
            ("probe_t7_bore_g55.cnc", "mm", "16"),
            ("probe_t7_boss_g54.cnc", "mm", "24"),
            ("probe_t7_bore_none.cnc", "mm", "16"),
            ("probe_t7_bore_g55.cnc", "inch", "0.6299"),
        ] {
            let prog = post(p, input, units);
            for (axis, form) in [("X", p.x), ("Y", p.y)] {
                let want = form.replace("{span}", span);
                assert!(has_block(&prog, &want), "{} {input} {units}: no {axis} size {want:?}:\n{prog}", p.name);
            }
            // After the deviations: the Y size follows the last deviation's tolerance test.
            let x = prog.find(&p.x.replace("{span}", span)).unwrap_or(0);
            let dev_y = if p.name == "sinumerik" { "R91=" } else { "#191=" };
            assert!(prog.find(dev_y).is_some_and(|d| d < x), "{} {input}: the sizes follow the deviations:\n{prog}", p.name);
        }
    }
}

#[test]
fn measure_only_stop_names_the_diameter_error() {
    for p in &POSTS {
        let prog = post(p, "probe_t7_bore_none.cnc", "mm");
        assert!(has_block(&prog, p.stop), "{}: no stop {:?}:\n{prog}", p.name, p.stop);
        if p.stop.starts_with("#3006") {
            // A #3006 message holds at most 26 characters.
            let text = &p.stop["#3006=1(".len()..p.stop.len() - 1];
            assert!(text.len() <= 26, "{}: {text:?} is {} characters", p.name, text.len());
        }
        // A result that sets an offset has no stop and keeps the sizes only.
        let set = post(p, "probe_t7_bore_g55.cnc", "mm");
        assert!(!set.contains(".. DIA"),"{}: no stop text when an offset is set:\n{set}", p.name);
    }
}

#[test]
fn edge_finds_no_size() {
    for p in &POSTS {
        let prog = post(p, "probe_t7_edge_g55.cnc", "mm");
        assert!(!prog.contains("#192") && !prog.contains("R92"), "{}:\n{prog}", p.name);
    }
}

/// Haas: the result variables are an option. A size that would land past
/// the common variables (#200-#499 are not) is refused by name, not written.
#[test]
fn haas_refuses_a_size_variable_outside_the_common_variables() {
    let out = engine::run_with(HAAS, &Value::Null, &recorded::input("probe_t7_bore_none.cnc"), &json!({ "probeResultVar": 198 }));
    let text = match out {
        Ok(o) => format!("{:?}\n{}", o.warnings, o.program),
        Err(e) => e.to_string(),
    };
    assert!(text.contains("diameter error would be kept in #200"), "{text}");
    assert!(!text.contains("\n#200="), "{text}");
}
