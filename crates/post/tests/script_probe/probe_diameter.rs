//! #6143 acceptance: the Probe operation in Bore and Boss mode reports the
//! measured diameter error on X and on Y, not only the centre. The posted
//! Tormach (PathPilot) program runs in a LinuxCNC controller model
//! (`linuxcnc_probe`) against a planted part: a pocket or a block whose X
//! and Y widths differ from the nominal 20 mm, off centre, touched by a
//! 4 mm ball. The program's #192 (X) and #193 (Y) must be the measured
//! width minus the nominal, in the program's unit, and each has its own
//! `(DEBUG, PROBE <axis> DIA ERROR #19n <unit>)` line in the program run.
//! A part of the nominal size reads zero for a bore and for a boss: a ball
//! applied with the wrong sign would read 8 mm (two ball diameters) off.
//! #6669: the generic LinuxCNC post writes and reports the same values; its
//! program runs in the same controller model.
//!
//! Provenance: LinuxCNC G-code reference (`G38.2`, `#5061-#5063`, DEBUG
//! comments, `#<_task>`); touch-probe practice (the size is the span of two
//! opposite trips, corrected by the ball); our own fixtures.
//!
//! Gate map (M4.4): covers `assets/posts/tormach.cps`, `assets/posts/linuxcnc.cps`,
//! `camcraft_post::post::probe_rec`, `camcraft_post::post::cnc`,
//! `camcraft_post::post::invert` (the size of a mirrored axis).

use crate::linuxcnc_probe::{self, Config, Pt, Stop};
use crate::recorded;

use camcraft_post::post::{cnc, engine, invert};
use serde_json::{json, Value};
use std::collections::HashMap;

const TORMACH: &str = include_str!("../../../../assets/posts/tormach.cps");
const LINUXCNC: &str = include_str!("../../../../assets/posts/linuxcnc.cps");
/// The two posts that write the LinuxCNC dialect. The generic LinuxCNC post
/// needs a retract mode without a machine (G28 here, as `probe_measure_flow`).
const POSTS: [&str; 2] = ["tormach", "linuxcnc"];

const G54: Pt = [100.0, 50.0, -405.0];
const G55: Pt = [250.0, -80.0, -350.0];
const TLO: f64 = 45.0;
const BALL_R: f64 = 2.0;
/// The feature of the recorded streams: centre (30, 30), rim Z 20, nominal radius 10.
const CENTRE: Pt = [30.0, 30.0, 20.0];
const NOMINAL_R: f64 = 10.0;
/// The part sits off its nominal centre: the centre error and the size error are separate.
const SHIFT: Pt = [0.12, -0.07, 0.0];
/// The controller model's trip resolution, in mm.
const EPS_MM: f64 = 0.004;

/// A rectangular pocket (bore) or block (boss) of half widths `half`, centred on
/// the nominal centre plus `SHIFT`. The touches run along X and Y through the
/// centre, so they meet the walls as they would meet a round feature's.
fn material(inside: bool, half: [f64; 2]) -> impl Fn(Pt) -> bool {
    move |tip: Pt| {
        let c = [tip[0] - G54[0] - SHIFT[0], tip[1] - G54[1] - SHIFT[1], tip[2] - G54[2] + BALL_R];
        let (dx, dy) = ((c[0] - CENTRE[0]).abs(), (c[1] - CENTRE[1]).abs());
        let below_rim = c[2] - CENTRE[2] < BALL_R;
        if inside {
            below_rim && (dx > half[0] - BALL_R || dy > half[1] - BALL_R)
        } else {
            below_rim && dx < half[0] + BALL_R && dy < half[1] + BALL_R
        }
    }
}

fn config() -> Config {
    let mut offsets = [[0.0; 3]; 9];
    offsets[0] = G54;
    offsets[1] = G55;
    let mut tool_tlo = HashMap::new();
    tool_tlo.insert(99, TLO);
    Config { offsets, rotations: [0.0; 9], tool_tlo, g92: [0.0; 3], task: true }
}

fn post(input: &str, units: &str) -> String {
    post_to("tormach", input, units)
}

fn post_to(name: &str, input: &str, units: &str) -> String {
    let (cps, opts) = match name {
        "linuxcnc" => (LINUXCNC, json!({ "Units": units, "retractMode": "g28" })),
        _ => (TORMACH, json!({ "Units": units })),
    };
    let out = engine::run_with(cps, &Value::Null, &recorded::input(input), &opts).expect("post");
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    out.program
}

fn run(prog: &str, inside: bool, half: [f64; 2]) -> linuxcnc_probe::Run {
    linuxcnc_probe::run(prog, config(), &material(inside, half)).unwrap_or_else(|e| panic!("{e}\n{prog}"))
}

fn var(r: &linuxcnc_probe::Run, n: u32, prog: &str) -> f64 {
    *r.vars.get(&n).unwrap_or_else(|| panic!("#{n} is not set:\n{prog}"))
}

struct Case {
    input: &'static str,
    inside: bool,
    stop: fn(&Stop) -> bool,
}

const CASES: [Case; 3] = [
    Case { input: "probe_t99_bore_g55.cnc", inside: true, stop: |s| *s == Stop::M30 },
    Case { input: "probe_t99_boss_g55.cnc", inside: false, stop: |s| *s == Stop::M30 },
    // #7106: a measure-only result in tolerance runs on to the end.
    Case { input: "probe_t99_bore_none.cnc", inside: true, stop: |s| *s == Stop::M30 },
];

#[test]
fn bore_and_boss_report_the_x_and_y_diameter_error_in_the_program_unit() {
    for (name, c) in POSTS.iter().flat_map(|n| CASES.iter().map(move |c| (*n, c))) {
        for (units, scale, unit) in [("mm", 1.0, "MM"), ("inch", 25.4, "IN")] {
            // X 0.08 mm wide, Y 0.06 mm narrow; then a part of the nominal size.
            for (half, want) in [([NOMINAL_R + 0.04, NOMINAL_R - 0.03], [0.08, -0.06]), ([NOMINAL_R; 2], [0.0, 0.0])] {
                let label = format!("{name} {} {units} half widths {half:?}", c.input);
                let prog = post_to(name, c.input, units);
                let r = run(&prog, c.inside, half);
                assert!((c.stop)(&r.stop), "{label}: stop {:?}\n{prog}", r.stop);
                for (a, n) in [(0usize, 192u32), (1, 193)] {
                    let got = var(&r, n, &prog) * scale;
                    assert!((got - want[a]).abs() <= EPS_MM, "{label}: #{n} = {got} mm, want {} mm\n{prog}", want[a]);
                    // The centre stays the centre: #190/#191 read the shift, not the size.
                    let centre = var(&r, n - 2, &prog) * scale;
                    assert!((centre - SHIFT[a]).abs() <= EPS_MM, "{label}: #{} = {centre} mm, want {} mm", n - 2, SHIFT[a]);
                }
                for (ax, n) in [("X", 192), ("Y", 193)] {
                    let line = format!("DEBUG, PROBE {ax} DIA ERROR #{n} {unit}");
                    assert!(r.debug_lines.iter().any(|l| l.trim() == line), "{label}: no {line:?} in {:?}\n{prog}", r.debug_lines);
                }
            }
        }
    }
}

#[test]
fn the_diameter_error_is_written_from_the_opposite_trips_and_the_nominal_span() {
    // The bore's nominal trips stand 2 mm (the ball radius) inside each wall: 16 mm
    // apart. The boss's stand outside: 24 mm apart. Trip k is kept in #(100+3k)..: #100 is
    // the +X wall's X, #103 the -X wall's; #107 the +Y wall's Y, #110 the -Y wall's.
    for name in POSTS {
        for (input, span) in [("probe_t99_bore_g55.cnc", "16"), ("probe_t99_boss_g55.cnc", "24")] {
            let prog = post_to(name, input, "mm");
            assert!(prog.contains(&format!("\n#192=[[#100-#103]-{span}]\n")), "{name} {input}:\n{prog}");
            assert!(prog.contains(&format!("\n#193=[[#107-#110]-{span}]\n")), "{name} {input}:\n{prog}");
        }
    }
}

#[test]
fn preview_shows_no_diameter_report() {
    for (name, c) in POSTS.iter().flat_map(|n| CASES.iter().map(move |c| (*n, c))) {
        let prog = post_to(name, c.input, "mm");
        let mut cfg = config();
        cfg.task = false;
        let r = linuxcnc_probe::run(&prog, cfg, &material(c.inside, [NOMINAL_R; 2])).unwrap_or_else(|e| panic!("{e}\n{prog}"));
        assert!(
            r.debug_lines.iter().all(|l| !l.contains("DIA ERROR")),
            "{name} {}: a DIA report in preview: {:?}",
            c.input,
            r.debug_lines
        );
    }
}

#[test]
fn edge_corner_and_face_find_no_size() {
    for input in ["probe_t99_face_g55.cnc", "probe_t99_edge_g55.cnc", "probe_t99_corner_g55.cnc"] {
        let prog = post(input, "mm");
        assert!(!prog.contains("DIA ERROR"), "{input}:\n{prog}");
        assert!(!recorded::input(input).contains(" SIZE "), "{input}");
    }
}

/// A size stays High - Low - Span after the mirror of an inverted axis
/// (`post::invert`): on a mirrored axis the plus-side trip is the other
/// touch, so the translation swaps Low and High; the span (a distance) stays.
#[test]
fn a_mirrored_size_keeps_its_high_trip_on_the_plus_side() {
    for input in ["inverted_probe_bore.cnc", "inverted_probe_boss.cnc"] {
        for (x, y) in [(true, false), (false, true), (false, false)] {
            let flip = invert::Flip { x, y, z: false };
            let mirrored = invert::translate_with(recorded::input_records(input), flip, true).expect("translates");
            let mut expect = HashMap::new();
            let mut sizes = Vec::new();
            for r in &mirrored {
                match r {
                    cnc::Record::Touch(t) => {
                        if let Some(k) = t.measure {
                            expect.insert(k, t.expect);
                        }
                    }
                    cnc::Record::Found(f) => sizes.clone_from(&f.sizes),
                    _ => {}
                }
            }
            assert_eq!(sizes.len(), 2, "{input} flip x {x} y {y}");
            for s in &sizes {
                let span = expect[&s.high][s.axis] - expect[&s.low][s.axis];
                assert!((span - s.span).abs() < 1e-9, "{input} flip x {x} y {y} axis {}: trip span {span}, size span {}", s.axis, s.span);
            }
        }
    }
}

#[test]
fn a_size_record_that_does_not_match_its_axis_is_refused() {
    let good = recorded::input("probe_t99_bore_g55.cnc");
    assert!(good.contains(" SIZE X 16000 1 0 SIZE Y 16000 3 2\n"), "{good}");
    cnc::parse(&good).expect("the recorded stream parses");
    for (bad, why) in [
        (" SIZE X 16000 1 0 SIZE Y 16000 0 1\n", "a measurement of another axis"),
        (" SIZE X 16000 1 1 SIZE Y 16000 3 2\n", "the same measurement twice"),
        (" SIZE X 0 1 0 SIZE Y 16000 3 2\n", "a zero span"),
        (" SIZE X 16000 1 0 SIZE X 16000 1 0\n", "an axis sized twice"),
        (" SIZE Z 16000 1 0 SIZE Y 16000 3 2\n", "an axis that no AXIS finds"),
        (" SIZE X 16000 1\n", "a missing measurement"),
    ] {
        let text = good.replace(" SIZE X 16000 1 0 SIZE Y 16000 3 2\n", bad);
        assert!(cnc::parse(&text).is_err(), "{why} must be refused:\n{text}");
    }
}
