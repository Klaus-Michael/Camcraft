//! The quick tier's executor (#7764). The builds run first, alone. Then the whole-file steps of one
//! test root run as ONE process (one libtest filter for each step), and the test steps share the job
//! budget in at most `MAX_LANES` lanes. UI, isolated and other alone steps run after the queue, one at
//! a time with the whole budget. Each planned step keeps its own summary row and its own log.
//! Provenance: our own build law (AGENTS.md "Three gate tiers"); libtest's CLI (a test runs when its
//! name contains one of the filters); the Rayon docs (`RAYON_NUM_THREADS`).

use std::collections::{BTreeSet, HashMap, VecDeque};
use std::ffi::OsString;
use std::sync::atomic::{AtomicUsize, Ordering};

use crate::direct::Direct;
use crate::exec::{Done, Run, log_name, read_log};
use crate::plan::{Plan, Step};
use crate::roots::PREFIX;

#[path = "quick_split.rs"]
mod split_log;
pub use split_log::{Part, split};
use crate::{budget, build_stop, lanes};

/// `CAMCRAFT_GATE_QUICK_SERIAL=1` runs the quick plan one step at a time, as before #7764.
pub const SERIAL: &str = "CAMCRAFT_GATE_QUICK_SERIAL";
/// The most lanes of the quick queue (speed lab of #7764: four lanes gave the best wall time).
pub const MAX_LANES: usize = 4;

/// The Rayon threads of each queued step while the quick queue runs; 0 at all other times.
static RAYON: AtomicUsize = AtomicUsize::new(0);

/// True when this run uses the quick executor: the quick tier, not its batch fallback, not opted out.
pub fn applies(label: &str, lanes: bool, serial: bool) -> bool {
    label == "quick" && !lanes && !serial
}

/// The lanes of the quick queue and the jobs of each lane: lanes x jobs never exceeds `budget`.
pub fn lanes_for(budget: usize, queued: usize) -> (usize, usize) {
    let lanes = MAX_LANES.min(budget::lane_limit(budget)).min(queued).max(1);
    (lanes, budget::per_lane(budget, lanes))
}

/// The budget line at the start of a gate: `budget::header`, except for a run of the quick executor.
pub fn header(label: &str, budget: usize, lanes: bool) -> String {
    if !applies(label, lanes, std::env::var_os(SERIAL).is_some_and(|v| v == "1")) {
        return budget::header(budget, lanes);
    }
    let (most, jobs) = lanes_for(budget, MAX_LANES);
    format!("gate budget: {budget} job(s) ({} overrides); quick: builds and alone steps run one at a time with -j {budget}, the queue in at most {most} lane(s) x -j {jobs}", budget::ENV)
}

/// `env` with `RAYON_NUM_THREADS=n` added when `n` is given.
pub fn with_threads(mut env: Vec<(&'static str, String)>, n: Option<usize>) -> Vec<(&'static str, String)> {
    env.extend(n.map(|n| ("RAYON_NUM_THREADS", n.to_string())));
    env
}

fn threads() -> Option<usize> {
    match RAYON.load(Ordering::SeqCst) {
        0 => None,
        n => Some(n),
    }
}

/// The cargo env of a step: unchanged, except in a lane of the quick queue.
pub fn rayon(env: Vec<(&'static str, String)>) -> Vec<(&'static str, String)> {
    with_threads(env, threads())
}

/// A direct run: unchanged, except in a lane of the quick queue.
pub fn rayon_direct(mut d: Direct) -> Direct {
    d.env.extend(threads().map(|n| ("RAYON_NUM_THREADS".to_string(), OsString::from(n.to_string()))));
    d
}

/// Where a step of a quick plan runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Build,
    Queue,
    Alone,
}

fn package(s: &Step) -> Option<&str> {
    let end = s.args.iter().position(|a| a == "--").unwrap_or(s.args.len());
    s.args[..end].windows(2).find(|w| w[0] == "-p").map(|w| w[1].as_str())
}

/// The kind of each step. A test step shares the queue only when an earlier build step of this plan
/// built its package (it then compiles nothing), it is not `lanes::alone` (UI, clippy, the `ISOLATED`
/// time-sensitive targets, whole app or kernel crates), and it is not a release, known-fail, site or
/// in-process step.
pub fn kinds(steps: &[Step]) -> Vec<Kind> {
    let mut built: BTreeSet<&str> = BTreeSet::new();
    let mut out = Vec::with_capacity(steps.len());
    for s in steps {
        let pkg = package(s);
        if lanes::is_build(s) {
            built.extend(pkg);
            out.push(Kind::Build);
            continue;
        }
        let plain = s.args.first().is_some_and(|a| a == "test")
            && !s.args.iter().any(|a| a == "--release")
            && s.expect_fail.is_none()
            && s.site.is_none()
            && !s.internal;
        let queued = plain && !lanes::alone(s) && pkg.is_some_and(|p| built.contains(p));
        out.push(if queued { Kind::Queue } else { Kind::Alone });
    }
    out
}

/// One process for several whole-file steps of one test root.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Group {
    pub step: Step,
    /// (plan index, file stem) of each step that the group runs, in plan order.
    pub members: Vec<(usize, String)>,
}

/// A whole-file step of a rooted file: (crate dir, stem, root, args with `--test <root>`).
fn whole_file(s: &Step, roots: &HashMap<String, String>) -> Option<(String, String, Vec<String>)> {
    let split = s.args.iter().position(|a| a == "--")?;
    let (cargo, libtest) = (&s.args[..split], &s.args[split + 1..]);
    let tests: Vec<usize> = cargo.iter().enumerate().filter(|(_, a)| *a == "--test").map(|(i, _)| i).collect();
    let [t] = tests.as_slice() else { return None };
    let stem = cargo.get(t + 1)?;
    let root = roots.get(stem)?;
    let named = libtest.iter().any(|a| !a.starts_with('-'));
    let special = libtest.iter().any(|a| matches!(a.as_str(), "--exact" | "--ignored" | "--include-ignored" | "--skip"));
    if named || special || cargo.iter().any(|a| matches!(a.as_str(), "--lib" | "--bins" | "--doc")) {
        return None;
    }
    let mut args = s.args.clone();
    args[t + 1] = root.clone();
    Some((stem.clone(), root.clone(), args))
}

/// The stem-to-root map of a crate dir (`roots::map`).
pub type Roots<'a> = &'a dyn Fn(&str) -> Result<HashMap<String, String>, String>;
/// (args with `--test <root>`, label, (plan index, stem) of each member).
type Keyed = (Vec<String>, String, Vec<(usize, String)>);

/// Joins the whole-file steps of `queued` (plan indices) that run the same root with the same args
/// into one `Group` each; a root with one such step keeps it. Returns the groups (most steps first) and
/// the queued steps that run as planned. `roots` gives the stem-to-root map of a crate dir
/// (`roots::map`). A standalone `[[test]]` target is in no map, so it always runs alone in its process.
pub fn group(steps: &[Step], queued: &[usize], roots: Roots) -> Result<(Vec<Group>, Vec<usize>), String> {
    let mut maps: HashMap<String, HashMap<String, String>> = HashMap::new();
    let mut keyed: Vec<Keyed> = Vec::new();
    let mut single = Vec::new();
    for &i in queued {
        let s = &steps[i];
        let Some(d) = package(s).and_then(|p| p.strip_prefix("camcraft-")) else {
            single.push(i);
            continue;
        };
        if !maps.contains_key(d) {
            maps.insert(d.to_string(), roots(d)?);
        }
        let Some((stem, root, args)) = maps.get(d).and_then(|m| whole_file(s, m)) else {
            single.push(i);
            continue;
        };
        match keyed.iter_mut().find(|(a, _, _)| *a == args) {
            Some(k) => k.2.push((i, stem)),
            None => keyed.push((args, format!("{d} root {root}"), vec![(i, stem)])),
        }
    }
    let mut groups = Vec::new();
    for (args, label, members) in keyed {
        if members.len() < 2 {
            single.extend(members.iter().map(|m| m.0));
            continue;
        }
        let mut args = args;
        args.extend(members.iter().map(|(_, stem)| format!("{PREFIX}{stem}::")));
        let d = label.split(' ').next().unwrap_or("").to_string();
        let name = format!("{label} ({} steps in one process)", members.len());
        groups.push(Group { step: Step::new(name, &[], &d).with(&args), members });
    }
    groups.sort_by_key(|g| std::cmp::Reverse(g.members.len())); // stable: ties keep plan order
    single.sort_unstable();
    Ok((groups, single))
}

impl Run {
    /// Runs a quick plan with the quick executor; `false` (nothing run) when it does not apply.
    pub(crate) fn run_quick(&mut self, plan: &Plan) -> Result<bool, String> {
        if !applies(&self.label, self.lanes, std::env::var_os(SERIAL).is_some_and(|v| v == "1")) {
            return Ok(false);
        }
        let steps = &plan.steps;
        let kinds = kinds(steps);
        let of = |k: Kind| -> Vec<usize> { (0..steps.len()).filter(|&i| kinds[i] == k).collect() };
        let (builds, queued, alone) = (of(Kind::Build), of(Kind::Queue), of(Kind::Alone));
        let root = self.root.clone();
        let (groups, single) = group(steps, &queued, &|d| crate::roots::map(&root, d))?;
        let joined: usize = groups.iter().map(|g| g.members.len()).sum();
        println!(
            "quick grouping: {joined} step(s) of {} test root(s) run as {} process(es), one libtest filter for each step; {} other queued step(s) and {} alone step(s) run as planned",
            groups.len(), groups.len(), single.len(), alone.len()
        );
        let mut rows: Vec<(usize, Done)> = Vec::new();
        let mut stop: Option<usize> = None;
        for &i in &builds {
            if self.check(&format!("before {}", steps[i].name)) {
                break;
            }
            println!("-- build alone x -j {}", self.budget);
            let mut d = Self::execute(&self.root, &self.log_dir, self.dry, i + 1, &steps[i], self.budget, &self.built)?;
            self.built.extend(d.built.take());
            let failed = !d.ok;
            rows.push((i, d));
            if failed && build_stop::stops(&steps[i].name) {
                stop = Some(i);
                break;
            }
        }
        let runs = |i: usize| stop.is_none_or(|k| i < k);
        if self.void.is_none() {
            self.queue_part(steps, &groups, &single, &runs, &mut rows)?;
        }
        for &i in alone.iter().filter(|&&i| runs(i)) {
            if self.void.is_some() || self.check(&format!("before {}", steps[i].name)) {
                break;
            }
            println!("-- alone x -j {}", self.budget);
            rows.push((i, Self::execute(&self.root, &self.log_dir, self.dry, i + 1, &steps[i], self.budget, &self.built)?));
        }
        if let Some(k) = stop.filter(|_| self.void.is_none()) {
            let note = build_stop::not_run_note(&steps[k].name);
            for (i, s) in steps.iter().enumerate().skip(k + 1) {
                build_stop::write_not_run(&self.log_dir, i + 1, &[(s.name.clone(), note.clone())])?;
                self.not_run.push((s.name.clone(), note.clone()));
            }
        }
        rows.sort_by_key(|(i, _)| *i);
        self.done.extend(rows.into_iter().map(|(_, d)| d));
        Ok(true)
    }

    /// Runs the groups and the other queued steps in the lanes (`queue::drain`), then gives each
    /// planned step of a group its row and log.
    fn queue_part(&mut self, steps: &[Step], groups: &[Group], single: &[usize], runs: &dyn Fn(usize) -> bool, rows: &mut Vec<(usize, Done)>) -> Result<(), String> {
        let mut all = steps.to_vec();
        let mut queue: Vec<usize> = Vec::new();
        let mut owned: HashMap<usize, &Group> = HashMap::new();
        let mut loose: Vec<usize> = Vec::new();
        for g in groups {
            if g.members.iter().all(|m| runs(m.0)) {
                owned.insert(all.len(), g);
                queue.push(all.len());
                all.push(g.step.clone());
            } else {
                loose.extend(g.members.iter().map(|m| m.0).filter(|&i| runs(i)));
            }
        }
        loose.extend(single.iter().copied().filter(|&i| runs(i)));
        loose.sort_unstable();
        queue.extend(loose);
        if queue.is_empty() {
            return Ok(());
        }
        let (lanes, jobs) = lanes_for(self.budget, queue.len());
        println!("-- quick queue: {} process(es) in {lanes} lane(s) x -j {jobs} (RAYON_NUM_THREADS={jobs}), each lane takes the next one when it finishes", queue.len());
        RAYON.store(jobs, Ordering::SeqCst);
        let done = self.drain(&all, &queue, lanes, jobs);
        RAYON.store(0, Ordering::SeqCst);
        let mut by_name: HashMap<&str, VecDeque<usize>> = HashMap::new();
        for &i in &queue {
            by_name.entry(all[i].name.as_str()).or_default().push_back(i);
        }
        for d in done? {
            let Some(i) = by_name.get_mut(d.name.as_str()).and_then(VecDeque::pop_front) else { continue };
            match owned.get(&i) {
                Some(g) => self.expand(steps, i + 1, g, d, rows)?,
                None => rows.push((i, d)),
            }
        }
        Ok(())
    }

    /// The rows and logs of the planned steps of group `g`, from the group's run `d` (log number `n`).
    fn expand(&self, steps: &[Step], n: usize, g: &Group, d: Done, rows: &mut Vec<(usize, Done)>) -> Result<(), String> {
        let file = log_name(n, &g.step.name);
        let stems: Vec<String> = g.members.iter().map(|m| m.1.clone()).collect();
        let head = format!("grouped: this step ran in one process with {} step(s) of its test root; whole output: {file}", stems.len());
        let parts = if self.dry {
            stems.iter().map(|_| Part { ok: true, stall: false, code: 0, text: String::new() }).collect()
        } else {
            let text = std::fs::read_to_string(self.log_dir.join(&file)).unwrap_or_default();
            split(&text, i32::from(!d.ok), d.stall, &head, &stems)
        };
        for ((i, _), p) in g.members.iter().zip(parts) {
            let s = &steps[*i];
            let note = if self.dry {
                "dry run".to_string()
            } else if p.stall || (!p.ok && p.text.contains("error: gate group:")) {
                d.note.clone()
            } else {
                read_log(&p.text, p.code)?
            };
            if !self.dry {
                let log = self.log_dir.join(log_name(i + 1, &s.name));
                std::fs::write(&log, &p.text).map_err(|e| format!("write {}: {e}", log.display()))?;
            }
            println!("[{:02}] {}  (in {file})", i + 1, s.name);
            println!("     {} in {}s {note}", crate::exec::gpu_report::report_row(p.ok, p.stall, &note), d.secs);
            rows.push((*i, Done { name: s.name.clone(), ok: p.ok, stall: p.stall, secs: d.secs, note, built: None }));
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "quick_run_tests.rs"]
mod tests;
