//! #2588 (slice 2): the command line of `--job`, the play seed of such a run, and `--job <project>`, which runs the
//! `camcraft-cli` beside `camcraft-sim`.
//!
//! Gate map: covers camcraft-simview src/check/job and src/play_seed.rs.
//!
//! Provenance: the jobs of `job.rs`; a stand-in shell script for the CLI.

use std::path::{Path, PathBuf};
use std::process::Command;

use camcraft_simview::check::args::{parse, Parsed};
use camcraft_simview::play_seed::seed;

use super::job::{analytic, fresh, job, nc, run, tool, Job};
use super::{check, program, text, STOCK, TOOLS};

#[test]
fn options_that_the_job_answers_are_refused_by_name() {
    let dir = job().write();
    let cases: [(&[&str], &str); 6] = [
        (&["--stock", STOCK], "--stock is refused with --job: the job gives the stock"),
        (&["--tools", TOOLS], "--tools is refused with --job: the job gives the tools"),
        (&["--fixture", STOCK], "--fixture is refused with --job: the job gives the workholding"),
        (&["--indexed-a", "+X"], "--indexed-a is refused with --job: a sim job states no rotary work"),
        (&["--setup", "Setup1"], "--setup needs a --job project"),
        (&["--job", "x"], "--job is given two times"),
    ];
    for (more, why) in cases {
        let (code, out) = run(&dir, &program(""), more);
        assert_eq!(code, Some(1), "{out}");
        assert!(out.contains(why), "{why}: {out}");
    }
    let file = nc(&program(""));
    let o = check(&[&file, "--dialect", "fanuc", "--stock", STOCK, "--tools", TOOLS, "--setup", "Setup1"]);
    assert_eq!(o.status.code(), Some(1));
    assert!(text(&o).contains("--setup names a setup of a --job project"), "{}", text(&o));
}

#[test]
fn the_play_seed_plays_a_job_box_and_refuses_another_stock() {
    let seeded = |job: Job| {
        let dir = job.write();
        let raw: Vec<String> = [nc(&program("")).as_str(), "--job", &dir, "--dialect", "fanuc"].iter().map(|s| (*s).to_owned()).collect();
        let Ok(Parsed::Run(a)) = parse(&raw) else { panic!("the arguments parse") };
        seed(&a)
    };
    let bull = tool("1", 10.0, 3.0, "");
    let played = seeded(Job { tools: vec![bull], ..job() }).expect("a box stock plays");
    assert_eq!(played.inputs.ops[0].corner, Some(3.0));
    let xs: Vec<f64> = played.inputs.stock_facets.iter().flat_map(|t| [t.a.x, t.b.x, t.c.x]).collect();
    assert!(xs.iter().all(|x| *x == -40.0 || *x == 40.0), "{xs:?}");
    let mesh = Job { stock: r#""stock_source":"mesh","stock":{"file":"part.stl"}"#.to_owned(), ..job() };
    let why = seeded(mesh).expect_err("no box");
    assert!(why.contains("a mesh stock is not judged: the play seed plays a box stock only"), "{why}");
    let round = Job { stock: analytic("cylindrical", [-20.0, -20.0, -10.0, 20.0, 20.0, 0.0]), ..job() };
    let why = seeded(round).expect_err("no box");
    assert!(why.contains("the job's stock is a cylinder: the play seed plays a box stock only"), "{why}");
}

/// A copy of `camcraft-sim` in an empty folder, with `cli` beside it when given.
fn beside(cli: Option<&str>) -> (PathBuf, PathBuf) {
    let dir = fresh("bin");
    let name = format!("camcraft-sim{}", std::env::consts::EXE_SUFFIX);
    std::fs::copy(env!("CARGO_BIN_EXE_camcraft-sim"), dir.join(&name)).expect("copy");
    if let Some(script) = cli {
        let path = dir.join(format!("camcraft-cli{}", std::env::consts::EXE_SUFFIX));
        std::fs::write(&path, script).expect("cli");
        #[cfg(unix)]
        std::fs::set_permissions(&path, std::os::unix::fs::PermissionsExt::from_mode(0o755)).expect("mode");
    }
    (dir.join(name), fresh("temp"))
}

/// Run that copy on a project, with its temporary folders under `temp`.
fn project(exe: &Path, temp: &Path, more: &[&str]) -> (Option<i32>, String) {
    let file = nc(&program(""));
    let mut command = Command::new(exe);
    command
        .arg("check")
        .args([file.as_str(), "--job", "my job.camproj", "--dialect", "fanuc"])
        .args(more)
        .env("TMPDIR", temp)
        .env("TMP", temp);
    // A test that forks while `beside` writes a file holds it open until its own exec, and
    // Linux refuses to run such a file ("Text file busy"). It ends by itself: try again.
    let mut tries = 0;
    let o = loop {
        let o = command.output();
        let busy = match &o {
            Ok(o) => text(o).contains("Text file busy"),
            Err(e) => e.kind() == std::io::ErrorKind::ExecutableFileBusy,
        };
        tries += 1;
        if !busy || tries == 100 {
            break o.expect("spawn");
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    };
    assert_eq!(std::fs::read_dir(temp).expect("temp").count(), 0, "the temporary folder is removed: {}", text(&o));
    (o.status.code(), text(&o))
}

#[test]
fn a_project_without_camcraft_cli_beside_is_refused_with_the_path() {
    let (exe, temp) = beside(None);
    let (code, out) = project(&exe, &temp, &[]);
    assert_eq!(code, Some(1), "{out}");
    let cli = exe.with_file_name(format!("camcraft-cli{}", std::env::consts::EXE_SUFFIX));
    assert!(out.contains(&format!("camcraft-cli is not beside camcraft-sim: there is no {}", cli.display())), "{out}");
}

/// A stand-in CLI (a shell script): it records its arguments and copies a ready job to `-o`.
#[cfg(unix)]
#[test]
fn a_project_is_exported_by_the_cli_beside_and_its_failure_is_passed_on() {
    let dir = job().write();
    let log = fresh("log").join("args");
    let script = format!(
        "#!/bin/sh\nprintf '%s|' \"$@\" > '{}'\nwhile [ \"$1\" != -o ]; do shift; done\ncp -r '{dir}' \"$2\"\necho exported\n",
        log.display()
    );
    let (exe, temp) = beside(Some(&script));
    let (_, out) = project(&exe, &temp, &["--setup", "Op 1"]);
    assert!(out.contains("job: my job.camproj (G54 at setup X100.000") && out.contains("PASS        stock: "), "{out}");
    assert!(!out.contains("exported"), "the CLI's text is not part of the report: {out}");
    let args = std::fs::read_to_string(&log).expect("log");
    assert!(args.starts_with("sim-job|my job.camproj|--setup|Op 1|-o|"), "{args}");
    let (exe, temp) = beside(Some("#!/bin/sh\necho 'no setup named Nope' >&2\nexit 1\n"));
    let (code, out) = project(&exe, &temp, &[]);
    assert_eq!(code, Some(1), "{out}");
    assert!(out.contains("camcraft-cli sim-job failed") && out.contains("no setup named Nope"), "{out}");
}
