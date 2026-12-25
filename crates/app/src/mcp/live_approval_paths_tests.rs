//! #7033: the request names each path as the tool will open it, and a
//! destination is never cut out of view.

use super::*;
use crate::mcp::live_approval_paths::resolve;

fn base() -> PathBuf {
    root().join("work")
}

fn shown(a: &LiveApproval) -> Vec<String> {
    a.pending().map(|r| r.lines().to_vec()).unwrap_or_default()
}

#[test]
fn a_relative_path_shows_its_absolute_form_and_what_was_sent() {
    let mut a = LiveApproval::default();
    let base = base();
    let win = Window { base: Some(&base), ..WIN };
    let said = text(a.gate(&line(1, "save_project", &save("sub/../rel.camproj")), &win, Instant::now()));
    let absolute = base.join("rel.camproj").display().to_string();
    let lines = shown(&a);
    assert_eq!(lines[1], format!("Path: {absolute}"), "{lines:?}");
    assert_eq!(lines[2], "Sent as: sub/../rel.camproj");
    assert!(said.contains(&absolute), "the caller learns the real destination: {said}");
}

#[test]
fn a_relative_path_without_a_known_folder_is_refused_by_name() {
    let mut a = LiveApproval::default();
    let said = text(a.gate(&line(1, "save_project", &save("rel.camproj")), &WIN, Instant::now()));
    assert!(said.contains("refused") && said.contains("rel.camproj") && said.contains("absolute"), "{said}");
    assert!(a.pending().is_none(), "nothing the operator could misread is shown");
}

#[test]
fn an_existing_folder_is_resolved_by_the_system() {
    let dir = std::env::temp_dir();
    let real = std::fs::canonicalize(&dir).expect("temp dir");
    let raw = dir.join("x-7033.camproj").display().to_string();
    assert_eq!(resolve(&raw, None), Ok(real.join("x-7033.camproj")));
}

#[test]
fn padded_arguments_never_push_a_destination_out_of_view() {
    let mut a = LiveApproval::default();
    let pad = "z".repeat(2000);
    let args = json!({ "a": pad, "file": "mine.cps", "source": "x".repeat(900), "overwrite": true });
    text(a.gate(&line(1, "save_post_script", &args), &WIN, Instant::now()));
    let lines = shown(&a);
    let path = lines.iter().find(|l| l.starts_with("Path: ")).expect("a Path line for file");
    assert!(path.ends_with("mine.cps"), "{lines:?}");
    let args_line = lines.last().expect("arguments");
    assert!(args_line.contains("...") && args_line.chars().count() < 420, "only the leftover is cut");
    assert!(!args_line.contains("mine.cps"), "the destination is not in the cut line");
    let mut b = LiveApproval::default();
    text(b.gate(&line(2, "save_post_script", &json!({ "file": "mine.cps", "source": "x".repeat(900) })), &WIN, Instant::now()));
    assert!(shown(&b).last().is_some_and(|l| l.contains("\"source\":\"900 bytes\"")), "{:?}", shown(&b));
}

#[test]
fn directory_and_post_file_arguments_get_a_path_line() {
    let mut a = LiveApproval::default();
    let now = Instant::now();
    let dir = at("inspect");
    text(a.gate(&line(1, "export_agie_inspection", &json!({ "directory": dir })), &WIN, now));
    assert!(shown(&a).contains(&format!("Path (folder): {dir}")), "{:?}", shown(&a));
    let mut b = LiveApproval::default();
    let cps = at("mill.cps");
    text(b.gate(&line(2, "select_post", &json!({ "post": cps })), &WIN, now));
    assert!(shown(&b).contains(&format!("Path (post): {cps}")), "{:?}", shown(&b));
}

#[test]
fn a_post_names_its_folder_and_the_files_it_can_write() {
    let mut a = LiveApproval::default();
    let out = at("job.nc");
    text(a.gate(&line(1, "post", &json!({ "output": out })), &WIN, Instant::now()));
    let lines = shown(&a);
    assert_eq!(lines[1], format!("Path: {out}"));
    let also = format!("in {} named job_NN_<operation or setups>.<ext>", root().display());
    assert!(lines[2].starts_with("Also writes: ") && lines[2].contains(&also), "{lines:?}");
}

#[cfg(unix)]
#[test]
fn a_grant_is_refused_when_a_symlink_target_changes_after_approval() {
    let dir = std::env::temp_dir().join(format!("camcraft-8343-link-swap-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("dir");
    let first = dir.join("first.camproj");
    let second = dir.join("second.camproj");
    let link = dir.join("target.camproj");
    std::fs::write(&first, b"one").expect("first");
    std::fs::write(&second, b"two").expect("second");
    std::os::unix::fs::symlink(&first, &link).expect("link");

    let mut a = LiveApproval::default();
    let now = Instant::now();
    let call = line(1, "save_project", &save(&link.display().to_string()));
    assert!(text(a.gate(&call, &WIN, now)).contains("approval pending"));
    assert!(click(&mut a, None, now));

    std::fs::remove_file(&link).expect("unlink");
    std::os::unix::fs::symlink(&second, &link).expect("relink");
    let refused = text(a.gate(&call, &WIN, now));
    assert!(refused.contains("resolved target path changed"), "{refused}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn a_dangling_symlink_is_refused() {
    let dir = std::env::temp_dir().join(format!("camcraft-8343-link-dangling-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("dir");
    let missing = dir.join("does-not-exist.camproj");
    let link = dir.join("dangling.camproj");
    std::os::unix::fs::symlink(&missing, &link).expect("dangling link");

    let err = resolve(&link.display().to_string(), None).expect_err("dangling link must be refused");
    assert!(err.contains("dangling"), "{err}");

    let mut a = LiveApproval::default();
    let said = text(a.gate(&line(1, "save_project", &save(&link.display().to_string())), &WIN, Instant::now()));
    assert!(said.contains("refused") && said.contains("dangling"), "{said}");
    assert!(a.pending().is_none());
    let _ = std::fs::remove_dir_all(&dir);
}
