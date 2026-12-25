//! #3203: optional DWG-to-DXF conversion via user-installed `dwg2dxf`.
//! Gate map: covers app::commands::import_dwg.

#[path = "scratch_support/mod.rs"]
mod scratch;

use std::path::{Path, PathBuf};
use std::time::Duration;

use camcraft_app::commands::{DxfOptions, History, ImportDwg, SetStock};
use camcraft_app::model;
use camcraft_app::stock::StockShape;
use camcraft_app::units::Unit;
use camcraft_app::world::new_world;
use scratch::Scratch;

#[cfg(unix)]
fn relative_to(from: &Path, to: &Path) -> PathBuf {
    use std::path::Component;
    let from_parts: Vec<_> = from.components().collect();
    let to_parts: Vec<_> = to.components().collect();
    let common = from_parts
        .iter()
        .zip(&to_parts)
        .take_while(|(a, b)| a == b)
        .count();
    assert!(common > 0, "paths must share a root: {} vs {}", from.display(), to.display());
    let mut out = PathBuf::new();
    for part in &from_parts[common..] {
        if matches!(part, Component::Normal(_)) {
            out.push("..");
        }
    }
    for part in &to_parts[common..] {
        out.push(part.as_os_str());
    }
    out
}

#[cfg(unix)]
fn target_relative_dir(scratch: &Scratch) -> PathBuf {
    assert!(
        scratch.path().starts_with(env!("CARGO_TARGET_TMPDIR")),
        "relative test folder must live under CARGO_TARGET_TMPDIR: {}",
        scratch.path().display()
    );
    let cwd = std::fs::canonicalize(std::env::current_dir().expect("cwd")).expect("canon cwd");
    let abs_dir = std::fs::canonicalize(scratch.path()).expect("canon scratch dir");
    let rel_dir = relative_to(&cwd, &abs_dir);
    assert!(rel_dir.is_relative(), "input path must be relative: {}", rel_dir.display());
    rel_dir
}

fn write_mock_converter(dir: &Path, name: &str, dxf_body: Option<&str>, exit_code: i32, sleep_secs: u64) -> PathBuf {
    #[cfg(windows)]
    {
        let p = dir.join(format!("{name}.cmd"));
        let mut s = String::from("@echo off\r\n");
        if sleep_secs > 0 {
            s.push_str(&format!("ping -n {} 127.0.0.1 >nul\r\n", sleep_secs + 1));
        }
        if let Some(dxf) = dxf_body {
            let dxf_src = dir.join(format!("{name}_payload.dxf"));
            std::fs::write(&dxf_src, dxf).expect("write payload");
            s.push_str(&format!("copy /Y \"{}\" \"%~2\" >nul\r\n", dxf_src.display()));
            s.push_str("echo mock warning: 1 unsupported entity 1>&2\r\n");
        } else {
            s.push_str("echo mock error: bad dwg 1>&2\r\n");
        }
        s.push_str(&format!("exit /b {exit_code}\r\n"));
        std::fs::write(&p, s).expect("write mock cmd");
        p
    }
    #[cfg(not(windows))]
    {
        use std::os::unix::fs::PermissionsExt;
        let p = dir.join(format!("{name}.sh"));
        let mut s = String::from("#!/bin/sh\n");
        if sleep_secs > 0 {
            s.push_str(&format!("sleep {sleep_secs}\n"));
        }
        if let Some(dxf) = dxf_body {
            let dxf_src = dir.join(format!("{name}_payload.dxf"));
            std::fs::write(&dxf_src, dxf).expect("write payload");
            s.push_str(&format!("cp \"{}\" \"$2\"\n", dxf_src.display()));
            s.push_str("echo 'mock warning: 1 unsupported entity' >&2\n");
        } else {
            s.push_str("echo 'mock error: bad dwg' >&2\n");
        }
        s.push_str(&format!("exit {exit_code}\n"));
        std::fs::write(&p, s).expect("write mock sh");
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).expect("chmod");
        p
    }
}

const RECT_DXF: &str = "\
0\nSECTION\n2\nENTITIES\n\
0\nLWPOLYLINE\n8\n0\n90\n4\n70\n1\n\
10\n0.0\n20\n0.0\n\
10\n20.0\n20\n0.0\n\
10\n20.0\n20\n10.0\n\
10\n0.0\n20\n10.0\n\
0\nENDSEC\n0\nEOF\n";

#[test]
fn dwg_import_refuses_missing_converter_with_guidance() {
    let world = new_world();
    let dir = Scratch::new("dwg-missing");
    let dwg = dir.path().join("part.dwg");
    std::fs::write(&dwg, b"AC1032").expect("dwg");
    let missing = dir.path().join("no-such-dwg2dxf");
    let err = ImportDwg::new(&world, None, &dwg, Some(&missing), &DxfOptions::default())
        .err()
        .expect("missing converter must refuse");
    let msg = err.to_string();
    assert!(msg.contains("dwg2dxf") && msg.contains("DXF"), "{msg}");
}

#[test]
fn dwg_import_refuses_non_zero_exit_and_timeout() {
    let world = new_world();
    let dir = Scratch::new("dwg-fail-timeout");
    let dwg = dir.path().join("part.dwg");
    std::fs::write(&dwg, b"AC1032").expect("dwg");

    let fail_cmd = write_mock_converter(dir.path(), "fail", None, 2, 0);
    let err = ImportDwg::new(&world, None, &dwg, Some(&fail_cmd), &DxfOptions::default())
        .err()
        .expect("non-zero exit must refuse");
    assert!(err.to_string().contains("dwg2dxf failed"), "{err}");

    let slow_cmd = write_mock_converter(dir.path(), "slow", None, 0, 5);
    let err = ImportDwg::with_timeout(
        &world,
        None,
        &dwg,
        Some(&slow_cmd),
        &DxfOptions::default(),
        Duration::from_millis(50),
    )
    .err()
    .expect("timeout must refuse");
    assert!(err.to_string().contains("timed out"), "{err}");
}

#[test]
fn dwg_import_routes_mock_converter_output_through_import_dxf_and_undoes() {
    let world = new_world();
    let mut h = History::default();
    h.execute(
        &world,
        SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, Default::default()).expect("stock"),
    );

    let dir = Scratch::new("dwg-ok");
    let dwg = dir.path().join("bracket.dwg");
    std::fs::write(&dwg, b"AC1032").expect("dwg");
    let ok_cmd = write_mock_converter(dir.path(), "ok", Some(RECT_DXF), 0, 0);

    let opts = DxfOptions { units: Some(Unit::Millimeters), ..Default::default() };
    let cmd = ImportDwg::new(&world, None, &dwg, Some(&ok_cmd), &opts).expect("import dwg");
    assert_eq!(cmd.name(), "bracket");
    assert!(cmd.warning().is_some_and(|w| w.contains("mock warning")), "{:?}", cmd.warning());

    h.execute(&world, cmd);
    assert!(model::find_by_name(&world, "bracket").is_some());
    h.undo(&world);
    assert!(model::find_by_name(&world, "bracket").is_none());
}

#[cfg(unix)]
#[test]
fn dwg_import_resolves_a_relative_input_against_the_caller_directory() {
    // Review of #6801: the converter runs inside a fresh temp dir, so a relative
    // input path was looked up there. This mock refuses an input it cannot read.
    let world = new_world();
    let mut h = History::default();
    h.execute(
        &world,
        SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, Default::default()).expect("stock"),
    );
    let dir = Scratch::new("dwg-relative");
    // #8288: place the input under CARGO_TARGET_TMPDIR (ignored target/), never
    // in the source tree, and name it by a relative path from the caller's CWD.
    let rel_scratch = Scratch::new("dwg-rel-input");
    let rel = target_relative_dir(&rel_scratch).join("rel.dwg");
    std::fs::write(&rel, b"AC1032").expect("dwg");
    let conv = write_raw_converter(
        dir.path(),
        "needs-input",
        "[ -r \"$3\" ] || { echo \"cannot read $3\" >&2; exit 3; }\ncp \"$(dirname \"$0\")/needs-input_payload.dxf\" \"$2\"\nexit 0\n",
        RECT_DXF,
    );
    let opts = DxfOptions { units: Some(Unit::Millimeters), ..Default::default() };
    ImportDwg::new(&world, None, &rel, Some(&conv), &opts)
        .expect("a relative input must reach the converter");
}

#[cfg(unix)]
#[test]
fn dwg_import_relative_dir_cleans_up_on_panic() {
    use std::panic::{catch_unwind, AssertUnwindSafe};
    let mut leaked_abs = None;
    let outcome = catch_unwind(AssertUnwindSafe(|| {
        let rel_scratch = Scratch::new("dwg-rel-panic");
        leaked_abs = Some(rel_scratch.path().to_owned());
        let rel = target_relative_dir(&rel_scratch).join("rel.dwg");
        std::fs::write(&rel, b"AC1032").expect("dwg");
        assert!(rel.is_relative() && rel.is_file());
        panic!("simulated test failure");
    }));
    assert!(outcome.is_err(), "body panicked");
    let abs = leaked_abs.expect("recorded scratch path");
    assert!(abs.starts_with(env!("CARGO_TARGET_TMPDIR")), "{}", abs.display());
    assert!(!abs.exists(), "scratch folder must be removed on panic: {}", abs.display());
}

#[cfg(unix)]
#[test]
fn dwg_import_warning_carries_the_skipped_entity_counts() {
    // Review of #6801: the skipped-entity summary of the converted DXF was
    // only on `ImportDxf::data()`, not in the warning.
    let world = new_world();
    let mut h = History::default();
    h.execute(
        &world,
        SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, Default::default()).expect("stock"),
    );
    let dir = Scratch::new("dwg-skipped");
    let dwg = dir.path().join("part.dwg");
    std::fs::write(&dwg, b"AC1032").expect("dwg");
    let dxf = RECT_DXF.replace("0\nENDSEC", "0\nHATCH\n8\n0\n0\nENDSEC");
    let conv = write_mock_converter(dir.path(), "skip", Some(&dxf), 0, 0);
    let opts = DxfOptions { units: Some(Unit::Millimeters), ..Default::default() };
    let cmd = ImportDwg::new(&world, None, &dwg, Some(&conv), &opts).expect("import dwg");
    let w = cmd.warning().expect("a warning");
    assert!(w.contains("skipped 1 unsupported entities") && w.contains("HATCH x1"), "{w}");
}

// The two tests below pin process behaviour with `/bin/sh` scripts, so they
// are gated to unix; the Windows branch of `write_mock_converter` covers the
// same code path there.

#[cfg(unix)]
fn write_raw_converter(dir: &Path, name: &str, body: &str, dxf_body: &str) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let dxf_src = dir.join(format!("{name}_payload.dxf"));
    std::fs::write(&dxf_src, dxf_body).expect("write payload");
    let p = dir.join(format!("{name}.sh"));
    std::fs::write(&p, format!("#!/bin/sh\n{body}")).expect("write script");
    std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).expect("chmod");
    p
}

#[cfg(unix)]
#[test]
fn dwg_import_survives_a_flooding_converter_and_caps_the_warning() {
    // BLOCKER 1 of the head's review (#6801): a converter that writes more
    // than the pipe buffer to stderr must not deadlock the import - the
    // pipes were left unread until the child exited, so a good conversion
    // failed as "timed out" - and the warning text must be capped.
    let world = new_world();
    let mut h = History::default();
    h.execute(
        &world,
        SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, Default::default()).expect("stock"),
    );
    let dir = Scratch::new("dwg-flood");
    let dwg = dir.path().join("part.dwg");
    std::fs::write(&dwg, b"AC1032").expect("dwg");
    let flood = write_raw_converter(
        dir.path(),
        "flood",
        "yes x | head -c 204800 >&2\ncp \"$(dirname \"$0\")/flood_payload.dxf\" \"$2\"\nexit 0\n",
        RECT_DXF,
    );
    let opts = DxfOptions { units: Some(Unit::Millimeters), ..Default::default() };
    let cmd = ImportDwg::with_timeout(&world, None, &dwg, Some(&flood), &opts, Duration::from_millis(5000))
        .expect("a flooding converter must not deadlock the import");
    let w = cmd.warning().expect("the converter noise becomes a warning");
    assert!(w.len() < 8192, "the warning text is capped, got {} bytes", w.len());
    assert!(w.contains("more bytes"), "the truncation is named: {w}");
}

#[cfg(unix)]
#[test]
fn dwg_import_does_not_wait_for_a_background_child() {
    // BLOCKER 1's third effect (#6801): the time limit did not cover
    // reading the output after the child exited - a background child that
    // holds the pipes made `wait_with_output` block past the deadline. The
    // import must return with the child's exit, inside the background sleep.
    let world = new_world();
    let mut h = History::default();
    h.execute(
        &world,
        SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, Default::default()).expect("stock"),
    );
    let dir = Scratch::new("dwg-bg-child");
    let dwg = dir.path().join("part.dwg");
    std::fs::write(&dwg, b"AC1032").expect("dwg");
    let bg = write_raw_converter(
        dir.path(),
        "bg",
        "sleep 2 &\ncp \"$(dirname \"$0\")/bg_payload.dxf\" \"$2\"\nexit 0\n",
        RECT_DXF,
    );
    let opts = DxfOptions { units: Some(Unit::Millimeters), ..Default::default() };
    let start = std::time::Instant::now();
    let cmd = ImportDwg::with_timeout(&world, None, &dwg, Some(&bg), &opts, Duration::from_millis(500))
        .expect("a background child must not hold the import");
    let elapsed = start.elapsed();
    assert!(elapsed < Duration::from_millis(1500), "returned after {elapsed:?}, the background sleep held it");
    let _ = cmd;
}
