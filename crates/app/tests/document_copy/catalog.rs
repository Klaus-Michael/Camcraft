// Provenance: our own pins of the document copy over CamCraft's example
// catalog and the first-* examples (#7054 S1, plan 1.4 step 1).
use std::path::PathBuf;

use camcraft_app::document_copy::Staged;
use camcraft_app::{project, world};

use super::support::{assert_same_mounts, copy_of, open, repo};

/// Each catalog case, as `<family>/<case>`, in name order.
fn catalog_cases() -> Vec<String> {
    let root = repo("examples/catalog");
    let mut out = Vec::new();
    for family in std::fs::read_dir(&root).expect("catalog").flatten().filter(|e| e.path().is_dir()) {
        for case in std::fs::read_dir(family.path()).expect("family").flatten().filter(|e| e.path().is_dir()) {
            out.push(format!("{}/{}", family.file_name().to_string_lossy(), case.file_name().to_string_lossy()));
        }
    }
    out.sort();
    out
}

pub fn case_file(case: &str) -> PathBuf {
    let name = case.rsplit('/').next().unwrap_or(case);
    repo(&format!("examples/catalog/{case}/{name}.camproj"))
}

/// The first-* example projects.
fn first_examples() -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = std::fs::read_dir(repo("examples"))
        .expect("examples folder")
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            let name = p.file_name().and_then(|n| n.to_str()).unwrap_or_default();
            name.starts_with("first-") && name.ends_with(".camproj")
        })
        .collect();
    out.sort();
    out
}

fn posts_the_same(cases: &[PathBuf]) {
    for path in cases {
        let label = path.file_stem().and_then(|s| s.to_str()).unwrap_or("case").to_owned();
        let started = std::time::Instant::now();
        let live = open(path);
        let copy = copy_of(&live);
        assert_same_mounts(&label, &live, &copy);
        eprintln!("copy-post {label} elapsed={:.1}s", started.elapsed().as_secs_f64());
    }
}

macro_rules! cases {
    ($($(#[$attr:meta])* $test:ident => $case:literal,)*) => {
        const PINNED: &[&str] = &[$($case),*];
        $(
            #[test]
            $(#[$attr])*
            fn $test() {
                posts_the_same(&[case_file($case)]);
            }
        )*
    };
}

mod the_copy_posts_the_catalog_byte_for_byte {
    use super::*;

    cases! {
        adaptive_pocket => "2d/adaptive-pocket",
        contour_tabs => "2d/contour-tabs",
        drill_overfeed => "2d/drill-overfeed",
        edge_work => "2d/edge-work",
        first_part => "2d/first-part",
        hole_work => "2d/hole-work",
        qa_q01_plate => "2d/qa-q01-plate",
        slots => "2d/slots",
        rest => "3d/rest",
        rough_finish => "3d/rough-finish",
        sinker => "edm/sinker",
        five_axis => "multiaxis/five-axis",
        guided => "multiaxis/guided",
        indexed => "multiaxis/indexed",
        #[ignore = "heavy lane (#7054 multiaxis/wrap-right-inch): two posts exceed the 60 s debug budget - run with --release -- --ignored"]
        wrap_right_inch => "multiaxis/wrap-right-inch",
        #[ignore = "heavy lane (#7054 multiaxis/wrapped): two posts are near the 60 s debug budget - run with --release -- --ignored"]
        wrapped => "multiaxis/wrapped",
        probe_face => "probing/probe-face",
        bushing => "turning/bushing",
        cone_thread => "turning/cone-thread",
        contour_finishes => "turning/contour-finishes",
        groove_part_off => "turning/groove-part-off",
        taper_finish => "turning/taper-finish",
    }

    #[test]
    fn first_examples_post_the_same() {
        let cases = first_examples();
        assert!(cases.len() >= 4, "the first-* examples: {cases:?}");
        posts_the_same(&cases);
    }
    /// Every catalog case has its test above.
    #[test]
    fn each_case_is_pinned() {
        assert_eq!(catalog_cases(), PINNED);
    }
}

/// The copy saves as the document: collect on the copy writes the same
/// text as collect on the live world.
#[test]
fn a_copy_of_a_collected_document_collects_the_same() {
    for path in first_examples().iter().chain([case_file("2d/first-part"), case_file("3d/rest")].iter()) {
        let live = open(path);
        let copy = copy_of(&live);
        let a = project::save_text(&live).expect("save live");
        let b = project::save_text(copy.world()).expect("save copy");
        assert!(a == b, "{}: the copy saves other text", path.display());
    }
}

/// The copy opens without a note: a note is a migration, and a copy is
/// never older than this build.
#[test]
fn a_copy_has_no_load_notes() {
    for path in first_examples() {
        let live = open(&path);
        let file = project::collect(&live);
        let copy = world::new_world();
        let notes = project::apply_noted(&copy, file).expect("the copy opens");
        assert!(notes.is_empty(), "{}: notes {notes:?}", path.display());
        assert!(Staged::of(&live).and_then(Staged::into_world).is_ok(), "{}", path.display());
    }
}
