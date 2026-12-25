//! #2587 (slice b): the play seed of a posted program, built from the
//! arguments of `camcraft-sim check` with no world: one play op per
//! section in the stock's frame, the NC line of each played move, and a
//! named refusal for each move the seed cannot place. `FieldPlay` builds
//! and plays the seed to its end.
//!
//! Gate map: covers camcraft-simview src/play_seed.rs and src/check.
//!
//! Provenance: our own fixtures; the catalog program is our own example.

use camcraft_sim::play::FieldPlay;
use camcraft_simview::check::args::{parse, Args, Parsed};
use camcraft_simview::play_seed::{seed, PlaySeed};

use super::{at, program, tmp, STOCK, TOOLS};

fn args(nc: &str, extra: &[&str]) -> Args {
    let mut raw: Vec<String> = [nc, "--dialect", "fanuc", "--stock", STOCK, "--tools", TOOLS].iter().map(|s| (*s).to_owned()).collect();
    raw.extend(extra.iter().map(|s| (*s).to_owned()));
    let Ok(Parsed::Run(a)) = parse(&raw) else { panic!("the arguments parse: {raw:?}") };
    *a
}

fn seeded(name: &str, nc: &str, extra: &[&str]) -> Result<PlaySeed, String> {
    seed(&args(&tmp(name, nc), extra))
}

#[test]
fn play_seed_plays_the_slot_program_with_the_nc_line_of_each_move() {
    // The slot program: the rapids of lines 8-9, the plunge of line 10, the slot of line 11
    // and the retract of line 12, all with T1 (10 mm) in G54.
    let s = seeded("seed-slot.nc", &program(""), &["--start", "-30,0,20"]).expect("the slot program seeds");
    assert_eq!(s.lines, vec![8, 9, 10, 11, 12]);
    let ops = &s.inputs.ops;
    assert_eq!(ops.len(), 1);
    assert_eq!(ops[0].name, "T1 (line 8)");
    assert_eq!(ops[0].moves.len(), s.lines.len());
    assert!((ops[0].radius - 5.0).abs() < 1e-12 && !ops[0].ball && !ops[0].drill);
    assert!(s.inputs.part.is_none() && s.inputs.tol.is_err() && s.inputs.rest.is_empty());
    assert_eq!(s.inputs.stock_facets.len(), 12);
    // An NC line maps to its playback position and back.
    assert_eq!(s.position_of(11), Some(3));
    assert_eq!(s.line_at(3), Some(11));
    assert_eq!(s.position_of(13), None);
    assert_eq!(s.line_at(s.lines.len()), None);
    // The seed plays with no world: the field builds and cuts each move.
    let mut play = FieldPlay::from_seed(s.inputs.clone()).expect("the seed builds a field");
    assert_eq!(play.index().total(), s.lines.len());
    assert_eq!(play.seek(s.lines.len()), Ok(true));
}

#[test]
fn play_seed_moves_a_section_of_another_work_offset_into_the_stock_frame() {
    // Line 12 selects G55, 10 mm along +X of G54: the rapid of line 13 to G55 X0 plays at X10.
    let nc = program("G55\nG0 X0. Y0. Z10.\n");
    let s = seeded("seed-g55.nc", &nc, &["--start", "-30,0,20", "--wcs", "G54=0,0,50", "--wcs", "G55=10,0,50"]).expect("both origins are given");
    let ops = &s.inputs.ops;
    assert_eq!(ops.len(), 2, "{:?}", ops.iter().map(|o| &o.name).collect::<Vec<_>>());
    assert_eq!(ops[1].name, "T1 (line 13)");
    let to = ops[1].moves[0].to;
    assert!((to.x - 10.0).abs() < 1e-9 && to.y.abs() < 1e-9 && (to.z - 10.0).abs() < 1e-9, "{to:?}");
    // Without the origins the start of line 13 is not known: refused by line.
    let e = seeded("seed-g55-bare.nc", &nc, &[]).expect_err("the G55 origin is not given");
    assert!(e.contains(": lines 13: ") && e.contains("after a change of work offset") && e.contains("does not guess one"), "{e}");
}

#[test]
fn play_seed_refuses_reference_moves_with_no_known_position_by_line() {
    let nc = at("examples/catalog/2d/first-part/first-part.nc");
    let tools = "T1=6:flute=30:holder=30x40,T2=6:flute=20:holder=30x40,T3=10:flute=25:holder=40x40";
    let raw: Vec<String> = [nc.as_str(), "--dialect", "fanuc", "--stock", "-50,-30,0,50,30,20", "--tools", tools].iter().map(|s| (*s).to_owned()).collect();
    let Ok(Parsed::Run(a)) = parse(&raw) else { panic!("the arguments parse") };
    let e = seed(&a).expect_err("the closing G28 moves have no known position");
    assert!(e.contains(": lines ") && e.contains("a G28, G30 or G53 move") && e.contains("the play seed does not guess one"), "{e}");
}

#[test]
fn play_seed_refuses_a_section_cut_at_an_a_index_by_line() {
    // Line 13 indexes to A90, line 14 rapids in the part frame, line 15 turns back to A0.
    let nc = program("G0 Z50.\nG0 A90.\nG0 X-30. Y-5. Z30.\nG0 A0.\n");
    let e = seeded("seed-a90.nc", &nc, &["--wcs", "G54=0,0,50", "--start", "-30,0,100", "--indexed-a", "+X"]).expect_err("part-frame moves");
    assert!(e.contains("cut at A90 (indexed A axis): the play seed does not play part-frame moves"), "{e}");
}

#[test]
fn play_seed_shares_the_unmapped_tool_refusal_of_the_check() {
    let e = seeded("seed-t2.nc", &program("T2 M6\nG0 Z20.\n"), &[]).expect_err("T2 is not in --tools");
    assert!(e.contains("line 13: the program uses T2, and --tools does not state it"), "{e}");
}
