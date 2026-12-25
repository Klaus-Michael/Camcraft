//! `camcraft-sim check --job` (#2588): the stock, the tools, the workholding and the work
//! offset of a sim job (`camcraft.sim-bundle.v1`, setup frame), mapped into the program's
//! frame for the checks. A check that passes falsely is the worst result: what the job does
//! not state exactly is refused by name or named as not judged.
//! Provenance: our own mapping over `camcraft_sim::sim_bundle`; a program coordinate is the
//! setup coordinate minus the work offset origin (the RS-274/NGC G54..G59 rule, NISTIR 6556).

mod export;
mod fixtures;
mod stock;
mod tools;

use std::collections::BTreeMap;
use std::path::Path;

use camcraft_sim::fixture::FixtureBox;
use camcraft_sim::fixture_mesh::MeshedFixture;
use camcraft_sim::sim_bundle::{load_bundle, SimBundle};
use camcraft_sim::HolderBand;

use super::args::{Args, ToolSpec};
use super::program::{g_words, Program};
use super::report::Report;

pub use stock::round_stock;

/// What a job states beyond the T map.
#[derive(Clone, Debug, Default)]
pub struct Shapes {
    /// The stock is an upright cylinder that fills the stock box in X and Y.
    pub round: bool,
    /// The corner radius of each bull nose.
    pub corner: BTreeMap<u32, f64>,
    /// The cotangent of the half point angle of each drill.
    pub point: BTreeMap<u32, f64>,
    /// The tools whose record states no kind.
    pub untyped: Vec<u32>,
    /// The holder segments of each tool that states them, bottom-up.
    pub holder: BTreeMap<u32, Vec<HolderBand>>,
    /// Why the holder stack of a tool is not stated.
    pub unstated: BTreeMap<u32, String>,
}

/// A sim job in the program's frame.
#[derive(Debug)]
pub struct Job {
    /// The path given to `--job`.
    name: String,
    /// 1 = G54 .. 6 = G59.
    offset: u8,
    /// The work offset origin in the setup frame.
    origin: [f64; 3],
    /// The stock box, or why the stock is not judged.
    stock: Result<[f64; 6], String>,
    pub tools: BTreeMap<u32, ToolSpec>,
    shapes: Shapes,
    boxes: Vec<FixtureBox>,
    meshes: Vec<MeshedFixture>,
    /// Why the workholding list cannot be taken as whole.
    gaps: Vec<String>,
    notes: Vec<String>,
}

fn is_project(path: &Path) -> bool {
    path.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("cc") || e.eq_ignore_ascii_case("camproj"))
}

/// Refuse the options that `--job` answers itself, and `--setup` without a project.
pub(super) fn check_options(a: &Args, stock: bool, tools: bool) -> Result<(), String> {
    let Some(job) = &a.job else {
        return match a.setup {
            Some(_) => Err("--setup names a setup of a --job project: it is refused without one".into()),
            None => Ok(()),
        };
    };
    for (given, option, why) in [
        (stock, "--stock", "the job gives the stock"),
        (tools, "--tools", "the job gives the tools"),
        (!a.fixtures.is_empty(), "--fixture", "the job gives the workholding"),
        (a.indexed_a.is_some(), "--indexed-a", "a sim job states no rotary work"),
    ] {
        if given {
            return Err(format!("{option} is refused with --job: {why}"));
        }
    }
    let path = Path::new(job);
    if a.setup.is_some() && (path.is_dir() || !is_project(path)) {
        return Err(format!("--setup needs a --job project (.cc or .camproj): the job directory {job} holds one setup already"));
    }
    Ok(())
}

/// Load the job at `job`: a bundle directory, or a project whose job `camcraft-cli` writes
/// to a temporary folder first.
///
/// # Errors
/// A job that cannot be read or placed, by name.
pub fn load(job: &str, setup: Option<&str>) -> Result<Job, String> {
    let path = Path::new(job);
    if path.is_dir() {
        return from_bundle(job, path);
    }
    if !is_project(path) {
        return Err(format!("--job {job}: not a sim job directory, and not a .cc or .camproj project"));
    }
    let temp = export::export(job, setup)?;
    from_bundle(job, &temp.job())
}

/// The one work offset of the job and its origin, on the setup's own axes.
fn work_offset(bundle: &SimBundle) -> Result<(u8, [f64; 3]), String> {
    let mut frames = bundle.wcs_frames.iter();
    let (Some((word, frame)), None) = (frames.next(), frames.next()) else {
        return Err(format!("wcs_frames states {} work offsets, and a job holds one", bundle.wcs_frames.len()));
    };
    let offset = ["G54", "G55", "G56", "G57", "G58", "G59"]
        .iter()
        .position(|g| g == word)
        .and_then(|i| u8::try_from(i + 1).ok())
        .ok_or_else(|| format!("wcs_frames names {word:?}: use G54 to G59"))?;
    let axes = (frame.x_axis, frame.y_axis, frame.z_axis);
    if axes != (Some([1.0, 0.0, 0.0]), Some([0.0, 1.0, 0.0]), Some([0.0, 0.0, 1.0])) {
        return Err(format!("wcs_frames.{word}: the axes are not the setup's X, Y and Z"));
    }
    let origin = frame.origin_mm.ok_or_else(|| format!("wcs_frames.{word} has no origin"))?;
    Ok((offset, origin))
}

fn from_bundle(name: &str, dir: &Path) -> Result<Job, String> {
    let bad = |why: String| format!("--job {name}: {why}");
    let bundle = load_bundle(dir).map_err(|e| bad(e.to_string()))?;
    if bundle.provenance.frame != "setup" {
        return Err(bad(format!("the manifest frame is {:?}, not \"setup\": its solids cannot be placed", bundle.provenance.frame)));
    }
    let (offset, origin) = work_offset(&bundle).map_err(bad)?;
    let (stock, round) = stock::place(&bundle.stock, origin);
    let mut notes = Vec::new();
    let mut shapes = Shapes { round, ..Shapes::default() };
    let tools = tools::collect(&bundle.tools, &mut shapes, &mut notes).map_err(bad)?;
    let (boxes, meshes, gaps) = fixtures::place(&bundle, origin);
    Ok(Job { name: name.to_owned(), offset, origin, stock, tools, shapes, boxes, meshes, gaps, notes })
}

impl Job {
    fn word(&self) -> String {
        format!("G{}", 53 + u32::from(self.offset))
    }

    /// Refuse a program that writes a work offset or shifts the frame: the job's relation
    /// between the setup and the program then does not hold.
    pub(super) fn refuse_offset_writes(&self, program: &str, text: &str) -> Result<(), String> {
        for (i, line) in text.lines().enumerate() {
            if let Some(g) = g_words(line).into_iter().find(|g| [10.0, 52.0, 92.0].contains(g)) {
                return Err(format!(
                    "{program}: line {}: G{g} writes or shifts a work offset, so the job's place of {} does not hold",
                    i + 1,
                    self.word()
                ));
            }
        }
        Ok(())
    }

    /// Refuse each section in another work offset than the job's: the job does not say
    /// where it stands.
    pub(super) fn refuse_other_offsets(&self, name: &str, program: &Program) -> Result<(), String> {
        for s in &program.sections {
            if s.offset != self.offset
                && let Some(line) = s.lines.first()
            {
                return Err(format!(
                    "{name}: line {line}: the program uses G{}, and the job states {} only",
                    53 + u32::from(s.offset),
                    self.word()
                ));
            }
        }
        Ok(())
    }

    /// What the job gives, and what of it no check reads.
    pub(super) fn notes(&self, r: &mut Report) {
        let [x, y, z] = self.origin;
        r.note(&format!(
            "job: {} ({} at setup X{x:.3} Y{y:.3} Z{z:.3}; program = setup minus it)",
            self.name,
            self.word()
        ));
        if let Ok([x0, y0, z0, x1, y1, z1]) = self.stock {
            let shape = if self.shapes.round { "upright cylinder in" } else { "box" };
            r.note(&format!("job stock: {shape} X{x0:.3}..{x1:.3} Y{y0:.3}..{y1:.3} Z{z0:.3}..{z1:.3}"));
        }
        for note in &self.notes {
            r.note(note);
        }
        if !self.shapes.untyped.is_empty() {
            let list: Vec<String> = self.shapes.untyped.iter().map(|n| format!("T{n}")).collect();
            r.note(&format!(
                "tools.json states no tool kind for {}: judged as an end, ball or bull mill, and a drill or a tapered tool is not known as one",
                list.join(", ")
            ));
        }
        r.note("the job's part model and planned toolpaths are NOT compared: no result here says that the program matches the plan or spares the part");
    }

    /// The stock and fixture checks of the job.
    pub(super) fn check(&self, program: &Program, cell: Option<f64>, r: &mut Report) {
        match &self.stock {
            Ok(stock) => super::stock::check(program, *stock, &self.tools, cell, &self.shapes, r),
            Err(why) => {
                r.not_judged("stock", why);
                r.not_judged("holder law", why);
                r.not_judged("spindle", &format!("{why}: the spindle state is not judged"));
                r.not_judged(super::entry::CHECK, &format!("{why}: a straight plunge is not judged"));
            }
        }
        fixtures::check(self, program, r);
    }

    /// The corner radius of T`n` when it is a bull nose.
    pub(crate) fn corner(&self, n: u32) -> Option<f64> {
        self.shapes.corner.get(&n).copied()
    }

    /// The cotangent of the half point angle of T`n` when it is a drill.
    pub(crate) fn point(&self, n: u32) -> Option<f64> {
        self.shapes.point.get(&n).copied()
    }

    /// The stock box that a play seed can play.
    pub(crate) fn play_box(&self) -> Result<[f64; 6], String> {
        match &self.stock {
            Ok(_) if self.shapes.round => Err("the job's stock is a cylinder: the play seed plays a box stock only".into()),
            Ok(stock) => Ok(*stock),
            Err(why) => Err(format!("{why}: the play seed plays a box stock only")),
        }
    }
}
