//! Tool commands: add, edit and delete tool entities. Validation is all
//! at construction (AGENTS.md: malformed input never enters the history);
//! `apply` is a pure world write so redo replays identically.
//! Provenance: our own command model; identity by name, snapshot-and-
//! restore inverses, like every sibling command.

use flecs_ecs::prelude::World;

use crate::commands::{Command, CommandError};
use crate::model;
use crate::schema::{STOCK_NAME, LEGACY_WCS_NAMES, ToolBody, ToolDef};
use crate::tools::Tool;

pub(super) fn reserved(world: &World, name: &str) -> Option<CommandError> {
    if name.is_empty() {
        return Some(CommandError::Invalid("tool name must not be empty".into()));
    }
    // Setup furniture names (M3.2 A): the legacy `Stock`/`G54`..`G59`,
    // every declared setup's own names, and the `SetupN/...` convention
    // so a tool cannot squat on the entity a future setup will lazily
    // spawn.
    let taken = name == STOCK_NAME
        || LEGACY_WCS_NAMES.contains(&name)
        || crate::setup::is_furniture_shape(name)
        || crate::setup::names(world).iter().any(|s| {
                crate::setup::stock_entity_name(world, Some(s)) == name
                    || crate::setup::wcs_entity_name(world, Some(s)) == name
            });
    if taken {
        return Some(CommandError::Invalid(format!(
            "'{name}' is a name reserved for a setup's stock and work offsets"
        )));
    }
    None
}

/// #898: store the catalog facts trimmed (blank = not stated), and
/// refuse ones that cannot be kept (helix outside 0..=90, too long) by
/// the tool's name, before anything enters the history.
fn catalog_gate(name: &str, tool: &mut Tool) -> Result<(), CommandError> {
    tool.catalog = tool.catalog.normalized();
    match tool.catalog.refusal() {
        Some(why) => Err(CommandError::Invalid(format!("tool '{name}': {why}"))),
        None => Ok(()),
    }
}

/// #890: refuse a per-material cutting-data table that cannot be kept
/// (non-finite or non-positive rpm / feed, a material twice) by the
/// tool's name, before anything enters the history.
/// #2015: a row's stepover is no wider than the cutter - a wider one
/// would leave ridges standing between passes.
fn cutting_gate(name: &str, tool: &Tool) -> Result<(), CommandError> {
    if let Some(why) = camcraft_tools::cutting_rows::refusal_for_kind(&tool.cutting, tool.kind) {
        return Err(CommandError::Invalid(format!("tool '{name}': {why}")));
    }
    if let Some(r) = tool.cutting.iter().find(|r| r.stepover.is_some_and(|s| s > tool.diameter)) {
        return Err(CommandError::Invalid(format!(
            "tool '{name}': cutting data for {}: stepover {} is wider than the {} mm cutter",
            camcraft_tools::cutting_rows::material_label(r.material),
            r.stepover.unwrap_or_default(),
            tool.diameter
        )));
    }
    Ok(())
}

/// Which holder a new tool starts with (#828).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HolderPick {
    /// The active setup's machine's `tooling.default_holder`, when it
    /// states one and the holder takes the tool; none otherwise.
    MachineDefault,
    /// This built-in library holder, stated by the caller - it wins
    /// over the machine's default, and a refusal refuses the add.
    Named(String),
    /// No holder body (the tool's own holder cylinder), as before #828.
    Bare,
}

/// Create a tool entity with the given definition - and (#828) the
/// holder body it starts with, landed in the same undo step.
pub struct AddTool {
    name: String,
    tool: Tool,
    /// Tool number (T/H) assigned at creation (#2442).
    number: u32,
    /// The library holder's name and its drawn body.
    holder: Option<(String, ToolBody)>,
    /// Why the machine's default holder was not applied, when it was not.
    skipped: Option<String>,
    /// #3792: the speed is outside the mounted machine's spindle range.
    warning: Option<String>,
    /// #6537: the catalog speed was held to the machine's spindle limit.
    clamp: Option<String>,
}

impl AddTool {
    /// The definition this command will land, including material seeding.
    #[must_use]
    pub fn definition(&self) -> &Tool {
        &self.tool
    }

    /// Tool number assigned to this tool at creation.
    #[must_use]
    pub fn number(&self) -> u32 {
        self.number
    }
}

impl AddTool {
    pub fn new(world: &World, name: &str, mut tool: Tool) -> Result<Self, CommandError> {
        if let Some(err) = reserved(world, name).or_else(|| camcraft_tools::tool_name::refusal(name).map(CommandError::Invalid)) {
            return Err(err);
        }
        catalog_gate(name, &mut tool)?;
        cutting_gate(name, &tool)?;
        // #2015: a stored Unknown row that only repeats the numbers is derived.
        camcraft_tools::cutting_rows::canonical(&mut tool);
        // #890: a tool entering a document with a stated material runs
        // its row for that material (one undo step with the add).
        if let Some(seeded) = crate::cutting_rows::seeded_for(&tool, crate::cutting::material_of(world)) {
            tool = seeded;
        }
        // #670: a torch stating a spindle speed is refused by name.
        if let Some(why) = tool.torch_refusal() {
            return Err(CommandError::Invalid(format!("tool '{name}': {why}")));
        }
        // #1186: the refusal names the tool and the rule it breaks.
        if let Some(why) = tool.why_not_sane() {
            return Err(CommandError::Invalid(format!("tool '{name}': {why}")));
        }
        if !model::name_is_free(world, name) {
            return Err(CommandError::NameConflict(name.to_string()));
        }
        let taken: Vec<u32> = crate::tool_numbers::numbers(world).map_err(CommandError::Invalid)?
            .into_iter().map(|(_, n)| n).collect();
        let number = crate::tool_reservations::allocate(world, name, tool.kind, &taken)
            .map_err(CommandError::Invalid)?;
        Ok(AddTool {
            name: name.to_string(),
            tool,
            number,
            holder: None,
            skipped: None,
            warning: None,
            clamp: None,
        })
    }

    /// #828: add the tool with the holder `pick` names. A stated
    /// holder that cannot take the tool refuses the add by name; the
    /// machine's default that cannot (a shank its collet does not take,
    /// a lathe-held insert) is left off and said so ([`Self::note`]) -
    /// the tool lands as it would without the key, never with another
    /// holder in its place.
    pub fn with_holder(world: &World, name: &str, tool: Tool, pick: HolderPick) -> Result<Self, CommandError> {
        let mut cmd = Self::new(world, name, tool)?;
        // #3792: said at the add; the speed stays what the library states.
        cmd.warning = crate::machine::of(world).1
            .and_then(|m| crate::machine::spindle_range_warning(&m, name, crate::posting::posted_rpm(&cmd.tool)));
        match pick {
            HolderPick::Bare => {}
            HolderPick::Named(entry) => {
                let body = super::tool_body::library_body(&cmd.tool, name, &entry, None, None)?;
                let canonical = camcraft_tools::holder_library::resolve(&entry, cmd.tool.shank_d).map(|e| e.name()).unwrap_or(entry);
                cmd.holder = Some((canonical, body));
            }
            HolderPick::MachineDefault => {
                if let Some(entry) = crate::machine::of(world).1.and_then(|m| m.default_holder) {
                    match super::tool_body::library_body(&cmd.tool, name, &entry, None, None) {
                        Ok(mut body) => {
                            // Assumed, not picked: judged floored (#828).
                            body.machine_default = true;
                            cmd.holder = Some((entry, body));
                        }
                        Err(e) => cmd.skipped = Some(format!("the machine's default holder {entry} was not applied - {e}")),
                    }
                }
            }
        }
        Ok(cmd)
    }

    /// The library holder the tool lands with, if any.
    #[must_use]
    pub fn holder(&self) -> Option<&str> {
        self.holder.as_ref().map(|(n, _)| n.as_str())
    }

    /// The resolved holder and its placement that this add will store.
    #[must_use]
    pub fn holder_reference(&self) -> Option<&crate::holder_library::HolderRef> {
        self.holder.as_ref()?.1.library.as_ref()
    }

    /// The add's holder line for the status bar and MCP: the holder it
    /// lands with, or why the machine's default was left off.
    #[must_use]
    pub fn note(&self) -> Option<String> {
        match (&self.holder, &self.skipped) {
            (Some((n, b)), _) if b.machine_default => {
                Some(format!("holder {n} (machine default - judged no smaller than the tool's holder cylinder)"))
            }
            (Some((n, _)), _) => Some(format!("holder {n}")),
            (None, Some(why)) => Some(why.clone()),
            (None, None) => None,
        }
    }

    /// #3792: the tool's speed is outside the mounted machine's spindle
    /// range - the machine check will hold the post; the line names the fix.
    #[must_use]
    pub fn warning(&self) -> Option<String> {
        self.warning.clone()
    }
}

impl Command for AddTool {
    fn apply(&self, world: &World) {
        let entity = match model::find_by_name(world, &self.name) {
            Some(entity) => entity,
            None => model::spawn(world, &self.name),
        };
        entity
            .entity_view(world)
            .set(ToolDef { tool: self.tool.clone(), number: Some(self.number) });
        if let Some((_, body)) = &self.holder {
            crate::tool_body::set_body(world, &entity, Some(body));
        }
    }

    fn invert(&self, world: &World) {
        if let Some(entity) = model::find_by_name(world, &self.name) {
            model::remove(world, &entity);
        }
    }
}

/// Replace a tool's definition (the tool library's edit path). Operations
/// that reference the tool read the new numbers and derive Stale from the
/// stamp mismatch - no cascade writes here. Only [`new`] holds the speed
/// to the machine and refuses a chip load over the table; the other
/// constructors land what they are judged on (#7569: `ApplyCuttingData`
/// builds with `judged` - its suggestion is already judged on the
/// operation's setup machine).
pub struct ChangeTool {
    name: String,
    prev: Tool,
    next: Tool,
    /// #6878: the stated speed was held to the machine's maximum.
    hold: Option<String>,
}

impl ChangeTool {
    pub fn new(world: &World, name: &str, next: Tool) -> Result<Self, CommandError> {
        // #6878/#7569: the hold caps the stated speed to the machine's
        // maximum - and refuses a chip load over the table - before the
        // judge, so the gates, the rows in force and the digest all read
        // the speed that lands.
        let (next, hold) = Self::cap(world, name, next)?;
        let mut cmd = Self::judged(world, name, next, true)?;
        cmd.hold = hold; // the hold rides the command
        Ok(cmd)
    }

    /// Every `new` law; `judge_cutter: false` skips the drawn cutter's
    /// agreement - only for `ReshapeTool` (#93 slice 3), which lands a
    /// cutter checked against `next` in the same undo step.
    pub(crate) fn judged(world: &World, name: &str, next: Tool, judge_cutter: bool) -> Result<Self, CommandError> {
        Self::judged_with(world, name, next, judge_cutter, true, None)
    }

    /// #3644: every `new` law, the body law judged against `body` (the
    /// body an assembly lands in the same undo step), not the current one.
    pub(crate) fn assembled(world: &World, name: &str, next: Tool, body: Option<&ToolBody>) -> Result<Self, CommandError> {
        Self::judged_with(world, name, next, true, true, Some(body))
    }

    /// #2015: a row's seed landing on the running numbers (`SetWorkMaterial`):
    /// every `new` law, but the numbers are the row's, not an edit, so the
    /// `Unknown` row does not follow them.
    pub(crate) fn seeding(world: &World, name: &str, next: Tool) -> Result<Self, CommandError> {
        Self::judged_with(world, name, next, true, false, None)
    }

    fn judged_with(
        world: &World, name: &str, mut next: Tool, judge_cutter: bool, follow: bool, body: Option<Option<&ToolBody>>,
    ) -> Result<Self, CommandError> {
        catalog_gate(name, &mut next)?;
        cutting_gate(name, &next)?;
        if let Some(why) = next.torch_refusal() {
            return Err(CommandError::Invalid(format!("tool '{name}': {why}")));
        }
        if let Some(why) = next.why_not_sane() {
            return Err(CommandError::Invalid(format!("tool '{name}': {why}")));
        }
        let Some(entity) = model::find_by_name(world, name) else {
            return Err(CommandError::NotFound(name.to_string()));
        };
        let prev = model::tool_of(world, &entity)
            .ok_or_else(|| CommandError::Invalid(format!("'{name}' is not a tool")))?;
        if let Some(number) = crate::tool_numbers::number_of(world, name) {
            crate::tool_reservations::for_tool(world, name, next.kind, number).map_err(CommandError::Invalid)?;
        }
        // #890: an edit of the per-material table that leaves the
        // running numbers alone loads the document material's row into
        // them; an edit that states rpm / feed itself keeps its own.
        if next.cutting != prev.cutting
            && next.rpm == prev.rpm
            && next.feed == prev.feed
            && let Some(seeded) = crate::cutting_rows::seeded_for(&next, crate::cutting::material_of(world))
        {
            next = seeded;
        }
        // #2015: running numbers edited while the Unknown row is in
        // force carry that row with them.
        if follow {
            crate::cutting_rows::follow_running(&prev, &mut next, crate::cutting::material_of(world));
        }
        // #2015: the canonical form - a stored Unknown row that only
        // repeats the running numbers is derived again.
        camcraft_tools::cutting_rows::canonical(&mut next);
        // The tool law (M10.1 B): a retype that would leave an operation
        // holding a tool its family cannot cut with is refused by name.
        if let Some(msg) =
            crate::operation::tool_gate::retype_refusal(world, name, prev.kind, next.kind)
        {
            return Err(CommandError::Invalid(msg));
        }
        // #3643: a bar overhang in the tool's stack is read only by the
        // lathe resolver of a turning tool; any other kind would save a
        // project that does not open again.
        if next.kind != crate::tools::ToolKind::Turning && crate::tool_assembly::states_bar_overhang(world, &entity) {
            return Err(CommandError::Invalid(format!(
                "tool '{name}': its assembly states the overhang of a bar in a bore, which only a turning tool \
                 resolves - a {} cannot hold it; seat the bar on its bore stop (clear the overhang) or detach the \
                 assembly first",
                next.kind
            )));
        }
        // #3475: a smaller cutter never strands a slot; a wider one can.
        if next.diameter > prev.diameter
            && let Some(msg) = crate::operation::tool_gate::resize_refusal(world, name, next.diameter)
        {
            return Err(CommandError::Invalid(msg));
        }
        // #368: an edit that would stand the tool's body over its flutes
        // (or retype it to a lathe insert) is refused by name.
        if let Some(body) = body.map_or_else(|| crate::tool_body::body_of(world, &entity), |b| b.cloned()) {
            crate::tool_body::fits(&next, &body)
                .map_err(|e| CommandError::Invalid(format!("tool '{name}': {e}")))?;
        }
        // #93 slice 2: a drawn cutter states the numbers it was drawn
        // to; an edit that leaves it disagreeing is refused by name
        // (clear it back to the numbers' outline first).
        if let Some(c) = crate::tool_cutter::cutter_of(world, &entity).filter(|_| judge_cutter) {
            camcraft_tools::cutter_profile::agrees(&next, &c).map_err(|e| {
                CommandError::Invalid(format!(
                    "tool '{name}': the drawn cutter profile no longer fits: {e} - reset the cutter profile to Parametric first"
                ))
            })?;
        }
        Ok(ChangeTool {
            name: name.to_string(),
            prev,
            next,
            hold: None,
        })
    }
}

impl Command for ChangeTool {
    // #221: the number is the tool table's, not the geometry's - a
    // ChangeTool (either way) keeps whatever number the tool has now.
    fn apply(&self, world: &World) {
        if let Some(entity) = model::find_by_name(world, &self.name) {
            let number = model::tool_number_of(world, &entity);
            entity
                .entity_view(world)
                .set(ToolDef { tool: self.next.clone(), number });
        }
    }

    fn invert(&self, world: &World) {
        if let Some(entity) = model::find_by_name(world, &self.name) {
            let number = model::tool_number_of(world, &entity);
            entity
                .entity_view(world)
                .set(ToolDef { tool: self.prev.clone(), number });
        }
    }
}

#[path = "tool_clamp.rs"]
mod clamp;

#[path = "tool_delete.rs"]
mod delete;
pub use delete::DeleteTool;
pub(crate) use delete::ToolRecords;

#[path = "tool_duplicate.rs"]
mod duplicate;
pub use duplicate::DuplicateTool;

#[path = "tool_rename.rs"]
mod rename;
pub use rename::RenameTool;

#[path = "tool_hold.rs"]
mod hold;
