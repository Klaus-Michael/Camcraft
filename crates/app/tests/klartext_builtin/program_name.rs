//! #7014: the name the Post window shows is the name the Klartext post writes after BEGIN PGM and END PGM.
//! Provenance: our own fixtures; the program forms follow the iTNC 530 user's manual (BEGIN PGM name MM).

use camcraft_app::commands::{History, SetProgramInfo};
use camcraft_app::schema::{PostRef, ProgramInfo};
use camcraft_app::{posting, project, world::new_world};
use flecs_ecs::prelude::World;

fn state(world: &World, number: Option<u32>, comment: Option<&str>) {
    let info = ProgramInfo { number, comment: comment.map(str::to_owned) };
    if info == posting::program_info(world) {
        return; // the document already states it (the command refuses an empty step)
    }
    let mut history = History::default();
    history.execute(world, SetProgramInfo::new(world, info).expect("a valid identity"));
}

/// The names written by the BEGIN PGM and END PGM blocks, and the comment lines that follow BEGIN.
fn blocks(nc: &str) -> (String, String, Vec<String>) {
    let name_of = |prefix: &str| {
        let line = nc.lines().find(|l| l.contains(prefix)).unwrap_or_else(|| panic!("no {prefix} block in {nc}"));
        let words: Vec<&str> = line.split_whitespace().collect();
        let at = words.iter().position(|w| *w == "PGM").expect("PGM word");
        words[at + 1].to_owned()
    };
    let comments = nc.lines().filter(|l| l.contains("; TESTONLY")).map(str::to_owned).collect();
    (name_of("BEGIN PGM"), name_of("END PGM"), comments)
}

fn post_after_reload(world: &World) -> (String, World) {
    let saved = serde_json::to_string(&project::collect(world)).expect("save");
    let reopened = new_world();
    project::open_noted(&reopened, &saved).expect("reopen");
    let nc = posting::post_setup_unwritten(&reopened).expect("posts").program;
    (nc, reopened)
}

#[test]
fn the_shown_name_is_the_name_of_both_blocks_after_save_and_reload() {
    for (number, comment, expected) in
        [(None, Some("TESTONLY"), "CAMCRAFT"), (Some(3155), Some("TESTONLY"), "3155"), (Some(7), None, "7"), (None, None, "CAMCRAFT")]
    {
        let world = super::generated_contour_and_face();
        state(&world, number, comment);
        let (nc, reopened) = post_after_reload(&world);
        let (begin, end, comments) = blocks(&nc);
        assert_eq!((begin.as_str(), end.as_str()), (expected, expected), "{nc}");
        let shown = posting::posted_program_name(&posting::post_of(&reopened), &posting::program_info(&reopened), 1)
            .expect("valid identity");
        assert_eq!(shown.as_deref(), Some(expected), "the Post window shows the posted name");
        assert_eq!(comments.len(), usize::from(comment.is_some()), "the comment is a comment line: {nc}");
    }
}

#[test]
fn another_post_states_no_klartext_name_and_a_bad_number_is_refused_by_name() {
    let info = ProgramInfo { number: Some(3155), comment: None };
    assert_eq!(posting::posted_program_name(&PostRef::Named("Fanuc".into()), &info, 1), Ok(None));
    let klartext = PostRef::Named(posting::KLARTEXT_POST.into());
    let bad = ProgramInfo { number: Some(10_000), comment: None };
    let why = posting::posted_program_name(&klartext, &bad, 1).expect_err("outside 1 to 9999");
    assert!(why.contains("program number 10000") && why.contains("9999"), "{why}");
    let last = ProgramInfo { number: Some(9999), comment: None };
    let why = posting::posted_program_name(&klartext, &last, 2).expect_err("second program past 9999");
    assert!(why.contains("past O9999"), "{why}");
    assert_eq!(posting::posted_program_name(&klartext, &last, 1), Ok(Some("9999".to_owned())));
}

/// The help of `set_program` says what the Klartext post really writes: the number or CAMCRAFT is the
/// name, the comment is not (#7014). Before the fix it called the comment "the program's name on Heidenhain".
#[test]
fn the_set_program_help_names_the_klartext_rule() {
    let mut server = camcraft_app::mcp::Server::new();
    server.handle(&serde_json::json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": { "protocolVersion": "2025-06-18" } }));
    let reply = server.handle(&serde_json::json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list" })).expect("reply");
    let tools = reply["result"]["tools"].as_array().expect("tools");
    let help = tools.iter().find(|t| t["name"] == "set_program").and_then(|t| t["description"].as_str()).expect("listed");
    assert!(help.contains("not on Heidenhain Klartext"), "{help}");
    assert!(help.contains("BEGIN PGM and END PGM hold the number, or CAMCRAFT"), "{help}");
    assert!(!help.contains("(the program's name on Heidenhain and SINUMERIK)"), "{help}");
}


#[test]
fn the_comment_preview_matches_the_actual_klartext_comment() {
    // All these comments pass the common validation, including punctuation
    // Klartext replaces with individual spaces.
    for comment in ["ALLOWANCE 0,5 MM", "A:  B!? C-._", "A=1+2", "A  B"] {
        let world = super::generated_contour_and_face();
        state(&world, None, Some(comment));
        let (nc, reopened) = post_after_reload(&world);
        let preview = posting::klartext_program_comment(&posting::program_info(&reopened))
            .expect("valid identity").expect("comment");
        assert!(
            nc.lines().any(|line| line.split_once("; ").is_some_and(|(_, text)| text == preview)),
            "{comment:?} preview {preview:?} does not match {nc}"
        );
    }
}
