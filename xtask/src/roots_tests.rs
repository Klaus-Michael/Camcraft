//! Pins the test roots (#7004): each file of `crates/app/tests` is in exactly one root or has its own
//! `[[test]]` target, and the gate filters a rooted file to its own module.
//! Provenance: our own build law (AGENTS.md "Testing").

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use crate::roots::{PREFIX, member_change, members, rewrite};

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

fn words(s: &str) -> Vec<String> {
    s.split_whitespace().map(str::to_string).collect()
}

/// The `(name, path)` of each `[[test]]` of a manifest.
fn declared(manifest: &str) -> Vec<(String, Option<String>)> {
    let value = |l: &str, key: &str| l.strip_prefix(key)?.trim_start().strip_prefix('=').map(|v| v.trim().trim_matches('"').to_string());
    manifest
        .split("\n[")
        .filter(|s| s.starts_with("[test]]"))
        .filter_map(|s| {
            let name = s.lines().find_map(|l| value(l, "name"))?;
            Some((name, s.lines().find_map(|l| value(l, "path"))))
        })
        .collect()
}

/// Each way in which the targets of the crate at `krate` do not cover its `tests/*.rs` one time each.
fn problems(krate: &Path) -> Vec<String> {
    let manifest = std::fs::read_to_string(krate.join("Cargo.toml")).expect("manifest");
    let stems = |dir: &Path| -> BTreeSet<String> {
        let Ok(read) = std::fs::read_dir(dir) else { return BTreeSet::new() };
        read.map(|e| e.expect("entry").path())
            .filter(|p| p.extension().is_some_and(|x| x == "rs"))
            .map(|p| p.file_stem().expect("stem").to_string_lossy().into_owned())
            .collect()
    };
    let (files, roots) = (stems(&krate.join("tests")), stems(&krate.join("tests/roots")));
    let mut out = Vec::new();
    if !manifest.lines().any(|l| l.trim() == "autotests = false") {
        out.push("Cargo.toml needs `autotests = false`".to_string());
    }
    let (mut own, mut listed) = (Vec::new(), BTreeSet::new());
    for (name, path) in declared(&manifest) {
        match path {
            None => own.push(name),
            Some(p) if p == format!("tests/roots/{name}.rs") => drop(listed.insert(name)),
            Some(p) => out.push(format!("[[test]] {name}: a `path` is for tests/roots only, not {p}")),
        }
    }
    if listed != roots {
        out.push(format!("the roots in Cargo.toml {listed:?} are not the files of tests/roots {roots:?}"));
    }
    let mut held: Vec<String> = own;
    for root in &roots {
        let text = std::fs::read_to_string(krate.join("tests/roots").join(format!("{root}.rs"))).expect("root");
        let inside = members(&text);
        let paths = text.lines().filter(|l| l.starts_with("#[path = \"../") && !l.contains("common/mod.rs")).count();
        if paths != inside.len() {
            out.push(format!("tests/roots/{root}.rs: each file is `#[path = \"../<stem>.rs\"]` then `mod {PREFIX}<stem>;`"));
        }
        held.extend(inside);
    }
    for stem in &files {
        match held.iter().filter(|h| *h == stem).count() {
            1 => {}
            0 => out.push(format!("tests/{stem}.rs is in no test target: add it to a root in tests/roots/ (two lines), or give it a `[[test]]` in Cargo.toml")),
            n => out.push(format!("tests/{stem}.rs is in {n} test targets")),
        }
    }
    out.extend(held.iter().filter(|h| !files.contains(*h)).map(|h| format!("`{h}` has a target but no file in tests/")));
    out
}

/// The text of `tests/<stem>.rs` and of each file under `tests/<stem>/`.
fn text_of(tests: &Path, stem: &str) -> String {
    let mut out = std::fs::read_to_string(tests.join(format!("{stem}.rs"))).unwrap_or_default();
    let mut stack = vec![tests.join(stem)];
    while let Some(dir) = stack.pop() {
        for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            if e.path().is_dir() {
                stack.push(e.path());
            } else {
                out.push_str(&std::fs::read_to_string(e.path()).unwrap_or_default());
            }
        }
    }
    out
}

#[test]
fn each_app_test_file_is_in_exactly_one_target() {
    let found = problems(&repo().join("crates/app"));
    assert!(found.is_empty(), "{}", found.join("\n"));
}

#[test]
fn a_file_that_a_gate_list_names_or_that_needs_its_process_is_not_rooted() {
    let tests = repo().join("crates/app/tests");
    let map = crate::roots::map(&repo(), "app").expect("roots");
    assert!(!map.is_empty(), "the app crate has test roots");
    let lanes = crate::lanes::ISOLATED.iter().chain(crate::plan::SLOW_BINARIES.iter()).filter_map(|k| k.strip_prefix("app:"));
    for stem in lanes.chain(crate::example_suites::SUITES) {
        assert!(!map.contains_key(stem), "{stem} is in a gate list: it needs its own target");
    }
    for stem in map.keys() {
        let text = text_of(&tests, stem);
        for mark in ["known-fail #", "light lane:", "current_exe", "set_global_default"] {
            assert!(!text.contains(mark), "tests/{stem}.rs has `{mark}`: it needs its own [[test]] target, not a root");
        }
    }
}

#[test]
fn a_file_in_no_target_is_reported() {
    let krate = std::env::temp_dir().join(format!("xtask_roots_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&krate);
    std::fs::create_dir_all(krate.join("tests/roots")).expect("dirs");
    let manifest = "[package]\nautotests = false\n\n[[test]]\nname = \"r\"\npath = \"tests/roots/r.rs\"\n\n[[test]]\nname = \"own\"\n";
    std::fs::write(krate.join("Cargo.toml"), manifest).expect("manifest");
    std::fs::write(krate.join("tests/roots/r.rs"), format!("#[path = \"../held.rs\"]\nmod {PREFIX}held;\n")).expect("root");
    for f in ["held.rs", "own.rs"] {
        std::fs::write(krate.join("tests").join(f), "").expect("test file");
    }
    assert_eq!(problems(&krate), Vec::<String>::new());
    std::fs::write(krate.join("tests/orphan.rs"), "").expect("orphan");
    let found = problems(&krate);
    let _ = std::fs::remove_dir_all(&krate);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].starts_with("tests/orphan.rs is in no test target"), "{found:?}");
}

#[test]
fn a_rooted_file_runs_as_its_module_and_nothing_else() {
    let root = std::env::temp_dir().join(format!("xtask_rewrite_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("crates/app/tests/roots")).expect("dirs");
    let text = format!("#[path = \"../a.rs\"]\nmod {PREFIX}a;\n#[path = \"../b.rs\"]\nmod {PREFIX}b;\n");
    std::fs::write(root.join("crates/app/tests/roots/r.rs"), text).expect("root");
    let run = |s: &str| rewrite(&root, &words(s)).map(|a| a.join(" "));
    assert_eq!(run("test -p camcraft-app --test a -- --ignored").unwrap(), "test -p camcraft-app --test r -- --ignored f0_a::");
    assert_eq!(run("test -p camcraft-app --test a").unwrap(), "test -p camcraft-app --test r -- f0_a::");
    // A quick submodule step passes `<module>::` with no `--exact`. The root keeps that path inside the file.
    assert_eq!(run("test -p camcraft-app --test a -- sub::mod::").unwrap(), "test -p camcraft-app --test r -- f0_a::sub::mod::");
    assert_eq!(run("test -p camcraft-app --test a -- f0_a::sub::mod::").unwrap(), "test -p camcraft-app --test r -- f0_a::sub::mod::");
    let exact = run("test -p camcraft-app --test b -- --exact x m::y --skip z").unwrap();
    assert_eq!(exact, "test -p camcraft-app --test r -- --exact f0_b::x f0_b::m::y --skip f0_b::z");
    assert_eq!(run(&exact.replace("--test r", "--test b")).unwrap(), exact, "a name is taken in one time");
    assert_eq!(run("test -p camcraft-app --no-run --test a --test b --test own").unwrap(), "test -p camcraft-app --no-run --test r --test own");
    for same in ["test -p camcraft-app --test own -- x", "test -p camcraft-ui --test a", "test -p camcraft-app --lib -- x"] {
        assert_eq!(run(same).unwrap(), same);
    }
    assert!(run("test -p camcraft-app --test a -- x").unwrap_err().contains("needs `--exact`"));
    assert!(run("test -p camcraft-app --test a -- --exact --skip z").unwrap_err().contains("its own [[test]]"));
    assert!(run("test -p camcraft-app --test a --test b").unwrap_err().contains("alone"));
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_new_member_of_a_root_selects_that_file_and_another_edit_selects_the_crate() {
    let pair = |s: &str| format!("#[path = \"../{s}.rs\"]\nmod {PREFIX}{s};\n");
    let before = format!("//! Root.\n{}{}", pair("a"), pair("c"));
    let after = format!("//! Root.\n{}{}{}", pair("a"), pair("b"), pair("c"));
    assert_eq!(member_change(&before, &after), Some(vec!["b".to_string()]));
    assert_eq!(member_change(&after, &before), Some(vec!["b".to_string()]));
    assert_eq!(member_change(&before, &format!("#![cfg(any())]\n{after}")), None, "a line that is no member");
    assert_eq!(member_change(&before, &format!("{after}#[path = \"../d.rs\"]\nmod other;\n")), None, "a wrong module name");
}

/// `gate test --binary <root>` selects a test of a file that the root holds. The root is not in
/// `scan::binaries`: a plan still names each file by its stem.
#[test]
fn a_named_root_binary_selects_its_test() {
    let root = std::env::temp_dir().join(format!("xtask_root_select_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("crates/app/tests/roots")).expect("dirs");
    std::fs::write(root.join("crates/app/tests/roots/r.rs"), format!("#[path = \"../held.rs\"]\nmod {PREFIX}held;\n")).expect("root");
    std::fs::write(root.join("crates/app/tests/held.rs"), "#[test]\nfn pin_case() {}\n").expect("held");
    let want = "app r | test -j 6 -p camcraft-app --test r -- --test-threads=6 --exact f0_held::pin_case";
    let line = |s: &crate::plan::Step| format!("{} | {}", s.name, s.args.join(" "));
    for (name, exact) in [("pin_case", false), ("f0_held", false), ("f0_held::pin_case", true)] {
        let f = crate::single::Filter { name, krate: Some("camcraft-app"), binary: Some("r"), exact };
        let got: Vec<String> = crate::single::plan(&root, &f).expect("plan").steps.iter().map(&line).collect();
        assert_eq!(got, [want], "{name}");
    }
    let miss = crate::single::Filter { name: "absent", krate: Some("camcraft-app"), binary: Some("r"), exact: false };
    assert!(crate::single::plan(&root, &miss).unwrap_err().contains("no #[test] fn matches"));
    let _ = std::fs::remove_dir_all(&root);
}
