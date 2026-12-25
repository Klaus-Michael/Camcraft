//! The one integration suite of `camcraft-gcode`: NC text in, `cl::Toolpath` sections or a line-numbered refusal out.
//! Provenance: RS-274/NGC (NISTIR 6556), ISO 6983, the LinuxCNC G-code reference and the Haas G04 reference (behaviour only).
//! Gate map: covers camcraft_gcode::{types, lexer, block, block_codes, arc, cycle, cycle_expand, dialect, domain, frame, motion, section, tooling, interp, subprogram, error}.

// #5091: an indexed A axis.
mod a_index;
mod codes_and_dwell;
mod comp_reading;
mod cutter_comp;
mod cutter_comp_held;
mod cutter_comp_refusals;
mod cutter_comp_tangent;
mod cycle_bounds;
mod cycle_rules;
mod degenerate_input;
mod dialects_and_planes;
mod fanuc_g80;
mod frames;
// #8076: the posted Grbl 1.1 program with an indexed A.
mod grbl_indexed_a;
// #5365: the Haas left-hand tap (G74).
mod haas_left_tap;
mod linuxcnc_tap;
mod macro_b;
mod numeric_domain;
mod passive_m;
// #5763: path-control events.
mod path_tolerance;
// #5214: G97 and G92.1 in a safety line.
mod preamble_modes;
mod sections;
mod subprogram;
mod three_axis;
mod tormach_tap;
mod work_offset_data;

use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use camcraft_gcode::{parse_with, GcodeError, ParseOptions, ParsedProgram};

/// Parse `nc` with `options` on a worker thread. Fail on a panic, or when no
/// answer arrives in five seconds (a hang is a failure, not a slow pass).
pub fn parse_in_time(nc: &str, options: &ParseOptions) -> Result<ParsedProgram, GcodeError> {
    let (tx, rx) = mpsc::channel();
    let (nc_owned, opts) = (nc.to_string(), options.clone());
    let worker = thread::spawn(move || {
        let _ = tx.send(parse_with(&nc_owned, &opts));
    });
    match rx.recv_timeout(Duration::from_secs(5)) {
        Ok(result) => {
            assert!(worker.join().is_ok(), "parse panicked for {nc:?}");
            result
        }
        Err(mpsc::RecvTimeoutError::Disconnected) => panic!("parse panicked for {nc:?}"),
        Err(mpsc::RecvTimeoutError::Timeout) => panic!("parse did not return in 5 s for {nc:?}"),
    }
}

/// Parse with default options in time, and return the refusal (fail if it parses).
pub fn refusal(nc: &str) -> GcodeError {
    match parse_in_time(nc, &ParseOptions::default()) {
        Ok(p) => panic!("expected a refusal for {nc:?}, got {} sections", p.sections.len()),
        Err(e) => e,
    }
}
