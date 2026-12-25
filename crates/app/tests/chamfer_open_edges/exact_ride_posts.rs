//! #6594 S3a: the posted numbers of an exact ride. The program text is read
//! back, and every cutting move must stand on the true outline of the
//! made-up plate: arcs by their centre words, chords by their middle.
//!
//! Provenance: our own plate and our own reader of RS-274 words; no vendor
//! material.

use camcraft_app::commands::{CreateSetup, SetUnits};
use camcraft_app::operation::{Height, OpParams};
use camcraft_app::{posting, units::Unit};

use super::exact_ride::{chamfered, doc, trace, Doc, H, L, R};
use super::{params, Side};

/// One cutting move of the program, mm: `arc` is the centre and the sense.
struct Cut {
    from: [f64; 2],
    to: [f64; 2],
    z: f64,
    arc: Option<([f64; 2], bool)>,
}

/// The G1, G2 and G3 moves with X or Y words, with the modal words held.
fn cuts(program: &str) -> Vec<Cut> {
    let mut scale = 1.0;
    let mut mode = 0;
    let (mut at, mut z) = ([f64::NAN; 2], f64::NAN);
    let mut out = Vec::new();
    for line in program.lines() {
        let line = line.split('(').next().unwrap_or_default();
        if line.starts_with(['%', 'O', ':']) {
            continue;
        }
        let mut words: Vec<(char, f64)> = Vec::new();
        let mut rest = line;
        while let Some(i) = rest.find(|c: char| c.is_ascii_uppercase()) {
            let letter = rest[i..].chars().next().expect("a letter");
            let tail = &rest[i + 1..];
            let end = tail.find(|c: char| !(c.is_ascii_digit() || "+-.".contains(c))).unwrap_or(tail.len());
            if let Ok(v) = tail[..end].parse::<f64>() {
                words.push((letter, v));
            }
            rest = &tail[end..];
        }
        for (_, g) in words.iter().filter(|(l, _)| *l == 'G') {
            match *g as i32 {
                20 => scale = 25.4,
                21 => scale = 1.0,
                // A block in machine coordinates moves no cut.
                m @ (0..=3 | 28 | 53) => mode = m,
                _ => {}
            }
        }
        let word = |l: char| words.iter().find(|(k, _)| *k == l).map(|(_, v)| v * scale);
        if matches!(mode, 28 | 53) {
            mode = 0;
            continue;
        }
        let from = at;
        at = [word('X').unwrap_or(at[0]), word('Y').unwrap_or(at[1])];
        z = word('Z').unwrap_or(z);
        if mode == 0 || (word('X').is_none() && word('Y').is_none()) {
            continue;
        }
        let arc = (mode > 1).then(|| ([from[0] + word('I').unwrap_or(0.0), from[1] + word('J').unwrap_or(0.0)], mode == 3));
        out.push(Cut { from, to: at, z, arc });
    }
    out
}

/// The distance of `p` to the outline of the plate: two straight sides and
/// two half circles about (L, 0) and (-L, 0).
fn off(p: [f64; 2]) -> f64 {
    if p[0].abs() <= L { (p[1].abs() - R).abs() } else { ((p[0].abs() - L).hypot(p[1]) - R).abs() }
}

/// Posts the operation and checks every cut against the outline and the
/// budget. The answer is the cuts.
fn posted(d: &Doc, case: &str) -> Vec<Cut> {
    d.why().unwrap_or_else(|e| panic!("{case}: {e}"));
    let p = posting::post_setup_unwritten(&d.w).unwrap_or_else(|e| panic!("{case}: {e}"));
    let all = cuts(&p.program);
    assert!(!all.is_empty(), "{case}:\n{}", p.program);
    for c in &all {
        let mid = match c.arc {
            None => [(c.from[0] + c.to[0]) * 0.5, (c.from[1] + c.to[1]) * 0.5],
            Some((o, ccw)) => {
                let (u, v) = ([c.from[0] - o[0], c.from[1] - o[1]], [c.to[0] - o[0], c.to[1] - o[1]]);
                let (a, b) = (u[1].atan2(u[0]), v[1].atan2(v[0]));
                let tau = std::f64::consts::TAU;
                let half = if ccw { (b - a).rem_euclid(tau) } else { -(a - b).rem_euclid(tau) } * 0.5;
                let r = u[0].hypot(u[1]);
                [o[0] + r * (a + half).cos(), o[1] + r * (a + half).sin()]
            }
        };
        for p in [c.from, mid, c.to] {
            assert!(off(p) <= 0.009, "{case}: {p:?} is {} mm off the outline", off(p));
        }
    }
    all
}

/// The arcs of `cuts` with their turned length on the right and the left end.
fn arcs(cuts: &[Cut]) -> Vec<&Cut> {
    cuts.iter().filter(|c| c.arc.is_some()).collect()
}

#[test]
fn a_chamfer_posts_its_half_circles_as_arcs_about_the_true_centres() {
    for (climb, inch) in [(true, false), (false, false), (true, true)] {
        let case = format!("climb {climb}, inch {inch}");
        let mut d = doc(|_| ());
        if inch {
            d.h.execute(&d.w, SetUnits::new(&d.w, Unit::Inches).expect("inch"));
        }
        let mut p = params();
        if let OpParams::Chamfer2D { climb: c, side, .. } = &mut p {
            (*c, *side) = (climb, Side::Auto);
        }
        d.make(p);
        let all = posted(&d, &case);
        let arcs = arcs(&all);
        for x in [L, -L] {
            let turned: f64 = arcs
                .iter()
                .filter_map(|c| c.arc.map(|(o, _)| (c, o)))
                .filter(|(_, o)| (o[0] - x).hypot(o[1]) <= 0.008)
                .map(|(c, o)| {
                    let (u, v) = ([c.from[0] - o[0], c.from[1] - o[1]], [c.to[0] - o[0], c.to[1] - o[1]]);
                    (u[0] * v[1] - u[1] * v[0]).atan2(u[0] * v[0] + u[1] * v[1]).abs()
                })
                .sum();
            // The middle check above says which way round; here the length. The
            // loop can start on a half circle, with one short chord there.
            assert!((turned - std::f64::consts::PI).abs() < 0.03, "{case}: {turned} rad about ({x}, 0)");
        }
        // An outside edge, cut with climb, runs clockwise.
        assert!(arcs.iter().all(|c| c.arc.is_some_and(|(_, ccw)| ccw != climb)), "{case}");
        // The tip runs the width under the edge (45 degrees).
        assert!(all.iter().all(|c| (c.z - (H - 1.0)).abs() < 0.001_4), "{case}");
    }
}

#[test]
fn a_trace_posts_chords_on_the_outline_at_its_level() {
    for inch in [false, true] {
        let mut d = doc(|_| ());
        if inch {
            d.h.execute(&d.w, SetUnits::new(&d.w, Unit::Inches).expect("inch"));
        }
        let mut p = trace();
        if let OpParams::Trace { bottom_z, stepdown, .. } = &mut p {
            (*bottom_z, *stepdown) = (Height::fixed(H - 0.3), 0.15);
        }
        d.make(p);
        let all = posted(&d, &format!("inch {inch}"));
        assert!(arcs(&all).is_empty(), "a Trace writes the points of its loop");
        for z in [H - 0.15, H - 0.3] {
            let length: f64 = all.iter().filter(|c| (c.z - z).abs() < 0.001_4).map(|c| (c.to[0] - c.from[0]).hypot(c.to[1] - c.from[1])).sum();
            let whole = 4.0 * L + 2.0 * std::f64::consts::PI * R;
            assert!((length - whole).abs() < 0.05, "inch {inch}, level {z}: {length} of {whole} mm");
        }
    }
}

#[test]
fn an_output_without_the_ride_takes_its_own_script_and_gets_no_note() {
    let mut d = chamfered(|_| ());
    for name in ["S1", "S2"] {
        d.h.execute(&d.w, CreateSetup::new(&d.w, Some(name), None).expect("setup"));
    }
    d.generate();
    d.why().expect("in the first setup");
    let own = format!("{}\n// my own\n", posting::builtin_post_text("Fanuc").expect("Fanuc"));
    let options = |setup: &str| posting::program_options_for_script(&d.w, &own, None, Some(setup), None);
    assert!(options("S1").is_err_and(|e| e.contains("a post script of your own")));
    options("S2").expect("no ride in this setup");
    let notes = |setups: &[&str], op: Option<&str>| {
        let setups: Vec<String> = setups.iter().map(|s| (*s).to_owned()).collect();
        let id = posting::document_program_id_for_op(&d.w, 1, &setups, op).expect("an id");
        id.notes.iter().filter(|n| n.contains("Exact edges")).count()
    };
    assert_eq!([notes(&[], None), notes(&["S1"], None), notes(&["S1", "S2"], None), notes(&[""], None)], [1; 4]);
    assert_eq!(notes(&["S2"], None), 0);
    assert_eq!((notes(&["S1"], Some("CHM")), notes(&["S1"], Some("OTHER"))), (1, 0));
}
