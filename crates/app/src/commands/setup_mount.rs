//! `SetSetupMachine` / `SetSetupPost` (#343): give a setup its own machine
//! or post, change it, or let it follow the document's again (`None`).
//! Construction validates exactly like `LoadMachine` / `SelectPost` (a
//! machine stating an impossible limit, an unreadable or broken `.cps`, a
//! registry name that does not exist - each refused by name) and
//! snapshots both values; `apply` / `invert` are pure writes, so undo puts
//! the previous mount back byte for byte.
//!
//! Provenance: our own design (setup furniture, the `SetSetupWorkOffset`
//! shape); no vendor implementation inspected.

use flecs_ecs::core::EntityViewGet; // try_get is not re-exported in prelude (0.2.2)
use flecs_ecs::prelude::World;

use crate::commands::{Command, CommandError};
use crate::machine::{self, Machine};
use crate::model;
use crate::post_source::{self, PostSource};
use crate::schema::{MachineDef, PostRef, SetupDef};

fn def_of(world: &World, setup: &str) -> Result<SetupDef, CommandError> {
    let entity = model::find_by_name(world, setup)
        .ok_or_else(|| CommandError::NotFound(setup.to_string()))?;
    entity
        .entity_view(world)
        .try_get::<&SetupDef>(|d| d.clone())
        .ok_or_else(|| CommandError::Invalid(format!("'{setup}' is not a setup")))
}

fn write(world: &World, setup: &str, edit: impl FnOnce(&mut SetupDef)) {
    let Some(entity) = model::find_by_name(world, setup) else {
        return;
    };
    let view = entity.entity_view(world);
    if let Some(mut def) = view.try_get::<&SetupDef>(|d| d.clone()) {
        edit(&mut def);
        view.set(def);
    }
}

pub(super) fn validate_machine(machine: &Machine) -> Result<(), CommandError> {
    if let Some(r) = crate::machine::tooling_refusal(machine) {
        return Err(CommandError::Invalid(format!("machine {r}")));
    }
    if !machine.is_sane() {
        return Err(CommandError::Invalid(
            "machine states a limit that cannot be meant".to_owned(),
        ));
    }
    Ok(())
}

/// Refuse a mount that would invalidate a setup's spindle mode.
pub(super) fn spindle_mode_mount_error(setup: &str, kind: machine::Kind) -> CommandError {
    CommandError::Invalid(format!(
        "setup '{setup}': part-in-spindle mode requires a mill; the new machine is a {}",
        kind.word()
    ))
}

/// #6542: the setup's own post and source once `next` is its machine (`None`
/// follows the document's machine). A setup that follows the document's post
/// is left alone unless the document's post is not the user's. The machine's
/// named post is checked first: a post that is not installed refuses the mount.
fn mount_post(
    world: &World,
    def: &SetupDef,
    next: Option<&MachineDef>,
) -> Result<(Option<PostRef>, PostSource), CommandError> {
    let machine = match next {
        Some(own) => own.machine.clone(),
        None => machine::document_of(world).1,
    };
    let named = post_source::named_by(machine.as_ref())?;
    let (current, source) = match &def.post {
        Some(p) => (p.clone(), def.post_source),
        None => (crate::setup_mount::document_post(world), post_source::document(world)),
    };
    if def.post.is_none() && (source == PostSource::User || named.is_none()) {
        return Ok((None, PostSource::Default));
    }
    let (post, source) = post_source::after_mount(&current, source, named.as_deref());
    Ok((Some(post), source))
}

/// Write a setup's own machine; `None` follows the document's.
#[derive(Debug)]
pub struct SetSetupMachine {
    setup: String,
    prev: Option<MachineDef>,
    next: Option<MachineDef>,
    /// #6542: the setup's own post and its source before and after the mount.
    post_prev: (Option<PostRef>, PostSource),
    post_next: (Option<PostRef>, PostSource),
}

impl SetSetupMachine {
    /// `next`: `Some((path, machine))` mounts that machine on the setup
    /// (`machine: None` - deliberately no machine); `None` follows the
    /// document again.
    pub fn new(
        world: &World,
        setup: &str,
        next: Option<(String, Option<Machine>)>,
    ) -> Result<Self, CommandError> {
        let def = def_of(world, setup)?;
        Self::for_def(world, setup, &def, next)
    }

    pub(super) fn for_def(
        world: &World,
        setup: &str,
        def: &SetupDef,
        next: Option<(String, Option<Machine>)>,
    ) -> Result<Self, CommandError> {
        if let Some((_, Some(m))) = &next {
            validate_machine(m)?;
        }
        let next = next.map(|(path, machine)| MachineDef { path, machine });
        if def.part_in_spindle.is_some() {
            let kind = match &next {
                Some(own) => machine::kind(own.machine.as_ref()),
                None => machine::kind(machine::document_of(world).1.as_ref()),
            };
            if kind != machine::Kind::Mill {
                return Err(spindle_mode_mount_error(setup, kind));
            }
        }
        if def.machine == next {
            return Err(CommandError::Invalid(match next {
                None => format!("setup '{setup}' already follows the document's machine"),
                Some(_) => format!("setup '{setup}' already mounts that machine"),
            }));
        }
        let post_prev = (def.post.clone(), def.post_source);
        let post_next = mount_post(world, def, next.as_ref())?;
        Ok(Self { setup: setup.to_owned(), prev: def.machine.clone(), next, post_prev, post_next })
    }

    pub(super) fn apply_to_def(&self, def: &mut SetupDef) {
        def.machine = self.next.clone();
        (def.post, def.post_source) = self.post_next.clone();
    }

    /// Mount a shipped library machine by NAME (the `LoadMachine::builtin`
    /// law: a stale name refuses, never mounts another machine).
    pub fn builtin(world: &World, setup: &str, name: &str) -> Result<Self, CommandError> {
        let text = crate::posting::builtin_machine_text(name).map_err(CommandError::Invalid)?;
        let m = crate::machine::parse_mch(text).map_err(CommandError::Invalid)?;
        Self::new(world, setup, Some((crate::posting::builtin_path(name), Some(m))))
    }

    /// Read and parse a `.mch` file, then mount it; the refusal names the file.
    pub fn from_file(world: &World, setup: &str, path: &std::path::Path) -> Result<Self, CommandError> {
        let text = crate::session_files::read_machine(path)
            .map_err(|e| CommandError::Invalid(format!("machine file {}: {e}", path.display())))?;
        let m = crate::machine::parse_mch(&text).map_err(|e| CommandError::Invalid(format!("{}: {e}", path.display())))?;
        Self::new(world, setup, Some((path.display().to_string(), Some(m))))
    }

    /// Mount a Machines-pane catalogue machine (#384), read and
    /// validated again (`library::read_for_assign`): a refused file
    /// never becomes the setup's machine.
    pub fn from_catalogue(
        world: &World,
        setup: &str,
        source: &crate::machine::library::MachineSource,
    ) -> Result<Self, CommandError> {
        let (path, m) = crate::machine::library::read_for_assign(source).map_err(CommandError::Invalid)?;
        Self::new(world, setup, Some((path, Some(m))))
    }

    #[must_use]
    pub fn setup(&self) -> &str {
        &self.setup
    }
}

impl Command for SetSetupMachine {
    fn apply(&self, world: &World) {
        write(world, &self.setup, |d| self.apply_to_def(d));
    }

    fn invert(&self, world: &World) {
        let (prev, post) = (self.prev.clone(), self.post_prev.clone());
        write(world, &self.setup, |d| {
            d.machine = prev;
            (d.post, d.post_source) = post;
        });
    }
}

/// Write a setup's own post; `None` follows the document's.
#[derive(Debug)]
pub struct SetSetupPost {
    setup: String,
    prev: Option<PostRef>,
    prev_source: PostSource,
    next: Option<PostRef>,
}

impl SetSetupPost {
    pub fn new(world: &World, setup: &str, next: Option<PostRef>) -> Result<Self, CommandError> {
        let def = def_of(world, setup)?;
        let next = next.map(crate::posting::aliases::current_ref);
        if let Some(p) = &next {
            super::post::validate(p)?;
        }
        // #6542: the same post picked over a machine's choice is a pick: it becomes the user's.
        if def.post == next && (next.is_none() || def.post_source != PostSource::Machine) {
            return Err(CommandError::Invalid(match next {
                None => format!("setup '{setup}' already follows the document's post"),
                Some(_) => format!("setup '{setup}' already posts with that post"),
            }));
        }
        Ok(Self { setup: setup.to_owned(), prev: def.post, prev_source: def.post_source, next })
    }
}

impl Command for SetSetupPost {
    fn apply(&self, world: &World) {
        let next = self.next.clone();
        // A hand pick is the user's; following the document again states no choice.
        let source = if next.is_some() { PostSource::User } else { PostSource::Default };
        write(world, &self.setup, |d| {
            d.post = next;
            d.post_source = source;
        });
    }

    fn invert(&self, world: &World) {
        let (prev, source) = (self.prev.clone(), self.prev_source);
        write(world, &self.setup, |d| {
            d.post = prev;
            d.post_source = source;
        });
    }
}
