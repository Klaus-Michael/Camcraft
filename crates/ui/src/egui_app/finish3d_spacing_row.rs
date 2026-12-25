//! The 3D Finish Parallel page's spacing source note (#6371): it says
//! whether the line spacing comes from the cusp height (no stepover
//! stated) or from the stated stepover (an override). The words and the
//! figure come from `finishing3d::line_spacing`, the rule the generator
//! spaces its lines by, so the note cannot name a source the path does
//! not use. A figure shows only when the generator would accept the
//! numbers (`finishing3d::spacing_accepted`) and the tool (`is_ball`, the check of `ball_refusal`);
//! a refusal reason is the Issues card's, never this page's.
//! Provenance: our own page code over the scallop law (public cusp
//! formula); no vendor material consulted.

use super::fields::*;
use camcraft_app::finishing3d::{FinishPattern, SpacingSource, line_spacing, spacing_accepted};
use camcraft_app::operation::finish3d_tool::is_ball;
use camcraft_app::tools::Tool;

/// The note under the Stepover row; `None` for a pattern whose spacing
/// this note does not describe.
pub(crate) fn spacing_note(u: Unit, pattern: FinishPattern, (stepover, steep): (Option<f64>, Option<f64>), tool: Option<&Tool>, cusp_height: f64) -> Option<String> {
    if pattern != FinishPattern::Parallel {
        return None;
    }
    let unit = if u == Unit::Millimeters { "mm" } else { "in" };
    let fmt = |v: f64| format!("{} {unit}", units::len(v, u, 3));
    // A figure only where the generator would cut: a ball-nose, and
    // numbers that pass its own spacing check.
    let diameter = tool.filter(|t| is_ball(t.kind)).map(|t| t.diameter);
    let shown = diameter.filter(|d| spacing_accepted(*d, cusp_height, stepover, steep));
    // Flat ground (m_z 1): the model's slopes only make the lines closer.
    let (source, value) = line_spacing(stepover, shown.map_or(0.0, |d| d * 0.5), cusp_height, 1.0);
    Some(match (source, shown) {
        (SpacingSource::Override, Some(_)) => format!("Spacing: your stepover, {}. The cusp height does not set it.", fmt(value)),
        (SpacingSource::Override, None) => "Spacing: your stepover. The cusp height does not set it.".to_string(),
        (SpacingSource::CuspHeight, Some(_)) => format!(
            "Spacing: from the cusp height {} by the scallop law, {} on flat ground and closer on slopes.",
            fmt(cusp_height),
            fmt(value)
        ),
        (SpacingSource::CuspHeight, None) => "Spacing: from the cusp height.".to_string(),
    })
}

/// One built note and the inputs it was built from.
#[derive(PartialEq)]
struct Key {
    unit: Unit,
    pattern: FinishPattern,
    stepover: Option<u64>,
    steep: Option<u64>,
    diameter: Option<u64>,
    ball: bool,
    cusp: u64,
}

/// The note, kept on `State::frame_cache` (crates/ui/AGENTS.md "Frame
/// cost"): built when an input changes, read back on each other frame.
#[derive(Default)]
pub(crate) struct SpacingNoteCache {
    entry: Option<(Key, Option<std::sync::Arc<str>>)>,
    #[cfg(test)]
    builds: usize,
}

impl SpacingNoteCache {
    pub(crate) fn read(&mut self, u: Unit, pattern: FinishPattern, steps: (Option<f64>, Option<f64>), tool: Option<&Tool>, cusp: f64) -> Option<std::sync::Arc<str>> {
        let key = Key {
            unit: u,
            pattern,
            stepover: steps.0.map(f64::to_bits),
            steep: steps.1.map(f64::to_bits),
            diameter: tool.map(|t| t.diameter.to_bits()),
            ball: tool.is_some_and(|t| is_ball(t.kind)),
            cusp: cusp.to_bits(),
        };
        if let Some((k, note)) = &self.entry
            && *k == key
        {
            return note.clone();
        }
        #[cfg(test)]
        {
            self.builds += 1;
        }
        let note: Option<std::sync::Arc<str>> = spacing_note(u, pattern, steps, tool, cusp).map(Into::into);
        self.entry = Some((key, note.clone()));
        note
    }

    /// How many notes this cache built (the counter pin).
    #[cfg(test)]
    pub(crate) fn builds(&self) -> usize {
        self.builds
    }
}

/// The page's note for the draft in `state`, read through the cache;
/// `None` for any kind but 3D Finish.
pub(super) fn cached(state: &mut State, u: Unit, tool: Option<&Tool>) -> Option<std::sync::Arc<str>> {
    let OpParams::Finish3D { pattern, stepover, steep_stepover, tolerance, .. } = &state.op_ui.params else {
        return None;
    };
    let (pattern, steps, cusp) = (*pattern, (*stepover, *steep_stepover), *tolerance);
    state.frame_cache.spacing_note.read(u, pattern, steps, tool, cusp)
}
