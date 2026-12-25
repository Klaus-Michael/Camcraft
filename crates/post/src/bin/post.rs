//! `post` - our command-line post processor (our own post.exe).
//!
//! Provenance: the CLI shape (`post [OPTIONS] <config> <intermediate>
//! <output>`, plus machine and log paths, with counted warnings
//! reported rather than fatal) follows the published Fusion 360 post
//! engine's documented behavior; this Rust, our flag spellings, and
//! our output text are ours. Development tool and CI check runner:
//! the in-app validation gate (M1.7b) is what refuses a machine. An
//! incomplete stream due to a refused arc, or a record `onCommand`
//! swallowed (#7820), also blocks this tool's output unless
//! `--allow-swallowed` is set.

use camcraft_post::post::{self, engine};
use serde_json::Value;
use std::path::Path;
use std::process::ExitCode;

const USAGE: &str = "\
post - CamCraft post processor (clean-room)

USAGE:
    post [OPTIONS] <config.cps> <intermediate.cnc|.cl> <output.nc>

ARGS:
    <config>          post script (.cps) to run
    <intermediate>    input stream (.cnc, or any golden .cl dump)
    <output>          program file to write

OPTIONS:
    --machine <mch>        machine definition (.mch JSON)
    --log <file>           write the warning list here instead of stderr
    --trace <file>         write the block-by-block trace here (stage D)
    --units <mm|inch>      the program's unit (#902; default mm)
    --option <key=value>   set a declared post option (repeatable)
    --program <n>          the program number the O-word states (#258), 1-99999
    --comment <text>       the program comment on the O-word's line (#258)
    --allow-swallowed      write the program even when onCommand swallowed a record
    -h, --help             print this text
    --version              print the version
";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut machine: Option<String> = None;
    let mut log: Option<String> = None;
    let mut trace: Option<String> = None;
    let mut units: Option<String> = None;
    let mut program: Option<String> = None;
    let mut comment: Option<String> = None;
    let mut options: Vec<String> = Vec::new();
    let mut allow_swallowed = false;
    let mut positional: Vec<String> = Vec::new();
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "-h" | "--help" => {
                print!("{USAGE}");
                return ExitCode::SUCCESS;
            }
            "--version" => {
                println!("post {} (boa_engine)", env!("CARGO_PKG_VERSION"));
                return ExitCode::SUCCESS;
            }
            "--allow-swallowed" => allow_swallowed = true,
            "--option" => match it.next() {
                Some(v) => options.push(v.clone()),
                None => {
                    eprintln!("post: --option needs a key=value argument");
                    return ExitCode::FAILURE;
                }
            },
            "--machine" | "--log" | "--trace" | "--units" | "--program" | "--comment" => {
                let slot = match a.as_str() {
                    "--machine" => &mut machine,
                    "--log" => &mut log,
                    "--units" => &mut units,
                    "--program" => &mut program,
                    "--comment" => &mut comment,
                    _ => &mut trace,
                };
                match it.next() {
                    Some(v) => *slot = Some(v.clone()),
                    None => {
                        eprintln!("post: {a} needs a value");
                        return ExitCode::FAILURE;
                    }
                }
            }
            other if other.starts_with("--") => {
                eprintln!("post: unknown option {other:?} (try --help)");
                return ExitCode::FAILURE;
            }
            other => positional.push(other.to_string()),
        }
    }
    if positional.len() != 3 {
        eprintln!("post: expected exactly three paths (try --help)");
        return ExitCode::FAILURE;
    }
    // #258: the document's program identity, as the app states it. A number
    // the dialect cannot write is the script's to refuse by name. 0 is no
    // program number in any dialect: it is refused here, so that no script
    // can post a different program (O00001) for it.
    let number = match program.as_deref().map(str::parse::<u32>) {
        None => None,
        Some(Ok(0)) => {
            eprintln!("post: --program 0 is not a program number (1-99999); nothing is posted");
            return ExitCode::FAILURE;
        }
        Some(Ok(n)) => Some(n),
        Some(Err(_)) => {
            eprintln!("post: --program needs a whole number");
            return ExitCode::FAILURE;
        }
    };
    let id = post::js::ProgramId {
        number: number.unwrap_or(1),
        numbered: number.is_some(),
        comment: comment.unwrap_or_default(),
        notes: Vec::new(),
    };
    run(RunArgs {
        config: &positional[0],
        input: &positional[1],
        output: &positional[2],
        machine: machine.as_deref(),
        log: log.as_deref(),
        trace: trace.as_deref(),
        units: units.as_deref(),
        option_specs: &options,
        id: &id,
        allow_swallowed,
    })
}

/// The machine value the engine posts with (#996): a vendor kinematics
/// tree (`kinematics.default.parts`, every shipped `.mch`) is read the
/// way the app reads it - parsed, then mirrored into the static grammar
/// the script's `machine` global and the invert pass walk
/// (`post::machine::mirror`, which carries the file's inverted axes as
/// `invertedAxes`). A file already in the static grammar has no tree to
/// mirror and posts as written, as it always did.
fn script_machine(raw: Value, parsed: &camcraft_post::machine::Machine) -> Value {
    if raw.pointer("/kinematics/default/parts").is_some() {
        post::machine::mirror(parsed)
    } else {
        raw
    }
}

fn die(msg: String) -> ExitCode {
    eprintln!("post: {msg}");
    ExitCode::FAILURE
}

struct RunArgs<'a> {
    config: &'a str,
    input: &'a str,
    output: &'a str,
    machine: Option<&'a str>,
    log: Option<&'a str>,
    trace: Option<&'a str>,
    units: Option<&'a str>,
    option_specs: &'a [String],
    id: &'a post::js::ProgramId,
    allow_swallowed: bool,
}

/// Each engine warning goes to `--log` when one is named, else to
/// stderr. Done before any refusal (#7820), so a refused run keeps its
/// reasons.
fn report_warnings(warnings: &[String], log: Option<&str>) -> Result<(), ExitCode> {
    if warnings.is_empty() {
        return Ok(());
    }
    let text: String = warnings.iter().map(|w| format!("warning: {w}\n")).collect();
    match log {
        Some(path) => {
            if let Err(e) = camcraft_post::atomic_write::write_atomic(Path::new(path), text.as_bytes()) {
                return Err(die(format!("cannot write {path}: {e}")));
            }
            eprintln!("post: {} warning(s) logged to {path}", warnings.len());
        }
        None => {
            eprint!("{text}post: {} warning(s)", warnings.len());
            eprintln!();
        }
    }
    Ok(())
}

/// The debugging trace (M3.3 stage D): every block of the program
/// annotated with the toolpath record that wrote it - the whole
/// stream-to-line story in one file. Swallowed records appear owning
/// no lines, visible by name; silent loss is the failure mode.
fn trace_text(out: &engine::PostOutput) -> String {
    let lines: Vec<&str> = out.program.lines().collect();
    let mut t = String::new();
    for b in &out.blocks {
        match b.record {
            Some(i) => t.push_str(&format!("; [record {i}] {}\n", b.label)),
            None => t.push_str(&format!("; {}\n", b.label)),
        }
        let lo = b.first.min(lines.len());
        let hi = b.last.min(lines.len());
        for (n, ln) in lines.iter().enumerate().skip(lo).take(hi - lo) {
            t.push_str(&format!("{:>5}  {ln}\n", n + 1));
        }
    }
    t
}

fn run(args: RunArgs<'_>) -> ExitCode {
    let RunArgs {
        config,
        input,
        output,
        machine,
        log,
        trace,
        units,
        option_specs,
        id,
        allow_swallowed,
    } = args;
    let cps = match std::fs::read_to_string(config) {
        Ok(s) => s,
        Err(e) => return die(format!("cannot read {config}: {e}")),
    };
    let stream = match std::fs::read_to_string(input) {
        Ok(s) => s,
        Err(e) => return die(format!("cannot read {input}: {e}")),
    };
    let mch: Value = match machine {
        Some(path) => {
            let text = match std::fs::read_to_string(path) {
                Ok(t) => t,
                Err(e) => return die(format!("cannot read {path}: {e}")),
            };
            // #373/#374: a file-form machine stating an inverted axis the
            // post cannot translate (Z, any letter but X/Y), or a garbled
            // direction, refuses by name - never standard-sign code for it.
            // An inverted X/Y posts: the engine mirrors the stream.
            let parsed = match camcraft_post::machine::parse_mch(&text) {
                Ok(m) => {
                    if let Some(why) = m.inverted_post_refusal() {
                        return die(why);
                    }
                    m
                }
                Err(e) => return die(format!("{path}: {e}")),
            };
            if let Err(why) = camcraft_post::machine::reservations::check_stream(&parsed, &stream) {
                return die(format!("{path}: {why}"));
            }
            let raw = match post::machine::from_json(&text) {
                Ok(v) => v,
                Err(e) => return die(format!("cannot parse {path}: {e}")),
            };
            script_machine(raw, &parsed)
        }
        None => Value::Null,
    };
    // #902: the document's unit, stated the way the app states it; the
    // engine refuses a word that is not mm or inch by name.
    let schema = match post::options::declared_options(&cps) {
        Ok(s) => s,
        Err(e) => return die(format!("{e}")),
    };
    let mut overrides = std::collections::BTreeMap::new();
    for spec in option_specs {
        match post::options::parse_cli_override(&schema, spec) {
            Ok((k, v)) => {
                overrides.insert(k, v);
            }
            Err(e) => return die(e),
        }
    }
    let base_options = units.map_or(Value::Null, |u| serde_json::json!({ "Units": u }));
    let options = if schema.is_empty() && overrides.is_empty() {
        base_options
    } else {
        match post::options::merge_post_options(&schema, &base_options, &overrides) {
            Ok(v) => v,
            Err(e) => return die(e),
        }
    };
    match engine::run_program_with(&cps, &mch, &stream, &options, id) {
        Ok(out) => {
            // #7820: the warnings (each `message()` reason) and the trace
            // are reported before any refusal, so a refused run still
            // says why and shows which record wrote nothing.
            if let Err(code) = report_warnings(&out.warnings, log) {
                return code;
            }
            if let Some(path) = trace
                && let Err(e) = camcraft_post::atomic_write::write_atomic(Path::new(path), trace_text(&out).as_bytes())
            {
                return die(format!("cannot write {path}: {e}"));
            }
            if let Some(warning) = out.warnings.iter().find(|text| post::cnc::is_unknown_arc_start_warning(text)) {
                return die(format!("output not written: {warning}"));
            }
            // #7820: a swallowed move is a hole. Do not write it unless
            // the caller asked for the partial program by name.
            if out.swallowed > 0 && !allow_swallowed {
                return die(format!(
                    "onCommand swallowed {} record(s): the program is incomplete and was not written \
                     (the warnings give the post's reasons; --allow-swallowed writes the partial program)",
                    out.swallowed
                ));
            }
            if let Err(e) = camcraft_post::atomic_write::write_atomic(Path::new(output), out.program.as_bytes()) {
                return die(format!("cannot write {output}: {e}"));
            }
            let lines = out.program.matches('\n').count();
            println!(
                "post: {input} -> {output}: {} line(s), {} mapped record(s), {} blocks, {} swallowed",
                lines,
                out.line_map.iter().filter(|l| l.record.is_some()).count(),
                out.blocks.len(),
                out.swallowed,
            );
            ExitCode::SUCCESS
        }
        Err(e) => die(e.to_string()),
    }
}
