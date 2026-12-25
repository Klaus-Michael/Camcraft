//! A shared post orchestration for per-op and per-mount posts (part of
//! #6896): the script verb `cam.post` and the UI's post in the window
//! (`post_in_window`) both run it, so for these two routes the choice of
//! the per-op or per-mount writer, the named post and the unapplied-options
//! warning are decided in one place.
//!
//! Not yet shared: the UI's background post job (`posting::job::run`, the
//! route of `route_post` / `start_check`) still chooses its per-op or
//! per-mount writer on its own, with its separate Check/Publish steps.
//! That route stays open under #6896.
//!
//! Provenance: our own orchestration over `posting` and `setup_post_options`.

use crate::post::options::OptionValue;
use crate::posting::{self, PostedFile, PostedMount, Refusal};
use crate::schema::PostRef;
use flecs_ecs::prelude::World;
use std::collections::BTreeMap;
use std::path::Path;

/// Where a post writes: one file per operation into a folder, or one
/// file per mount at (and beside) a path.
#[derive(Debug, Clone, Copy)]
pub enum PostTarget<'a> {
    /// One standalone program per operation in `dir`, named after `program`.
    PerOp { dir: &'a Path, program: &'a str },
    /// One file per mount; a one-mount program writes exactly this path.
    Mounts(&'a Path),
}

/// The files a post wrote, by the writer that wrote them.
#[derive(Debug)]
pub enum PostedFiles {
    PerOp(Vec<PostedFile>),
    Mounts(Vec<PostedMount>),
}

/// A post that went out, with the warning that a named post left stored
/// script options of the document or a setup unapplied (#2190).
#[derive(Debug)]
pub struct PostRun {
    pub files: PostedFiles,
    pub warning: Option<String>,
}

impl PostedFiles {
    /// The per-operation files, or a refusal by name for a per-mount run.
    pub fn into_per_op(self) -> Result<Vec<PostedFile>, String> {
        match self {
            Self::PerOp(files) => Ok(files),
            Self::Mounts(_) => Err("a per-operation post returned per-mount files".into()),
        }
    }

    /// The per-mount files, or a refusal by name for a per-operation run.
    pub fn into_mounts(self) -> Result<Vec<PostedMount>, String> {
        match self {
            Self::Mounts(files) => Ok(files),
            Self::PerOp(_) => Err("a per-mount post returned per-operation files".into()),
        }
    }
}

/// Post the program to `target`. `script` is a named post with its text
/// (`None`: each mount's own post, #388); `extra` holds per-run script
/// option overrides (#258). A refusal is the writer's own words; nothing
/// is written on refusal (posting's own law). It keeps its findings, for
/// the window and the clients (#5859).
pub fn run_post(
    world: &World,
    target: PostTarget<'_>,
    script: Option<&(PostRef, String)>,
    extra: Option<&BTreeMap<String, OptionValue>>,
) -> Result<PostRun, Refusal> {
    let explicit = script.map(|(post_ref, text)| (post_ref, text.as_str()));
    match target {
        PostTarget::PerOp { dir, program } => {
            let files = posting::refusal::post_per_op_through(world, dir, program, explicit, extra)?;
            let warning = script.and_then(|(post_ref, _)| {
                let mut setups: Vec<Vec<String>> = Vec::new();
                for file in &files {
                    let setup = crate::model::find_by_name(world, &file.op)
                        .and_then(|e| crate::model::operation_of(world, &e))
                        .and_then(|op| op.setup);
                    let group = vec![crate::setup::effective(world, setup.as_deref()).unwrap_or_default()];
                    if !setups.contains(&group) {
                        setups.push(group);
                    }
                }
                crate::setup_post_options::unapplied_script_warning(world, &setups, post_ref)
            });
            Ok(PostRun { files: PostedFiles::PerOp(files), warning })
        }
        PostTarget::Mounts(to) => {
            let files = posting::refusal::post_mounts_through(world, to, explicit, extra)?;
            let warning = script.and_then(|(post_ref, _)| {
                let setups: Vec<Vec<String>> = files.iter().map(|f| f.mount.setups.clone()).collect();
                crate::setup_post_options::unapplied_script_warning(world, &setups, post_ref)
            });
            Ok(PostRun { files: PostedFiles::Mounts(files), warning })
        }
    }
}
