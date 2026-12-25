//! The headless door (M5.3 G): `camcraft-cli` is the batch lane's
//! argv - two commands over one host. `script` runs a job file
//! through `script::run`; `process` runs a project through a script
//! the CLI generates (load, generate, post, verify), so the command
//! line speaks no dialect the verb table does not already have. The
//! exit code is the verdict: 0 the job stood, 1 a verb (or the
//! verify report) refused, 2 the command line itself was wrong or a
//! file could not be read. Diagnostics ride the streams the same way
//! every batch lane reads them: logs and the run's answer on stdout,
//! refusal lines on stderr.
//!
//! Provenance: our own CLI shape, specced from this repo's ROADMAP
//! line "CLI: headless project processing and regression runs".
//! Clean-room, public sources only.

use crate::cli_run::process_script;
pub(crate) use crate::cli_run::report;
use crate::posting;
use crate::script;

use std::path::{Path, PathBuf};

const USAGE: &str = "\
camcraft-cli - CamCraft headless batch lane (clean-room)

USAGE:
    camcraft-cli script   <job.js|job.camscript>
    camcraft-cli process  <job.cc> [-o <out.nc>] [--cps <name|file.cps>]
    camcraft-cli sim-job  <job.cc> [--setup <name>] -o <directory>
    camcraft-cli mcp      [--allow-post-save | --connect <host:port>]
    camcraft-cli help
    camcraft-cli version
    camcraft-cli <command> --help    the flags of one command
    camcraft-cli --ui [--window <pid|project>] <call <tool> [<json>] | script <job.js> | mcp | windows>
    camcraft-cli --skill <folder|claude|copilot> install [--dir <path>] [--user] [--force]

COMMANDS:
    script    run a job script through the cam verbs (assets/scripts/
              cam.d.ts types them; every world write rides the commands)
    process   headless project processing: load, generate, and - with
              -o - post; verify's verdict is the exit code
    sim-job   write one setup's sim job (part, stock, tools, planned paths)
    export-agie-inspection    write one zero-step Classic 2S inspection setup
    mcp       a Model Context Protocol server on stdio (JSON-RPC 2.0):
              an AI agent drives one headless document through tools;
              with --connect, a stdio bridge to a running app started
              with --mcp-port (the agent drives the open window live)

LIVE WINDOW:
    --ui      send MCP tool calls to a running CamCraft window, on its
              own undo history (camcraft-cli --ui --help); exit 3 when no
              window runs - it never falls back to a headless document

AI SKILL:
    --skill   install a skill that teaches an AI agent this CLI, for Claude
              Code, GitHub Copilot or a folder (camcraft-cli --skill --help)

A clean run prints its logs, then the last verb's JSON answer on
stdout; refusals print on stderr. A refused post also prints its
findings as one JSON line on stdout. Exit: 0 stood, 1 refused, 2 usage.
";

/// Per-command usage (`camcraft-cli <command> --help` or `-h`): printed
/// to stdout, exit 0, and the command never runs - `mcp --help` does
/// not start the server.
const SCRIPT_USAGE: &str = "\
camcraft-cli script <job.js|job.camscript>

    run a job script through the cam verbs (assets/scripts/cam.d.ts
    types them; every world write rides the commands)

ARGUMENTS:
    <job.js|job.camscript>  the job file; must end in .js or .camscript

OPTIONS:
    -h, --help        print this usage and exit 0

Exit: 0 stood, 1 refused, 2 usage.
";

const PROCESS_USAGE: &str = "\
camcraft-cli process <job.cc> [-o <out.nc>] [--cps <name|file.cps>] [--post-option <k=v>]... [--planner <v1|v2>]

    headless project processing: load, generate, and - with -o - post;
    verify's verdict is the exit code. The JSON answer is verify's
    report; with -o its post_findings lists the post's own warnings. A
    refused post prints {reason, findings} as one JSON line instead

ARGUMENTS:
    <job.cc>          the project to bring current

OPTIONS:
    -o, --out <out.nc>          post the program to this file
    --cps <name|file.cps>       the post to use (takes effect with -o)
    --post-option <k=v>         override a post script option (repeatable; with -o)
    --planner <v1|v2>           the planner of this run (default v1; v2: DEBUGGING V2 PATHS)
    -h, --help                  print this usage and exit 0

Exit: 0 stood, 1 refused, 2 usage.
";

const MCP_USAGE: &str = "\
camcraft-cli mcp [--allow-post-save | --connect <host:port> | reference | prompt | --schemas]

    a Model Context Protocol server on stdio (JSON-RPC 2.0): an AI agent
    drives one headless document through tools. Stdout carries the
    protocol, so --help prints here and does not start the server.

OPTIONS:
    --allow-post-save       let the agent save post scripts (.cps) in the
                            user posts folder; without it save_post_script
                            is refused, as a post script writes the G-code
    --connect <host:port>   bridge stdio to a running app started with
                            --mcp-port (the agent drives the open window)
    reference               print the Markdown tool reference, generated
                            from the live tool table, and exit 0
    prompt                  print the compact prompt for a local model
                            (rules and one line per tool), and exit 0
    --schemas               print each tool with its input and output
                            schemas as one JSON document, and exit 0
    -h, --help              print this usage and exit 0

Exit: 0 stood, 1 session ended with an error, 2 usage.
";

const AGIE_INSPECTION_USAGE: &str = "\
camcraft-cli export-agie-inspection <job.cc> <operation> <new-directory>

    Export one nominal 10 mm die opening with a 3 mm threading hole and zero working steps.
    Physical stock XY is unknown. Native length and width are zero.

OPTIONS:
    -h, --help        print this usage and exit 0
";

/// Every lane that takes `--help`: its name paired with its usage
/// text. The one list `command_usage` reads and the help test walks,
/// so a lane added here is checked and a lane added elsewhere is
/// caught by the test's cross-check against the top-level COMMANDS.
pub const HELP_LANES: [(&str, &str); 7] = [
    ("script", SCRIPT_USAGE),
    ("process", PROCESS_USAGE),
    ("sim-job", crate::cli_exports::SIM_JOB_USAGE),
    ("mcp", MCP_USAGE),
    ("export-agie-inspection", AGIE_INSPECTION_USAGE),
    ("--ui", crate::cli_ui::UI_USAGE),
    ("--skill", crate::cli_skill::SKILL_USAGE),
];

/// The top-level usage text (`camcraft-cli help`).
pub const TOP_USAGE: &str = USAGE;

/// The usage text for a lane that takes `--help`, or `None` for any
/// other word. Keeps the flag list next to the parser it describes.
fn command_usage(cmd: &str) -> Option<&'static str> {
    HELP_LANES
        .iter()
        .find(|(name, _)| *name == cmd)
        .map(|(_, text)| *text)
}

/// The argv entry: `main` hands this everything after the program
/// name and exits by its answer. Testable in-process, one parse.
pub fn run(args: &[String]) -> i32 {
    let Some(cmd) = args.first().map(String::as_str) else {
        eprint!("{USAGE}");
        return 2;
    };
    match cmd {
        "help" | "--help" | "-h" => {
            print!("{USAGE}");
            0
        }
        "version" | "--version" => {
            println!("camcraft-cli {} (boa_engine)", env!("CARGO_PKG_VERSION"));
            0
        }
        // #3751: the live window lane, before any headless lane parses.
        "--ui" => crate::cli_ui::run(&args[1..]),
        // #3751 part 2: write the AI agent skill for this CLI.
        "--skill" => crate::cli_skill::run(&args[1..]),
        // Any position: `process x.cc --help` answers too. Checked
        // before the lane parses, so no lane starts (or reads stdin).
        lane => match command_usage(lane) {
            Some(text) if args[1..].iter().any(|a| a == "--help" || a == "-h") => {
                print!("{text}");
                0
            }
            _ => match lane {
                "script" => lane_script(&args[1..]),
                "process" => lane_process(&args[1..]),
                "sim-job" => crate::cli_exports::sim_job(&args[1..]),
                "export-agie-inspection" => crate::cli_exports::agie_inspection(&args[1..]),
                "mcp" => lane_mcp(&args[1..]),
                other => {
                    eprintln!("camcraft-cli: unknown command {other:?} (try help)");
                    2
                }
            },
        },
    }
}

pub(crate) fn read_source(path: &Path) -> Option<String> {
    match std::fs::read_to_string(path) {
        Ok(s) => Some(s),
        Err(e) => {
            eprintln!("camcraft-cli: cannot read {}: {e}", path.display());
            None
        }
    }
}

fn lane_script(args: &[String]) -> i32 {
    let [job] = args else {
        eprintln!("camcraft-cli: script takes exactly one .js or .camscript file");
        return 2;
    };
    let path = PathBuf::from(job);
    let supported = path.extension().is_some_and(|e| {
        e.eq_ignore_ascii_case("js") || e.eq_ignore_ascii_case("camscript")
    });
    if !supported {
        eprintln!("camcraft-cli: {} is not a .js or .camscript job", path.display());
        return 2;
    }
    let Some(source) = read_source(&path) else { return 2 };
    report(&script::run(&source), false)
}

fn lane_process(args: &[String]) -> i32 {
    let mut proj: Option<PathBuf> = None;
    let mut out: Option<PathBuf> = None;
    let mut cps: Option<String> = None;
    let mut post_opt_specs: Vec<String> = Vec::new();
    let mut planner: Option<&str> = None;
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "-o" | "--out" => {
                let Some(p) = it.next() else {
                    eprintln!("camcraft-cli: {a} needs a path");
                    return 2;
                };
                out = Some(PathBuf::from(p));
            }
            "--cps" => {
                let Some(c) = it.next() else {
                    eprintln!("camcraft-cli: --cps needs a value");
                    return 2;
                };
                cps = Some(c.clone());
            }
            "--post-option" => {
                let Some(spec) = it.next() else {
                    eprintln!("camcraft-cli: --post-option needs key=value");
                    return 2;
                };
                if let Err(e) = posting::split_cli_post_option(spec) {
                    eprintln!("camcraft-cli: {e}");
                    return 2;
                }
                post_opt_specs.push(spec.clone());
            }
            "--planner" => match it.next().map(String::as_str) {
                Some(p @ ("v1" | "v2")) => planner = Some(p),
                _ => {
                    eprintln!("camcraft-cli: --planner needs v1 or v2");
                    return 2;
                }
            },
            other if other.starts_with('-') => {
                eprintln!("camcraft-cli: unknown option {other:?} (try help)");
                return 2;
            }
            other => {
                if proj.is_some() {
                    eprintln!("camcraft-cli: process takes one project (extra: {other:?})");
                    return 2;
                }
                proj = Some(PathBuf::from(other));
            }
        }
    }
    let Some(path) = proj else {
        eprintln!("camcraft-cli: process needs a .cc (or .camproj) project");
        return 2;
    };
    if !crate::project::extension::is_project_path(&path) {
        eprintln!("camcraft-cli: {} is not a .cc or .camproj project", path.display());
        return 2;
    }
    if out.is_none() && !post_opt_specs.is_empty() {
        eprintln!("camcraft-cli: --post-option takes effect only with -o / --out");
        return 2;
    }
    let post_options = match posting::parse_cli_post_options(&post_opt_specs, cps.as_deref()) {
        Ok(m) => m,
        Err(e) => {
            eprintln!("camcraft-cli: {e}");
            return 1;
        }
    };
    let source = process_script(&path, out.as_deref(), cps.as_deref(), &post_options, planner);
    report(&script::run(&source), out.is_some())
}

/// The MCP lane (#128): stdin/stdout are the protocol, so nothing else
/// may print on stdout; a broken pipe or unreadable input ends the
/// session with exit 1 and the reason on stderr.
fn lane_mcp(args: &[String]) -> i32 {
    let mut server = crate::mcp::Server::new();
    match args {
        [] => {}
        // #4688: the person who starts the server opts in to post file writes.
        [flag] if flag == "--allow-post-save" => server.allow_post_save(),
        // #1947, #4445: the generated agent docs and schemas, from the same tool table.
        [word] if crate::mcp::catalog::document(word).is_some() => {
            print!("{}", crate::mcp::catalog::document(word).unwrap_or_default());
            return 0;
        }
        // #183: bridge stdio to a running app's live session.
        [flag, addr] if flag == "--connect" => {
            return match crate::mcp::bridge(addr, std::io::stdin(), std::io::stdout().lock()) {
                Ok(()) => 0,
                Err(e) => {
                    eprintln!("camcraft-cli: mcp --connect {addr}: {e}");
                    1
                }
            };
        }
        _ => {
            eprintln!("camcraft-cli: mcp takes no arguments, --allow-post-save, --connect <host:port>, reference, prompt or --schemas");
            return 2;
        }
    }
    // #3035: the stdin reader runs on its own thread, so it takes a Send handle.
    match crate::mcp::serve_with(server, std::io::BufReader::new(std::io::stdin()), std::io::stdout().lock()) {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("camcraft-cli: mcp session ended: {e}");
            1
        }
    }
}
