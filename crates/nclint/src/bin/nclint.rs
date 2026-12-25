//! `nclint` - the command-line integration of the nclint core (#6873). It only parses
//! arguments, runs one nclint command (`ListControls`, `Lint`, `RenderReport`) and prints or
//! writes its result; the lint logic is in the library. Our own tool; the rules cite control
//! manuals over RS-274 / ISO 6983.

use std::path::PathBuf;
use std::process::ExitCode;

use camcraft_nclint::command::{
    Lint, ListControls, Program, RenderReport, ReportFormat, RuleSource,
};
use camcraft_nclint::{Command, CommandError};

const USAGE: &str = "\
nclint - check posted G-code against the dialect rules of a CNC control

USAGE:
    nclint lint --control <id> [--format brief|text|markdown|json] [--log <file>] <file.nc>...
    nclint --list-controls

Each finding names the line, the rule id and the cited fact (manual and page).
The report goes to standard output; --log also writes it to <file>.

EXIT STATUS:
    0   no finding of level error
    1   at least one finding of level error
    2   a usage error, or a refused command (unknown control, unreadable file)

OPTIONS:
    --control <id>    the rule set (nclint --list-controls shows the ids)
    --format <form>   brief (default), text, markdown or json
    --log <file>      also write the report to this file
    --list-controls   list the controls that have a built-in rule set
    -h, --help        print this text
    --version         print the version
";

/// Exit status of a lint run with a finding of level error.
const FOUND_ERRORS: u8 = 1;
/// Exit status of a usage error or a refused command.
const REFUSED: u8 = 2;

/// The parsed command line: which core command to run.
enum Cli {
    Help,
    Version,
    ListControls,
    Lint {
        control: String,
        format: ReportFormat,
        log: Option<PathBuf>,
        files: Vec<PathBuf>,
    },
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match parse(&args) {
        Ok(Cli::Help) => {
            print!("{USAGE}");
            ExitCode::SUCCESS
        }
        Ok(Cli::Version) => {
            println!("nclint {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        Ok(Cli::ListControls) => list_controls(),
        Ok(Cli::Lint {
            control,
            format,
            log,
            files,
        }) => lint(control, format, log, files),
        Err(msg) => die(&format!("{msg} (try --help)")),
    }
}

fn parse(args: &[String]) -> Result<Cli, String> {
    let mut it = args.iter();
    let first = match it.next() {
        None => return Err("no command".to_string()),
        Some(a) => a.as_str(),
    };
    match first {
        "-h" | "--help" => return Ok(Cli::Help),
        "--version" => return Ok(Cli::Version),
        "--list-controls" => {
            return match it.next() {
                None => Ok(Cli::ListControls),
                Some(a) => Err(format!("unexpected argument {a:?} after --list-controls")),
            };
        }
        "lint" => {}
        o => return Err(format!("unknown command {o:?}")),
    }
    let (mut control, mut format, mut log, mut files) = (None, None, None, Vec::new());
    while let Some(a) = it.next() {
        let mut value = |name: &str| {
            it.next()
                .cloned()
                .ok_or_else(|| format!("{name} needs a value"))
        };
        match a.as_str() {
            "-h" | "--help" => return Ok(Cli::Help),
            "--control" => set_once(&mut control, "--control", value("--control")?)?,
            "--format" => {
                let name = value("--format")?;
                let f = ReportFormat::parse(&name).ok_or_else(|| {
                    format!(
                        "unknown format {name:?} (one of {})",
                        ReportFormat::NAMES.join(", ")
                    )
                })?;
                set_once(&mut format, "--format", f)?;
            }
            "--log" => set_once(&mut log, "--log", PathBuf::from(value("--log")?))?,
            "--" => files.extend(it.by_ref().map(PathBuf::from)),
            o if o.starts_with('-') && o.len() > 1 => {
                return Err(format!("unknown option {o:?}"));
            }
            o => files.push(PathBuf::from(o)),
        }
    }
    let control = control.ok_or("lint needs --control <id>")?;
    if files.is_empty() {
        return Err("lint needs at least one <file.nc>".to_string());
    }
    Ok(Cli::Lint {
        control,
        format: format.unwrap_or_default(),
        log,
        files,
    })
}

fn set_once<T>(slot: &mut Option<T>, name: &str, value: T) -> Result<(), String> {
    if slot.replace(value).is_some() {
        return Err(format!("{name} is given more than once"));
    }
    Ok(())
}

fn list_controls() -> ExitCode {
    match ListControls.run() {
        Ok(list) => {
            for c in &list.controls {
                println!("{:<32} {} ({} rules)", c.id, c.title, c.rules);
            }
            ExitCode::SUCCESS
        }
        Err(e) => refused(&e),
    }
}

fn lint(
    control: String,
    format: ReportFormat,
    log: Option<PathBuf>,
    files: Vec<PathBuf>,
) -> ExitCode {
    let command = Lint {
        rules: RuleSource::Builtin(control),
        programs: files.into_iter().map(Program::File).collect(),
    };
    let report = match command.run() {
        Ok(r) => r,
        Err(e) => return refused(&e),
    };
    let failed = report.failed();
    let text = match (RenderReport { report, format }).run() {
        Ok(t) => t,
        Err(e) => return refused(&e),
    };
    print!("{text}");
    if let Some(path) = log
        && let Err(e) = std::fs::write(&path, &text)
    {
        return die(&format!("cannot write the log {}: {e}", path.display()));
    }
    if failed {
        ExitCode::from(FOUND_ERRORS)
    } else {
        ExitCode::SUCCESS
    }
}

fn refused(e: &CommandError) -> ExitCode {
    die(&e.to_string())
}

fn die(msg: &str) -> ExitCode {
    eprintln!("nclint: {msg}");
    ExitCode::from(REFUSED)
}
