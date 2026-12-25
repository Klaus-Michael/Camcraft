// Provenance: our own helpers for the document copy tests (#7054).
use std::path::{Path, PathBuf};
use std::sync::Arc;

use camcraft_app::document_copy::{DocumentCopy, Staged};
use camcraft_app::{posting, project, world};
use camcraft_post::watch::Scope;
use flecs_ecs::prelude::World;

pub fn repo(rel: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").join(rel)
}

/// A project file opened into its own world, with no load notes.
pub fn open(path: &Path) -> World {
    let w = world::new_world();
    let notes = project::load_noted(&w, path).unwrap_or_else(|e| panic!("open {}: {e}", path.display()));
    assert!(notes.is_empty(), "{}: load notes {notes:?}", path.display());
    w
}

/// The copy of `live`, built on this thread.
pub fn copy_of(live: &World) -> DocumentCopy {
    let staged = Staged::of(live).unwrap_or_else(|e| panic!("not copyable: {e}"));
    staged.into_world().unwrap_or_else(|e| panic!("copy failed: {e}"))
}

/// A temporary folder of its own, removed on drop.
pub struct Folder(pub PathBuf);

impl Folder {
    pub fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("camcraft-copy-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("temporary folder");
        Folder(dir)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// One written program, as the post reports it and as the disk holds it.
#[derive(Debug, PartialEq)]
pub struct Written {
    pub name: String,
    pub text: String,
    pub not_judged: Option<String>,
    pub warnings: Vec<String>,
    pub review: Option<String>,
}

/// What a post said: a refusal in its own words, or the written files.
#[derive(Debug, PartialEq)]
pub enum Outcome {
    Refused(String),
    Posted(Vec<Written>),
}

pub fn written(path: &Path, posted: &posting::Posted) -> Written {
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
    assert_eq!(text, posted.program, "the file holds the reported program");
    Written {
        name: path.file_name().and_then(|n| n.to_str()).unwrap_or_default().to_owned(),
        text,
        not_judged: posted.not_judged.clone(),
        warnings: posted.warnings.clone(),
        review: posted.controller_review.clone(),
    }
}

/// `post_mounts` of `world` into `dir`, as `job.nc`.
pub fn mounts(world: &World, dir: &Path) -> Outcome {
    match posting::post_mounts(world, &dir.join("job.nc")) {
        Ok(files) => Outcome::Posted(files.iter().map(|f| written(&f.path, &f.posted)).collect()),
        Err(why) => Outcome::Refused(why),
    }
}

/// `post_per_op` of `world` into `dir`, program `job`.
pub fn per_op(world: &World, dir: &Path) -> Outcome {
    match posting::post_per_op(world, dir, "job") {
        Ok(files) => Outcome::Posted(files.iter().map(|f| written(&f.path, &f.posted)).collect()),
        Err(why) => Outcome::Refused(why),
    }
}

/// The first difference of two outcomes, in one line.
pub fn difference(live: &Outcome, copy: &Outcome) -> Option<String> {
    match (live, copy) {
        (Outcome::Refused(a), Outcome::Refused(b)) if a == b => None,
        (Outcome::Posted(a), Outcome::Posted(b)) => {
            if a.len() != b.len() {
                return Some(format!("{} files live, {} on the copy", a.len(), b.len()));
            }
            a.iter().zip(b).find(|(x, y)| x != y).map(|(x, y)| {
                let line = x.text.lines().zip(y.text.lines()).position(|(p, q)| p != q);
                format!(
                    "{} / {}: first differing line {line:?}; not judged {:?} / {:?}; warnings {:?} / {:?}",
                    x.name, y.name, x.not_judged, y.not_judged, x.warnings, y.warnings
                )
            })
        }
        _ => Some(format!("live {}, copy {}", summary(live), summary(copy))),
    }
}

fn summary(o: &Outcome) -> String {
    match o {
        Outcome::Refused(why) => format!("refused: {why}"),
        Outcome::Posted(files) => format!("posted {} files", files.len()),
    }
}

/// Post `live` on this thread and `copy` through its own engine, each
/// into its own folder, by mounts; both must agree.
pub fn assert_same_mounts(label: &str, live: &World, copy: &DocumentCopy) -> Outcome {
    let (a, b) = (Folder::new(&format!("{label}-live")), Folder::new(&format!("{label}-copy")));
    let live_mounts = mounts(live, &a.0);
    // #7054 S5: the copy's side counts its progress, as the job does; the
    // live side has no watch.
    let copy_mounts = {
        let _watched = Scope::install(Arc::default());
        copy.run(|w| mounts(w, &b.0))
    };
    if let Some(d) = difference(&live_mounts, &copy_mounts) {
        panic!("{label}: post_mounts differs on the copy: {d}");
    }
    live_mounts
}

/// [`assert_same_mounts`], and by operation (`post_per_op`) as well.
pub fn assert_same_post(label: &str, live: &World, copy: &DocumentCopy) -> Outcome {
    let posted = assert_same_mounts(label, live, copy);
    let (c, d) = (Folder::new(&format!("{label}-live-op")), Folder::new(&format!("{label}-copy-op")));
    let live_ops = per_op(live, &c.0);
    let copy_ops = copy.run(|w| per_op(w, &d.0));
    if let Some(diff) = difference(&live_ops, &copy_ops) {
        panic!("{label}: post_per_op differs on the copy: {diff}");
    }
    posted
}
