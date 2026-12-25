//! The person's planner choice (#7382): the Settings control
//! "DEBUGGING V2 PATHS" picks the path kernel (v2) in place of the old
//! planners (v1) for the phase-1 kinds. The shell keeps the choice in its
//! per-user settings file and puts it on its world as a singleton; the
//! project file never stores it (no project reader or writer names it).
//! Every generation reads it at [`super::collect_job`], so a change takes
//! effect at the next generate, with no restart. The job carries it as a
//! [`Planner`] to the one dispatch point in `generate/v2.rs` (#7754).
//!
//! `CAMCRAFT_PLANNER` (the one switch of #4055, read one time per process,
//! #4407) overrides the choice, for CI and tests: when it is set, this
//! module lets the switch decide. Under v2, a phase-1 kind that the kernel
//! does not plan yet is refused by name - never a silent v1 fallback.
//! Provenance: our own design, specced from issue #7382.

use std::sync::OnceLock;

use flecs_ecs::core::WorldGet;
use flecs_ecs::prelude::*;

use camcraft_motion::pathkernel::{PLANNER_ENV, PlannerEngine, engine_from_switch};

use super::{GenError, OpType};

/// The exact label of the Settings control (#7382).
pub const DEBUG_V2_PATHS: &str = "DEBUGGING V2 PATHS";

/// The world's planner choice (a singleton). Absent reads as v1.
#[derive(Component, Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PlannerChoice {
    /// True: the path kernel (v2) plans the phase-1 kinds.
    pub v2: bool,
}

/// The choice on `world`: false (v1) when the shell never set one.
#[must_use]
pub fn planner_choice(world: &World) -> bool {
    world.try_get::<&PlannerChoice>(|c| c.v2).unwrap_or(false)
}

/// Put the person's choice on `world`. For the shell only; it calls this
/// for each world it generates from.
pub fn set_planner_choice(world: &World, v2: bool) {
    world.set(PlannerChoice { v2 });
}

/// The kinds of `PHASE1_KINDS` that the V2 planner plans (#8181). Each
/// other one is refused by name under V2 and keeps its v1 path current. A
/// unit test in `generate::v2` holds it equal to the kinds with a V2 arm.
pub const V2_PLANNED: [OpType; 7] = [OpType::Contour, OpType::Pocket, OpType::Adaptive2D, OpType::Offset2D, OpType::TrochoidalSlot, OpType::Face, OpType::Circular];
/// The note of a V2 path (#7774). The post refuses an operation whose path
/// holds it, until the switch PR of the kind (**Path kernel on main**).
pub const V2_EXPERIMENTAL: &str = "experimental (DEBUGGING V2 PATHS):";

/// True when the path on record of the operation `entity` was planned by
/// the V2 path planner: one of its notes starts with [`V2_EXPERIMENTAL`].
/// The one test of a V2 path (#8179): the post hold (#7774) and the
/// experimental mark of the status line and the operation list read it,
/// for each kind that V2 plans, so the UI never parses the note again.
#[must_use]
pub fn is_v2_path(world: &World, entity: &Entity) -> bool {
    crate::model::with_toolpath(world, entity, |tp| tp.path.notes.iter().any(|n| n.starts_with(V2_EXPERIMENTAL)))
        .unwrap_or(false)
}

/// What one generation job carries to choose its planner: the override of
/// the process and the Settings choice, both as they stood at the collect.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Planner {
    /// The engine of `CAMCRAFT_PLANNER`, when it overrides.
    pub env: Option<PlannerEngine>,
    /// The Settings choice on the world.
    pub v2: bool,
}

impl Planner {
    /// The planner of a generation on `world` now.
    #[must_use]
    pub fn of(world: &World) -> Self {
        // Reads the switch one time, so a bad value is in the log.
        let _ = super::planner_engine();
        Self { env: planner_env_override(), v2: planner_choice(world) }
    }

    /// The effective engine: the variable wins when set.
    #[must_use]
    pub fn engine(self) -> PlannerEngine {
        effective_engine(self.env, self.v2)
    }

    /// The V2 planner plans `params` on this planner (#8181): the engine is
    /// V2, the kind is in [`V2_PLANNED`], and V2 does not refuse a setting
    /// of a 2D Pocket by itself (#7786, for example conventional milling,
    /// #7795, which only v1 plans). The stamp digests it, so a path of the
    /// other planner reads Stale after a change of the choice.
    #[must_use]
    pub fn plans_v2(self, params: &super::OpParams) -> bool {
        let kind = params.kind();
        self.engine() == PlannerEngine::New
            && V2_PLANNED.contains(&kind)
            && (!matches!(kind, OpType::Pocket | OpType::Adaptive2D | OpType::Offset2D) || super::generate::v2::pocket::settings_planned(params))
            && (kind != OpType::TrochoidalSlot || super::generate::v2::trochoid::settings_planned(params))
            && (kind != OpType::Circular || super::generate::v2::circular::settings_planned(params))
    }

    /// The named refusal of `kind` under this planner. It names what
    /// selected v2, and so how to turn it off.
    pub fn check(self, kind: OpType) -> Result<(), GenError> {
        match self.env {
            Some(engine) => super::check_engine(kind, engine),
            None => check_choice(kind, None, self.v2),
        }
    }
}

/// The engine that `CAMCRAFT_PLANNER` names, when the variable is set to
/// a value that is not empty: it then overrides the Settings choice. Read
/// one time per process, as the switch itself (#4407).
#[must_use]
pub fn planner_env_override() -> Option<PlannerEngine> {
    static OVERRIDE: OnceLock<Option<PlannerEngine>> = OnceLock::new();
    *OVERRIDE.get_or_init(|| {
        let raw = std::env::var_os(PLANNER_ENV).map(|v| v.to_string_lossy().into_owned());
        override_of(raw.as_deref())
    })
}

/// The override that a value of `CAMCRAFT_PLANNER` gives: none when unset
/// or empty, else the engine it names (a bad value names the default, as
/// the switch reads it).
#[must_use]
pub fn override_of(raw: Option<&str>) -> Option<PlannerEngine> {
    let raw = raw.filter(|v| !v.trim().is_empty())?;
    Some(engine_from_switch(Some(raw)).0)
}

/// The engine that plans a job when the override is `env` and the
/// Settings choice is `v2`: the variable wins when set.
#[must_use]
pub fn effective_engine(env: Option<PlannerEngine>, v2: bool) -> PlannerEngine {
    env.unwrap_or(if v2 { PlannerEngine::New } else { PlannerEngine::Old })
}

/// Refuse `kind` by name when the Settings choice selects v2 and the path
/// kernel does not plan it yet. With `env` set, the switch of
/// [`super::check_engine`] decides instead (it names the variable), so
/// this passes.
pub fn check_choice(kind: OpType, env: Option<PlannerEngine>, v2: bool) -> Result<(), GenError> {
    if env.is_some() || !v2 {
        return Ok(());
    }
    super::check_engine(kind, PlannerEngine::New).map_err(|_| {
        GenError::Invalid(format!(
            "the new path planner does not plan {kind} yet (Settings: {DEBUG_V2_PATHS} is on) - turn {DEBUG_V2_PATHS} off for the old planner"
        ))
    })
}

/// What the Settings control shows while `CAMCRAFT_PLANNER` overrides it
/// (`env` set): its state (on for v2) and why it cannot be changed. None:
/// the control is the person's.
#[must_use]
pub fn override_shown(env: Option<PlannerEngine>) -> Option<(bool, String)> {
    let engine = env?;
    let v = if engine == PlannerEngine::New { "v2" } else { "v1" };
    Some((
        engine == PlannerEngine::New,
        format!("{PLANNER_ENV}={} overrides this setting: {v} plans the toolpaths.", engine.name()),
    ))
}

/// [`check_choice`] with the override of this process and the choice on
/// `world`: for the readers of [`super::collect_job`] that build no path
/// (post re-judge, previews, advice). A generation is refused at the
/// dispatch instead.
pub fn check_world(world: &World, kind: OpType) -> Result<(), GenError> {
    check_choice(kind, planner_env_override(), planner_choice(world))
}

/// The planner of one generation job (#7754), the earlier passes that a
/// 2D Contour reads as its cleared material under the V2 planner (#7774;
/// empty otherwise), and the earlier cuts that Rotary Flow's stepdown
/// skips as air (#7511; empty otherwise).
#[derive(Debug, Clone, Default)]
pub struct JobPlanner {
    pub planner: Planner,
    pub wall_passes: Vec<crate::machining2d::WallPass>,
    /// The source is a DXF sketch, of any kind (#7797 review): read here at
    /// the source, because each kind resolves its sketch into its own slot.
    pub sketch: bool,
    /// A Boundary control differs from the identity (#7797 review): read
    /// here, because the area context is consumed before the V2 arms.
    pub boundary: bool,
    pub prior_cuts: Vec<crate::multiaxis::PriorCut>,
}

impl JobPlanner {
    /// The planner of a generation of `op` on `world` now.
    #[must_use]
    pub fn of(world: &World, op: &crate::schema::Operation, op_name: &str, setup: Option<&str>, tool_r: f64) -> Self {
        let planner = Planner::of(world);
        let wall_passes = if matches!(op.params, super::OpParams::Contour { .. }) && planner.engine() == PlannerEngine::New {
            crate::rest::ahead::wall_passes(world, op_name, setup, tool_r)
        } else {
            Vec::new()
        };
        let sketch = !crate::sketch_model::source_profiles(world, &op.src).is_empty();
        let prior_cuts = crate::rest::ahead::prior_cuts(world, op_name, setup, &op.params);
        Self { planner, wall_passes, prior_cuts, sketch, boundary: op.area.has_boundary_edits() }
    }

    /// The effective engine of the job.
    #[must_use]
    pub fn engine(&self) -> PlannerEngine {
        self.planner.engine()
    }
}
