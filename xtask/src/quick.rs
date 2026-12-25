//! The quick tier's plan: from the files a diff touches to the test fns and suites that cover them.
//! Provenance: our own build law (AGENTS.md "Three gate tiers", "Test the change"), ported from
//! scripts/gate.ps1 (#748): changed #[test] fns run --exact, a changed src module runs the suites whose
//! Gate map names it, shared test code runs the crate's suites, shared crates / the manifest -> batch.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use regex::escape;

use crate::assets;
use crate::path_mods;
use crate::plan::{ALL_CRATES, J, Plan, SHARED, Step, T, clippy_for, pkg, ps_cmp, ps_sorted};
use crate::scan::{self, re};
use crate::suites;

#[path = "quick_describe.rs"]
mod describe;
#[path = "quick_subs.rs"] mod subs;
#[path = "quick_app_rules.rs"] mod app_rules; // #8915
#[path = "quick_run.rs"] pub(crate) mod run; // #7764: the quick executor

use describe::{by_fn, describe};

/// What quick does with a diff.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Quick {
    /// A shared crate or the workspace manifest changed (the first such file): run batch instead.
    Batch(String),
    Plan(Plan),
}

/// The diff, as quick reads it.
pub struct Diff<'a> {
    /// Changed and untracked files, `/`-separated, relative to the root.
    pub changed: &'a [String],
    pub untracked: &'a [String],
    /// The `@@ ` hunk headers of one file's zero-context diff against the merge base.
    pub hunks: &'a dyn Fn(&str) -> Vec<String>,
    /// Source at the merge base; an unavailable preimage requires conservative suite selection.
    pub before: &'a dyn Fn(&str) -> Option<String>,
}

#[derive(Default)]
struct Picks {
    whole: BTreeSet<String>,
    why: BTreeMap<String, String>,
    fns: BTreeSet<(String, String)>,
    ign: BTreeSet<(String, String)>,
    libs: BTreeSet<String>,
    mods: Vec<(String, String, String)>,
    /// (suite key, submodule path): a submodule changed outside its test fns (#3706).
    subs: BTreeSet<(String, String)>,
}

pub fn plan(root: &Path, diff: &Diff, heavy: bool) -> Result<Quick, String> {
    let manifest = re(r"(?i)^(Cargo\.(toml|lock)$|\.cargo/|rust-toolchain)")?;
    let shared_crate = re(&format!("(?i)^crates/({})/", SHARED.join("|")))?;
    if let Some(f) = diff
        .changed
        .iter()
        .find(|f| manifest.is_match(f) || shared_crate.is_match(f))
    {
        return Ok(Quick::Batch(f.clone()));
    }
    let mut p = Picks::default();
    let mut plan = Plan::default();
    let in_crate = re(r"(?i)^crates/([^/]+)/(.+)$")?;
    let suite_file = re(r"(?i)^tests/([^/]+?)(?:\.rs$|/)")?;
    let src_file = re(r"(?i)^src/([^/]+?)(\.rs)?(/([^/]+?)(\.rs)?(/.*)?)?$")?;
    let hunk_re = re(r"^@@ -(\d+)(?:,(\d+))? \+(\d+)(?:,(\d+))? @@")?;
    let xtask = diff
        .changed
        .iter()
        .any(|f| f.starts_with("xtask/") || f == "AGENTS.md" || f.starts_with("docs/process/"));
    for f in diff.changed {
        let Some(c) = in_crate.captures(f) else { continue };
        let (d, rest) = (c[1].to_string(), c[2].to_string());
        if !ALL_CRATES.contains(&d.as_str()) {
            continue;
        }
        let abs = root.join(f);
        // #7004: a test file that joins or leaves a test root is the change, not each file of the crate.
        if rest.starts_with("tests/roots/")
            && let (Some(before), Ok(after)) = ((diff.before)(f), std::fs::read_to_string(&abs))
            && let Some(moved) = crate::roots::member_change(&before, &after)
        {
            for stem in moved.iter().filter(|s| suites::entry(root, &d, s).is_file()) {
                let key = format!("{d}:{stem}");
                p.whole.insert(key.clone());
                p.why.insert(key, format!("moved in {rest}"));
            }
            continue;
        }
        if rest.starts_with("tests/")
            && rest.ends_with(".rs")
            && rest.matches('/').count() == 1
            && !abs.is_file()
        {
            continue; // deleted flat suite: Cargo no longer has this target
        }
        if let Some(t) = suite_file
            .captures(&rest)
            .filter(|t| suites::entry(root, &d, &t[1]).is_file())
        {
            let key = format!("{d}:{}", &t[1]);
            if !abs.is_file() {
                p.whole.insert(key.clone());
                p.why.insert(key, "suite module deleted".into());
                continue;
            }
            if diff.untracked.iter().any(|u| u.eq_ignore_ascii_case(f)) {
                p.whole.insert(key.clone());
                p.why.insert(key, "new suite".into());
                continue;
            }
            let sources = suites::sources(&suites::entry(root, &d, &t[1]))?;
            let source = sources.iter().find(|s| s.path == abs);
            let all = match source {
                Some(s) if s.precise => suites::test_fns(s)?,
                _ => Vec::new(),
            };
            let before_text = (diff.before)(f);
            let before = before_text.as_deref().map(scan::test_fns).transpose()?;
            let mut outside = source.is_none_or(|s| !s.precise) || before.is_none();
            for hk in (diff.hunks)(f) {
                let Some(h) = hunk_re.captures(&hk) else {
                    continue;
                };
                let old_start: usize = h[1].parse().unwrap_or(0);
                let old_count: usize = h.get(2).and_then(|m| m.as_str().parse().ok()).unwrap_or(1);
                let s: usize = h[3].parse().unwrap_or(0);
                let c: usize = h.get(4).and_then(|m| m.as_str().parse().ok()).unwrap_or(1);
                let e = s.max(s.saturating_add(c).saturating_sub(1));
                let lo = s.max(1);
                let hit: Vec<_> = all.iter().filter(|t| t.start <= e && t.end >= lo).collect();
                if c == 0
                    || (lo..=e).any(|line| !all.iter().any(|t| t.start <= line && t.end >= line))
                    || before.as_ref().is_some_and(|tests| {
                        (old_start..old_start.saturating_add(old_count))
                            .any(|line| !tests.iter().any(|t| t.start <= line && t.end >= line))
                    })
                {
                    outside = true;
                }
                for t in hit {
                    let set = if t.ignored { &mut p.ign } else { &mut p.fns };
                    set.insert((key.clone(), t.name.clone()));
                }
            }
            if outside && let Some(m) = subs::filter(source, before_text.as_deref())? {
                p.subs.insert((key, m));
            } else if outside {
                p.whole.insert(key.clone());
                p.why
                    .insert(key, "suite changed outside its test fns".into());
            }
        } else if rest.to_ascii_lowercase().starts_with("tests/")
            || rest.eq_ignore_ascii_case("Cargo.toml")
            || rest.eq_ignore_ascii_case("build.rs")
        {
            for b in scan::binaries(root, &d) {
                let key = format!("{d}:{b}");
                p.whole.insert(key.clone());
                p.why.insert(key, format!("shared test input {rest}"));
            }
            p.libs.insert(d);
        } else if src_file.is_match(&rest) {
            p.libs.insert(d.clone());
            p.mods.extend(src_modules(root, &d, &rest)?);
        }
    }
    p.mods.sort_by(|a, b| {
        ps_cmp(&a.0, &b.0)
            .then_with(|| ps_cmp(&a.1, &b.1))
            .then_with(|| ps_cmp(&a.2, &b.2))
    });
    p.mods.dedup();
    map_modules(root, &mut p, &mut plan.notes)?;
    let unmapped = map_assets(root, diff.changed, &mut p)?;
    app_rules::map(root, diff.changed, &mut p);
    crate::example_suites::map(root, diff.changed, &mut p.whole, &mut p.why);
    crate::fixture_inputs::map(root, diff.changed, &mut p.libs, &mut p.whole, &mut p.why)?;
    subs::settle(&mut p);
    describe(&p, heavy, xtask, &unmapped, &mut plan.notes);
    plan.steps = steps(p, heavy, xtask);
    crate::ui_readers::add(root, &mut plan, diff.changed);
    if plan.steps.iter().any(|s| s.args.first().is_some_and(|a| a == "clippy")) {
        plan.notes.push(
            "clippy: -D warnings for the crates the diff touches, so a green quick record covers them (#7702)".into(),
        );
    }
    if let Some(f) = crate::site_step::touched(diff.changed) {
        plan.notes.push(format!("site tests: {f} is an input of site/tests (site_step::INPUTS); a missing tool is a SKIP row"));
        plan.steps.push(crate::site_step::step(crate::site_step::Missing::Skip));
    }
    crate::boundary::add(&mut plan, diff.changed);
    Ok(Quick::Plan(plan))
}

/// The `(crate, module, submodule)` names of a changed `src/` file of crate `d` (`rest` is the path
/// under the crate dir): the file's own top module and submodule, and (#1021) the parent module that
/// includes it by `#[path]`. Empty for the crate roots (`src/lib.rs`, `src/main.rs`, `src/bin/..`).
pub fn src_modules(root: &Path, d: &str, rest: &str) -> Result<Vec<(String, String, String)>, String> {
    let src_file = re(r"(?i)^src/([^/]+?)(\.rs)?(/([^/]+?)(\.rs)?(/.*)?)?$")?;
    let Some(s) = src_file.captures(rest) else { return Ok(Vec::new()) };
    let mut out = Vec::new();
    let m = s[1].to_string();
    let sub = match s.get(4).map(|x| x.as_str()) {
        Some(x) if x != "mod" && x != "tests" => x.to_string(),
        _ => String::new(),
    };
    // #1021: a `#[path]`-included file is also its parent's submodule; both names are
    // mapped (a union), so resolving the includer can only ever add suites.
    if let Some((pm, ps)) = path_mods::included_as(root, d, rest)?
        && (pm.as_str(), ps.as_str()) != (m.as_str(), sub.as_str())
    {
        out.push((d.to_string(), pm, ps));
    }
    if !["lib", "main", "bin"].contains(&m.as_str()) {
        out.push((d.to_string(), m, sub));
    }
    Ok(out)
}

/// The Gate map text of each integration binary of each crate: `(crate, binary, text)`.
pub fn gate_maps(root: &Path) -> Result<Vec<(String, String, String)>, String> {
    let mut maps: Vec<(String, String, String)> = Vec::new();
    for d in ALL_CRATES {
        for b in scan::binaries(root, d) {
            let mut gm = String::new();
            for source in suites::sources(&suites::entry(root, d, &b))? {
                gm.push_str(&scan::gate_map(&scan::read(&source.path))?);
                gm.push(' ');
            }
            if !gm.is_empty() {
                maps.push(((*d).to_string(), b, gm));
            }
        }
    }
    Ok(maps)
}

/// The suites (`crate:binary`) whose Gate map names module `m` (submodule `sub`) of crate `md`, and
/// `true` when the submodule picked them: the suites naming `m::sub` (or `m (.. sub ..)`) when there
/// are any, else every suite naming `m`.
pub fn suites_naming(maps: &[(String, String, String)], md: &str, m: &str, sub: &str) -> Result<(Vec<String>, bool), String> {
    let (mm, ms) = (escape(m), escape(sub));
    let own = re(&format!(r"(?i)::{mm}\b|\{{[^}}]*\b{mm}\b"))?;
    let other = re(&format!(r"(?i)\b(camcraft_)?{}::{mm}\b", escape(md)))?;
    let by_sub_re = re(&format!(r"(?i)(::|\{{[^}}]*\b){mm}(::{ms}\b|\s*\([^)]*\b{ms}\b)"))?;
    let (mut by_sub, mut by_mod) = (Vec::new(), Vec::new());
    for (d, b, gm) in maps {
        let hit = if d == md { own.is_match(gm) } else { other.is_match(gm) };
        if !hit {
            continue;
        }
        by_mod.push(format!("{d}:{b}"));
        if !sub.is_empty() && by_sub_re.is_match(gm) {
            by_sub.push(format!("{d}:{b}"));
        }
    }
    let use_sub = !by_sub.is_empty();
    Ok((if use_sub { by_sub } else { by_mod }, use_sub))
}

/// src modules -> the suites whose Gate map names them (own crate: `::mod` or `{..mod..}`; others:
/// `crate::mod`). A file in a submodule picks the suites naming `mod::sub` or `mod (.. sub ..)` when
/// there are any, else every suite naming the module.
fn map_modules(root: &Path, p: &mut Picks, notes: &mut Vec<String>) -> Result<(), String> {
    if p.mods.is_empty() {
        return Ok(());
    }
    let maps = gate_maps(root)?;
    for (md, m, sub) in p.mods.clone() {
        let (pick, use_sub) = suites_naming(&maps, &md, &m, &sub)?;
        let lbl = if use_sub {
            format!("{md}::{m}::{sub}")
        } else {
            format!("{md}::{m}")
        };
        let shown_sub = if sub.is_empty() {
            String::new()
        } else {
            format!("::{sub}")
        };
        notes.push(format!(
            "  src {md}::{m}{shown_sub} -> {} suite(s) by gate map ({})",
            pick.len(),
            if use_sub { "submodule" } else { "module" }
        ));
        for k in pick {
            p.whole.insert(k.clone());
            p.why
                .entry(k)
                .or_insert_with(|| format!("gate map names {lbl}"));
        }
    }
    Ok(())
}

/// Changed post scripts / machine files -> the suites that post through them; returns the assets no
/// suite covers (reported by `describe`, never skipped silently).
fn map_assets(root: &Path, changed: &[String], p: &mut Picks) -> Result<Vec<String>, String> {
    let mut unmapped = Vec::new();
    for a in assets::changed_assets(changed) {
        if !root.join(&a.path).is_file() {
            continue; // deleted: nothing left to post through
        }
        let hits = assets::suites_for(root, &a)?;
        if hits.is_empty() {
            unmapped.push(a.path.clone());
        }
        for (k, why) in hits {
            p.whole.insert(k.clone());
            p.why
                .entry(k)
                .or_insert_with(|| format!("{} {why}", a.path));
        }
    }
    Ok(unmapped)
}

fn steps(mut p: Picks, heavy: bool, xtask: bool) -> Vec<Step> {
    let mut build_only: BTreeSet<String> = BTreeSet::new();
    if !heavy {
        build_only = p.ign.iter().map(|(k, _)| k.clone()).collect();
        p.ign.clear();
    }
    let whole = ps_sorted(p.whole.iter().cloned());
    let mut out = Vec::new();
    // #7702: the crates the diff reaches, each of which gets a step below and one lint at the end.
    let mut lint: Vec<&str> = Vec::new();
    for &d in ALL_CRATES {
        let started = out.len();
        let pk = pkg(d);
        let mine = |k: &String| k.split(':').next() == Some(d);
        let bin = |k: &String| k.split(':').nth(1).unwrap_or("").to_string();
        // One build, then one step for each target (#1941): lib, whole suites, suites with changed fns.
        // A suite whose only changed fns are skipped heavy ones is built here and not run.
        let mut targets: Vec<(String, Vec<String>)> = Vec::new();
        if p.libs.contains(d) {
            targets.push(("lib".into(), vec!["--lib".into()]));
        }
        for k in whole.iter().filter(|k| mine(k)) {
            targets.push((bin(k), vec!["--test".to_string(), bin(k)]));
        }
        let mut build: Vec<String> = targets.iter().flat_map(|t| t.1.clone()).collect();
        let mut seen: BTreeSet<String> = whole.iter().filter(|k| mine(k)).map(&bin).collect();
        let heavy_only = ps_sorted(build_only.iter().cloned());
        let fn_keys = p.fns.iter().chain(&p.subs).map(|(k, _)| k.clone());
        let mut units = targets.len(); // targets in the build list
        for k in heavy_only.into_iter().chain(ps_sorted(fn_keys)).filter(|k| mine(k)) {
            if seen.insert(bin(&k)) {
                build.extend(["--test".to_string(), bin(&k)]);
                units += 1;
            }
        }
        // Skip the build only when one run step covers the one target of the build list (review of #1952).
        let fn_steps: BTreeSet<&String> =
            p.fns.iter().chain(&p.subs).map(|(k, _)| k).filter(|k| mine(k) && !p.whole.contains(*k)).collect();
        if !build.is_empty() && !(units == 1 && targets.len() + fn_steps.len() == 1) {
            let name = format!("{d} build (--no-run)");
            out.push(Step::new(name, &["test", "-j", J, "-p", &pk, "--no-run"], d).with(&build));
        }
        for (label, sel) in targets {
            let base = Step::new(
                format!("{d} suites: {label}"),
                &["test", "-j", J, "-p", &pk, "--no-fail-fast"],
                d,
            );
            out.push(base.with(&sel).with(&["--".into(), T.into()]));
        }
        for (set, is_ign) in [(&p.fns, false), (&p.ign, true)] {
            let mut groups: BTreeMap<String, Vec<String>> = BTreeMap::new();
            for (k, f) in by_fn(set) {
                if mine(&k) && (is_ign || !p.whole.contains(&k)) { // a whole suite does not run its ignored tests
                    groups.entry(k).or_default().push(f);
                }
            }
            let mut keys: Vec<String> = groups.keys().cloned().collect();
            keys.sort_by(|a, b| ps_cmp(a, b));
            for k in keys {
                let names = groups.remove(&k).unwrap_or_default();
                let b = bin(&k);
                let tag = if is_ign { ", ignored, release" } else { "" };
                let name = format!("{d} {b} ({} fn{tag})", names.len());
                let mut args: Vec<String> = vec!["test".into()];
                if is_ign {
                    args.push("--release".into());
                }
                for a in ["-j", J, "-p", &pk, "--test", &b, "--", T] {
                    args.push(a.into());
                }
                if is_ign {
                    args.push("--ignored".into());
                }
                args.push("--exact".into());
                args.extend(names);
                out.push(Step::new(name, &[], d).with(&args));
            }
        }
        out.extend(subs::steps(&p, d, &pk));
        // A crate with a step is a crate the diff reaches; every pick of a crate yields at least one.
        if out.len() > started {
            lint.push(d);
        }
    }
    if xtask {
        out.push(Step::new("xtask unit tests", &["test", "-j", J, "-p", "xtask", "--", T], ""));
    }
    // Last, as in batch and release: quick runs its steps one at a time, so the order costs no wall,
    // and the per-crate build of a crate that does not compile reports before its lint does.
    if !lint.is_empty() {
        out.push(clippy_for(&lint));
    }
    out
}
