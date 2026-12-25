//! The limit judgment of `camcraft-sim check` (#2586): each move against
//! the machine's stated strokes and feed ceilings, by the pure machine
//! check of #2585. A stroke of the machine file is in PROGRAM
//! coordinates (`assets/machines/AGENTS.md`, `travel`), so the moves are
//! judged as the program states them, with no work offset. A move cut at
//! an A index is judged at its program words too, before the part-frame
//! turn (#5120); the travel of the A axis itself is not judged here. A
//! stroke that the machine file does not state is named as not judged.
//! The span of each set-up (one work offset at one origin) is judged
//! against each stated slide length (#5767, #5817), named at the first NC
//! line of the set-up.
//! Provenance: general machine-tool practice; the judgment is
//! `camcraft_post::machine::MachineCheck`.

use std::collections::BTreeMap;

use camcraft_post::machine::{Extent, MachineCheck, SourceLocation};
use camcraft_sim::cl::Toolpath;

use super::args::ToolSpec;
use super::frames::unturned;
use super::inputs::MachineFile;
use super::program::Program;
use super::report::Report;

const CHECK: &str = "machine limits";

/// The name and the whole length (flute + shank + holder, mm) of the tool
/// of a section from the T map, the stack that the fixture law reads. A
/// tool that the map does not state with a flute and a holder has NaN.
fn tool_length(tool: Option<u32>, tools: &BTreeMap<u32, ToolSpec>) -> (String, f64) {
    let name = tool.map_or_else(|| "(no T word)".to_owned(), |n| format!("T{n}"));
    let length = tool
        .and_then(|n| tools.get(&n))
        .and_then(|t| Some(t.flute? + t.shank.map_or(0.0, |s| s.1) + t.holder?.1))
        .unwrap_or(f64::NAN);
    (name, length)
}

/// Judge each move that the run knows against `m`; `tools` is the T map.
pub fn check(program: &Program, m: Option<&MachineFile>, tools: &BTreeMap<u32, ToolSpec>, report: &mut Report) {
    let Some(m) = m else {
        return report.not_judged(CHECK, "no machine file is given (--machine)");
    };
    let unstated: Vec<&str> = ["X", "Y", "Z"]
        .iter()
        .enumerate()
        .filter(|(k, _)| m.machine.axis(*k).and_then(|a| a.travel).is_none())
        .map(|(_, l)| *l)
        .collect();
    if !unstated.is_empty() {
        report.not_judged(CHECK, &format!("{} states no stroke for {}: travel is not judged on it", m.name, unstated.join(", ")));
    }
    let (mut judged, mut found) = (0usize, 0usize);
    // #5817: one set-up is one work offset at one origin (the frame of the
    // app's NC check); each keeps the NC line of its first move.
    let mut frames: Vec<(u8, Option<[f64; 3]>, usize, Extent)> = Vec::new();
    for s in &program.sections {
        for ((mv, line), skip) in s.moves.iter().zip(&s.lines).zip(&s.skip) {
            if *skip {
                continue;
            }
            let mut c = MachineCheck::default();
            // #5120: an indexed move is turned back to its program words.
            let path = Toolpath::new(vec![if s.index_a.is_some() { unturned(mv) } else { *mv }]);
            // The NC moves are program coordinates already: the origin is zero.
            c.check_path(&m.machine, Some(SourceLocation::NcLine(*line)), &path, [0.0; 3], [false; 3], true);
            for p in &c.problems {
                found += 1;
                report.fail(CHECK, &p.replacen(": move 0 ", ": the move ", 1));
            }
            judged += 1;
            let at = frames.iter().position(|f| f.0 == s.offset && f.1 == s.origin).unwrap_or_else(|| {
                frames.push((s.offset, s.origin, *line, Extent::new()));
                frames.len() - 1
            });
            if let Some(f) = frames.get_mut(at) {
                // #5903: the Z slide reaches the gauge line, tip plus the
                // tool's whole length from the T map; a length that the map
                // does not state is NaN, refused by the tool's name.
                let (name, length) = tool_length(s.tool, tools);
                f.3.add_path(&path, &name, length);
            }
        }
    }
    // #5767: the moves of one set-up together, against each stated slide
    // length; a set-up that fits names the check that remains.
    for (_, _, line, extent) in &frames {
        let mut c = MachineCheck::default();
        c.check_span(&m.machine, &format!("line {line}"), extent);
        for p in &c.problems {
            found += 1;
            report.fail(CHECK, p);
        }
        for n in &c.notes {
            report.note(&format!("{CHECK}: {n}"));
        }
    }
    if judged > 0 && found == 0 {
        let what = if unstated.is_empty() { "each move is inside the strokes and feed ceilings" } else { "each move is inside the stated strokes and feed ceilings" };
        report.pass(CHECK, &format!("{judged} moves: {what} of {}", m.name));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec(flute: Option<f64>, shank: Option<(f64, f64)>, holder: Option<(f64, f64)>) -> ToolSpec {
        ToolSpec { diameter: 6.0, ball: false, probe: false, flute, shank, holder, center_cut: None }
    }

    #[test]
    fn the_z_span_lift_is_the_whole_stack_of_the_t_map_and_nan_where_unstated() {
        // #6050 (#5903 at the simview caller): flute + shank + holder; a T
        // map entry without a flute or a holder, or no entry, is not guessed.
        let tools: BTreeMap<u32, ToolSpec> = [
            (1, spec(Some(20.0), Some((6.0, 15.0)), Some((40.0, 35.0)))),
            (2, spec(Some(20.0), None, Some((40.0, 35.0)))),
            (3, spec(Some(20.0), None, None)),
        ]
        .into_iter()
        .collect();
        assert_eq!(tool_length(Some(1), &tools), ("T1".to_owned(), 70.0));
        assert_eq!(tool_length(Some(2), &tools), ("T2".to_owned(), 55.0));
        assert!(tool_length(Some(3), &tools).1.is_nan());
        assert!(tool_length(Some(9), &tools).1.is_nan());
        assert!(tool_length(None, &tools).1.is_nan());
    }
}
