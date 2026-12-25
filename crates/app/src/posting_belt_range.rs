//! The chosen spindle belt range (#7148): a post that declares the
//! `spindleRange` option (Tormach PathPilot) lets a job stay in one belt
//! range of its machine (`.mch` spindle.ranges) - `low` is the lowest
//! range, `high` the highest. Verify warns, without blocking the post,
//! for each operation whose posted speed falls outside the chosen range;
//! the post names the range that speed needs in the program.
//! Provenance: our own design; no vendor implementation inspected.

use camcraft_post::post::options::OptionValue;
use flecs_ecs::prelude::World;

use super::GateWarning;
use crate::{model, setup, setup_mount, setup_post_options};

/// The post option key, as the script declares it.
pub const OPTION: &str = "spindleRange";

/// The chosen range of `ranges` for `ask` (`low` / `high`), as its bounds
/// and its name: `LOW` / `HIGH` for two ranges, else `lo-hi rpm`.
/// `None` for `any`, an unknown value or fewer than two ranges.
#[must_use]
pub fn chosen(ranges: &[(f64, f64)], ask: &str) -> Option<((f64, f64), String)> {
    if ranges.len() < 2 {
        return None;
    }
    let pick = |better: fn(&(f64, f64), &(f64, f64)) -> bool| {
        ranges.iter().copied().reduce(|a, b| if better(&b, &a) { b } else { a })
    };
    let (range, two_name) = match ask {
        "low" => (pick(|b, a| b.0 < a.0)?, "LOW"),
        "high" => (pick(|b, a| b.1 > a.1)?, "HIGH"),
        _ => return None,
    };
    let name = if ranges.len() == 2 { two_name.to_owned() } else { format!("{:.0}-{:.0} rpm", range.0, range.1) };
    Some((range, name))
}

/// The warning kind verify reports (`findings[].kind`).
pub const KIND: &str = "spindle_belt_range";

/// The warning for `rpm` outside the chosen `range`, if it is.
#[must_use]
pub fn outside(rpm: f64, range: (f64, f64), name: &str) -> Option<String> {
    if rpm.is_nan() || rpm <= 0.0 {
        return None;
    }
    if rpm < range.0 {
        Some(format!("spindle {rpm:.0} rpm is below the {name} belt range minimum of {:.0} rpm", range.0))
    } else if rpm > range.1 {
        Some(format!("spindle {rpm:.0} rpm is above the {name} belt range maximum of {:.0} rpm", range.1))
    } else {
        None
    }
}

/// One non-blocking warning per program operation whose posted speed is
/// outside the belt range its setup's post options choose.
#[must_use]
pub fn warnings(world: &World) -> Vec<GateWarning> {
    crate::active_program::membership(world)
        .active
        .iter()
        .filter_map(|(name, e)| {
            let op = model::operation_of(world, e)?;
            let here = setup::effective(world, op.setup.as_deref());
            let post = setup_mount::post_of(world, here.as_deref());
            let opts = setup_post_options::script_for_post(world, here.as_deref(), &post);
            let Some(OptionValue::Str(ask)) = opts.get(OPTION) else {
                return None;
            };
            let machine = setup_mount::machine_of(world, here.as_deref()).1?;
            let (range, range_name) = chosen(&machine.spindle_ranges, ask)?;
            let tool = model::find_by_name(world, &op.tool).and_then(|t| model::tool_of(world, &t))?;
            let message = outside(super::posted_rpm_in(world, &op, &tool), range, &range_name)?;
            Some(GateWarning { op: name.clone(), kind: KIND, message })
        })
        .collect()
}
