//! #7049: a split Klartext export gives each file its own `BEGIN PGM` name.
//! Two setups posted with One file per setup used to write the same name
//! (`203`, or `CAMCRAFT`) in both files. Now file k is program k: a stated
//! number counts up (203, 204), as the one-file-per-operation export does,
//! and without a number the names are CAMCRAFT, CAMCRAFT2. The Post page map
//! (`posting::posted_program_names`) states the same names before the export.
//! A count past 9999 is refused by name. The ISO posts are unchanged.
//!
//! Provenance: our own fixtures (the two-setup job of `flipped_setup.rs`);
//! the program forms follow the iTNC 530 user's manual (BEGIN PGM name MM).
//! Gate map: covers app::posting_mounts, app::posting_program,
//! assets/posts/heidenhain-klartext.cps.

use camcraft_app::commands::{History, SetPostOptions, SetProgramInfo, SetSetupPost};
use camcraft_app::posting;
use camcraft_app::schema::{PostOptions, PostRef, ProgramInfo};
use flecs_ecs::prelude::World;

use super::flipped_setup::two_setups;

fn number(world: &World, number: Option<u32>) {
    if number.is_some() {
        let info = ProgramInfo { number, comment: None };
        History::default().execute(world, SetProgramInfo::new(world, info).expect("a valid identity"));
    }
}

/// The program of each file, or the refusal.
fn split(world: &World, tag: &str) -> Result<Vec<String>, String> {
    let dir = std::env::temp_dir().join(format!("camcraft-7049-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    let out = posting::post_mounts(world, &dir.join("PLATE.H")).map(|files| files.iter().map(|f| f.posted.program.clone()).collect());
    let _ = std::fs::remove_dir_all(&dir);
    out
}

/// The word after `PGM` in the first line that holds `prefix`.
fn name(nc: &str, prefix: &str) -> String {
    let line = nc.lines().find(|l| l.contains(prefix)).unwrap_or_else(|| panic!("no {prefix} block in {nc}"));
    let words: Vec<&str> = line.split_whitespace().collect();
    let at = words.iter().position(|w| *w == "PGM").expect("PGM word");
    words[at + 1].to_owned()
}

#[test]
fn each_file_of_a_split_klartext_export_has_its_own_program_name() {
    for (stated, expected) in [(Some(203), ["203", "204"]), (None, ["CAMCRAFT", "CAMCRAFT2"])] {
        let world = two_setups(true);
        number(&world, stated);
        let programs = split(&world, if stated.is_some() { "numbered" } else { "blank" }).expect("posts");
        let begin: Vec<String> = programs.iter().map(|nc| name(nc, "BEGIN PGM")).collect();
        let end: Vec<String> = programs.iter().map(|nc| name(nc, "END PGM")).collect();
        assert_eq!(begin, expected, "{programs:?}");
        assert_eq!(end, expected, "END PGM closes the program it began");
        assert!(programs[0].contains("Q339=+1") && programs[1].contains("Q339=+2"), "file order is setup order");
        // The Post page states the same map before the export.
        let map = posting::posted_program_names(&world).expect("a valid identity");
        let shown: Vec<&str> = map.iter().map(|(_, n)| n.as_str()).collect();
        assert_eq!(shown, expected);
        assert_eq!((map[0].0.as_str(), map[1].0.as_str()), ("Setup1", "Setup2"), "{map:?}");
    }
}

#[test]
fn a_split_export_past_program_9999_is_refused_by_name() {
    let world = two_setups(false);
    number(&world, Some(9999));
    let why = split(&world, "past").expect_err("program 2 would be 10000");
    assert!(why.contains("program 2 would be number 10000, past O9999 - state a lower program number"), "{why}");
    let map = posting::posted_program_names(&world).expect_err("the map refuses it too");
    assert_eq!(map, why);
    assert_eq!(posting::verify_report(&world).problems, [why], "#8606: and so does verify");
    // The last number is a number: two files fit under it.
    let world = two_setups(false);
    number(&world, Some(9998));
    assert_eq!(posting::verify_report(&world).problems, Vec::<String>::new());
    assert!(split(&world, "last").is_ok());
}

#[test]
fn one_file_and_an_iso_split_keep_their_names() {
    // One setup posts one file: no map, and the name is the number (program_name.rs pins the file).
    let world = two_setups(false);
    let single = PostOptions { between_setups: camcraft_app::schema::BetweenSetups::Pause, ..posting::post_options(&world) };
    History::default().execute(&world, SetPostOptions::new(&world, single).expect("one program"));
    assert_eq!(posting::posted_program_names(&world), Ok(Vec::new()));
    // The ISO Heidenhain post numbers each file as before: both files carry the stated number.
    let world = two_setups(false);
    number(&world, Some(203));
    for setup in ["Setup1", "Setup2"] {
        let post = Some(PostRef::Named("Heidenhain".into()));
        History::default().execute(&world, SetSetupPost::new(&world, setup, post).expect("ISO post"));
    }
    assert_eq!(posting::posted_program_names(&world), Ok(Vec::new()), "the ISO post states no Klartext name");
    let programs = split(&world, "iso").expect("posts");
    let first: Vec<&str> = programs.iter().map(|nc| nc.lines().next().unwrap_or_default()).collect();
    assert_eq!(first.len(), 2);
    assert_eq!(first[0], first[1], "{programs:?}");
    assert!(first[0].contains("203"), "{first:?}");
}
