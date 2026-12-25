//! Hole patterns on the stock (#3195, #4476): the one door that both the
//! MCP tool `add_hole_pattern` and the Stock page's "Hole pattern" form go
//! through. A Drill, Bore or Thread operation on the stock whose holes come
//! from a list of centres, with an optional spot drill ahead of it, made by
//! `CreateOperation` in one undo group.
//!
//! Provenance: our own door over this repo's commands (moved from
//! `mcp/hole_pattern_tools.rs`); hole centres from a profile's circles by
//! plain placement transforms; no vendor material consulted.

use camcraft_geometry::drawing::Entity2D as Primitive;
pub use camcraft_geometry::hole_pattern::{CircleSpacing, HolePattern};
use flecs_ecs::prelude::World;
use serde_json::{Map, Value, json};

use crate::commands::{CreateOperation, History};
use crate::geo2d::Point2;
use crate::geometry::{Point3, transform_point};
use crate::model;
use crate::operation::{self, KindInfo, OpParams, OpType, SrcRef};
use crate::project;
use crate::units::{self, Unit};

/// Two circles of a profile whose diameters differ by less than this (mm)
/// are one hole size.
pub const SAME_DIAMETER_MM: f64 = 1e-6;

/// The operation kinds a hole pattern makes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HoleKind {
    Drill,
    Bore,
    Thread,
}

impl HoleKind {
    pub const ALL: [HoleKind; 3] = [HoleKind::Drill, HoleKind::Bore, HoleKind::Thread];

    #[must_use]
    pub fn op_type(self) -> OpType {
        match self {
            HoleKind::Drill => OpType::Drill,
            HoleKind::Bore => OpType::Bore,
            HoleKind::Thread => OpType::Thread,
        }
    }

    /// The kind's row in [`KindInfo::ALL`] - the index `seed_params` takes.
    #[must_use]
    pub fn ordinal(self) -> usize {
        self.op_type().ordinal()
    }

    /// The kind's display label ("Drill").
    #[must_use]
    pub fn label(self) -> &'static str {
        KindInfo::ALL.get(self.ordinal()).map_or("Operation", |k| k.label)
    }

    /// The hole kind of a [`KindInfo::ALL`] row, `None` for every other kind.
    #[must_use]
    pub fn of_ordinal(kind: usize) -> Option<HoleKind> {
        Self::ALL.into_iter().find(|k| k.ordinal() == kind)
    }
}

/// The spot drill ahead of the pattern's operation.
#[derive(Clone, Debug, PartialEq)]
pub struct SpotSpec {
    pub tool: String,
    pub name: String,
    pub depth: f64,
}

/// One hole pattern to add, with its names and its top already resolved.
#[derive(Clone, Debug, PartialEq)]
pub struct HolePatternSpec {
    pub kind: HoleKind,
    pub tool: String,
    pub name: String,
    pub points: Vec<Point2>,
    pub diameter: f64,
    pub depth: f64,
    /// The Z where the holes start (mm).
    pub top: f64,
    pub through: bool,
    /// The operation's other fields, as a params patch (empty in the app).
    pub patch: Map<String, Value>,
    pub spot: Option<SpotSpec>,
}

/// What [`add`] made.
#[derive(Clone, Debug, PartialEq)]
pub struct Made {
    /// The operations, in program order (the spot first).
    pub operations: Vec<String>,
    pub holes: usize,
    pub top: f64,
    /// The hole centres off the setup's stock footprint.
    pub off_stock: Vec<Point2>,
}

/// Sets a field map on the seeded params: the stock heights, then the
/// operation's patch, then `holes`.
pub type ApplyFields<'a> = &'a dyn Fn(&OpParams, Map<String, Value>) -> Result<OpParams, String>;

/// Why the stock top, the default Z where the holes start, could not be read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TopError {
    /// The setup has no stock entity. Callers keep their own "no stock" sentence.
    NoStock,
    /// The sim refused, or the top is not a finite Z. The text is the reason.
    Other(String),
}

/// The active setup's stock top, the default Z where the holes start.
/// A carried stock is the material that is left, not the raw block (#8438).
pub fn default_top(world: &World) -> Result<f64, TopError> {
    let setup = crate::setup::active(world);
    match crate::stock_corner::read(world, setup.as_deref()) {
        crate::stock_corner::Read::Box(b) if b.max.z.is_finite() => Ok(b.max.z),
        crate::stock_corner::Read::Box(_) => Err(TopError::Other("the stock top is not a finite Z".into())),
        crate::stock_corner::Read::NoStock => Err(TopError::NoStock),
        crate::stock_corner::Read::Unknown(why) => Err(TopError::Other(why)),
    }
}

/// Whole-field replace through the project format: the app's apply, for a
/// field map whose values are whole fields (the stock heights, `cycle`,
/// `holes`).
///
/// # Errors
/// When the params cannot be written or read back.
pub fn apply_fields(base: &OpParams, full: Map<String, Value>) -> Result<OpParams, String> {
    let Value::Object(tagged) = project::params_to_json(base) else {
        return Err("the operation's parameters could not be read".into());
    };
    let Some((key, Value::Object(mut fields))) = tagged.into_iter().next() else {
        return Err("the operation's parameters could not be read".into());
    };
    fields.extend(full);
    project::params_from_json(&json!({ key: fields })).map_err(|e| format!("the hole list could not be stored: {e}"))
}

fn holes(pts: &[Point2], radius: f64, top: f64, depth: f64, through: bool) -> Value {
    Value::Array(pts.iter().map(|p| json!({ "xy": [p.x, p.y], "radius": radius, "entry_z": top, "floor_z": top - depth, "through": through })).collect())
}

/// The seed's heights that measure from the model, measured from the
/// stock instead: a pattern stands on the stock, and a stock-only setup
/// has no model top to resolve. A stated height in the patch still wins.
fn stock_heights(params: &OpParams) -> Map<String, Value> {
    let Value::Object(tagged) = project::params_to_json(params) else {
        return Map::new();
    };
    let Some((_, Value::Object(fields))) = tagged.into_iter().next() else {
        return Map::new();
    };
    fields
        .into_iter()
        .filter_map(|(k, mut v)| {
            let to = match v.get("reference")?.as_str()? {
                "top_of_model" => "top_of_stock",
                "bottom_of_model" => "bottom_of_stock",
                _ => return None,
            };
            v["reference"] = json!(to);
            Some((k, v))
        })
        .collect()
}

/// The operation's create command: the kind's seed, the tool's one seed
/// chain (#6882, as `add_operation` does), the heights on the stock,
/// then the patch and the holes.
fn build(world: &World, kind: usize, tool: &str, name: &str, patch: Map<String, Value>, holes: Value, apply: ApplyFields<'_>) -> Result<CreateOperation, String> {
    let mut params = operation::seed_params(kind);
    if let Some(t) = model::find_by_name(world, tool).and_then(|e| model::tool_of(world, &e)) {
        operation::seed_for_tool(world, &mut params, &t);
    }
    let named_entry = patch.contains_key("entry");
    let mut full = stock_heights(&params);
    full.extend(patch);
    full.insert("holes".into(), holes);
    let params = apply(&params, full)?;
    CreateOperation::with_named_entry(world, name, tool, SrcRef::Stock, params, named_entry).map_err(|e| e.to_string())
}

fn positive(v: f64, what: &str) -> Result<f64, String> {
    if v.is_finite() && v > 0.0 { Ok(v) } else { Err(format!("the {what} must be more than 0 mm (it is {v})")) }
}

/// Add the pattern's operation, and its spot drill first, as one undo
/// step. Both commands are built (and so checked) before either runs: a
/// refusal leaves the document and its history as they were.
///
/// # Errors
/// A sentence naming what was refused.
pub fn add(world: &World, history: &mut History, spec: HolePatternSpec, apply: ApplyFields<'_>) -> Result<Made, String> {
    let HolePatternSpec { kind, tool, name, points, diameter, depth, top, through, patch, spot } = spec;
    let radius = positive(diameter, "hole diameter")? / 2.0;
    positive(depth, "hole depth")?;
    if !top.is_finite() {
        return Err(format!("the hole top must be a finite Z (it is {top})"));
    }
    let spot = match spot {
        None => None,
        Some(s) => {
            positive(s.depth, "spot depth")?;
            if s.name == name {
                return Err(format!("the spot drill and the operation cannot both be named '{name}'"));
            }
            // #7189: the stated spot depth is the op's bottom_z, so the
            // spot law (2 mm under the mouth) never replaces it.
            let bottom = json!({ "reference": "fixed", "offset": top - s.depth });
            let spot_patch = Map::from_iter([("cycle".to_owned(), json!("spot")), ("bottom_z".to_owned(), bottom)]);
            let cmd = build(world, OpType::Drill.ordinal(), &s.tool, &s.name, spot_patch, holes(&points, radius, top, s.depth, false), apply)?;
            Some((s.name, cmd))
        }
    };
    let kind = kind.ordinal();
    let main_holes = holes(&points, radius, top, depth, through);
    let main = build(world, kind, &tool, &name, patch.clone(), main_holes.clone(), apply)?;

    history.begin_group(format!("Hole pattern: {name}"));
    let mut made = Vec::new();
    let main = match spot {
        None => main,
        Some((spot_name, cmd)) => {
            history.execute(world, cmd);
            made.push(spot_name);
            // A create command takes its program position when it is
            // built: build the operation again so it runs after the spot.
            match build(world, kind, &tool, &name, patch, main_holes, apply) {
                Ok(again) => again,
                Err(e) => {
                    history.cancel_group();
                    history.undo(world);
                    return Err(e);
                }
            }
        }
    };
    history.execute(world, main);
    made.push(name);
    history.commit_group();

    let setup = crate::setup::active(world);
    // Unknown material is not a footprint: do not judge the holes against the raw block.
    let off_stock = match crate::stock_corner::read(world, setup.as_deref()) {
        crate::stock_corner::Read::Box(b) => {
            points.iter().copied().filter(|p| p.x < b.min.x || p.x > b.max.x || p.y < b.min.y || p.y > b.max.y).collect()
        }
        crate::stock_corner::Read::NoStock | crate::stock_corner::Read::Unknown(_) => Vec::new(),
    };
    Ok(Made { operations: made, holes: points.len(), top, off_stock })
}

/// The advice said when an operation is made: a clearance plane inside
/// raw stock (#2121) and a pocket the tool fits nowhere in (#3631).
#[must_use]
pub fn advice(world: &World, name: &str) -> Vec<String> {
    let op = model::find_by_name(world, name).and_then(|e| model::operation_of(world, &e));
    let clearance = op.and_then(|o| operation::clearance_in_stock_advice(world, o.setup.as_deref(), &o.src, &o.params, Some(name)));
    clearance.into_iter().chain(operation::pocket_fit_advice(world, name)).collect()
}

/// The circle centres of profile `name` where it lies on the stock, and
/// the one diameter they share (mm).
///
/// # Errors
/// No such profile, a profile with no circles, or circles of more than
/// one diameter (both named in `unit`).
pub fn sketch_circles(world: &World, name: &str, unit: Unit) -> Result<(Vec<Point2>, f64), String> {
    let (entity, sketch) = crate::sketch::find(world, name).ok_or_else(|| format!("no profile named '{name}'"))?;
    let pose = crate::sketch::world_pose(world, &entity).ok_or_else(|| format!("profile '{name}' lies on no stock"))?;
    let mut centres = Vec::new();
    let mut diameter: Option<f64> = None;
    for item in sketch.data.primitives() {
        let Primitive::Circle { center, radius } = item.primitive else {
            continue;
        };
        let d = radius * 2.0;
        match diameter {
            Some(first) if (first - d).abs() >= SAME_DIAMETER_MM => {
                let shown = |v: f64| format!("{} {}", units::len(v, unit, 3), unit.suffix());
                return Err(format!("profile '{name}' has circles of two diameters ({} and {}) - one pattern makes one hole size", shown(first), shown(d)));
            }
            Some(_) => {}
            None => diameter = Some(d),
        }
        let w = transform_point(Point3::new(center.x, center.y, 0.0), pose.pos, pose.rot);
        if !(w.x.is_finite() && w.y.is_finite()) {
            return Err(format!("profile '{name}' places a circle at a non-finite point"));
        }
        centres.push(Point2::new(w.x, w.y));
    }
    let diameter = diameter.ok_or_else(|| format!("profile '{name}' has no circles to take hole centres from"))?;
    Ok((centres, diameter))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_hole_kind_is_its_row_in_the_kind_table() {
        for (kind, label) in [(HoleKind::Drill, "drill"), (HoleKind::Bore, "bore"), (HoleKind::Thread, "thread")] {
            let row = KindInfo::ALL.get(kind.ordinal()).map(|k| (k.ty, k.label.to_ascii_lowercase()));
            assert_eq!(row, Some((kind.op_type(), label.to_owned())));
            assert_eq!(HoleKind::of_ordinal(kind.ordinal()), Some(kind));
        }
    }
}
