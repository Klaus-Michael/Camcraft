//! Unit tests for `reviewed_heads` (#5280).

use std::collections::BTreeSet;

use crate::reviewed_heads::{
    count_pr, format_counts, is_safety_pr, issue_is_p1_for_pr, parse_pr_json, run, ReadyPr,
    ReviewRecord,
};

const HEAD: &str = "abcdef1234567890abcdef1234567890abcdef12";
const RULE_FROM: &str = "2026-12-01T12:00:00Z";

fn collabs() -> BTreeSet<String> {
    ["mkinney", "qsmits", "NeoTech"].into_iter().map(str::to_string).collect()
}

fn pr(body: &str, files: &[&str], records: Vec<ReviewRecord>) -> ReadyPr {
    ReadyPr {
        number: 9001,
        author: "paulsvc".into(),
        head: HEAD.into(),
        head_committed_date: None,
        created_at: "2026-12-05T00:00:00Z".into(),
        body: body.into(),
        files: files.iter().map(|s| (*s).to_string()).collect(),
        closing_issues: Vec::new(),
        commit_messages: Vec::new(),
        records,
    }
}

fn rec(author: &str, body: String) -> ReviewRecord {
    ReviewRecord {
        author: author.into(),
        editor: None,
        last_edited_at: None,
        timestamp: "2026-12-05T01:00:00Z".into(),
        body,
    }
}

fn good_body(agent: &str, level: &str) -> String {
    format!(
        "<!-- pr-reviewer: {HEAD} -->\nAgent: {agent} · mkinney\nLevel: {level}\nReady to merge\n\n| Command | Outcome |\n|---|---|\n| `cargo test` | ok |"
    )
}

#[test]
fn marker_without_agent_counts_only_before_rule_from() {
    let legacy_before = ReviewRecord {
        author: "mkinney".into(),
        editor: None,
        last_edited_at: None,
        timestamp: "2026-11-30T10:00:00Z".into(),
        body: format!("<!-- pr-reviewer: {HEAD} -->\nReady to merge"),
    };
    let legacy_after = ReviewRecord {
        author: "qsmits".into(),
        editor: None,
        last_edited_at: None,
        timestamp: "2026-12-02T10:00:00Z".into(),
        body: format!("<!-- pr-reviewer: {HEAD} -->\nReady to merge"),
    };
    let p = pr("Agent: worker-1 · paulsvc\nFixes #100", &["crates/app/src/lib.rs"], vec![legacy_before, legacy_after]);
    let c = count_pr(&p, &collabs(), RULE_FROM, &BTreeSet::new());
    assert_eq!(c.have, 1);
    assert_eq!(c.need, 1);
    assert_eq!(c.agents, vec!["old:mkinney"]);
}

#[test]
fn a_contributors_review_counts_like_a_collaborators() {
    // Maintainer's order of 2026-12-10: an outside account's review counts.
    let outsider = rec(
        "someone-outside",
        good_body("rev-9", "normal").replace("rev-9 · mkinney", "rev-9 · someone-outside"),
    );
    let p = pr(
        "Agent: worker-1 · paulsvc\nFixes #100",
        &["crates/app/src/lib.rs"],
        vec![outsider],
    );
    let c = count_pr(&p, &collabs(), RULE_FROM, &BTreeSet::new());
    assert_eq!(c.have, 1);
    assert_eq!(c.need, 1);
}

#[test]
fn author_own_agent_id_and_mismatched_or_missing_account_are_ignored() {
    let same_agent = rec("mkinney", good_body("worker-1", "normal"));
    let mismatch_acct = rec(
        "qsmits",
        format!(
            "<!-- pr-reviewer: {HEAD} -->\nAgent: rev-2 · mkinney\nLevel: normal\n\n| Cmd | Res |\n|---|---|\n| ok | ok |"
        ),
    );
    let missing_acct = rec(
        "qsmits",
        format!(
            "<!-- pr-reviewer: {HEAD} -->\nAgent: rev-3\nLevel: normal\n\n| Cmd | Res |\n|---|---|\n| ok | ok |"
        ),
    );
    let p = pr(
        "Agent: worker-1 · paulsvc\nFixes #100",
        &["crates/app/src/lib.rs"],
        vec![same_agent, mismatch_acct, missing_acct],
    );
    let c = count_pr(&p, &collabs(), RULE_FROM, &BTreeSet::new());
    assert_eq!(c.have, 0);
    assert_eq!(c.need, 1);
}

#[test]
fn p1_pr_with_one_review_needs_two_including_post_open_and_commit_refs() {
    let rev = rec("mkinney", good_body("rev-1", "safety floor (P1)"));
    let mut p = pr("Agent: worker-1 · paulsvc", &["crates/app/src/lib.rs"], vec![rev]);
    p.commit_messages = vec!["fix: something\n\nRefs #100".into()];
    assert!(issue_is_p1_for_pr(
        &[
            ("labeled".into(), "P1".into(), "2026-12-04T00:00:00Z".into()),
            ("unlabeled".into(), "P1".into(), "2026-12-06T00:00:00Z".into()),
        ],
        &p.created_at
    ));
    assert!(issue_is_p1_for_pr(
        &[("labeled".into(), "P1".into(), "2026-12-06T00:00:00Z".into())],
        &p.created_at
    ));
    let mut p1 = BTreeSet::new();
    p1.insert(100);
    let c = count_pr(&p, &collabs(), RULE_FROM, &p1);
    assert_eq!(c.have, 1);
    assert_eq!(c.need, 2);
    assert_eq!(format_counts(&[c]).trim(), format!("9001 paulsvc {HEAD} 1/2 rev-1"));
}

#[test]
fn review_from_the_pr_author_account_is_not_counted() {
    // #8139: the PR author account cannot review its own PR, also not with an
    // invented agent id, and its own legacy record does not count either.
    let invented_agent = rec(
        "paulsvc",
        format!(
            "<!-- pr-reviewer: {HEAD} -->\nAgent: fake-rev · paulsvc\nLevel: normal\nReady to merge\n\n| Cmd | Res |\n|---|---|\n| ok | ok |"
        ),
    );
    let legacy_own = ReviewRecord {
        author: "paulsvc".into(),
        editor: None,
        last_edited_at: None,
        timestamp: "2026-11-30T10:00:00Z".into(),
        body: format!("<!-- pr-reviewer: {HEAD} -->\nReady to merge"),
    };
    let p = pr(
        "Agent: worker-1 · paulsvc\nFixes #100",
        &["crates/app/src/lib.rs"],
        vec![invented_agent, legacy_own],
    );
    let c = count_pr(&p, &collabs(), RULE_FROM, &BTreeSet::new());
    assert_eq!(c.have, 0);
    assert_eq!(c.need, 1);
}

#[test]
fn a_collaborator_author_account_gives_a_counted_review_of_another_agent() {
    // #8139 rework (PR #8198 change request): the author-account refusal is
    // for an outside author only. A different agent id of a collaborator
    // author account counts (review.md **Each record names its agent**: the
    // account does not decide this). The PR body's own agent id still does
    // not count.
    let same_account_other_agent = rec("mkinney", good_body("rev-7", "normal"));
    let own_agent = rec("mkinney", good_body("worker-9", "normal"));
    let mut p = pr(
        "Agent: worker-9 · mkinney\nFixes #100",
        &["crates/app/src/lib.rs"],
        vec![same_account_other_agent, own_agent],
    );
    p.author = "mkinney".into();
    let c = count_pr(&p, &collabs(), RULE_FROM, &BTreeSet::new());
    assert_eq!(c.have, 1);
    assert_eq!(c.agents, vec!["rev-7"]);
}

#[test]
fn record_edited_after_the_head_push_is_not_counted() {
    // #8139: an edit after the push of the head can put its marker into an
    // old review. The author's own edit passes the editor checks alone.
    let edited_after_push = ReviewRecord {
        author: "mkinney".into(),
        editor: Some("mkinney".into()),
        last_edited_at: Some("2026-12-05T02:00:00Z".into()),
        timestamp: "2026-12-04T01:00:00Z".into(),
        body: good_body("rev-4", "normal"),
    };
    let clean = rec("mkinney", good_body("rev-5", "normal"));
    let mut p = pr(
        "Agent: worker-1 · paulsvc\nFixes #100",
        &["crates/app/src/lib.rs"],
        vec![edited_after_push, clean],
    );
    p.head_committed_date = Some("2026-12-04T12:00:00Z".into());
    let c = count_pr(&p, &collabs(), RULE_FROM, &BTreeSet::new());
    assert_eq!(c.have, 1);
    assert_eq!(c.agents, vec!["rev-5"]);
}

#[test]
fn a_review_of_the_head_edited_by_its_own_account_counts() {
    // #8139 rework (PR #8198 change request): the edit refusal is for a
    // record submitted before the head push and edited after it. A review
    // submitted after the push, edited later to add a row (review.md
    // **Review tier**), is a review of the head and counts.
    let edited_rows = ReviewRecord {
        author: "mkinney".into(),
        editor: Some("mkinney".into()),
        last_edited_at: Some("2026-12-04T14:00:00Z".into()),
        timestamp: "2026-12-04T13:00:00Z".into(),
        body: good_body("rev-8", "normal"),
    };
    let mut p = pr(
        "Agent: worker-1 · paulsvc\nFixes #100",
        &["crates/app/src/lib.rs"],
        vec![edited_rows],
    );
    p.head_committed_date = Some("2026-12-04T12:00:00Z".into());
    let c = count_pr(&p, &collabs(), RULE_FROM, &BTreeSet::new());
    assert_eq!(c.have, 1);
    assert_eq!(c.agents, vec!["rev-8"]);
}

#[test]
fn record_edited_by_different_or_deleted_account_is_ignored() {
    let edited = ReviewRecord {
        author: "mkinney".into(),
        editor: Some("paulsvc".into()),
        last_edited_at: Some("2026-12-05T02:00:00Z".into()),
        timestamp: "2026-12-05T01:00:00Z".into(),
        body: good_body("rev-1", "normal"),
    };
    let deleted_editor = ReviewRecord {
        author: "mkinney".into(),
        editor: None,
        last_edited_at: Some("2026-12-05T02:00:00Z".into()),
        timestamp: "2026-12-05T01:00:00Z".into(),
        body: good_body("rev-2", "normal"),
    };
    let p = pr("Agent: worker-1 · paulsvc\nFixes #100", &["crates/app/src/lib.rs"], vec![edited, deleted_editor]);
    let c = count_pr(&p, &collabs(), RULE_FROM, &BTreeSet::new());
    assert_eq!(c.have, 0);
}

#[test]
fn missing_evidence_rows_or_not_built_with_table_is_ignored_and_parenthetical_level_counts() {
    let no_table = rec(
        "mkinney",
        format!("<!-- pr-reviewer: {HEAD} -->\nAgent: rev-1 · mkinney\nLevel: normal\nReady to merge"),
    );
    let not_built_with_table = rec(
        "mkinney",
        format!(
            "<!-- pr-reviewer: {HEAD} -->\nAgent: rev-2 · mkinney\nLevel: normal\nNot built - needs a maintainer look\n\n| Light | Result |\n|---|---|\n| gate | Not run |"
        ),
    );
    let valid_note_level = rec("mkinney", good_body("rev-3", "normal (0 hits in safety diff)"));
    let p = pr(
        "Agent: worker-1 · paulsvc\nFixes #100",
        &["crates/app/src/lib.rs"],
        vec![no_table, not_built_with_table, valid_note_level],
    );
    let c = count_pr(&p, &collabs(), RULE_FROM, &BTreeSet::new());
    assert_eq!(c.have, 1);
    assert_eq!(c.agents, vec!["rev-3"]);
}

#[test]
fn is_safety_pr_covers_geometry_src_only() {
    assert!(is_safety_pr(&["crates/geometry/src/lib.rs".into()]));
    assert!(!is_safety_pr(&["crates/geometry/tests/foo.rs".into()]));
    assert!(!is_safety_pr(&["crates/app/src/lib.rs".into()]));
}

#[test]
fn empty_pr_body_and_paged_graphql_parse_cleanly() {
    let first_page = format!(
        r#"{{"data":{{"repository":{{"pullRequest":{{"number":42,"isDraft":false,"state":"OPEN","createdAt":"2026-12-05T00:00:00Z","headRefOid":"{HEAD}","body":"","author":{{"login":"paulsvc"}},"closingIssuesReferences":{{"nodes":[{{"number":77}}]}},"commits":{{"nodes":[{{"commit":{{"message":"init","oid":"{HEAD}","committedDate":"2026-12-05T00:30:00Z"}}}}]}},"files":{{"pageInfo":{{"hasNextPage":true,"endCursor":"c1"}},"nodes":[{{"path":"crates/app/src/a.rs"}}]}},"reviews":{{"pageInfo":{{"hasNextPage":false,"endCursor":null}},"nodes":[]}},"comments":{{"pageInfo":{{"hasNextPage":false,"endCursor":null}},"nodes":[]}}}}}}}}}}"#
    );
    let second_page = r#"{"data":{"repository":{"pullRequest":{"files":{"pageInfo":{"hasNextPage":false,"endCursor":null},"nodes":[{"path":"crates/geometry/src/b.rs"}]}}}}}"#;
    let parsed = parse_pr_json(&first_page, "NeoTech", "Camcraft", 42, |_| Ok(second_page.into()))
        .expect("parse")
        .expect("open ready");
    assert_eq!(parsed.body, "");
    assert_eq!(parsed.head_committed_date.as_deref(), Some("2026-12-05T00:30:00Z"));
    assert_eq!(parsed.closing_issues, vec![77]);
    assert_eq!(parsed.files, vec!["crates/app/src/a.rs", "crates/geometry/src/b.rs"]);
}

#[test]
fn run_filters_completed_prs_in_multi_mode_and_isolates_p1_across_prs() {
    let mut calls = 0usize;
    let out = run(Some("NeoTech/Camcraft"), None, |args| {
        calls += 1;
        if args[0] == "api" && args[1].ends_with("/collaborators") {
            return Ok("mkinney\n".into());
        }
        if args[0] == "pr" && args[1] == "view" {
            return Ok("2026-12-01T12:00:00Z\n".into());
        }
        if args[0] == "issue" && args[1] == "list" {
            return Ok("".into());
        }
        if args[0] == "pr" && args[1] == "list" {
            return Ok("1\n2\n".into());
        }
        if args[0] == "api" && args[1] == "graphql" {
            let is_pr1 = args.contains(&"number=1");
            let created = if is_pr1 { "2026-12-04T00:00:00Z" } else { "2026-12-06T00:00:00Z" };
            let rev = format!("<!-- pr-reviewer: {HEAD} -->\\nAgent: rev-1 · mkinney\\nLevel: safety floor\\n\\n| C | R |\\n|---|---|\\n| ok | ok |");
            return Ok(format!(
                r#"{{"data":{{"repository":{{"pullRequest":{{"number":{},"isDraft":false,"state":"OPEN","createdAt":"{created}","headRefOid":"{HEAD}","body":"Fixes #100","author":{{"login":"paulsvc"}},"closingIssuesReferences":{{"nodes":[]}},"commits":{{"nodes":[]}},"files":{{"pageInfo":{{"hasNextPage":false,"endCursor":null}},"nodes":[{{"path":"crates/app/src/a.rs"}}]}},"reviews":{{"pageInfo":{{"hasNextPage":false,"endCursor":null}},"nodes":[{{"author":{{"login":"mkinney"}},"editor":null,"lastEditedAt":null,"submittedAt":"2026-12-06T01:00:00Z","body":"{rev}"}}]}},"comments":{{"pageInfo":{{"hasNextPage":false,"endCursor":null}},"nodes":[]}}}}}}}}}}"#,
                if is_pr1 { 1 } else { 2 }
            ));
        }
        if args[0] == "api" && args[1].contains("/issues/100/events") {
            return Ok("labeled\tP1\t2026-12-03T00:00:00Z\nunlabeled\tP1\t2026-12-05T00:00:00Z\n".into());
        }
        Err(format!("unexpected gh call #{calls}: {args:?}"))
    })
    .expect("run");
    // PR 1 opened while #100 was P1 -> 1/2 (printed); PR 2 opened after P1 removed -> 1/1 (filtered out).
    assert_eq!(out, format!("1 paulsvc {HEAD} 1/2 rev-1\n"));
}

#[test]
fn merge_plan_parse_rejects_incompatible_reviewed_heads_flags() {
    let err = crate::merge_plan_git::parse(&[
        "--reviewed-heads".into(),
        "--delta".into(),
        "1".into(),
        "--reviewed".into(),
        HEAD.into(),
    ])
    .expect_err("must reject");
    assert!(err.contains("--reviewed-heads"), "{err}");

    let err2 = crate::merge_plan_git::parse(&["--reviewed-heads".into(), "1".into(), "2".into()])
        .expect_err("must reject > 1 PR");
    assert!(err2.contains("at most one"), "{err2}");
}
