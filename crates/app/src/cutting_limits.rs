//! The stated machine limits that a feeds-and-speeds edit is judged
//! by (#6889): the machine the document answers to (read from the
//! world), and its spindle maximum and feed ceiling. These numbers
//! moved here from the UI so both readers - the MCP suggestion and the
//! UI's held-value edits - judge one machine by the same stated limits.
//!
//! Provenance: the unstated-limit law (a machine that states no limit
//! checks nothing, and a `None` limit checks nothing) and the feed
//! ceiling reading (`Machine::feed_ceiling`) are this repo's own rules
//! over its machine data; no external source.
//! #6137: the maximum chip load is the tool's own stated limit, not the
//! machine's: [`Limits::with_tool_chip_load`] adds it to the machine's
//! limits, one mapping for every reader.
//! #6981: an operation that follows a surface can put its whole feed on
//! Z, so its suggestion is held to the slowest of X, Y and Z
//! ([`hold_to_driven_axes`]).
//! #8535: a 3+2 tilted operation leans the tool and is judged by the
//! slowest-axis rule (`machine::feed_problem_in`), so its suggestion is
//! held to the slowest of X, Y and Z as well.

use flecs_ecs::prelude::World;

use crate::cutting::Suggestion;
use crate::machine::Machine;
use crate::operation::OpParams;

/// #6981: can this operation's cutting moves (its entries, ramps and leads
/// aside) climb or fall at any slope? Then a move at the cutting feed can
/// drive Z at nearly the whole feed: a finish on a steep wall, a V-carve
/// into a corner, a trace or a deburr along a sloped 3D edge. The
/// multi-axis and rotary kinds are here too: their leaning paths are judged
/// by the slowest axis that a move drives (`machine::path_posed`). The
/// kinds that cut in level planes are not.
#[must_use]
pub fn follows_slopes(p: &OpParams) -> bool {
    match p {
        OpParams::Trace { edge, .. } => edge.is_some(),
        OpParams::VCarve { .. }
        | OpParams::Finish3D { .. }
        | OpParams::Deburr { .. }
        | OpParams::MultiAxisDeburr { .. }
        | OpParams::Contour5D { .. }
        | OpParams::Parallel5D { .. }
        | OpParams::Swarf { .. }
        | OpParams::AdvancedSwarf { .. }
        | OpParams::RotaryContour { .. }
        | OpParams::RotaryParallel { .. }
        | OpParams::RotaryOffset { .. }
        | OpParams::RotaryFlow { .. }
        | OpParams::RotaryGuided { .. }
        | OpParams::MultiAxisRough { .. }
        | OpParams::MultiAxisContour { .. }
        | OpParams::Flow5D { .. } => true,
        _ => false,
    }
}

/// #8535: does this operation carry a 3+2 tilt that leans the tool off
/// vertical? A leaning path is judged by the slowest-axis rule
/// (`machine::feed_problem_in`) and its tilted cuts drive Z, so its
/// suggestion is held to the slowest of X, Y and Z. No tilt and a tilt
/// of 0 stand upright (`is_vertical`) and keep their X/Y suggestion.
#[must_use]
pub fn is_tilted(p: &OpParams) -> bool {
    p.tilt().and_then(|t| t.frame()).is_some_and(|f| !crate::cl::is_vertical(&f.axis))
}

/// Hold the suggested feed of an operation that [`follows_slopes`] or
/// [`is_tilted`] to the slowest stated feed of X, Y and Z, and say so
/// (#6981, #8535). A move at that feed keeps each axis inside its own
/// limit whatever its direction, so the post's machine check takes the
/// suggestion. An unstated Z feed holds nothing.
pub fn hold_to_driven_axes(s: &mut Suggestion, p: &OpParams, machine: Option<&Machine>) {
    let reason = if is_tilted(p) {
        "this operation is tilted (3+2), so its cuts can drive Z"
    } else if follows_slopes(p) {
        "a steep cut of this operation can drive Z at the whole feed"
    } else {
        return;
    };
    let Some(ceil) = machine.and_then(|m| m.feed_ceiling([1.0, 1.0, 1.0])) else {
        return;
    };
    let feed = s.feed;
    if feed > ceil {
        s.notes.push(format!("{feed:.0} mm/min held to the machine's {ceil:.0}"));
        s.notes.push(reason.into());
        s.feed = ceil.floor();
    }
}

/// The machine a setup's milling data answers to (#6000): its mounted
/// machine, or - with none mounted - the limits the default machine file
/// states, which the post checks that setup's operations against (#2321).
/// `true` when it is the default machine. A default file that does not
/// read gives `None` (the post names that file itself).
pub fn judged_machine(world: &World, setup: Option<&str>) -> (Option<Machine>, bool) {
    match crate::machine::of_setup(world, setup).1 {
        Some(m) => (Some(m), false),
        None => (crate::posting::default_machine_checked().ok().map(|v| crate::posting::default_limits(&v)), true),
    }
}

/// The machine limits a feeds-and-speeds edit is checked against.
/// Each limit is `None` where the machine states none.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Limits {
    /// The stated spindle maximum, rpm.
    pub max_rpm: Option<f64>,
    /// The stated feed ceiling of the driven axes, mm/min: the slowest
    /// of the axes a move drives.
    pub max_feed: Option<f64>,
    /// The tool's stated maximum chip load, mm per tooth (#6137): no
    /// machine file states one; [`Limits::with_tool_chip_load`] reads it
    /// from the tool.
    pub max_chip_load: Option<f64>,
}

impl Limits {
    /// The limits the stated machine gives, or none where no machine
    /// answers. This is the whole mapping: an unstated limit stays
    /// `None` and checks nothing.
    #[must_use]
    pub fn of(machine: Option<&Machine>) -> Limits {
        match machine {
            Some(m) => Limits {
                max_rpm: m.spindle_max,
                max_feed: m.feed_ceiling([1.0, 1.0, 0.0]),
                max_chip_load: None,
            },
            None => Limits::default(),
        }
    }

    /// The limits of the machine that `setup` answers to
    /// ([`judged_machine`]): the one reading of the world that both the
    /// MCP suggestion and the UI's edits judge by.
    #[must_use]
    pub fn judged(world: &World, setup: Option<&str>) -> Limits {
        Limits::of(judged_machine(world, setup).0.as_ref())
    }

    /// These limits with the tool's stated maximum chip load, mm per
    /// tooth (#6137, `Tool::max_chip_load`). `None` states none and checks
    /// nothing. A stated limit that is not a finite number over zero is
    /// refused when the tool is saved (`Tool::why_not_sane`); should one
    /// still reach here, it reads as zero, so every chip load over zero
    /// is refused: it fails closed, never open.
    #[must_use]
    pub fn with_tool_chip_load(self, stated: Option<f64>) -> Limits {
        let max_chip_load = stated.map(|v| if v.is_finite() && v > 0.0 { v } else { 0.0 });
        Limits { max_chip_load, ..self }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn machine() -> Machine {
        Machine {
            spindle_max: Some(12_000.0),
            axes: vec![
                crate::machine::AxisLimits {
                    name: "X".to_owned(),
                    feed: Some(6_000.0),
                    ..Default::default()
                },
                crate::machine::AxisLimits {
                    name: "Y".to_owned(),
                    feed: Some(5_000.0),
                    ..Default::default()
                },
            ],
            ..Default::default()
        }
    }

    #[test]
    fn a_machine_gives_its_stated_limits() {
        let m = machine();
        let lim = Limits::of(Some(&m));
        assert_eq!(lim.max_rpm, Some(12_000.0));
        // The ceiling is the slowest stated axis a move drives.
        assert_eq!(lim.max_feed, Some(5_000.0));
        assert_eq!(lim.max_chip_load, None);
    }

    #[test]
    fn an_unstated_limit_checks_nothing() {
        assert_eq!(Limits::of(None), Limits::default());
        // A machine that states nothing gives no limits to check.
        let bare = Machine::default();
        assert_eq!(Limits::of(Some(&bare)), Limits::default());
    }

    #[test]
    fn the_tools_stated_chip_load_is_the_limit_and_an_absent_one_checks_nothing() {
        let m = machine();
        let lim = Limits::of(Some(&m)).with_tool_chip_load(Some(0.05));
        assert_eq!(lim.max_chip_load, Some(0.05));
        // The machine's own limits stay as they were.
        assert_eq!((lim.max_rpm, lim.max_feed), (Some(12_000.0), Some(5_000.0)));
        assert_eq!(Limits::of(Some(&m)).with_tool_chip_load(None), Limits::of(Some(&m)));
        assert_eq!(Limits::of(None).with_tool_chip_load(None), Limits::default());
    }

    #[test]
    fn an_unusable_stated_chip_load_fails_closed() {
        for bad in [f64::NAN, f64::INFINITY, 0.0, -0.05] {
            assert_eq!(Limits::default().with_tool_chip_load(Some(bad)).max_chip_load, Some(0.0), "{bad}");
        }
    }
}