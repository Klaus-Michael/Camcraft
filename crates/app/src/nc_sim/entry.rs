//! The straight plunge law of an external NC program (#7967): what it reads
//! of each mapped tool, the text of its findings, and what it does not judge.
//! Provenance: CamCraft's own tool kinds and plunge law (`sim::verify::nc_plunge`).

use crate::stock_sim::{Planned, SimOp};
use crate::tools::ToolKind;
use crate::verify::{PlungeTool, StockRapidSection, Warning};

use super::tools::NcTool;
use super::{checks, Section};

/// The flute length that a plunge must not pass, or `None` for a tool that
/// opens or threads a hole: its cutting length does not limit the hole depth.
fn flute(t: &NcTool) -> Option<f64> {
    match t.tool.kind {
        ToolKind::EndMill | ToolKind::BallNose | ToolKind::BullNose | ToolKind::Taper | ToolKind::Drill | ToolKind::SpotDrill => {
            Some(t.installed.judged.flute_len)
        }
        _ => None,
    }
}

/// The sections as the stock pass cuts and judges them.
pub(super) fn stock_sections<'a>(planned: &'a [Planned], sections: &[Section<'_>]) -> Vec<StockRapidSection<'a>> {
    planned
        .iter()
        .zip(sections)
        .enumerate()
        .map(|(i, (p, s))| {
            let flute = flute(s.tool);
            let continue_plunge = i.checked_sub(1).and_then(|k| sections.get(k)).is_some_and(|prev| {
                prev.src.tool_number == s.src.tool_number
                    && prev.src.work_offset == s.src.work_offset
                    && prev.src.work_origin == s.src.work_origin
                    && prev.src.index_a == s.src.index_a
                    && prev.frame == s.frame
            });
            StockRapidSection {
                op: SimOp { moves: &p.moves, radius: p.radius, ball: p.ball, cone: p.cone, corner: p.corner },
                cutter: checks::judged_cutter(s.tool),
                plunge: Some(PlungeTool { center_cutting: s.tool.tool.center_cutting, flute, center_only: flute.is_none() }),
                // The stopped-spindle watch is set by `spindle::judge` (#7966).
                watch_spindle: false,
                continue_plunge,
            }
        })
        .collect()
}

/// One note for each tool whose plunge depth is not judged.
pub(super) fn notes(sections: &[Section<'_>]) -> Vec<String> {
    let mut seen = Vec::new();
    let mut out = Vec::new();
    for t in sections.iter().map(|s| s.tool) {
        if flute(t).is_none() && !seen.contains(&t.number) {
            seen.push(t.number);
            out.push(format!("T{} '{}' is a {} - its plunge depth is not judged against its flute length", t.number, t.name, t.tool.kind));
        }
    }
    out
}

/// The text of a plunge finding, for an NC program: the verify text names a
/// stepdown and an operation, and a program has neither.
pub(super) fn text(w: &Warning) -> Option<String> {
    match w {
        Warning::CenterCutPlunge { .. } => Some(
            "a tool that is not centre-cutting plunges straight into standing stock - use a ramp or helix entry, or a centre-cutting tool".into(),
        ),
        Warning::PlungeTooDeep { mm, limit_mm, .. } => Some(format!(
            "the straight plunge goes {mm:.3} mm into standing stock, deeper than the {limit_mm:.3} mm flute length of the tool - \
             cut the levels above first, or use a tool with a longer flute"
        )),
        Warning::PlungeNotJudged { .. } => Some(
            "the feed down into stock was not judged. A straight plunge: stock stands only at the rim of the tool, thinner than \
             the stock probe can read - it is a plunge into stock if the rim is real, and no fault if a tool already cut it. \
             A feed with X or Y travel: it goes down steeper than 30 degrees from level, which is no ramp for a tool that is \
             not centre-cutting - use a ramp or helix entry, or a centre-cutting tool"
                .into(),
        ),
        _ => None,
    }
}
