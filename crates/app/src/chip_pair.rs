//! #8143: the chip load of an operation at the speed that POSTS (the row of
//! its setup's material, `cutting_rows::rpm_in`, or the operation's own) and
//! the feeds it writes as F ([`feeds::posted`], one arm for each kind), judged
//! every time for every operation that spins the spindle and that the table
//! speaks for: a milling cutter by feed per tooth (a side pass with the radial
//! chip thinning its engagement allows, a plunge, ramp or helix with none), a
//! twist, spot or center drill by feed per revolution against twice the
//! table's start (`drill_data::FEED_CEILING_SHARE`). The worst feed speaks. A tap's feed is its pitch times the
//! speed by construction (generation reads the same speed, and the stamp
//! digests it), so it is not judged here. Judged only where every input is
//! stated (the unstated-limit law of `cutting`). A feed the user typed is
//! kept, and judged like any other.
//!
//! Judged for every post, with or without a machine (the program gate's own
//! clause, `ChipLoad`). Owner decision (22 Dec): a pair above
//! [`BLOCK_FACTOR`] x the table's limit refuses the post; between 1 x and
//! that factor the operation reads Review (a warning that names the factor)
//! and the post goes on.
//!
//! Provenance: our own check over the cutting-data tables
//! (`camcraft_tools::cutting`, `drill_data`; public handbook relations).

use flecs_ecs::prelude::World;

use crate::posting::GateWarning;
use crate::schema::Operation;
use crate::tools::{Tool, ToolKind};

pub mod feeds;

use feeds::{Cut, PostedFeed};

/// The factor over the table's limit above which a pair refuses the post.
pub const BLOCK_FACTOR: f64 = 2.0;

/// The warning kind (`findings[].kind`).
pub const KIND: &str = "chip_load";

/// What one pair says: the factor over the table's limit, the full line and the short phrase.
#[derive(Clone, Debug, PartialEq)]
pub struct Finding {
    pub factor: f64,
    pub message: String,
    /// "chip load x1.50 of the Mild steel table for T3" (the Issues row and the band).
    pub phrase: String,
}

/// The finding of the operation `entity` at the speed that posts, if its pair is over the limit.
#[must_use]
pub fn of_entity(world: &World, entity: &flecs_ecs::prelude::Entity) -> Option<Finding> {
    let op = crate::model::operation_of(world, entity)?;
    if op.suppressed {
        return None;
    }
    let tool = crate::model::find_by_name(world, &op.tool).and_then(|t| crate::model::tool_of(world, &t))?;
    let rpm = crate::posting::posted_rpm_in(world, &op, &tool);
    let name = crate::model::name_of(world, entity).unwrap_or_default();
    let feeds = crate::model::with_toolpath(world, entity, |t| feeds::posted_on(&op.params, Some(&t.path)))
        .unwrap_or_else(|| feeds::posted(&op.params));
    judge(world, &name, &op, &tool, rpm, &feeds).map(|(factor, message)| {
        let material = crate::stock_material::in_force(world, op.setup.as_deref()).map_or("", crate::tools::WorkMaterial::label);
        Finding { factor, message, phrase: format!("chip load x{factor:.2} of the {material} table for {}", op.tool) }
    })
}

/// The findings of every active operation of the program: (op name, finding).
fn findings(world: &World) -> Vec<(String, Finding)> {
    crate::active_program::membership(world)
        .active
        .iter()
        .filter_map(|(name, e)| of_entity(world, e).map(|f| (name.clone(), f)))
        .collect()
}

/// The texts of the warning band, for the post's own warning list: those of the
/// operations `ops` (a file carries only its own), or of the whole program for `None`.
#[must_use]
pub fn warning_texts(world: &World, ops: Option<&[String]>) -> Vec<String> {
    findings(world)
        .into_iter()
        .filter(|(name, f)| f.factor <= BLOCK_FACTOR && ops.is_none_or(|o| o.contains(name)))
        .map(|(_, f)| f.message)
        .collect()
}

/// The program gate's blocking lines: pairs above [`BLOCK_FACTOR`] x the limit.
#[must_use]
pub fn problems(world: &World) -> Vec<String> {
    findings(world).into_iter().filter(|(_, f)| f.factor > BLOCK_FACTOR).map(|(_, f)| f.message).collect()
}

/// The program gate's warnings: pairs over the limit, up to [`BLOCK_FACTOR`] x it.
#[must_use]
pub fn warnings(world: &World) -> Vec<GateWarning> {
    findings(world)
        .into_iter()
        .filter(|(_, f)| f.factor <= BLOCK_FACTOR)
        .map(|(op, f)| GateWarning { op, kind: KIND, message: f.message })
        .collect()
}

/// The line for `op` (named `name`) at the posted `rpm` when its pair is over the limit, at any factor.
#[must_use]
pub fn problem(world: &World, name: &str, op: &Operation, tool: &Tool, rpm: f64) -> Option<String> {
    judge(world, name, op, tool, rpm, &feeds::posted(&op.params)).map(|(_, m)| m)
}

/// The factor over the limit and the line of the worst of `feeds`, or `None`
/// while each pair is inside the table.
fn judge(world: &World, name: &str, op: &Operation, tool: &Tool, rpm: f64, feeds: &[PostedFeed]) -> Option<(f64, String)> {
    let material = crate::stock_material::in_force(world, op.setup.as_deref())?;
    let tm = tool.tool_material?;
    if !(rpm.is_finite() && rpm > 0.0) {
        return None;
    }
    // The limit of a side pass and of a full-width cut, and the edges that share the feed.
    let (side, full, unit, edges) = if crate::cutting_hole::tabulated(tool.kind) {
        // The drill table speaks for a feed along the axis: a spot drill that breaks an edge has no row.
        if !matches!(op.params, crate::operation::OpParams::Drill { .. }) {
            return None;
        }
        let mut start = camcraft_tools::drill_data::feed_per_rev(material, tm, crate::cutting_hole::feed_diameter(tool))?;
        if tool.kind == ToolKind::SpotDrill {
            start *= camcraft_tools::drill_data::SPOT_FEED_SHARE;
        }
        let top = start * camcraft_tools::drill_data::FEED_CEILING_SHARE;
        (top, top, "mm/rev", 1.0)
    } else if crate::cutting::tabulated(tool.kind) {
        let z = tool.flutes.filter(|z| *z > 0)?;
        let d = if material.router() && tool.kind == ToolKind::Taper { 0.5 * tool.diameter } else { tool.diameter };
        if !(d.is_finite() && d > 0.0) {
            return None;
        }
        let thin = crate::cutting::engagement(&op.params, tool.diameter)
            .map_or(1.0, |(_, ae)| camcraft_tools::cutting::thinning_factor(ae / tool.diameter));
        let top = material.window(tm).fz10.1 * material.chip_scale(d);
        (top / thin, top, "mm/tooth", f64::from(z))
    } else {
        return None;
    };
    let mut worst: Option<(f64, &PostedFeed, f64, f64)> = None;
    for f in feeds {
        let per = f.feed / (rpm * edges);
        let limit = if f.cut == Cut::Pass { side } else { full };
        if f.feed.is_finite() && f.feed > 0.0 && per > limit + 1e-9 && worst.as_ref().is_none_or(|w| per / limit > w.0 + 1e-9) {
            worst = Some((per / limit, f, per, limit));
        }
    }
    let (factor, PostedFeed { feed, what, .. }, per, limit) = worst?;
    Some((
        factor,
        format!(
            "{name}: {what} {feed:.0} at {rpm:.0} rpm is {per:.4} {unit}, over the {limit:.4} that the table allows for {} (x{factor:.2}) - lower the {what}, or give the operation its own spindle speed (the speed comes from {} of tool {})",
            material.label(),
            crate::cutting_rows::speed_source(tool, Some(material)),
            op.tool
        ),
    ))
}
