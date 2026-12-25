//! `camcraft-sim check` (#2586): a posted 3-axis G-code file judged
//! headless against a machine file, a post manifest, a stock box and
//! the tools. Each check passes, fails with NC line numbers, or is named
//! as not judged; the exit code says which (`crate::EXIT_*`).
//! Provenance: our own command over the gcode, post and sim crates.

pub mod args;
mod cutter;
mod entry;
mod entry_feed;
mod fixtures;
pub mod frames;
mod height;
pub mod inputs;
pub mod job;
mod limits;
mod mechanical;
pub(crate) mod model;
mod posed;
pub mod program;
pub mod report;
mod sat;
mod stock;
mod stopped;
pub mod urdf;

use std::sync::Arc;

use crate::{die, EXIT_OK};
use args::{Args, Parsed};
use inputs::{MachineFile, PostManifest};
use program::Program;
use report::Report;

const POST: &str = "post";

/// Run the subcommand with its arguments (the word `check` removed).
#[must_use]
pub fn run(raw: &[String]) -> u8 {
    let a = match args::parse(raw) {
        Ok(Parsed::Run(a)) => a,
        Ok(Parsed::Help) => {
            print!("{}", args::USAGE);
            return EXIT_OK;
        }
        Err(e) => return die(&e),
    };
    match judge(&a) {
        Ok(report) => {
            println!("{}", report.text());
            report.exit_code()
        }
        Err(e) => die(&e),
    }
}

/// The hint of a compensation refusal with no `--comp` (#4784).
const COMP_HINT: &str = " (state what the D register holds with --comp radius or --comp wear)";

/// The inputs of a run, read and checked (#2587): the files that `judge`
/// judges and that the play seed (`crate::play_seed`) plays.
#[derive(Clone, Debug)]
pub struct Inputs {
    pub post: Option<PostManifest>,
    pub machine: Option<MachineFile>,
    /// The name of the dialect the program was read in.
    pub dialect: String,
    pub program: Program,
    /// The sim job of `--job` (#2588).
    pub job: Option<Arc<job::Job>>,
}

/// Read the post, the machine file and the program of `a`, and refuse what
/// no reading of them can judge: a post that does not serve the machine,
/// a T that `--tools` does not state.
///
/// # Errors
/// The named bad input: a file that does not read or parse, a post that
/// does not serve the machine, a tool that `--tools` does not state.
pub fn read_inputs(a: &Args) -> Result<Inputs, String> {
    let post = a.post.as_deref().map(inputs::read_post).transpose()?;
    let machine = a.machine.as_deref().map(inputs::read_machine).transpose()?;
    if let (Some(p), Some(m)) = (&post, &machine)
        && !inputs::serves(p, m.kind)
    {
        return Err(format!("post {} does not serve the {:?} machine {} (its serves: {:?})", p.name, m.kind, m.name, p.serves));
    }
    let dialect = inputs::choose_dialect(a.dialect.as_deref(), post.as_ref())?;
    let dialect_name = dialect.name.clone();
    let job = a.job.as_deref().map(|j| job::load(j, a.setup.as_deref())).transpose()?.map(Arc::new);
    let tools = job.as_ref().map_or(&a.tools, |j| &j.tools);
    let text = std::fs::read_to_string(&a.program).map_err(|e| format!("cannot read {}: {e}", a.program))?;
    if let Some(j) = &job {
        j.refuse_offset_writes(&a.program, &text)?;
    }
    // #4784: the cutter radii of G41/G42 are the `--tools` radii under the stated `--comp` reading.
    let radii: Vec<(u32, f64)> = tools.iter().map(|(n, t)| (*n, 0.5 * t.diameter)).collect();
    let comp = a.comp.map(|reading| (reading, radii.as_slice()));
    let program = program::read_with(&text, dialect, &a.wcs, a.start, &a.passive_m, a.indexed_a, comp).map_err(|e| {
        // #5091: an A word refused for want of the flag names the flag; `--job` refuses that flag.
        let hint = if a.job.is_none() && a.indexed_a.is_none() && e.contains("rotary axis word 'A'") { " (state an indexed A axis with --indexed-a +X or -X)" } else { "" };
        // #4784: a compensated program with no stated reading names the flag.
        let hint = if a.comp.is_none() && e.contains("cutter radius compensation") { COMP_HINT } else { hint };
        format!("{}: {e}{hint}", a.program)
    })?;
    if let Some(j) = &job {
        j.refuse_other_offsets(&a.program, &program)?;
    }
    // An unmapped T refuses: a guessed tool gives a wrong verdict (#2213).
    for s in &program.sections {
        if let Some(n) = s.tool
            && !tools.contains_key(&n)
        {
            let line = s.lines.first().copied().unwrap_or_default();
            let source = if job.is_some() { "the job" } else { "--tools" };
            return Err(format!("{}: line {line}: the program uses T{n}, and {source} does not state it", a.program));
        }
    }
    Ok(Inputs { post, machine, dialect: dialect_name, program, job })
}

/// Read the inputs and run each check. An `Err` is bad input; the
/// findings of the run are [`Report::findings`] (#2587), and `run` prints
/// [`Report::text`].
///
/// # Errors
/// The bad input of [`read_inputs`].
pub fn judge(a: &Args) -> Result<Report, String> {
    let Inputs { post, machine, dialect: dialect_name, program, job } = read_inputs(a)?;
    let tools = job.as_ref().map_or(&a.tools, |j| &j.tools);

    let mut r = Report::default();
    r.note(&format!("program: {} ({} sections, dialect {dialect_name})", a.program, program.sections.len()));
    header(&mut r, post.as_ref(), machine.as_ref());
    if let Some(j) = &job {
        j.notes(&mut r);
    }
    if let Some((line, why)) = program.first_sweep {
        r.not_judged(
            "first move sweep",
            &format!("line {line}: the starting position is unknown ({why}); only the end point can be judged"),
        );
    }
    post_checks(&program, post.as_ref(), machine.as_ref(), &mut r);
    let skipped = program.skipped_lines();
    if !skipped.is_empty() {
        let list: Vec<String> = skipped.iter().map(ToString::to_string).collect();
        r.not_judged(
            "reference moves",
            &format!(
                "lines {}: a G28, G30 or G53 move (or the move after it) in a work offset with no --wcs has no known position",
                list.join(", ")
            ),
        );
    }
    // #5091 (review of #5094): the part turns about X while the tool stands
    // still; no check here reads that motion, so each turn is named by line.
    for (line, from, to) in &program.turns {
        r.not_judged("indexed A", &format!("line {line}: A{from} to A{to} (an indexed A turn): the turn of the part is not judged"));
    }
    for (first, last, index) in program.indexed() {
        r.not_judged(
            "indexed A",
            &format!("lines {first}-{last}: cut at A{index} (indexed A axis); the fixtures and the machine model are not judged on these moves (which fixtures turn with the A axis is not known)"),
        );
    }
    match &job {
        Some(j) => j.check(&program, a.cell, &mut r),
        None => {
            stock::check(&program, a.stock, &a.tools, a.cell, &job::Shapes::default(), &mut r);
            fixtures::check(&program, &a.fixtures, &a.tools, &mut r);
        }
    }
    limits::check(&program, machine.as_ref(), tools, &mut r);
    mechanical::check(&program, machine.as_ref(), &mut r);
    model::check(&program, machine.as_ref(), &mut r);
    Ok(r)
}

fn header(r: &mut Report, post: Option<&PostManifest>, machine: Option<&MachineFile>) {
    if let Some(p) = post {
        let units = p.units.as_ref().map_or_else(|| "not stated".to_owned(), |u| u.join(" "));
        r.note(&format!(
            "post: {} (extension {}, programUnits {units}, work offsets 1..{})",
            p.name, p.extension, p.work_offset_max
        ));
    }
    if let Some(m) = machine {
        r.note(&format!("machine: {} ({:?})", m.name, m.kind));
        // A URDF model's notes include each <limit> that disagrees with
        // the .mch travel (#3641): the travel stays the program limit.
        if let Some(u) = &m.urdf {
            r.note(&format!("machine model: URDF file {} ({} links)", u.file, u.model.part_ids().count()));
            for n in &u.model.notes {
                r.note(n);
            }
        }
    }
}

/// What the post manifest states against what the program asks: the
/// machine kind, the program units and the work offsets.
fn post_checks(program: &Program, post: Option<&PostManifest>, machine: Option<&MachineFile>, r: &mut Report) {
    let Some(p) = post else {
        return r.not_judged(POST, "no post is given (--post): the units, work offsets and machine kind are not judged");
    };
    let units = p.units.clone().unwrap_or_else(|| vec!["mm".to_owned()]);
    for (asks, word, g) in [(program.inch, "inch", "G20"), (program.mm, "mm", "G21")] {
        if asks && !units.iter().any(|u| u == word) {
            r.fail(POST, &format!("the program states {g} ({word}), and {} writes {} programs only", p.name, units.join(" ")));
        }
    }
    for s in &program.sections {
        if u32::from(s.offset) > p.work_offset_max {
            let line = s.lines.first().copied().unwrap_or_default();
            r.fail(
                POST,
                &format!("line {line}: the program uses G{}, and {} posts work offsets 1..{} only", 53 + s.offset, p.name, p.work_offset_max),
            );
        }
    }
    match machine {
        Some(m) => r.note(&format!("{} serves the {:?} machine {}", p.name, m.kind, m.name)),
        None => r.not_judged(POST, "no machine file is given (--machine): the machine kind that the post serves is not judged"),
    }
    if !r.failed() {
        r.pass(POST, &format!("the units and the work offsets agree with {}", p.name));
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
#[path = "spindle_tests.rs"]
mod spindle_tests;
