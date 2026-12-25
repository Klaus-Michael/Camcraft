//! The workspace mode table and the mode-switch findings (#6885): one home
//! for the mode a document switches to and for what a switch leaves unfit,
//! so the ribbon's prompt and MCP `load_machine` read the same law.
//!
//! Provenance: our own mode table over the shipped built-in library
//! (`crate::posting::MACHINES`); no vendor material consulted.

use flecs_ecs::prelude::World;

use crate::machine::Kind;
use crate::schema::PostRef;

/// One workspace mode: the kind the document switches to, the Title-case
/// caption it wears on the ribbon, and the built-in library machine the
/// switch mounts.
pub type ModeRow = (Kind, &'static str, &'static str);

/// The ribbon's machine modes (the ribbon law): the workspace kind,
/// the Title-case caption it wears on the bar, and the built-in
/// library machine switching to it mounts. The names must exist in
/// `crate::posting::MACHINES` - the switch is a
/// `LoadBuiltinMachine`, never a bare field poke, so a mode change
/// rides undo exactly like the Setup pane's picker does. A mill's
/// reference is the plain VMC (the library's entry 0); the Tilt-head
/// 5-axis stays picker-only, because a mode says what the document
/// machines, not which five axes it owns. The table is explicit (one
/// reference per kind, named here); `machine_mode_tests` fails when a
/// kind with a shipped machine has no row, or a row mounts nothing.
pub const MACHINE_MODES: [ModeRow; 7] = [
    (Kind::Mill, "Milling", "VMC 3-axis"),
    (Kind::Lathe, "Turning", "Lathe"),
    (Kind::MillTurn, "Mill-turning", "Mill-turn"),
    (Kind::Plasma, "Plasma cutting", "Tormach 1300PL"),
    (Kind::WireEdm, "Wire EDM", "Sodick ALC400G"),
    (Kind::SinkerEdm, "Sinker EDM", "Sinker EDM 3-axis (template)"),
    // #4081: a plain row; the 2D / 3D grouping of the switch is #4577.
    (Kind::Laser, "Laser cutting", "Grbl laser cutter (template)"),
];

/// The mode row that switches to `kind`, or `None` when no mode owns that
/// kind - a kind with no shipped built-in machine has no row (`Waterjet`
/// today). The caller refuses in its own words; it never guesses a row.
#[must_use]
pub fn mode_row(kind: Kind) -> Option<ModeRow> {
    MACHINE_MODES.iter().copied().find(|(k, _, _)| *k == kind)
}

/// What a mode switch leaves unfit (#5489, #6885): the operations whose
/// machine the switch changes and that the new machine does not run, and
/// the post that does not serve the new machine.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SwitchFindings {
    /// The workspace kind the switch asks for.
    pub kind: Kind,
    /// The setup the switch edits (`None` when it edits the document's).
    pub target: Option<String>,
    /// How many operations the switch moves to the new machine.
    pub affected: usize,
    /// The operations whose kind the new machine does not run.
    pub unfit: Vec<String>,
    /// The post that does not serve the new machine, if any.
    pub post: Option<String>,
}

impl SwitchFindings {
    /// No operation is left unfit and no post is left behind.
    #[must_use]
    pub fn fits(&self) -> bool {
        self.unfit.is_empty() && self.post.is_none()
    }

    /// What the switch leaves unfit, one line each; empty when all fits.
    /// The one home for the words: the prompt and the MCP reply show the
    /// same lines.
    #[must_use]
    pub fn lines(&self) -> Vec<String> {
        let mut lines = Vec::new();
        match self.unfit.len() {
            0 => {}
            1 => lines.push(format!("1 operation does not fit this machine: {}", self.unfit.join(", "))),
            n => lines.push(format!("{n} operations do not fit this machine: {}", self.unfit.join(", "))),
        }
        if let Some(post) = &self.post {
            lines.push(format!("The post {post} does not serve a {} machine", self.kind.label()));
        }
        lines
    }
}

/// The findings of switching `target` to a machine of `kind`: the
/// operations whose machine the switch changes and that the new machine
/// cannot run, and the post that does not serve it (#6885).
///
/// This is the one home of the analysis: the ribbon's mode prompt and MCP
/// `load_machine` both report it. The unfit reading is the post's own law
/// (`crate::posting_family::misfit`): a part-in-spindle setup answers
/// through its own door and is not flagged here (#5489, #3406). A `target`
/// of `None` takes the operations that follow the document's machine, and the
/// active setup's post.
#[must_use]
pub fn switch_findings(world: &World, kind: Kind, target: Option<&str>) -> SwitchFindings {
    let mut affected = 0usize;
    let mut unfit = Vec::new();
    for (op_name, entity) in crate::setup::operation_order(world) {
        let Some(op) = crate::model::operation_of(world, &entity) else {
            continue;
        };
        let setup_name = op.setup.as_deref();
        let changes = match target {
            Some(t) => setup_name == Some(t),
            None => crate::setup_mount::own_machine(world, setup_name).is_none(),
        };
        if !changes {
            continue;
        }
        affected += 1;
        // #5489 / #3406: matches `posting_family::misfit` - part-in-spindle
        // setups answer through their own door and are not flagged here.
        if !crate::part_in_spindle::active(world, setup_name) && !op.params.kind().info().admits(kind) {
            unfit.push(op_name);
        }
    }
    // #7917: the post of the setup that the switch edits, which is not always
    // the active one (MCP `load_machine` takes any setup).
    let post = match target {
        Some(t) => crate::posting::post_of_setup(world, Some(t)),
        None => crate::posting::post_of(world),
    };
    SwitchFindings { kind, target: target.map(str::to_owned), affected, unfit, post: post_unfit_for(&post, kind) }
}

/// The name of `post` when it does not serve a machine of `kind` (the post's
/// own law, `crate::posting::post_serves`). A user's own post file is not
/// judged here: its dialect is not known before the post.
#[must_use]
pub fn post_unfit_for(post: &PostRef, kind: Kind) -> Option<String> {
    let name = crate::posting::post_name(post)?;
    (!crate::posting::post_serves(name, kind)).then(|| name.to_owned())
}

/// The active setup's post when it does not serve the active setup's machine,
/// with the machine kind: the status chip flags it (#5489).
#[must_use]
pub fn post_mismatch(world: &World) -> Option<(String, Kind)> {
    let kind = crate::machine::kind_of(world);
    post_unfit_for(&crate::posting::post_of(world), kind).map(|p| (p, kind))
}

#[cfg(test)]
#[path = "machine_modes_tests.rs"]
mod tests;
