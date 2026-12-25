//! Pins of the run-time data directory lookup (#2282).

use super::*;

#[cfg(windows)]
const ROOT: &str = "C:";
#[cfg(not(windows))]
const ROOT: &str = "";

fn p(s: &str) -> PathBuf {
    PathBuf::from(format!("{ROOT}{s}"))
}

fn dirs(accept: &[&str]) -> impl Fn(&Path) -> bool {
    let set: Vec<PathBuf> = accept.iter().map(|s| p(s)).collect();
    move |q: &Path| set.iter().any(|d| d == q)
}

const EXE: &str = "/opt/cc/target/release/camcraft-ui.exe";
const FINGERPRINT: &str = "/opt/cc/target/release/.fingerprint";
const MANIFEST: &str = "/src/camcraft/crates/post";

/// A fresh, empty scratch directory for one test.
fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("camcraft-data-dir-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("scratch dir");
    dir
}

#[test]
fn the_order_is_exe_dev_manifest_in_a_cargo_tree() {
    let got = candidates("posts", Some(&p(EXE)), Some(&p(MANIFEST)), &dirs(&[FINGERPRINT]));
    assert_eq!(
        got,
        vec![p("/opt/cc/target/release/assets/posts"), p("/opt/cc/assets/posts"), p("/src/camcraft/assets/posts")]
    );
    let test_bin = p("/opt/cc/target/debug/deps/posting-1234.exe");
    let got = candidates("posts", Some(&test_bin), Some(&p(MANIFEST)), &dirs(&["/opt/cc/target/debug/.fingerprint"]));
    assert_eq!(got.last(), Some(&p("/src/camcraft/assets/posts")), "a test binary in deps/ finds the source tree");
}

/// #2316: the new cargo build-dir layout (the post-merge runner's cargo)
/// puts a test exe in `target/<profile>/build/<pkg>/<hash>/out` and has
/// no `target/<profile>/.fingerprint`. The test exes and the uplifted
/// binaries still find the repository assets; nothing else is let in.
#[test]
fn the_new_cargo_build_dir_layout_finds_the_repository_assets() {
    let tree = dirs(&["/opt/cc/target/debug/build/camcraft-post", "/opt/cc/assets/posts"]);
    for exe in [
        "/opt/cc/target/debug/build/camcraft-app/022e328e1d2fcaa4/out/posting-022e328e1d2fcaa4",
        "/opt/cc/target/debug/build/camcraft-post/4d4a6b2fbedf41a7/out/camcraft_post-4d4a6b2fbedf41a7",
        "/opt/cc/target/debug/camcraft-cli",
    ] {
        let exe = p(exe);
        let got = candidates("posts", Some(&exe), Some(&p(MANIFEST)), &tree);
        assert_eq!(got[1..], [p("/opt/cc/assets/posts"), p("/src/camcraft/assets/posts")], "{}", exe.display());
        assert_eq!(resolve("posts", Some(&exe), Some(&p(MANIFEST)), &tree), Ok(p("/opt/cc/assets/posts")));
    }
    // An exe in an `out` folder that is not a cargo unit folder stays an
    // installed exe: only the folder beside it.
    let stray = p("/opt/app/build/x/y/out/camcraft-ui");
    let elsewhere = dirs(&["/opt/assets/posts", "/src/camcraft/assets/posts"]);
    assert_eq!(candidates("posts", Some(&stray), Some(&p(MANIFEST)), &elsewhere).len(), 1);
    let why = resolve("posts", Some(&stray), Some(&p(MANIFEST)), elsewhere).expect_err("not a cargo tree");
    assert!(why.starts_with("no posts folder found"), "{why}");
}

/// Review of #2293: an installed exe never falls back to the build
/// machine's checkout or to `<exe>/../../assets` (`/usr/assets`, `C:/assets`).
#[test]
fn an_installed_exe_without_assets_is_refused_not_redirected() {
    for exe in ["/usr/lib/camcraft/camcraft-ui", "/Program Files/CamCraft/camcraft-ui.exe"] {
        let exe = p(exe);
        assert_eq!(candidates("posts", Some(&exe), Some(&p(MANIFEST)), &|_| false).len(), 1, "{}", exe.display());
        let elsewhere = dirs(&["/usr/assets/posts", "/assets/posts", "/src/camcraft/assets/posts"]);
        let why = resolve("posts", Some(&exe), Some(&p(MANIFEST)), elsewhere).expect_err("no assets beside the exe");
        assert!(why.starts_with("no posts folder found"), "{why}");
        assert!(!why.contains("src"), "{why}");
    }
}

#[test]
fn beside_the_exe_wins_over_the_source_tree() {
    let both = dirs(&["/opt/cc/target/release/assets/machines", "/src/camcraft/assets/machines", FINGERPRINT]);
    let got = resolve("machines", Some(&p(EXE)), Some(&p(MANIFEST)), both);
    assert_eq!(got, Ok(p("/opt/cc/target/release/assets/machines")));
}

#[test]
fn the_macos_bundle_resources_are_found() {
    let exe = p("/Applications/CamCraft.app/Contents/MacOS/camcraft-ui");
    let want = "/Applications/CamCraft.app/Contents/Resources/assets/posts";
    assert_eq!(resolve("posts", Some(&exe), None, dirs(&[want])), Ok(p(want)));
}

/// Done means (#2282): a test pins the error for a missing directory.
#[test]
fn a_missing_directory_is_a_named_error_not_a_crash() {
    let why = resolve("posts", Some(&p(EXE)), None, dirs(&[])).expect_err("nothing exists");
    assert!(why.starts_with("no posts folder found"), "{why}");
    assert!(why.contains("assets/posts directory beside the executable"), "{why}");
    let first = candidates("posts", Some(&p(EXE)), None, &|_| false)[0].display().to_string();
    assert!(why.contains(&first), "{why}");
    let files = DataFiles::new(Err(why.clone()));
    assert_eq!(files.read("fanuc.cps").map(|_| ()), Err(why), "a read names the missing directory");
    let none = resolve("machines", None, None, dirs(&[])).expect_err("no exe path");
    assert!(none.contains("nowhere"), "{none}");
}

#[test]
fn a_missing_file_names_the_file_and_the_directory() {
    let dir = scratch("missing-file");
    let files = DataFiles::new(Ok(dir.clone()));
    let why = files.read("gone.cps").expect_err("no such file");
    assert!(why.starts_with("gone.cps in "), "{why}");
    assert!(why.contains(&dir.display().to_string()), "{why}");
    let _ = std::fs::remove_dir_all(dir);
}

/// Done means (#2282): an edited file on disk changes what is loaded,
/// and the read is cached (one read per file, never per frame).
#[test]
fn an_edited_file_on_disk_is_what_loads_and_the_read_is_cached() {
    let dir = scratch("edited");
    std::fs::write(dir.join("mine.cps"), "// edited by the user\n").expect("write");
    let files = DataFiles::new(Ok(dir.clone()));
    assert_eq!(&*files.read("mine.cps").expect("reads"), "// edited by the user\n");
    std::fs::write(dir.join("mine.cps"), "// changed again\n").expect("rewrite");
    assert_eq!(&*files.read("mine.cps").expect("cached"), "// edited by the user\n", "a second read comes from the cache");
    assert_eq!(&*DataFiles::new(Ok(dir.clone())).read("mine.cps").expect("fresh"), "// changed again\n");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_file_that_is_not_text_is_refused_by_name() {
    let dir = scratch("binary");
    std::fs::write(dir.join("bad.mch"), [0xff_u8, 0xfe, 0x00]).expect("write");
    let why = DataFiles::new(Ok(dir.clone())).read("bad.mch").expect_err("not UTF-8");
    assert!(why.contains("bad.mch in") && why.contains("not UTF-8"), "{why}");
    let _ = std::fs::remove_dir_all(dir);
}

/// The dev run and the tests find the repository `assets` directory.
#[test]
fn the_dev_run_finds_the_repository_assets() {
    for (kind, file) in [("posts", "fanuc.cps"), ("machines", "vmc.mch")] {
        let files = DataFiles::from_process(kind);
        let dir = files.dir().unwrap_or_else(|why| panic!("{why}"));
        assert!(dir.join(file).is_file(), "{}", dir.display());
        assert!(!files.read(file).expect("reads").is_empty());
    }
}

/// The 4 MiB hostile-input cap: a file of exactly `MAX_BYTES` reads, one
/// byte more is refused by name (zero bytes are valid UTF-8, so only the
/// cap can refuse it).
#[test]
fn a_file_over_the_size_cap_is_refused_by_name() {
    let dir = scratch("cap");
    let at = std::fs::File::create(dir.join("at.cps")).expect("create");
    at.set_len(MAX_BYTES).expect("size");
    let over = std::fs::File::create(dir.join("over.cps")).expect("create");
    over.set_len(MAX_BYTES + 1).expect("size");
    drop((at, over));
    assert_eq!(read_file(&dir, "at.cps").map(|t| t.len() as u64), Ok(MAX_BYTES));
    let why = read_file(&dir, "over.cps").expect_err("over the cap");
    assert!(why.starts_with("over.cps in ") && why.contains("byte limit - refused"), "{why}");
    let _ = std::fs::remove_dir_all(dir);
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn bounded_regular_read_checks_type_and_byte_limit() {
    let dir = tempfile::tempdir().expect("scratch directory");
    let path = dir.path().join("input.nc");
    std::fs::write(&path, b"G21").expect("write input");
    assert_eq!(read_bounded_regular_file(&path, 3).expect("at the limit"), b"G21");
    assert!(matches!(read_bounded_regular_file(&path, 2), Err(RegularFileReadError::TooLarge)));
    assert!(matches!(read_bounded_regular_file(dir.path(), 3), Err(RegularFileReadError::NotRegular)));
}

#[cfg(any(target_os = "linux", target_vendor = "apple"))]
#[test]
fn bounded_regular_read_rejects_a_final_symlink() {
    let dir = tempfile::tempdir().expect("scratch directory");
    let path = dir.path().join("input.nc");
    let link = dir.path().join("link.nc");
    std::fs::write(&path, b"G21").expect("write input");
    std::os::unix::fs::symlink(&path, &link).expect("link to a regular file");
    let err = read_bounded_regular_file(&link, 3).expect_err("final symlink refused at open");
    let RegularFileReadError::Io(err) = err else { panic!("expected an open error, got {err}") };
    assert_eq!(err.raw_os_error(), Some(rustix::io::Errno::LOOP.raw_os_error()));
}

/// #8341: a post, a machine, a library or a project behind a link still opens.
#[cfg(unix)]
#[test]
fn a_user_selected_link_is_followed_with_the_same_limits() {
    let dir = tempfile::tempdir().expect("scratch directory");
    let path = dir.path().join("real.cps");
    let link = dir.path().join("link.cps");
    std::fs::write(&path, b"G21").expect("write input");
    std::os::unix::fs::symlink(&path, &link).expect("link to a regular file");
    assert_eq!(read_bounded_text(&link, 3).expect("a link to a valid file"), "G21");
    let name = link.to_str().expect("utf8");
    assert_eq!(crate::session_files::read_post(name).expect("a linked post"), "G21");
    assert_eq!(crate::session_files::read_machine(&link).expect("a linked machine"), "G21");
    let over = read_bounded_text(&link, 2).expect_err("the limit holds behind a link").to_string();
    assert!(over.contains("link.cps") && over.contains("byte limit"), "{over}");
    let folder = dir.path().join("folder.cps");
    std::os::unix::fs::symlink(dir.path(), &folder).expect("link to a folder");
    let odd = read_bounded_text(&folder, 3).expect_err("a link to a folder").to_string();
    assert!(odd.contains("regular file"), "{odd}");
    let gone = read_bounded_text(&dir.path().join("gone.cps"), 3).expect_err("no file");
    assert_eq!(gone.kind(), std::io::ErrorKind::NotFound);
    assert!(gone.to_string().contains("gone.cps"), "{gone}");
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
#[test]
fn bounded_regular_read_opens_nonblocking_and_refuses_a_fifo() {
    use rustix::fs::{Mode, OFlags, fcntl_getfl, open};

    let dir = tempfile::tempdir().expect("scratch directory");
    let fifo = dir.path().join("pipe.nc");
    #[cfg(target_os = "linux")]
    rustix::fs::mkfifoat(rustix::fs::CWD, &fifo, Mode::RUSR | Mode::WUSR).expect("create FIFO");
    #[cfg(target_os = "macos")]
    assert!(std::process::Command::new("mkfifo").arg(&fifo).status().expect("run mkfifo").success());

    // Keep both ends open so an accidental blocking open cannot hang the test.
    let _reader = open(&fifo, OFlags::RDONLY | OFlags::NONBLOCK, Mode::empty()).expect("FIFO reader");
    let writer = open(&fifo, OFlags::WRONLY | OFlags::NONBLOCK, Mode::empty()).expect("FIFO writer");
    let file = open_for_bounded_read(&fifo, FinalLink::Refuse).expect("open FIFO");
    assert!(fcntl_getfl(&file).expect("open flags").contains(OFlags::NONBLOCK));
    // A regression that skips both type checks can reach the read cap.
    assert_eq!(rustix::io::write(&writer, b"G21\n").expect("write FIFO fixture"), 4);
    assert!(matches!(read_bounded_regular_file(&fifo, 3), Err(RegularFileReadError::NotRegular)));
}

/// #3028: an install folder with the exe and `assets/posts`, and a
/// `bin` folder beside it, for the link and the copy.
fn install_tree(tag: &str) -> (PathBuf, PathBuf, PathBuf) {
    let root = scratch(tag);
    let install = root.join("install");
    std::fs::create_dir_all(install.join("assets").join("posts")).expect("assets/posts");
    let exe = install.join("camcraft-cli");
    std::fs::write(&exe, b"exe").expect("exe file");
    let bin = root.join("bin");
    std::fs::create_dir_all(&bin).expect("bin dir");
    (root, exe, bin)
}

/// #3028: `camcraft-cli` on the PATH through a symbolic link finds the
/// posts beside the real file, not beside the link.
#[cfg(unix)]
#[test]
fn a_symlinked_exe_finds_the_assets_beside_the_real_file() {
    let (root, exe, bin) = install_tree("symlink");
    let link = bin.join("camcraft-cli");
    std::os::unix::fs::symlink(&exe, &link).expect("symlink");
    let real = real_exe(link.clone());
    assert_eq!(real, std::fs::canonicalize(&exe).expect("real exe"), "the link resolves to the installed file");
    let want = std::fs::canonicalize(exe.with_file_name("assets").join("posts")).expect("assets/posts");
    assert_eq!(resolve("posts", Some(&real), None, Path::is_dir), Ok(want));
    // Before the fix: the link path itself looks only beside the link.
    let why = resolve("posts", Some(&link), None, Path::is_dir).expect_err("nothing beside the link");
    assert!(why.contains(&bin.join("assets").join("posts").display().to_string()), "{why}");
    // A chain of links resolves to the end.
    let link2 = root.join("camcraft-cli-2");
    std::os::unix::fs::symlink(&link, &link2).expect("second symlink");
    assert_eq!(real_exe(link2), real);
    // A link that does not resolve stays the link path: the refusal names its folder.
    let dangling = bin.join("gone");
    std::os::unix::fs::symlink(root.join("no-such-exe"), &dangling).expect("dangling symlink");
    assert_eq!(real_exe(dangling.clone()), dangling);
    let _ = std::fs::remove_dir_all(root);
}

/// #3028: a plain copy of the exe is not a link, finds no assets, and the
/// refusal says how to start the program instead.
#[test]
fn a_copied_exe_is_refused_with_the_fix() {
    let (root, exe, bin) = install_tree("copy");
    let copy = bin.join("camcraft-cli");
    std::fs::copy(&exe, &copy).expect("copy exe");
    assert_eq!(real_exe(copy.clone()), copy, "a plain file stays as it is");
    assert_eq!(real_exe(exe.clone()), exe, "the installed file stays as it is");
    let why = resolve("posts", Some(&copy), None, Path::is_dir).expect_err("no assets beside the copy");
    assert!(why.starts_with("no posts folder found"), "{why}");
    assert!(why.contains(&bin.join("assets").join("posts").display().to_string()), "{why}");
    assert!(why.ends_with(COPY_HINT), "{why}");
    assert!(COPY_HINT.contains("install folder") && COPY_HINT.contains("symbolic link"), "{COPY_HINT}");
    let _ = std::fs::remove_dir_all(root);
}
