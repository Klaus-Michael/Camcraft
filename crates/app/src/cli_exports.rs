//! The export lanes of `camcraft-cli`: `sim-job` (#2588) and
//! `export-agie-inspection` load a project and write files through their tool.
//! Provenance: our own command line over `crate::sim_job` and the Agie export.

use serde_json::{Map, Value, json};
use std::path::PathBuf;

use crate::cli::report;
use crate::script;

pub(crate) const SIM_JOB_USAGE: &str = "\
camcraft-cli sim-job <job.cc> [--setup <name>] -o <directory>

    write the sim job of one setup: part, stock, workholding, tools and the
    planned toolpaths as a camcraft.sim-bundle.v1 directory. Toolpaths must
    be generated and current.

ARGUMENTS:
    <job.cc>                the project (.cc or .camproj)

OPTIONS:
    -o, --out <directory>   the directory to write: new or empty
    --setup <name>          the setup; needed when the project has several
    -h, --help              print this usage and exit 0

Exit: 0 stood, 1 refused, 2 usage.
";

pub(crate) fn sim_job(args: &[String]) -> i32 {
    let mut project: Option<PathBuf> = None;
    let mut out: Option<&String> = None;
    let mut setup: Option<&String> = None;
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "-o" | "--out" => {
                let Some(p) = it.next() else {
                    eprintln!("camcraft-cli: {a} needs a path");
                    return 2;
                };
                out = Some(p);
            }
            "--setup" => {
                let Some(name) = it.next() else {
                    eprintln!("camcraft-cli: --setup needs a name");
                    return 2;
                };
                setup = Some(name);
            }
            other if other.starts_with('-') => {
                eprintln!("camcraft-cli: unknown option {other:?} (try help)");
                return 2;
            }
            other => {
                if project.is_some() {
                    eprintln!("camcraft-cli: sim-job takes one project (extra: {other:?})");
                    return 2;
                }
                project = Some(PathBuf::from(other));
            }
        }
    }
    let (Some(project), Some(out)) = (project, out) else {
        eprintln!("camcraft-cli: sim-job needs a project and -o <directory>");
        return 2;
    };
    if !crate::project::extension::is_project_path(&project) {
        eprintln!("camcraft-cli: {} is not a .cc or .camproj project", project.display());
        return 2;
    }
    let mut call = Map::new();
    call.insert("directory".to_owned(), json!(out));
    if let Some(name) = setup {
        call.insert("setup".to_owned(), json!(name));
    }
    let source = format!(
        "cam.load({});\ncam.call(\"export_sim_job\", {})",
        json!(project.display().to_string()),
        Value::Object(call)
    );
    report(&script::run(&source), true)
}

pub(crate) fn agie_inspection(args: &[String]) -> i32 {
    let [project, operation, directory] = args else {
        eprintln!("Use export-agie-inspection <job.cc> <operation> <new-directory>");
        return 2;
    };
    let call = json!({"operation":operation, "directory":directory});
    let source = format!("cam.load({});\ncam.call(\"export_agie_inspection\", {call})", json!(project));
    report(&script::run(&source), true)
}
