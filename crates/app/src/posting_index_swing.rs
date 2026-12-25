//! The index-swing clause of the program gate (#804, #818): before a
//! rotary that turns the work about a horizontal line indexes, the tool
//! is retracted to the machine's safe Z - and the tool tip there must
//! clear the radius the stock, the parts and the workholding that turns
//! with them sweep about that line. Too short a clearance refuses the
//! post by name.
//!
//! Provenance: our own design (issues #804, #813, #818). The geometry is
//! plain: every point of a vertical tool at height h above a horizontal
//! line through the WCS origin is at least h from it (its distance is
//! the hypotenuse of h and the level offset), so the tip is the tool's
//! nearest point to the line; the swept radius is the farthest stated
//! vertex from that line, `|(p - o) x u|`. Machine numbers are the
//! `.mch` file's (Tormach 770MX spec page, Tormach 4th-axis comparison
//! sheet 02/24); rotary lettering is RS-274 / ISO 6983 - no vendor
//! implementation inspected.
//!
//! The laws:
//! - **Who is judged.** Every posted op whose machine states a rotary
//!   that turns the work ([`verdict`]): a G30 or a section start can
//!   index before any op, so every op's retract is an index pose. The
//!   line is the stated `axis` vector, else the RS-274 letter's (A about
//!   X, B about Y, C about Z, #813). A level line (a table A, a table B,
//!   an A stated off X) is judged; a vertical one (a C) keeps every
//!   height and is safe; a leaning, zero or non-finite vector, or no
//!   vector and no RS-274 letter, refuses by name - never judged as if
//!   level. Machines without one are untouched. A non-zero stated
//!   `pivot` or `offset` puts a level line (or any line of two turning
//!   rotaries) off the WCS origin: refused by name (#3127).
//! - **Where the tip is.** The rotary's line passes through the setup's
//!   pivot (`posting_swing_pivot.rs`, #5455: the WCS origin, unless the
//!   setup states where it is from the pivot), so at the safe Z the tip is at
//!   program Z `nose_to_axis - tool length` (cutter, shank and holder:
//!   the same protrusion the magazine law measures). An unstated or
//!   non-finite `nose_to_axis` refuses: the gate cannot show the turn
//!   clears.
//! - **What sweeps.** The farthest vertex, from the line through the
//!   pivot, of the setup's stock, its parts and its tagged fixtures
//!   that turn with the work (a chuck); fixed steel does not turn. Along
//!   the whole line: the tool's position at the index is the G30
//!   position, which the program does not know. With two rotaries
//!   turning the work (a trunnion's A and C), each moves the other's
//!   line, so the sweep is taken from the pivot point itself - the only
//!   distance every turn about a line through it keeps.
//! - **Nested rotaries** (#1973). Two work-turning rotaries the machine
//!   file nests (C in A) are not swept from the WCS origin: the work is
//!   swept through every C turn about the A line, which stands where C's
//!   stated `offset` puts it (`posting_swing_chain`), and the tip at the
//!   safe Z stands A's `nose_to_axis` over that line. No offset stated:
//!   refused by name, never read as zero.
//! - **A raised rotary** (#821). A rotary standing on a subplate and
//!   plates is judged with the EFFECTIVE `nose_to_axis`: the setup's
//!   stated figure when it has one, else the machine's less the stack's
//!   thickness (`crate::rotary_stack`). A stack whose thickness is not
//!   known, or an effective figure at or under zero, refuses by name; so
//!   does a stated figure above the machine's, or above the machine's
//!   less the setup's own stack. No stack and no stated figure: judged
//!   as before, word for word.
//! - **The margin.** [`MARGIN_MM`] between the tip and the swept radius.
//! - **The tool change** (ours). A machine whose tool station states
//!   `change_drop` (a side-mount arm pulls the tool down out of the taper
//!   before it turns) has each change judged too: the table is where the
//!   last op left it, so the incoming tool's tip, that far below the
//!   nose - or the changer's own steel, `change_reach` below it, when
//!   lower - must clear the work by the same margin. Once per change (an
//!   op whose tool is not the last op's). Where over the work the change
//!   happens is not known, so the work's highest point is under it; but
//!   the post indexes at a section's first motion, after the change, so
//!   the table holds the work as the LAST op's setup turned it: that
//!   setup's turning bodies, highest above that setup's rotary pivot. The first op's
//!   change finds the table in any pose: the whole sweep.
//! - **What stands still** (#1107): the same swept work against the
//!   face the rotary stands on and the fixed fixtures is the sibling
//!   clause `posting_swing_standing.rs`.

use crate::rotary_stack::Rise;
use crate::model;
use flecs_ecs::prelude::World;

/// The clearance the tip must keep over the swept radius, mm (5 mm,
/// about 0.2 in): covers the nominal spec numbers behind `nose_to_axis`,
/// a tool-length measurement and the chuck's centring.
pub const MARGIN_MM: f64 = 5.0;

/// How far a stated axis vector may lean, as a fraction of its length,
/// and still read as horizontal (or vertical). 1e-6 rad is 1 um of
/// height over a metre of travel - far inside [`MARGIN_MM`] - while a
/// visibly leaning line is refused, never judged as if level.
const LEVEL_TOL: f64 = 1e-6;

/// Which line a rotary turns about, as far as the swing clause can
/// tell (#813, #818). Every line passes through the WCS origin (the
/// indexed post's setup law).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RotaryLine {
    /// A horizontal line along this unit vector (z = 0): a stated level
    /// vector, or an unstated one on a rotary named A (RS-274 / ISO
    /// 6983: about X) or B (about Y). Its index can swing the work up
    /// into the tool - judged.
    Horizontal([f64; 3]),
    /// A vertical line: a stated vector along Z, or an unstated one on a
    /// rotary named C. Turning keeps every point's height - safe.
    Vertical,
    /// A stated vector that leans - neither level nor vertical - or one
    /// that is zero or not finite. Not judged: refused by name.
    Leaning,
    /// No vector and no RS-274 rotary letter: the line is unknown.
    Unknown,
}

/// The line rotary `a` turns about (#813, #818): its stated `axis`
/// vector, else the RS-274 letter's default line, else
/// [`RotaryLine::Unknown`].
#[must_use]
pub fn rotary_line(a: &crate::machine::AxisLimits) -> RotaryLine {
    let Some(d) = a.axis else {
        return match a.name.trim().to_ascii_uppercase().as_str() {
            "A" => RotaryLine::Horizontal([1.0, 0.0, 0.0]),
            "B" => RotaryLine::Horizontal([0.0, 1.0, 0.0]),
            "C" => RotaryLine::Vertical,
            _ => RotaryLine::Unknown,
        };
    };
    let len = d[0].hypot(d[1]).hypot(d[2]);
    if !(len.is_finite() && len > 0.0 && d.iter().all(|c| c.is_finite())) {
        return RotaryLine::Leaning;
    }
    let level = d[0].hypot(d[1]);
    if d[2].abs() <= LEVEL_TOL * len && level > 0.0 {
        // Exactly level: the tip's distance to it is at least its height.
        RotaryLine::Horizontal([d[0] / level, d[1] / level, 0.0])
    } else if level <= LEVEL_TOL * len {
        RotaryLine::Vertical
    } else {
        RotaryLine::Leaning
    }
}

/// What the clause makes of a machine's work-turning rotaries.
pub(super) enum Verdict {
    /// The rotaries whose index can swing the work up: the first one's
    /// letter and unit line, the least stated `nose_to_axis` (or the
    /// first rotary whose one is unstated or garbled), and whether another
    /// rotary also turns the work (then lines move: the sweep is taken
    /// about the WCS origin, which every line passes through).
    Judged { letter: String, line: [f64; 3], nose: Result<f64, Nose>, stacked: bool },
    /// A rotary turning the work about a line nobody stated (#813).
    Unlined(String),
    /// A rotary turning the work about a leaning or garbled line (#818).
    Leaning(String),
    /// A rotary turning the work whose stated `pivot` or `offset` moves
    /// its line off the WCS origin (#3127).
    OffOrigin(String),
    /// Two nested work-turning rotaries (#1973): judged about the real
    /// line of the parent, through every turn of the child.
    Chained(Box<crate::fixture_chain::ChainMachine>),
    /// Nested rotaries whose numbers cannot be read: why, by name.
    ChainUnstated(String),
}

/// #3127: whether rotary `a` states a `pivot` or an `offset` that is not
/// zero (or not finite). Every clause here reads a line through the WCS
/// origin; such a line is elsewhere, and is refused, never judged as if
/// it passed through the origin.
#[must_use]
pub fn off_origin(a: &crate::machine::AxisLimits) -> bool {
    [a.pivot, a.offset].iter().flatten().any(|v| v.iter().any(|c| !(c.is_finite() && c.abs() <= 1e-9)))
}

/// Why a judged rotary's `nose_to_axis` cannot be used: its letter.
pub(super) enum Nose {
    Unstated(String),
    NotFinite(String),
}

/// The machine's work-turning rotaries, judged (#818): an unknown or a
/// leaning line refuses first, then every horizontal one is judged;
/// vertical ones alone are safe. None when nothing needs judging.
pub(super) fn verdict(m: &crate::machine::Machine) -> Option<Verdict> {
    let turning: Vec<_> = m.axes.iter().filter(|a| a.rotary && a.turns_part == Some(true)).collect();
    let lines: Vec<_> = turning.iter().map(|a| (*a, rotary_line(a))).collect();
    if let Some((a, _)) = lines.iter().find(|(_, l)| *l == RotaryLine::Unknown) {
        return Some(Verdict::Unlined(a.name.clone()));
    }
    if let Some((a, _)) = lines.iter().find(|(_, l)| *l == RotaryLine::Leaning) {
        return Some(Verdict::Leaning(a.name.clone()));
    }
    // #1973: nested rotaries (an A cradle carrying a C platter) are read
    // about the parent's real line, never through the WCS origin.
    match crate::fixture_chain::chain_of(m) {
        crate::fixture_chain::ChainRead::Chain(c) => {
            return Some(match rotary_line(&c.root) {
                RotaryLine::Horizontal(_) => Verdict::Chained(c),
                _ => Verdict::ChainUnstated(format!(
                    "{} turns the work on {} carrying {}, and {} is not level",
                    m.model, c.root.name, c.child.name, c.root.name
                )),
            });
        }
        crate::fixture_chain::ChainRead::Unstated(why) => return Some(Verdict::ChainUnstated(why)),
        crate::fixture_chain::ChainRead::None => {}
    }
    // #3127: a vertical line keeps every height wherever it stands; a
    // level one, or any line of two turning rotaries, is read through the
    // WCS origin.
    let stacked = turning.len() > 1;
    if let Some((a, _)) = lines.iter().find(|(a, l)| off_origin(a) && (stacked || *l != RotaryLine::Vertical)) {
        return Some(Verdict::OffOrigin(a.name.clone()));
    }
    let level: Vec<_> = lines
        .iter()
        .filter_map(|(a, l)| match l {
            RotaryLine::Horizontal(u) => Some((*a, *u)),
            _ => None,
        })
        .collect();
    let (first, line) = *level.first()?;
    let mut nose = Ok(f64::INFINITY);
    for (a, _) in &level {
        nose = match (nose, a.nose_to_axis) {
            (Ok(n), Some(d)) if d.is_finite() => Ok(n.min(d)),
            (Ok(_), Some(_)) => Err(Nose::NotFinite(a.name.clone())),
            (Ok(_), None) => Err(Nose::Unstated(a.name.clone())),
            (e, _) => e,
        };
    }
    Some(Verdict::Judged { letter: first.name.clone(), line, nose, stacked })
}

/// The angle an op indexes to about `line` (horizontal, unit): the
/// first leaning move's tool axis read as the turn that brings +Z onto
/// it, `atan2(t . (line x Z), t . Z)` - for X the post's own
/// `a = atan2(-y, z)`, for Y `b = atan2(x, z)` - else 0.
pub(super) fn index_angle(path: &crate::cl::Toolpath, line: [f64; 3]) -> f64 {
    let side = [line[1], -line[0], 0.0]; // line x Z
    path.moves
        .iter()
        .find_map(|mv| mv.axis.filter(|a| !crate::cl::is_vertical(a)))
        .map_or(0.0, |t| (t[0] * side[0] + t[1] * side[1]).atan2(t[2]).to_degrees())
}

pub(super) use super::swing_chain::{Swept, highest, swept};

/// The clause: one problem per op whose index pose cannot be shown to
/// clear, in program order.
pub(super) fn index_swing_problems(world: &World) -> Vec<String> {
    let Ok(ops) = super::program_ops(world) else {
        return Vec::new(); // the post refuses the program by name first
    };
    let mut out = Vec::new();
    let mut last_tool: Option<String> = None;
    let mut last_setup: Option<Option<String>> = None;
    // A stop or a trip home between two ops - the op's own, or the
    // re-clamp stop at a setup change (#1532, the default) - leaves the
    // table where the operator or a trip home put it. The change after
    // one finds the table in any pose: the whole sweep, as the first
    // op's does. Stops that cannot be read count as stops.
    let afters = crate::program_entry::posted_afters(world, &ops, |e| {
        model::operation_of(world, e)
            .is_some_and(|op| crate::setup_post_options::of(world, op.setup.as_deref()).skip_stops)
    })
    .and_then(|mut a| super::setup_change::fold(world, &ops, &mut a, false).map(|_| a));
    let stops_after =
        |name: &str| afters.as_ref().map_or(true, |a| a.get(name).is_some_and(|x| *x != crate::post::AfterOperation::None));
    let mut last_name: Option<String> = None;
    for (name, e) in ops {
        let after_stop = last_name.replace(name.clone()).is_some_and(|p| stops_after(&p));
        let Some(op) = model::operation_of(world, &e) else { continue };
        // A tool change comes before each op whose tool is not the last op's.
        let changed = last_tool.as_deref() != Some(op.tool.as_str());
        last_tool = Some(op.tool.clone());
        // ...with the table where the last op's setup turned it (None: the first op).
        let left_in = last_setup.replace(op.setup.clone());
        let left_in = if after_stop { None } else { left_in };
        let Some(m) = crate::machine::of_setup(world, op.setup.as_deref()).1 else { continue };
        let (letter, line, nose, stacked, chain) = match verdict(&m) {
            None => continue,
            Some(Verdict::Unlined(r)) => {
                out.push(format!(
                    "{name}: {} turns the work on rotary {r} but states no axis vector for it, and {r} is no \
                     RS-274 rotary letter - whether its index swings the work under the tool cannot be judged \
                     (state its \"axis\" in the machine file)",
                    m.model
                ));
                continue;
            }
            Some(Verdict::Leaning(r)) => {
                out.push(format!(
                    "{name}: {} turns the work on rotary {r} about a line that is neither level nor vertical \
                     (or no direction at all) - its index swing is not judged, so the post is refused (state a \
                     level or vertical \"axis\" for {r} in the machine file)",
                    m.model
                ));
                continue;
            }
            Some(Verdict::OffOrigin(r)) => {
                out.push(format!(
                    "{name}: {} turns the work on rotary {r}, whose stated pivot or offset moves its line off the \
                     WCS origin - its index swing is not judged, so the post is refused (the clause reads only a \
                     line through the WCS origin)",
                    m.model
                ));
                continue;
            }
            Some(Verdict::ChainUnstated(why)) => {
                out.push(format!("{name}: {why} - its index swing is not judged, so the post is refused"));
                continue;
            }
            Some(Verdict::Chained(c)) => {
                let RotaryLine::Horizontal(u) = rotary_line(&c.root) else { continue };
                // #7971 audit: the chain clause reads bodies and lines in
                // one frame only when the part stands as modelled and the
                // zero is the platter centre; a setup that is not known to
                // be in that frame is refused by name before any read.
                if let Some(why) = crate::fixture_turning::chain_refusal(world, op.setup.as_deref()) {
                    out.push(format!("{name}: {why} - its index swing is not judged, so the post is refused"));
                    continue;
                }
                let nose = match super::swing_chain::mounted_nose(world, op.setup.as_deref(), &c.root) {
                    Ok(n) => n,
                    Err(why) => {
                        out.push(format!("{name}: {why} - its index swing is not judged, so the post is refused"));
                        continue;
                    }
                };
                (c.root.name.clone(), u, nose, false, Some(c))
            }
            Some(Verdict::Judged { letter, line, nose, stacked }) => (letter, line, nose, stacked, None),
        };
        let a = model::toolpath_of(world, &e).map_or(0.0, |c| match &chain {
            Some(cm) => cm.first_index(&c.path),
            None => index_angle(&c.path, line),
        });
        // #821: a rotary raised by a stack is judged from its raised line.
        let (nose, from) = match crate::rotary_stack::rise(world, op.setup.as_deref()) {
            Rise::Table => (nose, String::new()),
            Rise::Stated(v) => {
                // #821 review: a stated figure never loosens the check
                // past the machine's own, or past the machine's less the
                // stack the setup models.
                let checked = match nose {
                    Ok(n) if n.is_finite() => crate::rotary_stack::check_stated(world, op.setup.as_deref(), v, n),
                    _ => Ok(()),
                };
                if let Err(why) = checked {
                    out.push(format!(
                        "{name}: {why} - the {letter}{a:.3} index swing is not judged (correct the setup's \
                         nose_to_axis, or the machine file's)"
                    ));
                    continue;
                }
                (Ok(v), format!(" (the setup's stated nose_to_axis {v:.3} mm)"))
            }
            Rise::Stack(s) => (
                nose.map(|n| n - s.thickness),
                format!(" (nose_to_axis less the {:.3} mm stack under the rotary: {})", s.thickness, s.describe()),
            ),
            Rise::Refused(why) => {
                out.push(format!(
                    "{name}: {why} - the {letter}{a:.3} index swing is not judged (state the plate's thickness, or \
                     the setup's nose_to_axis)"
                ));
                continue;
            }
        };
        let finite = |n: f64| if n.is_finite() { Ok(n) } else { Err(Nose::NotFinite(letter.clone())) };
        let nose = match nose.and_then(finite) {
            Ok(n) => n,
            Err(Nose::NotFinite(r)) => {
                out.push(format!(
                    "{name}: {} turns the work on {r} with a nose_to_axis that is no finite number - the \
                     tool's clearance over the part swept by the {letter}{a:.3} index cannot be judged",
                    m.model
                ));
                continue;
            }
            Err(Nose::Unstated(r)) => {
                out.push(format!(
                    "{name}: {} turns the work on {r} but states no nose_to_axis - the tool's clearance \
                     over the part swept by the {letter}{a:.3} index cannot be judged",
                    m.model
                ));
                continue;
            }
        };
        if !from.is_empty() && nose <= 0.0 {
            out.push(format!(
                "{name}: the effective nose_to_axis is {nose:.3} mm{from} - the {letter} centerline is at or above \
                 the spindle nose, so the {letter}{a:.3} index swing is not judged"
            ));
            continue;
        }
        // A lost tool is the machine clause's refusal, by name, already.
        let Some(tool_e) = model::find_by_name(world, &op.tool) else { continue };
        let Some(tool) = model::tool_of(world, &tool_e) else { continue };
        let tool = match crate::tool_body::judged(world, &tool_e, tool) {
            Ok((t, _)) => t,
            Err(why) => {
                out.push(format!("{name}: tool {}: {why} - the {letter} index clearance cannot be judged", op.tool));
                continue;
            }
        };
        let len = tool.flute_len + tool.shank_len + tool.holder_len;
        let (_, origin) = super::wcs_context(world, op.setup.as_deref());
        // #5455: about the setup's stated pivot, else the WCS origin. Two
        // rotaries turning the work move each other's lines: only the
        // distance from the point they meet at survives both turns.
        let about = super::swing_pivot::about(world, op.setup.as_deref());
        // #1973: a chain sweeps about the parent's real line; else the
        // sweep is about the pivot above.
        let swept = match &chain {
            Some(cm) => super::swing_chain::swept_chain(world, op.setup.as_deref(), origin, cm).swept.r,
            None => swept(world, op.setup.as_deref(), about.point, (!stacked).then_some(line)).r,
        };
        // #1973: the message names the chain's real line; else #5455's pivot text.
        let about_text = match &chain {
            Some(cm) => format!(" (about the {letter} centerline through every {} turn)", cm.child.name),
            None => about.whence(stacked),
        };
        let tip = nose - len;
        let clearance = tip - swept;
        if !(clearance.is_finite() && clearance >= MARGIN_MM) {
            let whence = about_text.clone();
            out.push(format!(
                "{name}: the {letter}{a:.3} index turns the work under the tool - at the safe Z the tip of \
                 {} ({len:.3} mm long) is {tip:.3} mm above the {letter} centerline, the stock, part and \
                 turning fixtures sweep {swept:.3} mm{whence}, a clearance of {clearance:.3} mm against the \
                 {MARGIN_MM:.1} mm needed{from}",
                op.tool
            ));
        }
        // The changer pulls the tool, and brings its own steel, below the
        // nose at the change, with the table where the last op left it:
        // the work as that op's setup holds it, its highest point under the
        // change; the first op's change, the whole sweep.
        // ponytail: as if the change were over the work's highest point; a
        // change position off the work would judge less, once a machine file
        // can state one.
        if let (true, Some(drop)) = (changed, m.change_drop) {
            let reach = m.change_reach.unwrap_or(0.0);
            let at = nose - (drop + len).max(reach);
            let (under, work) = match &left_in {
                Some(prev) => {
                    // `at` is above the A line: on a chain whose child states an
                    // offset that line is not at the WCS origin, so the last
                    // setup's work is measured from its A line, on its machine.
                    // Else #5455: from the last setup's stated pivot, or the
                    // WCS origin.
                    let pw = super::wcs_context(world, prev.as_deref()).1;
                    let prev_chain =
                        match crate::machine::of_setup(world, prev.as_deref()).1.map(|pm| crate::fixture_chain::chain_of(&pm)) {
                            Some(crate::fixture_chain::ChainRead::Chain(pc)) => Some(pc),
                            _ => None,
                        };
                    // #7971 audit: the change reads the last setup's work over
                    // its chain lines, which a turned part or a stated zero the
                    // lines never read is not in; refused by name before any read.
                    let refused = prev_chain.as_ref().and_then(|_| crate::fixture_turning::chain_refusal(world, prev.as_deref()));
                    if let Some(why) = refused {
                        out.push(format!("{name}: {why} - the tool change is not judged, so the post is refused"));
                        continue;
                    }
                    let base = match &prev_chain {
                        Some(pc) => {
                            let [root, _] = pc.lines(pw);
                            [root.origin.x, root.origin.y, root.origin.z]
                        }
                        None => super::swing_pivot::about(world, prev.as_deref()).point,
                    };
                    let h = highest(world, prev.as_deref(), base);
                    let held = prev.as_deref().map_or_else(|| "the setup".to_string(), |s| format!("setup {s}"));
                    (h, format!("stand {h:.3} mm above it as {held} holds them"))
                }
                None => (
                    swept,
                    format!(
                        "sweep {swept:.3} mm{about_text}{}",
                        if after_stop { " (after a stop: the table may have moved)" } else { "" }
                    ),
                ),
            };
            let clearance = at - under;
            if !(clearance.is_finite() && clearance >= MARGIN_MM) {
                let what = if reach > drop + len {
                    format!("the changer's own steel, {reach:.3} mm below the nose,")
                } else {
                    format!("its tip ({len:.3} mm long)")
                };
                out.push(format!(
                    "{name}: the tool change to {} pulls it {drop:.3} mm below the spindle nose over the work - \
                     {what} is then {at:.3} mm above the {letter} centerline, the stock, part and turning fixtures \
                     {work}, a clearance of {clearance:.3} mm against the {MARGIN_MM:.1} mm needed{from} (a \
                     shorter tool, or a lower setup)",
                    op.tool
                ));
            }
        }
    }
    out
}
