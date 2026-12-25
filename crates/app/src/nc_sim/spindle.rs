//! A cut made while the spindle is stopped (#7966).
//! Provenance: `ParsedSection::spindle_dir` is the parser's `M3` / `M4` / `M5`
//! state, stopped after a tool change `M6` (RS-274/NGC §3.7.3) and turning in a
//! tapping cycle of a dialect whose tap starts the spindle (#8015). A touch probe
//! measures and removes no stock, so it stays exempt.

use camcraft_gcode::SpindleDir;

use crate::stock_sim::Dexel;
use crate::tools::ToolKind;

use super::{checks, entry};
use super::{NcFinding, NcFindingKind, Prepared};

/// Whether a cut with this tool and spindle state is a finding.
fn watched(kind: ToolKind, dir: SpindleDir) -> bool {
    dir == SpindleDir::Off && kind != ToolKind::Probe
}

/// Rapid warnings, stopped-spindle findings, and notes for probes that did not finish.
type Judged = (Vec<(usize, Vec<crate::verify::Warning>)>, Vec<NcFinding>, Vec<String>);

/// Cut `dex` in program order. Return the rapid warnings, one finding for
/// each NC line that cuts stock with the spindle stopped, and a note for
/// each move whose probe did not finish.
pub(super) fn judge(dex: &mut Dexel, prep: &Prepared<'_>, tol: f64) -> Result<Judged, String> {
    // The sections carry the plunge law's tool (#7967); the watch is set here.
    let mut sections = entry::stock_sections(&prep.planned, &prep.sections);
    for (sec, s) in sections.iter_mut().zip(&prep.sections) {
        sec.watch_spindle = watched(s.tool.tool.kind, s.src.spindle_dir);
    }
    let run = crate::verify::simulate_stock_and_spindle(dex, &sections, tol, checks::Z_TOL)
        .map_err(|e| e.to_string())?;
    let mut findings = Vec::new();
    let mut seen = Vec::new();
    for (sec_idx, at) in run.spindle_hits {
        let src = prep.sections[sec_idx].src;
        let line = src.move_lines.get(at).copied().unwrap_or(0);
        if !seen.contains(&(src.index, line)) {
            seen.push((src.index, line));
            findings.push(NcFinding {
                line,
                section: src.index,
                kind: NcFindingKind::SpindleStopped,
                message: format!("line {line}: the spindle is stopped while the tool cuts stock"),
            });
        }
    }
    let line_of = |(sec_idx, at): (usize, usize)| {
        prep.sections.get(sec_idx).and_then(|s| s.src.move_lines.get(at)).copied().unwrap_or(0)
    };
    let mut notes: Vec<String> = entry::notes(&prep.sections);
    let mut note = |text: String| {
        if !notes.contains(&text) {
            notes.push(text);
        }
    };
    for at in run.spindle_unjudged {
        note(format!(
            "line {}: the spindle state is not judged (the move is longer than the probe)",
            line_of(at)
        ));
    }
    // Review of #7979: a cut thinner than the grid is not a silent pass.
    for at in run.spindle_near {
        note(format!(
            "line {}: the spindle is stopped and the tool runs within the stock grid's resolution of material - a thin cut or a touch, not judged",
            line_of(at)
        ));
    }
    if let Some(at) = run.spindle_spent {
        note(format!(
            "line {}: the stopped-spindle probe budget of the program is spent - this and each later move with the spindle stopped are not judged",
            line_of(at)
        ));
    }
    Ok((run.warnings, findings, notes))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_touch_probe_is_exempt_and_a_stopped_end_mill_is_not() {
        assert!(!watched(ToolKind::Probe, SpindleDir::Off));
        assert!(watched(ToolKind::EndMill, SpindleDir::Off));
        assert!(!watched(ToolKind::EndMill, SpindleDir::Cw));
        assert!(!watched(ToolKind::EndMill, SpindleDir::Ccw));
    }
}
