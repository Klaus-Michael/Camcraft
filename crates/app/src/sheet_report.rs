//! The sheet job report of one setup (#4590), read from the document: the
//! setup's operations in program order with their cached paths, the
//! sheet (the setup's sheet job record, else its stock box) and the
//! workpiece material. The numbers and the writers are
//! [`crate::cl::sheet_report`] and [`crate::cl::sheet_report_write`].
//!
//! A pure read of the world, like the tool list and the setup sheet:
//! nothing enters the history, and a caller writes the string to a file
//! or returns it over MCP. The time law is the tool list's
//! ([`crate::tool_list::tally`]): each move's length over its feed,
//! rapids at the rapid rate, plus the cycle dwells. The pierce delay is
//! the operation's own: a plasma path's recorded pierce delay (else the
//! operation's), a waterjet's pierce time plus its abrasive delay (the
//! nozzle recipe's when the operation cuts at it, #6520), a laser's
//! pierce time; other kinds state none. The document holds no nest yet
//! (#2160), so the nest section is absent.
//!
//! A suppressed operation is not in the program, so it is not in the
//! report: the post's law (#110). A stale path is still counted, as the
//! tool list counts it, but its row is marked stale: its numbers are the
//! old path's, and the pierce delay is the current parameters'.
//!
//! Provenance: our own design over this repo's document; see the cl
//! module for the report fields and the pierce law.

use std::path::Path;

use flecs_ecs::prelude::World;

use crate::cl::sheet_report::{pierce_count, SheetOp, SheetReport, SheetStock};
use crate::cl::sheet_report_write;
use crate::cl::Toolpath;
use crate::model;
use crate::operation::{waterjet_recipe, OpParams};
use crate::schema::Operation;
use crate::setup;

/// The delay at each pierce that `params` states, seconds; 0 for a kind
/// with no pierce delay. Negative or non-finite values read as 0.
#[must_use]
pub fn pierce_delay_of(params: &OpParams) -> f64 {
    let s = match params {
        OpParams::PlasmaProfile(p) => p.pierce_delay.unwrap_or(0.0),
        OpParams::WaterjetProfile(p) => p.pierce_time + p.abrasive_delay,
        OpParams::LaserProfile(p) => p.pierce_time,
        _ => 0.0,
    };
    if s.is_finite() && s > 0.0 { s } else { 0.0 }
}

/// One operation's report row from its cached path (`None`: not
/// generated, all numbers zero). `pierce_s` is the operation's stated
/// delay; a plasma record's own pierce delay takes its place.
#[must_use]
pub fn op_row(name: &str, kind: &str, tool: &str, path: Option<&Toolpath>, pierce_s: f64) -> SheetOp {
    let mut row = SheetOp { name: name.to_owned(), kind: kind.to_owned(), tool: tool.to_owned(), pierce_s, ..SheetOp::default() };
    let Some(path) = path else { return row };
    let (cut, rapid, cut_s, rapid_s) = crate::tool_list::tally(&path.moves, &path.cycles);
    row.generated = true;
    row.pierces = pierce_count(path);
    row.cut_mm = cut;
    row.rapid_mm = rapid;
    row.motion_s = cut_s + rapid_s;
    if let Some(d) = path.plasma.as_ref().and_then(|p| p.pierce_delay).filter(|d| d.is_finite() && *d >= 0.0) {
        row.pierce_s = d;
    }
    row
}

/// The report of `setup_name`'s slice of the program (`None`: the
/// implicit first setup, the tool list's law). Operations that mount no
/// tool (a wire cut) are left out, as in the tool list.
#[must_use]
pub fn for_setup(world: &World, setup_name: Option<&str>) -> SheetReport {
    let effective = setup::effective(world, setup_name);
    let order = setup::names(world);
    let want = setup::rank(&order, effective.as_deref());
    let mut ops = Vec::new();
    for (name, e) in setup::operation_order(world) {
        let Some(op) = model::operation_of(world, &e) else { continue };
        if op.suppressed || setup::rank(&order, op.setup.as_deref()) != want || !op.params.kind().info().mounts_tool() {
            continue;
        }
        ops.push(row_of(world, &name, &e, &op));
    }
    SheetReport { setup: effective.clone().unwrap_or_else(|| "Setup".to_owned()), stock: stock_of(world, effective.as_deref()), nest: None, ops }
}

fn row_of(world: &World, name: &str, e: &flecs_ecs::prelude::Entity, op: &Operation) -> SheetOp {
    let kind = op.params.kind().info().label;
    let delay = cut_delay(world, op);
    let mut row = model::with_toolpath(world, e, |cache| op_row(name, kind, &op.tool, Some(&cache.path), delay))
        .unwrap_or_else(|| op_row(name, kind, &op.tool, None, delay));
    row.stale = row.generated && crate::operation::status_of(world, e) == crate::operation::OpStatus::Stale;
    row
}

/// The delay at each pierce of `op`, seconds: the nozzle recipe's when a
/// Waterjet Profile cuts at it (#6520, the generation's own lookup), else
/// the stated one. A recipe that cannot be read generates no path, so the
/// stated delay then stands on a row with no pierces or a stale one.
fn cut_delay(world: &World, op: &Operation) -> f64 {
    model::find_by_name(world, &op.tool)
        .and_then(|t| model::tool_of(world, &t))
        .and_then(|t| waterjet_recipe::in_use(world, op.setup.as_deref(), &op.src, &op.params, &op.tool, &t))
        .and_then(Result::ok)
        .map_or_else(|| pierce_delay_of(&op.params), |w| pierce_delay_of(&OpParams::WaterjetProfile(w)))
}

/// The sheet: the setup's sheet job record when it has one, else the
/// world box of its stock. The material is the stock's own, else the
/// document's. `None` when the setup has neither record nor stock.
fn stock_of(world: &World, setup_name: Option<&str>) -> Option<SheetStock> {
    let stock = setup::stock_entity(world, setup_name);
    // #8143: the one reading of the material in force.
    let material = crate::stock_material::in_force(world, setup_name).map(|m| m.label().to_owned());
    if let Some(job) = setup_name.and_then(|s| crate::sheet_job::of(world, s)) {
        return Some(SheetStock { length: job.length, width: job.width, thickness: job.thickness, material, source: "sheet job" });
    }
    let facets = model::world_facets(world, &stock?)?;
    let mut lo = [f64::INFINITY; 3];
    let mut hi = [f64::NEG_INFINITY; 3];
    for p in facets.iter().flat_map(|t| [t.a, t.b, t.c]) {
        for (i, v) in [p.x, p.y, p.z].into_iter().enumerate() {
            if v.is_finite() {
                lo[i] = lo[i].min(v);
                hi[i] = hi[i].max(v);
            }
        }
    }
    let size = |i: usize| (hi[i] - lo[i]).max(0.0);
    (0..3).all(|i| size(i).is_finite()).then(|| SheetStock { length: size(0), width: size(1), thickness: size(2), material, source: "stock box" })
}

/// The file formats of the report.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Csv,
    Html,
    Json,
}

impl Format {
    /// The format a word names ("csv", "html", "json"), any case.
    #[must_use]
    pub fn from_word(w: &str) -> Option<Self> {
        match w.to_ascii_lowercase().as_str() {
            "csv" => Some(Self::Csv),
            "html" | "htm" => Some(Self::Html),
            "json" => Some(Self::Json),
            _ => None,
        }
    }

    /// The format a file name's extension names; CSV when it names none.
    #[must_use]
    pub fn of_path(path: &Path) -> Self {
        path.extension().and_then(|e| e.to_str()).and_then(Self::from_word).unwrap_or(Self::Csv)
    }
}

/// The report of `setup_name` as text in `format`.
#[must_use]
pub fn render(world: &World, setup_name: Option<&str>, format: Format) -> String {
    let report = for_setup(world, setup_name);
    match format {
        Format::Csv => sheet_report_write::to_csv(&report),
        Format::Html => sheet_report_write::to_html(&report),
        Format::Json => sheet_report_write::to_json(&report),
    }
}
