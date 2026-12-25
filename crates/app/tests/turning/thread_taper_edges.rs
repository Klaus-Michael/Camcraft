//! The tapered-thread edges of review 6430117984 (#5565): a `THREAD ...
//! TAPER` record without its `PARAM TaperThread` is refused by a post with
//! no taper word, once; the Fanuc G76 cycle takes an end root that falls
//! between two microns at either taper sign (the record writes `EY` and
//! `MINOR` rounded apart) under G21 and G20, and the end root of a 1/2-14
//! NPT; it refuses a taper under one least increment by name; the G32
//! passes of a negative taper shrink toward the chuck under G21 and G20.
//! A submodule of `thread_taper` (its fixture); every number by hand.
//!
//! Provenance: the 1 in 16 pipe taper and the 1/2-14 NPT size are the
//! public standard's (ASME B1.20.1); the checks are our own.
//!
//! Gate map (M4.4): covers post::post (the taperThreading law on the
//! THREAD record), the Fanuc lathe post's G76 and G32 taper words,
//! camcraft_app::posting (stream_records).
//! Lane shape (M4.4): all tests here run in seconds.

use super::*;
use camcraft_app::post::cnc::Record;

const TORMACH: &str = include_str!("../../../../assets/posts/tormach-lathe.cps");

/// (program, every warning) of a stream through `script`, gate-free,
/// in inch (G20) when `inch`.
fn post_in(world: &World, script: &str, records: &[Record], options: PostOptions, inch: bool) -> (String, Vec<String>) {
    let mut opts = posting::options_value(options);
    if inch {
        opts["Units"] = "inch".into();
    }
    let out = engine::run_with(script, &posting::machine_value(world), &cnc::serialize(records), &opts)
        .expect("the script runs");
    (out.program, out.warnings)
}

/// The line of `prog` that starts with `head` (empty when none does).
fn line_of<'a>(prog: &'a str, head: &str) -> &'a str {
    prog.lines().find(|l| l.starts_with(head)).unwrap_or_default()
}

/// BLOCKER 1: the THREAD record is the canonical one - a stream that
/// carries `TAPER` without the optional PARAM is refused all the same by
/// Haas and Tormach, never posted as a straight G76; with both, one
/// refusal.
#[test]
fn a_taper_record_without_its_param_is_refused_by_a_post_with_no_taper_word() {
    let (world, _h) = thread_world(PIPE_TAPER);
    let full = posting::stream_records(&world).expect("generated");
    let bare: Vec<Record> = full
        .iter()
        .filter(|r| !matches!(r, Record::Param { name, .. } if name == "TaperThread"))
        .cloned()
        .collect();
    assert_eq!(bare.len() + 1, full.len(), "the PARAM was there to strip");
    assert!(bare.iter().any(|r| matches!(r, Record::Thread(Some(t)) if t.taper == PIPE_TAPER)));
    for (name, script) in [("haas", HAAS), ("tormach", TORMACH)] {
        for records in [&full, &bare] {
            for options in [PostOptions::default(), g76()] {
                let (prog, warns) = post(&world, script, records, options);
                let said = warns
                    .iter()
                    .filter(|w| w.contains("operation TH1") && w.contains("does not declare taperThreading"))
                    .count();
                assert_eq!(said, 1, "{name}, {} records: {warns:?}", records.len());
                assert_eq!(line_of(&prog, "G76"), "", "{name}: no straight cycle: {prog}");
            }
        }
    }
}

/// BLOCKER 2: roots 4.6125 (+1/16) and 4.5625 (-1/16) at z 8 sit half a
/// micron off the lattice, so `EY` and `MINOR` round 1 µm apart - the
/// cycle still stands on its minor diameter. By hand, R = the radius at
/// Z16 minus at Z8 = -taper/2 x 8: -0.25 (G20: -0.0098) for +1/16.
#[test]
fn the_fanuc_g76_cycle_takes_an_end_root_between_microns_at_either_sign() {
    for (major, taper, r_mm, r_in) in [(5.8125, PIPE_TAPER, "R-0.25", "R-0.0098"), (5.7625, -PIPE_TAPER, "R0.25", "R0.0098")] {
        let (world, mut history) = thread_world_at(taper, major);
        history.execute(&world, SetPostOptions::new(&world, g76()).expect("G76 chosen"));
        let records = posting::stream_records(&world).expect("generated");
        let text = cnc::serialize(&records);
        assert!(text.contains(&format!(" TAPER {taper:.6}\n")), "{text}");
        for (inch, r) in [(false, r_mm), (true, r_in)] {
            let (prog, warns) = post_in(&world, FANUC, &records, g76(), inch);
            assert!(warns.is_empty(), "{taper}, inch {inch}: {warns:?}");
            assert!(prog.contains(if inch { "G20" } else { "G21" }), "{prog}");
            assert!(line_of(&prog, "G76 X").contains(&format!(" {r} P")), "{taper}, inch {inch}: {prog}");
        }
    }
}

/// Move the radial word of `p` (the one off the axis) outward by `d`.
fn lift(p: &mut [f64; 3], d: f64) {
    let i = usize::from(p[1].abs() > p[0].abs());
    p[i] += d.copysign(p[i]);
}

/// The end root of a 1/2-14 NPT, 9.21657 (`EY 9217`, `MINOR 18433`): the
/// +1/16 cycle record lifted onto it posts its G76 at X18.434, R-0.25.
#[test]
fn the_fanuc_g76_cycle_takes_the_end_root_of_a_half_inch_npt() {
    let (world, mut history) = thread_world(PIPE_TAPER);
    history.execute(&world, SetPostOptions::new(&world, g76()).expect("G76 chosen"));
    let mut records = posting::stream_records(&world).expect("generated");
    let d = 9.21657 - (MAJOR - DEPTH);
    for r in &mut records {
        if let Record::Thread(Some(t)) = r {
            lift(&mut t.start, d);
            lift(&mut t.end, d);
            t.major_diameter += 2.0 * d;
            t.minor_diameter += 2.0 * d;
        }
    }
    let text = cnc::serialize(&records);
    assert!(text.contains("EY 9217 ") || text.contains("EX 9217 "), "{text}");
    assert!(text.contains(" MINOR 18433 "), "{text}");
    let (prog, warns) = post_in(&world, FANUC, &records, g76(), false);
    assert!(warns.is_empty(), "{warns:?}");
    assert!(line_of(&prog, "G76 X").starts_with("G76 X18.434 Z8. R-0.25 P"), "{prog}");
}

/// fanuc-lathe.cps g76Why: a taper whose R word rounds to no least
/// increment over the thread would state a straight G76 - refused by
/// name (G21 and G20).
#[test]
fn the_fanuc_g76_cycle_refuses_a_taper_under_one_least_increment() {
    let (world, mut history) = thread_world(0.0);
    history.execute(&world, SetPostOptions::new(&world, g76()).expect("G76 chosen"));
    let mut records = posting::stream_records(&world).expect("generated");
    for r in &mut records {
        if let Record::Thread(Some(t)) = r {
            t.taper = 1e-5; // R = 4e-5 mm over the 8 mm thread
        }
    }
    for inch in [false, true] {
        let (prog, warns) = post_in(&world, FANUC, &records, g76(), inch);
        assert!(warns.iter().any(|w| w.contains("less than the program's least increment")), "inch {inch}: {warns:?}");
        assert_eq!(line_of(&prog, "G76 X"), "", "{prog}");
    }
}

/// SHOULD-FIX 6: a -1/16 taper (shrinking toward the chuck) through G32:
/// every half-turn of a pass falls 0.0625 of diameter (G20: 0.0025), the
/// root ends at radius 4.55 at z 8.
#[test]
fn the_fanuc_g32_passes_of_a_negative_taper_shrink_toward_the_chuck() {
    let (world, _h) = thread_world_at(-PIPE_TAPER, 5.75);
    let records = posting::stream_records(&world).expect("generated");
    for (inch, step, tol) in [(false, -0.0625, 0.002), (true, -0.0625 / 25.4, 0.00015)] {
        let (prog, warns) = post_in(&world, FANUC, &records, PostOptions::default(), inch);
        assert!(warns.is_empty(), "inch {inch}: {warns:?}");
        let g32: Vec<&str> = prog.lines().filter(|l| l.starts_with("G32")).collect();
        assert_eq!(g32.len(), 3 * 8, "{prog}");
        for pass in g32.chunks(8) {
            for w in pass.windows(2) {
                let d = x_of(w[1]) - x_of(w[0]);
                assert!((d - step).abs() < tol, "inch {inch}, {w:?}: {d}");
            }
        }
        if !inch {
            assert_eq!(g32.last().copied(), Some("G32 X9.1 Z8. F2."), "{prog}");
        }
    }
}
