//! `cargo xtask`: the workspace's process tooling, one implementation for Windows, macOS and Linux -
//! the gate tiers (`gate quick|batch|release|test`), the decision collection (`decisions`), the icon
//! rasteriser (`icons`, #661), the Windows portable zip (`package`) and the release cut (`release`).
//! Provenance: our own build and process law (AGENTS.md "Three gate tiers", "Test the change",
//! release step 2), replacing the scripts/gate.*, collect-decisions.* and release.ps1 twins (#748, #749).

mod artifacts;
#[cfg(test)]
mod artifacts_tests;
#[cfg(test)]
mod asset_tests;
mod assets;
mod boundary;
mod braces;
mod budget;
mod build_stop;
mod cache_probe;
#[cfg(test)]
mod cache_probe_tests;
#[cfg(test)]
mod build_stop_tests;
#[cfg(test)]
mod budget_tests;
mod catalog;
mod catalog_media;
mod catalog_pdf;
#[cfg(test)]
mod catalog_tests;
mod cut_times;
#[cfg(test)]
mod cut_times_tests;
mod checkout;
#[cfg(test)]
mod checkout_tests;
mod contributors;
mod cut_runners;
#[cfg(test)]
mod cut_runners_tests;
mod decisions;
mod direct;
#[cfg(test)]
mod direct_tests;
mod docs_images;
mod roots;
#[cfg(test)]
mod roots_tests;
#[cfg(test)]
mod directory_tests;
mod example_suites;
#[cfg(test)]
mod example_suites_tests;
mod exec;
mod exit_status;
mod fixture_inputs;
mod gate_args;
mod heavy;
mod heavy_covers;
#[cfg(test)]
mod heavy_covers_tests;
mod heavy_files;
#[cfg(test)]
mod heavy_files_tests;
#[cfg(test)]
mod heavy_gate_map_tests;
mod lanes;
mod light;
#[cfg(test)]
mod light_tests;
#[cfg(test)]
mod gate_maps_tests;
#[cfg(test)]
mod heavy_plan_tests;
#[cfg(test)]
mod heavy_tests;
mod icon_font;
mod icons;
mod json;
mod known_fail;
mod known_fail_scan;
#[cfg(test)]
mod known_fail_tests;
#[cfg(test)]
mod icons_tests;
mod lane_split;
#[cfg(test)]
mod lane_split_tests;
#[cfg(test)]
mod lanes_tests;
mod logo;
#[cfg(test)]
mod logo_tests;
mod merge_delta;
mod merge_plan;
#[cfg(test)]
mod merge_plan_det_tests;
mod merge_plan_git;
mod merge_plan_out;
#[cfg(test)]
mod merge_plan_tests;
mod merge_review;
mod merge_trial;
mod package;
#[cfg(test)]
mod ownership_contract_tests;
mod path_mods;
mod plan;
mod process_bump;
mod queue;
mod reviewed_heads;
mod reviewed_heads_graphql;
#[cfg(test)]
mod reviewed_heads_tests;
#[cfg(test)]
mod process_bump_tests;
mod quick;
mod release;
mod release_bump;
mod release_notes;
mod release_notes_fmt;
mod release_notes_range;
#[cfg(test)]
mod release_notes_tests;
mod release_pack;
#[cfg(test)]
mod release_tests;
mod scan;
mod seed;
#[cfg(test)]
mod seed_tests;
mod select;
mod shard;
mod shard_run;
#[cfg(test)]
mod shard_run_tests;
#[cfg(test)]
mod shard_tests;
#[cfg(test)]
mod select_tests;
mod single;
mod site_step;
#[cfg(test)]
mod site_step_tests;
mod stale_base;
#[cfg(test)]
mod stale_base_tests;
#[cfg(test)]
mod step_tests;
mod suites;
mod ui_readers;
#[cfg(test)]
mod ui_readers_tests;
mod unit_env;
mod unit_sweep;
#[cfg(test)]
mod unit_sweep_tests;
#[cfg(test)]
mod tests;
mod verdict;
mod watchdog;
#[cfg(test)]
mod watchdog_tests;
#[cfg(test)]
mod verdict_tests;
#[cfg(test)]
mod package_paths_tests;
#[cfg(all(test, unix))]
mod cut_scripts_tests;

use std::path::{Path, PathBuf};
use std::process::ExitCode;

pub use gate_args::{parse_gate, GateArgs};

pub(crate) const USAGE: &str = "\
usage:
  cargo xtask gate quick [--base main] [--heavy]   tests the diff touches (test fns where it can), then clippy -D warnings for the crates it touches; the site tests when a site_step::INPUTS path changed
  cargo xtask gate batch                           per-crate debug prebuilds, then parallel lanes for each test target minus SLOW_BINARIES, ui, clippy, site tests (#1941, #2727, #4133)
  cargo xtask gate light                           the light twins of the heavy tests, in release (#2569): a tool, no condition (#6194)
  cargo xtask gate heavy [--base main]             the release --ignored heavy lanes the diff reaches, also through crate dependencies (#2568)
      gate heavy: --covers <PR>:<head sha> [--covers ...]   a wave's trial tree: refuse a head that is not an ancestor of HEAD,
                                                   print the heads and HEAD^{tree}, write covers.txt to the logs (#3460)
  cargo xtask gate release [--no-snapshots]        everything, plus the --ignored heavy lanes (one step per binary) and the ui snapshot lane
                                                   site tests (python, zola, node): a missing tool is SKIP in quick/batch, FAIL in release (#4133)
                                                   (--no-snapshots: not the Windows-made pixel goldens - cut.yml on Linux, #1413)
  cargo xtask gate test <filter> [--crate c] [--binary b] [--exact]   exactly the matching test(s)
      any gate (not test): --only <step> [--only <step>...]   run only the steps whose name starts with <step> (kernel, clippy, ui, site tests)
      any gate (not test): --failed <gate-logs/run>           run only the steps that failed in that earlier run (#1702)
      any gate: --dry-run (or --plan) prints the plan without running it. Logs: gate-logs/<tier>-<timestamp>/.
  cargo xtask gate batch|release --lane N/M        lane N of M of that tier plan: each step is in exactly one lane; a
                                                   batch lane builds only its own crates, and a release lane keeps the
                                                   two whole-workspace builds; writes lane-result.tsv (#2908, #5153)
  cargo xtask gate-verdict <dir>...                one verdict from the lane records under the dirs: lanes, runners, times, red steps (#2908)
  cargo xtask cut-runners [--max N]                the CUT_GATE_RUNNERS value on stdin: one line for each lane, or a
                                                   refusal of a runner that is not the cut or post-merge runner (#5153)
  cargo xtask icons [--check | --sheet <out.png> [--px N] [--zoom N]]
                                                   rasterise assets/ui/svg/*.svg to the 32 px PNGs (#661), check
                                                   them against their masters, or draw a 16 px contact sheet
  cargo xtask logo [--check]                       generate assets/logo/icons/ (PNG sizes, camcraft.ico) from the logotype (#1459)
  cargo xtask decisions --version X.Y.Z            gather docs/decisions/*.md into RECOMMENDED.md
  cargo xtask release-notes --version X.Y.Z [--from <ref>] [--to <ref>] [--repo <owner/repo>] [--cut-list <N,M>] [--dry-run]
                                                   write RELEASE_NOTES.md, CHANGELOG.md rows, and known issues via gh (#5346)
  cargo xtask contributors                        refresh the offline contributor manifest from public GitHub logins
  cargo xtask release --version X.Y.Z --no-tag [--title T] [--skip-gate] [--skip-build] [--installer] [--dry-run]
                                                   the release cut on release/vX.Y.Z (scripts/release.ps1's phases)
  cargo xtask merge-plan <PR>... | --label <name> [--json] [--check] | --delta <PR> --reviewed <sha> | --reviewed-heads [<PR>]
                                                   the merge order of open PRs (waves, refresh only at merge time)
                                                   or the delta class of a PR since a reviewed head (#1221)
  cargo xtask cut-times [--file PATH] [--threshold 3h] start|end <step> | table | report
                                                    the time of each cut step: record start and end,
                                                    print the table for the release PR body, name the
                                                    slow steps when the cut passes the threshold (#5347)
  cargo xtask process-bump                         PROCESS_VERSION + 1, the one writer of that file (#1153)
  cargo xtask boundary [--list] [--lower]          the front-end bypass counts against xtask/boundary-baseline.txt: fail on a rise (#6886)
  cargo xtask package [--version X.Y.Z] [--out dist] [--bin-dir target/release] [--dry-run]
                                                   stage the Windows portable tree and write camcraft-<ver>-win-x64.zip
                                                   (no bump/commit/build; version defaults to post.exe --version;
                                                   reports version/stage/zip to $GITHUB_OUTPUT when set)
  cargo xtask docs-images [--check]                render all User Guide PNGs off-screen or verify site/static/images/guide/ (#1902)
  cargo xtask catalog [--case <family/case>] [--check] [--screenshots] [--pdf]
                                                   rebuild/verify example catalog cases, render screenshots onto an
                                                   images-only branch, or build per-case PDFs (#2393)";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(code) => ExitCode::from(u8::try_from(code).unwrap_or(1)),
        Err(e) => {
            eprintln!("xtask: {e}");
            ExitCode::from(2)
        }
    }
}

/// The workspace root: the parent of xtask/ (CARGO_MANIFEST_DIR at run time under `cargo xtask`, else
/// where this binary was built from).
fn root() -> PathBuf {
    let manifest = std::env::var_os("CARGO_MANIFEST_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")));
    manifest.parent().map(Path::to_path_buf).unwrap_or(manifest)
}

fn run(args: &[String]) -> Result<i32, String> {
    match args.first().map(String::as_str) {
        Some("gate") => gate(&root(), &parse_gate(&args[1..])?),
        Some("decisions") => decisions::run(&root(), &args[1..]),
        Some("boundary") => boundary::run(&root(), &args[1..]),
        Some("contributors") => contributors::run(&root(), &args[1..]),
        Some("icons") => icons::run(&root(), &args[1..]),
        Some("logo") => logo::run(&root(), &args[1..]),
        Some("docs-images") => docs_images::run(&root(), &args[1..]),
        Some("catalog") => catalog::run(&root(), &args[1..]),
        Some("cut-times") => cut_times::run(&root(), &args[1..]),
        Some("gate-verdict") => verdict::run(&args[1..]),
        Some("cut-runners") => cut_runners::run(&args[1..]),
        Some("merge-plan") => merge_plan_git::run(&root(), &args[1..]),
        Some("process-bump") => process_bump::run(&root(), &args[1..]),
        Some("package") => {
            let a = package::parse(&args[1..]).map_err(|e| format!("{e}\n{USAGE}"))?;
            Ok(package::run(&root(), &a))
        }
        Some("release-notes") => release_notes::run(&root(), &args[1..]),
        Some("release") => {
            let a = release::parse(&args[1..]).map_err(|e| format!("{e}\n{USAGE}"))?;
            Ok(release::release(&root(), a))
        }
        Some("-h" | "--help" | "help") | None => {
            println!("{USAGE}");
            Ok(0)
        }
        Some(other) => Err(format!("unknown task '{other}'\n{USAGE}")),
    }
}

fn gate(root: &Path, g: &GateArgs) -> Result<i32, String> {
    let failed = match &g.failed {
        Some(dir) => Some(select::failed_in_dir(Path::new(dir))?),
        None => None,
    };
    let mut run = exec::Run::new(root, &g.tier, g.dry)?;
    seed::before_gate(root, g.dry);
    if let Some(name) = &g.filter {
        let f = single::Filter {
            name,
            krate: g.krate.as_deref(),
            binary: g.binary.as_deref(),
            exact: g.exact,
        };
        match single::plan(root, &f) {
            Ok(p) => run.plan(&p)?,
            Err(e) => {
                println!("{e}");
                return Ok(1);
            }
        }
        return Ok(run.summary());
    }
    let mut trial = None;
    let plan = match g.tier.as_str() {
        "heavy" => {
            if !g.covers.is_empty() {
                let t = heavy_covers::check(root, &g.covers, &g.base)?;
                heavy_covers::header(&t).iter().for_each(|l| println!("{l}"));
                trial = Some(t);
            }
            let (_, changed, _) = changed_since(root, &g.base)?;
            println!("changed since {}: {} file(s)", g.base, changed.len());
            heavy::plan(root, &changed)?
        }
        "quick" => {
            let (mb, changed, untracked) = changed_since(root, &g.base)?;
            let short: String = mb.chars().take(7).collect();
            println!(
                "changed since {} ({short}): {} file(s)",
                g.base,
                changed.len()
            );
            let hunks = |f: &str| -> Vec<String> {
                exec::git(root, &["diff", "-U0", &mb, "--", f])
                    .map(|s| {
                        s.lines()
                            .filter(|l| l.starts_with("@@ "))
                            .map(String::from)
                            .collect()
                    })
                    .unwrap_or_default()
            };
            let before = |f: &str| exec::git(root, &["show", &format!("{mb}:{f}")]).ok();
            let diff = quick::Diff {
                changed: &changed,
                untracked: &untracked,
                hunks: &hunks,
                before: &before,
            };
            match quick::plan(root, &diff, g.heavy)? {
                quick::Quick::Plan(p) => p,
                quick::Quick::Batch(f) => {
                    println!("shared crate / workspace touched ({f}): quick falls back to batch");
                    run.lanes = true;
                    boundary::with(plan::batch(root))
                }
            }
        }
        "light" => match light::plan(root) {
            Ok(p) => p,
            Err(e) => {
                println!("{e}");
                return Ok(1);
            }
        },
        _ => tier_plan(root, g),
    };
    let plan = match g.lane {
        Some(lane) => lane_split::apply(plan, lane)?,
        None => plan,
    };
    let planned = plan.steps.len();
    let plan = select::apply(plan, &g.only, failed.as_deref())?;
    if g.tier == "release" {
        match known_fail::check_issues(root, g.dry) {
            Ok(notes) => notes.iter().for_each(|n| println!("{n}")),
            Err(e) => {
                println!("{e}");
                return Ok(1);
            }
        }
    }
    run.plan(&plan)?;
    if let Some(lane) = g.lane {
        verdict::record(&run, lane, planned);
    }
    let covers = match &trial {
        Some(t) => heavy_covers::write(&run, t, plan.steps.len())?,
        None => Vec::new(),
    };
    let code = run.summary();
    covers.iter().for_each(|l| println!("  {l}"));
    Ok(code)
}

/// The merge base of HEAD with `base`, the files changed since it (untracked ones included, sorted) and
/// the untracked files: the diff that the quick and the heavy tier plan from.
fn changed_since(root: &Path, base: &str) -> Result<(String, Vec<String>, Vec<String>), String> {
    let mb = exec::git(root, &["merge-base", base, "HEAD"])
        .map(|s| s.trim().to_string())
        .ok()
        .filter(|s| !s.is_empty())
        .ok_or_else(|| format!("no merge base with '{base}'"))?;
    stale_base::warnings(root, base).iter().for_each(|w| println!("{w}"));
    let lines = |s: String| -> Vec<String> {
        s.lines()
            .filter(|l| !l.is_empty())
            .map(|l| l.replace('\\', "/"))
            .collect()
    };
    let untracked = lines(exec::git(
        root,
        &["ls-files", "--others", "--exclude-standard"],
    )?);
    let mut changed = lines(exec::git(root, &["diff", "--name-only", &mb])?);
    changed.extend(untracked.iter().cloned());
    Ok((mb, plan::ps_sorted(changed), untracked))
}

/// The plan of a non-quick tier, pure (no cargo, no git): `gate()` runs exactly this, so the
/// `--no-snapshots` wiring is pinned by `tests::gate_no_snapshots_reaches_the_release_plan`.
pub(crate) fn tier_plan(root: &Path, g: &GateArgs) -> plan::Plan {
    match g.tier.as_str() {
        "batch" => plan::batch(root),
        _ => plan::release_with(root, !g.no_snapshots),
    }
}
