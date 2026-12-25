//! #7522: the air-cut kit of the horizontal A-swivel / B-rotary machine
//! (`assets/machines/horizontal-ab-5axis-g550style.mch`, the five-axis mill
//! of the game Milling Machine Simulator 2) through `fanuc.cps` with
//! `toolOffsetWords: mounted`. Three programs, each compared with its
//! golden in `docs/tester-kits/horizontal-ab-5axis-mms2/`:
//!
//! - `indexed_faces.nc` (3+2): the four sides at A0 with B 0/90/180/270 in
//!   one section (B unwinds to 270, it does not turn back to -90), then the
//!   top face at A90 with B 0, 90, 180 and -90, one section each.
//! - `tcp_cone.nc` (continuous 5-axis): the tool tip held at one point
//!   20 mm over the top face while B turns a full turn and A swings 50..70;
//!   then a flowline air pass where the tip moves while B turns.
//! - the A limits and the B winding are in `horizontal_ab_limits.rs`.
//!
//! Each program is read back with a forward model of the machine (the
//! letters `Ry(B)·Rx(A)·Z` in the part frame, A word = -A letter for the
//! `table_rh` A) and the tool body (a 10 mm cylinder 80 mm long from the
//! tip) is held clear of the 100 mm test cube (top face centre at the work
//! origin, table normal +Y) at each block end and at 16 points inside each
//! block, the five axes moving in a straight line as G43.4 moves them.
//!
//! Provenance: our own streams and rigid-body math; G43.4 behaviour (the tip
//! in the work frame, the angles interpolated with it) from the player's
//! statement of the game control in #7522 and the FANUC tool centre point
//! control description already cited in `fanuc.cps`.
//!
//! Regenerate the goldens after an intentional change, then read the diff:
//! `WRITE_GOLDEN=1 cargo test -p camcraft-post --test script_rotary horizontal_ab`
//!
//! Gate map: covers assets/machines/horizontal-ab-5axis-g550style.mch,
//! assets/posts/fanuc.cps (toolOffsetWords, tilt), cl::tilt_chain (unwound),
//! post::tilt_chain, machine::tilt_chain.

use camcraft_post::machine::parse_mch;
use camcraft_post::post::{engine, machine::mirror};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

pub(super) const MCH: &str = "assets/machines/horizontal-ab-5axis-g550style.mch";
const KIT: &str = "docs/tester-kits/horizontal-ab-5axis-mms2";
/// The test cube: X -50..50, Y -100..0 (the top face at Y 0), Z -50..50.
const CUBE: [[f64; 2]; 3] = [[-50.0, 50.0], [-100.0, 0.0], [-50.0, 50.0]];
const TOOL_RADIUS: f64 = 5.0;
const TOOL_LENGTH: f64 = 80.0;

pub(super) fn repo(rel: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").join(rel)
}

pub(super) fn read(rel: &str) -> String {
    std::fs::read_to_string(repo(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"))
}

pub(super) fn machine() -> Value {
    mirror(&parse_mch(&read(MCH)).unwrap_or_else(|e| panic!("{MCH} parses: {e}")))
}

pub(super) fn mounted() -> Value {
    json!({ "Units": "mm", "toolOffsetWords": "mounted" })
}

pub(super) fn post(stream: &str) -> Result<engine::PostOutput, String> {
    engine::run_with(&read("assets/posts/fanuc.cps"), &machine(), stream, &mounted()).map_err(|e| e.to_string())
}

/// A stream record word: mm and deg in thousandths.
fn m(v: f64) -> i64 {
    (v * 1000.0).round() as i64
}

/// One pose as stream words: the tip (mm) and the pose letters (deg).
pub(super) fn pose(tip: [f64; 3], a: f64, b: f64) -> String {
    format!("X {} Y {} Z {} A {} B {} C 0", m(tip[0]), m(tip[1]), m(tip[2]), m(a), m(b))
}

pub(super) fn section(name: &str, body: &str) -> String {
    format!(
        "PARAM WorkOffset 1\nPARAM OperationName {name}\nPARAM ClearancePlane 200\nPARAM RetractPlane 200\nPARAM SpindleSpeed 1000\nSECTION\n{body}ENDSECTION\n"
    )
}

pub(super) fn head() -> String {
    String::from("; HSMW-CNC v1\nTOOL 1 T1\n")
}

/// The pose letters' tool axis in the part frame: Ry(B)·Rx(A)·Z.
pub(super) fn axis(a: f64, b: f64) -> [f64; 3] {
    let (sa, ca) = a.to_radians().sin_cos();
    let (sb, cb) = b.to_radians().sin_cos();
    [sb * ca, -sa, cb * ca]
}

/// A square of side 80 on a face, at `gap` off it along `n`; `u`, `v` span
/// the face, `c` is the face centre.
fn square(c: [f64; 3], n: [f64; 3], u: [f64; 3], v: [f64; 3], gap: f64, a: f64, b: f64) -> String {
    let at = |s: f64, t: f64, g: f64| [0, 1, 2].map(|k| c[k] + n[k] * g + u[k] * s + v[k] * t);
    let mut out = format!("Rapid {}\n", pose(at(0.0, 0.0, 100.0), a, b));
    out += &format!("Feed {} F 500000\n", pose(at(-40.0, -40.0, gap), a, b));
    for (s, t) in [(40.0, -40.0), (40.0, 40.0), (-40.0, 40.0), (-40.0, -40.0)] {
        out += &format!("Feed {} F 500000\n", pose(at(s, t, gap), a, b));
    }
    out += &format!("Rapid {}\n", pose(at(0.0, 0.0, 100.0), a, b));
    out
}

/// 3+2: the four sides at A0 (B 0, 90, 180 and the stream's -90), then the
/// top face at A90 (letter A -90) with four B, one section each.
pub(super) fn indexed_stream() -> String {
    let mut s = head();
    let mut sides = String::new();
    for b in [0.0_f64, 90.0, 180.0, -90.0] {
        let n = axis(0.0, b);
        let c = [n[0] * 50.0, -50.0, n[2] * 50.0];
        let u = [n[2], 0.0, -n[0]];
        sides += &square(c, n, u, [0.0, 1.0, 0.0], 10.0, 0.0, b);
    }
    s += &section("SIDES A0", &sides);
    for b in [0.0, 90.0, 180.0, -90.0] {
        let top = square([0.0; 3], [0.0, 1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0], 10.0, -90.0, b);
        s += &section(&format!("TOP A90 B{b}"), &top);
    }
    s
}

/// Continuous 5-axis: the tip held 20 mm over the top-face centre while B
/// turns 0..360 and the tilt from the table normal swings 20..40 deg (A word
/// 70..50); then a flowline: the tip moves X -40..40 at 20 mm while B turns
/// -30..30 at a 30 deg tilt.
pub(super) fn cone_stream() -> String {
    head() + &cone_section() + &flow_section()
}

fn cone_section() -> String {
    let tip = [0.0, 20.0, 0.0];
    let tilt = |k: i32| -60.0 - 10.0 * (f64::from(k) * 5.0).to_radians().sin(); // the A letter
    let wrap = |b: f64| if b > 180.0 { b - 360.0 } else { b };
    let mut cone = format!("Rapid {}\n", pose([0.0, 120.0, 0.0], tilt(0), 0.0));
    cone += &format!("Feed {} F 500000\n", pose(tip, tilt(0), 0.0));
    for k in 1..=72 {
        cone += &format!("Feed {} F 500000\n", pose(tip, tilt(k), wrap(f64::from(k) * 5.0)));
    }
    cone += &format!("Rapid {}\n", pose([0.0, 120.0, 0.0], tilt(72), 0.0));
    section("TCP CONE", &cone)
}

fn flow_section() -> String {
    let mut flow = format!("Rapid {}\n", pose([-40.0, 120.0, 0.0], -60.0, -30.0));
    for k in 0..=12 {
        let x = -40.0 + 80.0 * f64::from(k) / 12.0;
        flow += &format!("Feed {} F 500000\n", pose([x, 20.0, 0.0], -60.0, -30.0 + 5.0 * f64::from(k)));
    }
    flow += &format!("Rapid {}\n", pose([40.0, 120.0, 0.0], -60.0, 30.0));
    section("FLOWLINE", &flow)
}

/// The modal [X, Y, Z, A, B] after each motion block that states a word of
/// them, under G43.4 (the tip in the work frame).
pub(super) fn blocks(program: &str) -> Vec<[f64; 5]> {
    let mut at = [f64::NAN, f64::NAN, f64::NAN, 0.0, 0.0];
    let mut tcp = false;
    let mut out = Vec::new();
    for l in program.lines() {
        let ws: Vec<&str> = l.split('(').next().unwrap_or("").split_whitespace().collect();
        if ws.contains(&"G43.4") {
            tcp = true;
        }
        if ws.contains(&"G49") {
            tcp = false;
        }
        if ws.iter().any(|w| *w == "G28" || *w == "G53" || *w == "G91") {
            continue; // a machine-frame move: not a tip position
        }
        let mut moved = false;
        for (k, c) in ['X', 'Y', 'Z', 'A', 'B'].iter().enumerate() {
            if let Some(v) = ws.iter().find_map(|w| w.strip_prefix(*c).and_then(|r| r.parse::<f64>().ok())) {
                at[k] = v;
                moved = true;
            }
        }
        if moved && tcp && at[..3].iter().all(|v| v.is_finite()) {
            out.push(at);
        }
    }
    out
}

/// The least distance from the tool body (tip and 80 mm of a 10 mm cylinder
/// along the axis) to the cube, at a block state [X, Y, Z, A word, B word].
fn clearance(p: [f64; 5]) -> f64 {
    let n = axis(-p[3], p[4]);
    (0..=16)
        .map(|i| {
            let s = TOOL_LENGTH * f64::from(i) / 16.0;
            let q = [0, 1, 2].map(|k| p[k] + n[k] * s);
            let d = [0, 1, 2].map(|k| (CUBE[k][0] - q[k]).max(q[k] - CUBE[k][1]).max(0.0));
            (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt() - TOOL_RADIUS
        })
        .fold(f64::INFINITY, f64::min)
}

pub(super) fn least_clearance(p: &[[f64; 5]]) -> f64 {
    let mut least = p.iter().map(|q| clearance(*q)).fold(f64::INFINITY, f64::min);
    for w in p.windows(2) {
        for k in 1..16 {
            let t = f64::from(k) / 16.0;
            least = least.min(clearance([0, 1, 2, 3, 4].map(|i| w[0][i] + (w[1][i] - w[0][i]) * t)));
        }
    }
    least
}

fn golden(name: &str, program: &str) {
    let path = repo(&format!("{KIT}/{name}"));
    if std::env::var_os("WRITE_GOLDEN").is_some() {
        std::fs::write(&path, program).expect("write golden");
    }
    let want = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    assert_eq!(program, want, "{name} moved; regenerate with WRITE_GOLDEN=1 and read the diff");
}

#[test]
fn the_indexed_faces_program_posts_clear_and_matches_its_golden() {
    let out = post(&indexed_stream()).expect("posts");
    assert!(out.warnings.is_empty(), "{:?}\n{}", out.warnings, out.program);
    let p = blocks(&out.program);
    let least = least_clearance(&p);
    assert!(least >= 4.9, "the tool body comes {least} mm from the cube\n{}", out.program);
    // The sides index B 0, 90, 180 and 270 in one section: no turn back.
    let side_b: Vec<f64> = p.iter().filter(|q| q[3].abs() < 1e-9).map(|q| q[4]).collect();
    for want in [90.0, 180.0, 270.0] {
        assert!(side_b.iter().any(|b| (b - want).abs() < 1e-9), "B{want} missing: {side_b:?}");
    }
    assert!(side_b.iter().all(|b| *b >= -1e-9), "a side turned B back below 0: {side_b:?}");
    // The top face is A90 (table face to the spindle) at four B.
    for want in [0.0, 90.0, 180.0, -90.0] {
        assert!(p.iter().any(|q| (q[3] - 90.0).abs() < 1e-9 && (q[4] - want).abs() < 1e-9), "A90 B{want}");
    }
    golden("indexed_faces.nc", &out.program);
}

#[test]
fn the_cone_holds_the_tip_while_b_turns_a_full_turn_and_matches_its_golden() {
    let out = post(&cone_stream()).expect("posts");
    assert!(out.warnings.is_empty(), "{:?}\n{}", out.warnings, out.program);
    let p = blocks(&out.program);
    let least = least_clearance(&p);
    assert!(least >= 4.9, "the tool body comes {least} mm from the cube\n{}", out.program);
    // Each feed of the cone holds the tip at (0, 20, 0) and B climbs to 360
    // with no step back (shortest path, unwound past 180).
    let only = post(&(head() + &cone_section())).expect("the cone alone posts");
    let p = blocks(&only.program);
    let cone: Vec<&[f64; 5]> = p.iter().filter(|q| q[0].abs() < 1e-9 && (q[1] - 20.0).abs() < 1e-9 && q[2].abs() < 1e-9).collect();
    assert!(cone.len() >= 73, "{} cone blocks", cone.len());
    for w in cone.windows(2) {
        let step = w[1][4] - w[0][4];
        assert!((-1e-9..=5.0 + 1e-9).contains(&step), "B steps {step} between {:?} and {:?}", w[0], w[1]);
    }
    assert!((cone.last().map_or(0.0, |q| q[4]) - 360.0).abs() < 1e-9, "the turn ends at B360");
    // The written angles give back the stream's tool axis.
    for (k, q) in cone.iter().enumerate().skip(1) {
        let want = axis(-60.0 - 10.0 * (k as f64 * 5.0).to_radians().sin(), k as f64 * 5.0);
        let have = axis(-q[3], q[4]);
        assert!((0..3).all(|i| (want[i] - have[i]).abs() < 1e-4), "block {k}: {have:?} vs {want:?}");
    }
    golden("tcp_cone.nc", &out.program);
}

#[test]
fn the_kit_writes_no_h_or_d_word_and_no_lathe_word() {
    for stream in [indexed_stream(), cone_stream()] {
        let out = post(&stream).expect("posts");
        for l in out.program.lines() {
            let code = l.split('(').next().unwrap_or("");
            for w in code.split_whitespace() {
                assert!(!w.starts_with('H') && !w.starts_with('D'), "an offset register word: {l}");
                for lathe in ["G32", "G50", "G70", "G71", "G72", "G73", "G74", "G75", "G76", "G96"] {
                    assert_ne!(w, lathe, "a lathe word on the mill: {l}");
                }
            }
        }
        assert!(out.program.contains("G43.4\n") || out.program.lines().any(|l| l.trim() == "G43.4"), "{}", out.program);
    }
}

/// The G and M words that the game's player listed for its control (#7522),
/// as far as a milling program of this kit can use them.
const GAME_WORDS: [&str; 23] = [
    "G00", "G01", "G02", "G03", "G17", "G21", "G28", "G40", "G43", "G43.4", "G49", "G53", "G54", "G80", "G90", "G91",
    "G94", "M3", "M5", "M6", "M8", "M9", "M30",
];

#[test]
fn the_kit_writes_only_words_that_the_game_lists() {
    for stream in [indexed_stream(), cone_stream()] {
        let out = post(&stream).expect("posts");
        for l in out.program.lines() {
            let code = l.split('(').next().unwrap_or("");
            for w in code.split_whitespace().filter(|w| w.starts_with('G') || w.starts_with('M')) {
                assert!(GAME_WORDS.contains(&w), "{w} is not a word of the game's list: {l}");
            }
        }
    }
}

#[test]
fn the_register_default_still_writes_h_on_g43_4() {
    let out = engine::run_with(&read("assets/posts/fanuc.cps"), &machine(), &cone_stream(), &json!({ "Units": "mm" }))
        .expect("posts");
    assert!(out.program.lines().any(|l| l.starts_with("G43.4 H01")), "{}", out.program);
}
