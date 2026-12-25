//! `FaceToSize` (#3196): face a block to height from numbers, as ONE
//! undoable step - an optional `SetStock` (a box of the stated size,
//! its top at the stated top Z) and a normal `CreateOperation` of a
//! Face on the setup's stock, from the top Z down to the final Z in
//! passes of the stated depth. The Z values are program Z: measured
//! from the active setup's placed WCS, else from the world origin.
//! Every number is checked at construction; a refusal names it and
//! leaves the world as it was.
//!
//! Provenance: our own design over plain facing practice (top Z, final
//! Z, depth per pass, stepover); the `SetSheetJob` composite shape; no
//! vendor material consulted.

use flecs_ecs::prelude::World;

use crate::commands::{BatchCommand, Command, CommandError, CreateOperation, SetStock};
use crate::model;
use crate::operation::{Height, OpParams, SrcRef};
use crate::schema::Location;
use crate::stock::StockShape;

/// How far the clearance plane stands over the top Z, mm (the seed's).
const CLEARANCE_MM: f64 = 25.0;
/// The slack a top Z may sit under the stock top (a float round-off).
const TOP_SLACK_MM: f64 = 1e-6;
/// The name a face to size takes when the caller gives none.
pub const DEFAULT_NAME: &str = "Face to size";

/// What a face to size asks for, in plain machining terms (mm, mm/min).
#[derive(Clone, Debug, PartialEq)]
pub struct FaceToSizeSpec {
    /// The operation's name; `None` takes the first free [`DEFAULT_NAME`].
    name: Option<String>,
    /// The facing tool, by its document name.
    tool: String,
    /// A box stock `[length X, width Y, height Z]` with its top at
    /// `top_z`; `None` faces the setup's stock as it stands.
    stock: Option<[f64; 3]>,
    /// The Z of the first pass's top, program Z.
    top_z: f64,
    /// The finished Z, program Z.
    final_z: f64,
    /// Depth per pass.
    stepdown: f64,
    /// Radial stepover between rows.
    stepover: f64,
    /// Climb (true) or conventional cut.
    climb: bool,
    /// Cutting feed.
    feed: f64,
    /// Plunge feed.
    plunge_feed: f64,
}

impl FaceToSizeSpec {
    /// The one way to state a face to size: the fields are private, so no
    /// statement is built around the checks. The numbers are refused when
    /// the command is created ([`FaceToSize::new`]), by name, before any
    /// world change: a draft on the Stock page is incomplete until the
    /// user applies it, and that draft state is immediate-mode UI state,
    /// not a world change (the Prime Directive validates at the command).
    #[must_use]
    #[allow(clippy::too_many_arguments)] // the spec states ten numbers; the constructor mirrors the struct
    pub fn new(
        name: Option<String>,
        tool: String,
        stock: Option<[f64; 3]>,
        top_z: f64,
        final_z: f64,
        stepdown: f64,
        stepover: f64,
        climb: bool,
        feed: f64,
        plunge_feed: f64,
    ) -> Self {
        Self { name, tool, stock, top_z, final_z, stepdown, stepover, climb, feed, plunge_feed }
    }

    /// The operation's name as stated; `None` takes [`DEFAULT_NAME`].
    #[must_use]
    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    /// The facing tool as stated.
    #[must_use]
    pub fn tool(&self) -> &str {
        &self.tool
    }

    /// The stock box as stated.
    #[must_use]
    pub fn stock(&self) -> Option<[f64; 3]> {
        self.stock
    }

    /// The Z of the first pass's top, program Z.
    #[must_use]
    pub fn top_z(&self) -> f64 {
        self.top_z
    }

    /// The finished Z, program Z.
    #[must_use]
    pub fn final_z(&self) -> f64 {
        self.final_z
    }

    /// Depth per pass.
    #[must_use]
    pub fn stepdown(&self) -> f64 {
        self.stepdown
    }

    /// Radial stepover between rows.
    #[must_use]
    pub fn stepover(&self) -> f64 {
        self.stepover
    }

    /// Climb (true) or conventional cut.
    #[must_use]
    pub fn climb(&self) -> bool {
        self.climb
    }

    /// Cutting feed.
    #[must_use]
    pub fn feed(&self) -> f64 {
        self.feed
    }

    /// Plunge feed.
    #[must_use]
    pub fn plunge_feed(&self) -> f64 {
        self.plunge_feed
    }

    /// State a new operation name.
    pub fn set_name(&mut self, name: Option<String>) {
        self.name = name;
    }

    /// State a new facing tool.
    pub fn set_tool(&mut self, tool: String) {
        self.tool = tool;
    }

    /// State a new stock box.
    pub fn set_stock(&mut self, stock: Option<[f64; 3]>) {
        self.stock = stock;
    }

    /// State a new top Z (program Z).
    pub fn set_top_z(&mut self, top_z: f64) {
        self.top_z = top_z;
    }

    /// State a new final Z (program Z).
    pub fn set_final_z(&mut self, final_z: f64) {
        self.final_z = final_z;
    }

    /// State a new depth per pass.
    pub fn set_stepdown(&mut self, stepdown: f64) {
        self.stepdown = stepdown;
    }

    /// State a new stepover.
    pub fn set_stepover(&mut self, stepover: f64) {
        self.stepover = stepover;
    }

    /// State a new cut direction.
    pub fn set_climb(&mut self, climb: bool) {
        self.climb = climb;
    }

    /// State a new cutting feed.
    pub fn set_feed(&mut self, feed: f64) {
        self.feed = feed;
    }

    /// State a new plunge feed.
    pub fn set_plunge_feed(&mut self, plunge_feed: f64) {
        self.plunge_feed = plunge_feed;
    }
}

/// The stock and the Face as one undo step.
pub struct FaceToSize {
    operation: String,
    stock_set: bool,
    batch: BatchCommand,
}

impl std::fmt::Debug for FaceToSize {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FaceToSize").field("operation", &self.operation).field("stock_set", &self.stock_set).finish_non_exhaustive()
    }
}

fn invalid(why: impl Into<String>) -> CommandError {
    CommandError::Invalid(why.into())
}

/// The numbers alone, before the world is read.
fn check_numbers(s: &FaceToSizeSpec) -> Result<(), CommandError> {
    let named = [
        ("top Z", s.top_z),
        ("final Z", s.final_z),
        ("depth per pass", s.stepdown),
        ("stepover", s.stepover),
        ("feed", s.feed),
        ("plunge feed", s.plunge_feed),
    ];
    if let Some((what, v)) = named.iter().find(|(_, v)| !v.is_finite()) {
        return Err(invalid(format!("the {what} {v} is not a number")));
    }
    if s.final_z >= s.top_z {
        return Err(invalid(format!("the final Z {} must be below the top Z {}", s.final_z, s.top_z)));
    }
    if s.stepdown <= 0.0 {
        return Err(invalid(format!("the depth per pass {} must be more than 0", s.stepdown)));
    }
    if s.stepover <= 0.0 {
        return Err(invalid(format!("the stepover {} must be more than 0", s.stepover)));
    }
    if s.feed <= 0.0 || s.plunge_feed <= 0.0 {
        return Err(invalid(format!("the feed {} and the plunge feed {} must be more than 0", s.feed, s.plunge_feed)));
    }
    if let Some(size) = s.stock
        && !size.iter().all(|v| v.is_finite() && *v > 0.0)
    {
        return Err(invalid(format!("the stock size {size:?} must be three numbers more than 0")));
    }
    if s.tool.trim().is_empty() {
        return Err(CommandError::Needs("face to size needs a tool - add a facing tool first".into()));
    }
    Ok(())
}

/// The tool must be a document tool that clears the stepover in one row
/// (the Face's own limit, #8127): a wider one leaves ribs between the rows.
fn check_tool(world: &World, s: &FaceToSizeSpec) -> Result<(), CommandError> {
    let entity = model::find_by_name(world, &s.tool).ok_or_else(|| CommandError::NotFound(s.tool.clone()))?;
    let tool = model::tool_of(world, &entity).ok_or_else(|| invalid(format!("'{}' is not a tool", s.tool)))?;
    let limit = tool.face_width();
    if s.stepover > limit + 1e-9 {
        return Err(invalid(format!(
            "the stepover {} is wider than the tool '{}' clears in one row ({:.3} mm): ribs would stand between the rows",
            s.stepover,
            s.tool,
            camcraft_motion::machining2d::stated_reach(limit)
        )));
    }
    Ok(())
}

/// The first free name: the caller's, or `Face to size`, `Face to size 2`...
fn op_name(world: &World, asked: Option<&str>) -> String {
    if let Some(n) = asked {
        return n.to_owned();
    }
    (1..)
        .map(|i| if i == 1 { DEFAULT_NAME.to_owned() } else { format!("{DEFAULT_NAME} {i}") })
        .find(|n| model::name_is_free(world, n))
        .unwrap_or_else(|| DEFAULT_NAME.to_owned())
}

/// The world Z of program Z0 for the active setup: its placed WCS, else 0.
fn program_zero(world: &World, setup: Option<&str>) -> [f64; 3] {
    crate::setup::wcs_entity(world, setup)
        .and_then(|e| model::transform_of(world, &e))
        .map_or([0.0; 3], |l| [l.pos.x, l.pos.y, l.pos.z])
}

/// The Face that steps from `top` down to `bottom` (world Z).
fn face_params(s: &FaceToSizeSpec, top: f64, bottom: f64) -> OpParams {
    OpParams::Face {
        floor_stock: 0.0,
        holes: Default::default(),
        tilt: None,
        stepover: s.stepover,
        clearance_z: Height::fixed(top + CLEARANCE_MM),
        cut_z: Height::fixed(bottom),
        top_z: Some(Height::fixed(top)),
        stepdown: Some(s.stepdown),
        feed: s.feed,
        plunge_feed: s.plunge_feed,
        climb: s.climb,
        blend_turns: false,
        blend_radius: None,
        picks: Default::default(),
    }
}

/// The stock the face cuts must hold the final Z, and its top must not
/// stand over the top Z: the first pass would cut more than one depth.
fn check_against_stock(stock_top: f64, stock_bottom: f64, top: f64, bottom: f64, s: &FaceToSizeSpec) -> Result<(), CommandError> {
    if top < stock_top - TOP_SLACK_MM {
        return Err(invalid(format!(
            "the top Z {} is below the stock top (Z{:.3} here): the first pass would cut more than the depth per pass",
            s.top_z,
            stock_top - (top - s.top_z)
        )));
    }
    if bottom <= stock_bottom {
        return Err(invalid(format!(
            "the final Z {} is at or below the stock bottom (Z{:.3} here): the face would cut through the block",
            s.final_z,
            stock_bottom - (bottom - s.final_z)
        )));
    }
    Ok(())
}

impl FaceToSize {
    /// Validate `spec` against the world and build the step. Refuses by
    /// name: a final Z not below the top Z, a depth per pass or stepover
    /// not above 0, a missing tool or one narrower than the stepover, no
    /// stock (and no size), a top Z under the stock top, or a final Z at
    /// or under the stock bottom.
    pub fn new(world: &World, spec: &FaceToSizeSpec) -> Result<Self, CommandError> {
        check_numbers(spec)?;
        check_tool(world, spec)?;
        let setup = crate::setup::active(world);
        let zero = program_zero(world, setup.as_deref());
        let (top, bottom) = (zero[2] + spec.top_z, zero[2] + spec.final_z);
        let name = op_name(world, spec.name.as_deref());
        let params = face_params(spec, top, bottom);
        let stock = match spec.stock {
            Some([dx, dy, dz]) => {
                check_against_stock(top, top - dz, top, bottom, spec)?;
                // Kept where the stock sat in XY; at the WCS when none.
                let (cx, cy) = model::stock_world_aabb_for(world, setup.as_deref())
                    .map_or((zero[0], zero[1]), |b| ((b.min.x + b.max.x) / 2.0, (b.min.y + b.max.y) / 2.0));
                let at = Location { pos: crate::geometry::Point3 { x: cx, y: cy, z: top - dz }, ..Location::default() };
                Some(SetStock::new(world, StockShape::Box { dx, dy, dz }, at)?)
            }
            None => {
                let b = model::stock_world_aabb_for(world, setup.as_deref()).ok_or_else(|| {
                    CommandError::Needs("face to size needs stock - give the stock size, or set up the stock first".into())
                })?;
                check_against_stock(b.max.z, b.min.z, top, bottom, spec)?;
                None
            }
        };
        // The Face is checked against the stock it will cut: the new stock
        // stands in the world while the op is built, then is taken back.
        if let Some(s) = &stock {
            s.apply(world);
        }
        let op = CreateOperation::new(world, &name, &spec.tool, SrcRef::Stock, params);
        if let Some(s) = &stock {
            s.invert(world);
        }
        let op = op?;
        let stock_set = stock.is_some();
        let mut steps: Vec<Box<dyn Command>> = Vec::with_capacity(2);
        if let Some(s) = stock {
            steps.push(Box::new(s));
        }
        steps.push(Box::new(op));
        Ok(Self { operation: name, stock_set, batch: BatchCommand::new("Face to size", steps) })
    }

    /// The operation this step creates.
    #[must_use]
    pub fn operation(&self) -> &str {
        &self.operation
    }

    /// Whether this step sets the stock (else it faces the stock as it stands).
    #[must_use]
    pub fn stock_set(&self) -> bool {
        self.stock_set
    }
}

impl Command for FaceToSize {
    fn apply(&self, world: &World) {
        self.batch.apply(world);
    }

    fn invert(&self, world: &World) {
        self.batch.invert(world);
    }
}
