//! Pure machine limit judgment over caller-provided program values (#2585).
//! Provenance: general machine-tool practice; extracted from our app machine checks.

use super::judge::{c_letter_problem, move_extremes, pose_problems, say};
use super::{Kind, Machine, kind};
use crate::cl::Toolpath;

/// The caller's source for a finding. NC callers can judge each line's moves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SourceLocation<'a> {
    Operation(&'a str),
    NcLine(usize),
}

fn source_name(source: Option<SourceLocation<'_>>) -> String {
    match source {
        Some(SourceLocation::Operation(name)) => name.to_owned(),
        Some(SourceLocation::NcLine(line)) => format!("line {line}"),
        None => "program".into(),
    }
}

/// The fix that a spindle-range finding names (#3792).
pub const SPINDLE_FIX: &str = "set the speed of the tool's row for the material (edit_tool), or the operation's own spindle speed, or apply_cutting_data";

/// Each stated spindle limit that `rpm` is outside of, as (side, limit):
/// the maximum first. A zero RPM is an unspun tool and is never outside.
fn outside_spindle_range(machine: &Machine, rpm: f64) -> Vec<(&'static str, f64)> {
    if rpm.is_nan() || rpm <= 0.0 {
        return Vec::new();
    }
    let above = machine.spindle_max.filter(|hi| rpm > *hi).map(|hi| ("above", hi));
    let below = machine.spindle_min.filter(|lo| rpm < *lo).map(|lo| ("below", lo));
    above.into_iter().chain(below).collect()
}

/// The warning for a tool that enters a document outside the mounted
/// machine's spindle range (#3792), in the words of the machine check.
/// `None` inside the range, and for a machine that states no range.
#[must_use]
pub fn spindle_range_warning(machine: &Machine, tool_name: &str, rpm: f64) -> Option<String> {
    let (side, limit) = outside_spindle_range(machine, rpm).into_iter().next()?;
    Some(format!(
        "{tool_name} runs {rpm:.0} rpm, {side} the {}'s {limit:.0} - the post will be held; {SPINDLE_FIX}",
        machine.model
    ))
}

/// What a program asks that the machine cannot give. Findings name the
/// caller-provided source, so a limit violation identifies where it occurs.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MachineCheck {
    pub problems: Vec<String>,
    /// How many more the reporter withheld (the walk caps its list;
    /// the count never lies).
    pub more: usize,
    /// What the machine's kind puts outside this check (#669 - a plasma
    /// table's Z depth and rpm), named so a skip is never silent. Notes
    /// never block: they say what was NOT judged, not what failed.
    pub notes: Vec<String>,
}

impl MachineCheck {
    #[must_use]
    pub fn is_ok(&self) -> bool {
        self.problems.is_empty()
    }
}

pub const REPORT_CAP: usize = 40;

impl MachineCheck {
    /// Count distinct tool identities across the whole program.
    pub fn check_tool_count(&mut self, machine: &Machine, tools: &[&str]) {
        if let Some(slots) = machine.tool_count {
            let mut names = Vec::new();
            for name in tools {
                if !names.contains(name) {
                    names.push(*name);
                }
            }
            if names.len() > slots {
                say(
                    self,
                    format!(
                        "program calls {} tools, the changer holds {slots}",
                        names.len()
                    ),
                );
            }
        }
    }

    /// Check posted RPM and whole protruding tool dimensions, in millimeters.
    pub fn check_tool(
        &mut self,
        machine: &Machine,
        source: Option<SourceLocation<'_>>,
        tool_name: &str,
        len: f64,
        diameter: f64,
        rpm: f64,
    ) {
        self.check_spindle(machine, source, tool_name, rpm);
        self.check_tool_size(machine, source, tool_name, len, diameter);
    }

    /// A zero RPM represents an unspun tool, such as a probe. A finding of
    /// an operation names the fix (#3792); an NC line has no tool to edit.
    pub fn check_spindle(
        &mut self,
        machine: &Machine,
        source: Option<SourceLocation<'_>>,
        tool_name: &str,
        rpm: f64,
    ) {
        let name = source_name(source);
        let fix = match source {
            Some(SourceLocation::Operation(_)) => format!(" - {SPINDLE_FIX}"),
            _ => String::new(),
        };
        for (side, limit) in outside_spindle_range(machine, rpm) {
            say(
                self,
                format!("{name}: tool {tool_name} runs {rpm:.0} rpm, {side} the machine's {limit:.0}{fix}"),
            );
        }
    }

    /// Check the full protrusion and cutter diameter against magazine limits.
    pub fn check_tool_size(
        &mut self,
        machine: &Machine,
        source: Option<SourceLocation<'_>>,
        tool_name: &str,
        len: f64,
        diameter: f64,
    ) {
        let name = source_name(source);
        if let Some(l) = machine.max_tool_length
            && len > l
        {
            say(
                self,
                format!(
                    "{name}: tool {} is {len:.1} mm long, the machine takes {l:.1}",
                    tool_name
                ),
            );
        }
        if let Some(diam) = machine.max_tool_diameter
            && diameter > diam
        {
            say(
                self,
                format!(
                    "{name}: tool {} is {:.1} mm across, the machine takes {diam:.1}",
                    tool_name, diameter
                ),
            );
        }
    }

    /// Judge pose, feed and program-coordinate travel in millimeters.
    /// Set `check_travel` false only when the caller separately judges the
    /// posted lathe slide path. Pose and feed are still checked.
    pub fn check_path(
        &mut self,
        machine: &Machine,
        source: Option<SourceLocation<'_>>,
        path: &Toolpath,
        origin: [f64; 3],
        flip: [bool; 3],
        check_travel: bool,
    ) {
        self.check_path_on(true, machine, source, path, origin, flip, check_travel);
    }

    /// [`Self::check_path`] with the caller's word on the path's frame:
    /// `on_slides` false says its X, Y, Z are not the machine's linear
    /// slides even on a mill (a part turned in the mill's spindle, #3406),
    /// so every feed move keeps the slowest-axis rule (#6981). A machine
    /// that is not a mill keeps that rule whatever the caller says.
    #[allow(clippy::too_many_arguments)]
    pub fn check_path_on(
        &mut self,
        on_slides: bool,
        machine: &Machine,
        source: Option<SourceLocation<'_>>,
        path: &Toolpath,
        origin: [f64; 3],
        flip: [bool; 3],
        check_travel: bool,
    ) {
        let name = source_name(source);
        let lathe = kind(Some(machine)) == Kind::Lathe;
        // #4417: the held angles of this path, as the post keeps them.
        let mut track = super::tilt_chain::JointTrack::new(machine);
        // Off the slides, or any lean or C turn in the path: the
        // slowest-axis feed rule for all of it (#6981).
        let slowest = !on_slides || super::path_posed(&path.moves);
        for (i, mv) in path.moves.iter().enumerate() {
            // Pose (M5.1 stage A): a move that leans the tool asks
            // the machine to hold an angle, and the machine answers
            // with its rotaries - by name, never silently. Absence
            // is the ordinary case (prismatic), checked exact so no
            // float dust enters this branch from a normal path.
            // A C-axis live-tool move (issue #33) states the spindle's
            // angle; its pose is the fixed station's, so the letter it
            // asks for is C alone - read here, never re-derived from
            // the part-frame axis (whose A/B the machine does not have).
            if let Some(c) = mv.rotary {
                if let Some(msg) = c_letter_problem(machine, i, c) {
                    say(self, format!("{name}: {msg}"));
                }
            } else if let Some(a) = mv.axis
                && !crate::cl::is_vertical(&a)
            {
                // The letters (or, on a 4th-axis table, the angle about
                // X, #797) name what the rotaries must hold (`judge`).
                for msg in pose_problems(machine, i, a, &mut track, mv) {
                    say(self, format!("{name}: {msg}"));
                }
            }
            // Feed: only stated feeds check against stated ceilings, each
            // axis against its own share of the feed (#6981, `feed_share`).
            if let Some(msg) = super::feed_problem_in(machine, i, mv, slowest) {
                say(self, format!("{name}: {msg}"));
            }
            if !check_travel {
                continue; // its stroke was judged above, as posted (#647)
            }
            // Travel: endpoints and - for arcs - the quarter points
            // the sweep can bulge past. A straight move's extremes
            // ARE its endpoints. The stroke is the machine's own; an
            // inverted axis (#373) reads program `v` as `-v`, so the
            // band is judged in the machine's coordinates.
            // #631: on a lathe, an arc about the SPINDLE axis (a thread's
            // half-turn) is the spindle turning, not the slide: its far
            // side (negative X, and the quarter points) is the CL's
            // antipode, never a slide position. The slide reaches the
            // radius - judge |r| in X. Every other move keeps its signed X,
            // so a real move past centre is judged as before.
            let spindle_arc = lathe
                && mv.arc.is_some_and(|a| {
                    a.plane.is_xy()
                        && (a.center.x - origin[0]).abs() < 1e-6
                        && (a.center.y - origin[1]).abs() < 1e-6
                });
            for p in move_extremes(mv) {
                for (k, w) in [p.x, p.y, p.z].iter().enumerate() {
                    let Some(ax) = machine.axis(k) else { continue };
                    let Some((lo, hi)) = ax.travel else { continue };
                    // #1649: a flipped WCS axis posts the other sign too.
                    let sign = ax.direction.sign()
                        * if flip.get(k).copied().unwrap_or(false) {
                            -1.0
                        } else {
                            1.0
                        };
                    let v = if spindle_arc && k == 0 {
                        (p.x - origin[0]).hypot(p.y - origin[1]) * sign
                    } else {
                        (w - origin[k]) * sign
                    };
                    if v < lo || v > hi {
                        let inv = if ax.direction.is_standard() {
                            ""
                        } else {
                            " (inverted axis)"
                        };
                        say(
                            self,
                            format!(
                                "{name}: move {i} reaches {v:.3} in {}{inv}, the stroke is {lo:.3}..{hi:.3}",
                                ax.name
                            ),
                        );
                    }
                }
            }
        }
    }
}
