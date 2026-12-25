//! Part-in-spindle mode on a mill (#3406): the mill spindle holds the
//! bar in a collet and turns it, and stationary lathe tools sit on the
//! table, each at its own work offset. A setup on a `Kind::Mill` machine
//! states the mode ([`PartInSpindle`]: the stock's length-offset register,
//! the collet's stick-out and outer diameter) and its table stations
//! (each tool's 1-based work offset, approach side and spindle
//! direction). `None`, the default and every earlier file, states none.
//!
//! ## What the mode does
//!
//! - **The family door** ([`door`]): the setup admits the turning family
//!   and an axial Drill (the spindle's own hole), and refuses milling
//!   work and live-tool cross holes by name.
//! - **Generation** ([`work_kind`]): the setup's work is judged as a
//!   lathe's - the part turns about the spindle, the tool stands still.
//! - **The collet's rating**: `SetupDef::workholding_max_rpm` is
//!   required, and the work-spindle limit applies as on a lathe
//!   (`setup_workholding`).
//! - **The post** ([`station_of`], #4486): each operation posts at its
//!   tool's table station - the station's work offset, side and spindle
//!   word, under the stock's `G43 H` (`post::table_station`). A tool with
//!   no station is refused by name ([`program_problems`]), and a mill
//!   post that does not write the section refuses it by name - never
//!   posted through a milling post as milling.
//!
//! Provenance: our own design (#2580's research: a part held in a mill
//! spindle, lathe tools on the table, one work offset for each tool);
//! the practice is general machining knowledge. No vendor material.

use flecs_ecs::prelude::World;
use serde::{Deserialize, Serialize};

pub use crate::machine::active_work_kind;
use crate::machine::Kind;
use crate::model;
use crate::operation::{Family, OpParams};
use crate::setup;

/// The highest length-offset register a setup may state: a typo guard.
pub const MAX_H_REGISTER: u32 = 9999;
/// The longest stick-out or widest collet a setup may state, mm.
pub const MAX_SIZE_MM: f64 = 1000.0;

/// How the spindle holds the stock: the length-offset register of the
/// stock (`G43 H<h_register>`), and the collet's stick-out and outer
/// diameter, mm.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Holding {
    pub h_register: u32,
    pub stick_out: f64,
    pub collet_od: f64,
}

/// The side of the part a table tool approaches from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ApproachSide {
    #[serde(rename = "-X")]
    MinusX,
    #[serde(rename = "+X")]
    PlusX,
}

impl ApproachSide {
    pub const ALL: [ApproachSide; 2] = [ApproachSide::MinusX, ApproachSide::PlusX];

    #[must_use]
    pub fn word(self) -> &'static str {
        match self {
            ApproachSide::MinusX => "-X",
            ApproachSide::PlusX => "+X",
        }
    }

    #[must_use]
    pub fn from_word(w: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|s| s.word().eq_ignore_ascii_case(w.trim()))
    }
}

/// The direction the mill spindle turns the part for a station.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SpindleDir {
    M3,
    M4,
}

impl SpindleDir {
    pub const ALL: [SpindleDir; 2] = [SpindleDir::M3, SpindleDir::M4];

    #[must_use]
    pub fn word(self) -> &'static str {
        match self {
            SpindleDir::M3 => "M3",
            SpindleDir::M4 => "M4",
        }
    }

    #[must_use]
    pub fn from_word(w: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|s| s.word().eq_ignore_ascii_case(w.trim()))
    }
}

/// One tool on the table: its 1-based work offset, the side it
/// approaches from, and the spindle direction it cuts with.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TableStation {
    pub tool: String,
    pub work_offset: usize,
    pub side: ApproachSide,
    pub spindle: SpindleDir,
}

/// A setup's part-in-spindle record.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PartInSpindle {
    pub holding: Holding,
    #[serde(default)]
    pub stations: Vec<TableStation>,
}

fn size_refusal(what: &str, v: f64) -> Option<String> {
    (!(v.is_finite() && v > 0.0 && v <= MAX_SIZE_MM))
        .then(|| format!("a collet {what} must be more than 0 and at most {MAX_SIZE_MM} mm, got {v}"))
}

/// Why `h` cannot be a holding; `None` when it can.
#[must_use]
pub fn invalid_holding(h: &Holding) -> Option<String> {
    if h.h_register == 0 || h.h_register > MAX_H_REGISTER {
        return Some(format!(
            "the stock's length offset register must be 1 to {MAX_H_REGISTER}, got {}",
            h.h_register
        ));
    }
    size_refusal("stick-out", h.stick_out).or_else(|| size_refusal("outer diameter", h.collet_od))
}

/// Why `record` cannot be stated; `None` when it can: a bad holding, a
/// work offset out of range, a tool with two stations, or two tools that
/// share one work offset.
#[must_use]
pub fn invalid(record: &PartInSpindle) -> Option<String> {
    if let Some(why) = invalid_holding(&record.holding) {
        return Some(why);
    }
    let top = crate::setup_offsets::MAX_SLOT.saturating_add(1);
    for (i, s) in record.stations.iter().enumerate() {
        if s.tool.trim().is_empty() {
            return Some("a table station names no tool".into());
        }
        if s.work_offset == 0 || s.work_offset > top {
            return Some(format!("tool {}'s work offset must be 1 to {top}, got {}", s.tool, s.work_offset));
        }
        for other in record.stations.iter().take(i) {
            if other.tool == s.tool {
                return Some(format!("tool {} has two table stations", s.tool));
            }
            if other.work_offset == s.work_offset {
                return Some(format!(
                    "tools {} and {} share work offset {} - each table tool needs its own work offset",
                    other.tool, s.tool, s.work_offset
                ));
            }
        }
    }
    None
}

/// The record of a declared setup context, whatever its machine; `None`
/// when it states none or the document has no setups.
#[must_use]
pub fn of(world: &World, declared: Option<&str>) -> Option<PartInSpindle> {
    let name = setup::effective(world, declared)?;
    setup::def_of(world, &name)?.part_in_spindle
}

/// Whether the declared setup context holds the part in a mill spindle:
/// it states the mode and its machine is a mill.
#[must_use]
pub fn active(world: &World, declared: Option<&str>) -> bool {
    of(world, declared).is_some() && crate::machine::kind_of_setup(world, declared) == Kind::Mill
}

/// The machine kind the setup's work is judged as: a lathe in an active
/// part-in-spindle setup (the part turns, the tool stands still), else
/// the kind of the machine it mounts.
#[must_use]
pub fn work_kind(world: &World, declared: Option<&str>) -> Kind {
    if active(world, declared) { Kind::Lathe } else { crate::machine::kind_of_setup(world, declared) }
}

/// Whether an active part-in-spindle setup runs `params`: the turning
/// family, and a Drill with no cross holes.
pub(crate) fn runs(params: &OpParams) -> bool {
    params.kind().info().family() == Family::Turn || matches!(params, OpParams::Drill { cross, .. } if cross.is_empty())
}

/// The family door of an active part-in-spindle setup: `None` when the
/// context is not one (the machine's own door judges), else the verdict.
///
/// # Errors
/// The refusal of a milling kind or a cross-hole Drill, by name.
pub(crate) fn door(world: &World, context: Option<&str>, params: &OpParams) -> Option<Result<(), String>> {
    let name = setup::effective(world, context)?;
    if !active(world, Some(&name)) {
        return None;
    }
    if runs(params) {
        return Some(Ok(()));
    }
    let work = match params {
        OpParams::Drill { .. } => "a Drill operation with cross holes needs live tooling".to_owned(),
        _ => format!("a {} operation is {} work", params.kind(), params.kind().info().family().work()),
    };
    Some(Err(format!(
        "{work}; setup '{name}' holds the part in the mill spindle (part-in-spindle mode), where only turning operations and an on-centre Drill run - use another setup, or clear the mode"
    )))
}

/// The operations whose effective setup is `name`, in program order.
pub(crate) fn ops_of(world: &World, name: &str) -> Vec<(String, crate::schema::Operation)> {
    setup::operation_order(world)
        .into_iter()
        .filter_map(|(n, e)| model::operation_of(world, &e).map(|op| (n, op)))
        .filter(|(_, op)| setup::effective(world, op.setup.as_deref()).as_deref() == Some(name))
        .collect()
}

/// The table station an operation of the `declared` setup context posts
/// at (#4486), with the stock's length-offset register: `None` when the
/// context is not an active part-in-spindle setup (it posts as before).
///
/// # Errors
/// The tool has no table station in the setup, by name: with no work
/// offset, side and spindle word of its own the section cannot be written.
pub(crate) fn station_of(world: &World, declared: Option<&str>, tool: &str) -> Option<Result<(u32, TableStation), String>> {
    let name = setup::effective(world, declared)?;
    if !active(world, Some(&name)) {
        return None;
    }
    let record = setup::def_of(world, &name)?.part_in_spindle?;
    let station = record.stations.iter().find(|s| s.tool == tool).cloned();
    Some(station.map(|s| (record.holding.h_register, s)).ok_or_else(|| {
        format!(
            "tool {tool} has no table station in setup '{name}', which holds the part in the mill spindle (part-in-spindle mode) - give the tool a table station with its own work offset, or use a tool that has one"
        )
    }))
}

/// The table stations that the unsuppressed operations of setup `name`
/// post at, each one time, in program order.
fn used_stations(world: &World, name: &str) -> Vec<TableStation> {
    let mut used: Vec<TableStation> = Vec::new();
    for (_, op) in ops_of(world, name).into_iter().filter(|(_, op)| !op.suppressed) {
        if let Some(Ok((_, station))) = station_of(world, Some(name), &op.tool)
            && !used.contains(&station)
        {
            used.push(station);
        }
    }
    used
}

/// The table stations that the program of the `declared` setup context
/// writes, with the setup's name (#5199): `None` when the context is not
/// an active part-in-spindle setup. The readers of a program word (the
/// NC simulation frame) judge it against these, as the post writes them.
pub(crate) fn stations_in_use(world: &World, declared: Option<&str>) -> Option<(String, Vec<TableStation>)> {
    let name = setup::effective(world, declared)?;
    if !active(world, Some(&name)) {
        return None;
    }
    let used = used_stations(world, &name);
    Some((name, used))
}

/// A table station's work offset that another setup of the program also
/// posts at: the control holds one zero for the word, and the two zeros
/// differ (a tool tip on the table, a part datum). Another part-in-spindle
/// setup clashes where it posts a different station at the offset (another
/// tool, side or spindle word), or the same station from a different work
/// zero (a moved WCS origin, #5124); the same station at the same zero is
/// the same zero.
fn shared_offset(world: &World, name: &str, station: &TableStation) -> Option<String> {
    let offset = u32::try_from(station.work_offset).ok()?;
    let other = setup::setups(world).into_iter().map(|(n, _)| n).find(|n| {
        if n == name {
            return false;
        }
        if active(world, Some(n)) {
            return used_stations(world, n).iter().any(|s| {
                s.work_offset == station.work_offset
                    && (s != station || !crate::posting::same_placement(world, Some(name), Some(n.as_str())))
            });
        }
        crate::setup_offsets::index(world, Some(n)) == offset && ops_of(world, n).iter().any(|(_, op)| !op.suppressed)
    })?;
    Some(format!(
        "setup '{name}' posts table tool {} at work offset {offset}, and setup '{other}' posts at the same work offset - the control holds one zero for it; give the table tool a work offset of its own",
        station.tool
    ))
}

/// The most two stick-outs of one register may differ and still be one
/// length, mm: the control holds one value, so a real difference is a wrong Z.
const STICK_OUT_TOL_MM: f64 = 1e-6;

/// The setups of the program, after `name` in program order, that post the
/// stock's `G43 H` section at the same register as `name` with a different
/// stick-out (#5198): the control holds one length for the register, so one
/// of the two sections runs with the other's length offset - a wrong Z.
/// Only the stick-out is read: the collet's outer diameter is not in the
/// post and does not change the length that the register holds. A setup
/// that posts no section (no unsuppressed operation at a station) holds no
/// register. The pair is named one time, from its earlier setup.
fn shared_register(world: &World, name: &str, holding: &Holding) -> Vec<String> {
    let all: Vec<String> = setup::setups(world).into_iter().map(|(n, _)| n).collect();
    let Some(at) = all.iter().position(|n| n == name) else { return Vec::new() };
    all.iter()
        .skip(at + 1)
        .filter_map(|other| {
            let theirs = of(world, Some(other)).filter(|_| active(world, Some(other)))?.holding;
            if theirs.h_register != holding.h_register || used_stations(world, other).is_empty() {
                return None;
            }
            // A stick-out that is not a number fails `<=` and is refused.
            if (theirs.stick_out - holding.stick_out).abs() <= STICK_OUT_TOL_MM {
                return None;
            }
            Some(format!(
                "setup '{name}' (stick-out {} mm) and setup '{other}' (stick-out {} mm) both post G43 H{} - the control holds one length for the register, so one setup runs with the other's length offset; give each setup its own H register, or the same stick-out",
                holding.stick_out, theirs.stick_out, holding.h_register
            ))
        })
        .collect()
}

/// The gate's not-judged line (#5722): no check covers a contact of the
/// active tool with the collet nose, or of the spinning stock with another
/// table tool. It names each active setup that runs work; `None` when no
/// setup does. It blocks nothing, and it is no pass.
pub(crate) fn not_judged(world: &World) -> Option<String> {
    let names: Vec<String> = setup::setups(world)
        .into_iter()
        .map(|(name, _)| name)
        .filter(|name| active(world, Some(name)) && ops_of(world, name).iter().any(|(_, op)| !op.suppressed))
        .map(|name| format!("'{name}'"))
        .collect();
    (!names.is_empty()).then(|| {
        format!(
            "part-in-spindle (setup {}): contact of the active tool with the collet nose, and of the spinning stock with the other table tools, was not checked - this is not a pass; check these clearances yourself",
            names.join(", ")
        )
    })
}

/// The program-level clause: each setup that states the mode, refused
/// by name where its machine is not a mill, where it states no collet
/// rating, where an operation's tool has no table station (#4486), where
/// a used station shares its work offset with another setup, and where
/// two setups post one `G43 H` register with different stick-outs (#5198).
#[must_use]
pub fn program_problems(world: &World) -> Vec<String> {
    let mut out = Vec::new();
    for (name, _) in setup::setups(world) {
        let Some(def) = setup::def_of(world, &name) else { continue };
        if def.part_in_spindle.is_none() {
            continue;
        }
        let kind = crate::machine::kind_of_setup(world, Some(&name));
        if kind != Kind::Mill {
            out.push(format!(
                "setup '{name}' states part-in-spindle mode, but its machine is a {} - the mode is for a mill; clear it",
                kind.word()
            ));
            continue;
        }
        if def.workholding_max_rpm.is_none() {
            out.push(format!(
                "setup '{name}' holds the part in the mill spindle (part-in-spindle mode) but states no workholding maximum rpm for its collet - state it before posting"
            ));
        }
        for (op_name, op) in ops_of(world, &name).into_iter().filter(|(_, op)| !op.suppressed) {
            if let Some(Err(why)) = station_of(world, Some(&name), &op.tool) {
                out.push(format!("{op_name}: {why}"));
            }
        }
        out.extend(used_stations(world, &name).iter().filter_map(|s| shared_offset(world, &name, s)));
        if !used_stations(world, &name).is_empty()
            && let Some(record) = def.part_in_spindle.as_ref()
        {
            out.extend(shared_register(world, &name, &record.holding));
        }
    }
    out
}
