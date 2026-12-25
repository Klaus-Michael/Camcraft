//! Provenance: our own refusal summaries over the findings of a post (#5490, #5859).

use camcraft_app::testkit;
use super::*;
use crate::state::State;
use camcraft_app::operation::post_warning;
use camcraft_app::post::PostWarning;
use camcraft_app::post_refusal_groups::warning_list;
use camcraft_app::schema::Toolpath;

fn with_warnings(operations: &[(&str, &[Warning])]) -> State {
    let mut state = State::new();
    crate::egui_app::world::seed(&mut state);
    let seed = model::find_by_name(&state.world, "Contour1").expect("seed operation");
    let operation = model::operation_of(&state.world, &seed).expect("operation");
    for (name, warnings) in operations {
        let entity = model::find_by_name(&state.world, name)
            .unwrap_or_else(|| testkit::model(&state.world, name));
        entity
            .entity_view(&state.world)
            .set(operation.clone())
            .set(Toolpath::new(Default::default(), warnings.to_vec()));
    }
    state
}

/// The findings of `operation` as the post carries them.
fn found(operation: &str, warnings: &[Warning]) -> Vec<PostWarning> {
    warnings.iter().map(|w| post_warning(operation, format!("{operation}: {w}"), w)).collect()
}

/// The refusal of one mount's file by `findings`, as the post gives it.
fn mounted(findings: Vec<PostWarning>) -> Refusal {
    let texts: Vec<String> = findings.iter().map(|f| f.text.clone()).collect();
    Refusal { reason: format!("post blocked - Mill: Fanuc: {}", warning_list(&texts)), findings, hint: String::new(), ..Refusal::default() }
}

#[test]
fn post_refusal_groups_92_consecutive_findings_of_one_kind() {
    let warnings: Vec<_> = (48..=139)
        .map(|at| Warning::ShankHit { at, part: false, point: None, short_mm: 0.0 })
        .collect();
    let state = with_warnings(&[("Contour1", &warnings)]);
    let summary = from_refusal(&state.world, &mounted(found("Contour1", &warnings))).expect("findings");
    assert_eq!(
        summary.findings,
        ["Contour1: shank/holder collides with uncut stock on moves 48-139 (92 moves)",]
    );
}

#[test]
fn shank_hits_of_one_cause_group_together_through_their_spots() {
    // #6716: each move's finding names its own spot and shortfall -
    // measurements of where the band struck, not what it is. The post
    // refusal groups them as the one cause they are, not one line per
    // spot.
    let warnings: Vec<_> = (4..=9)
        .map(|at| Warning::ShankHit {
            at,
            part: false,
            point: Some([at as f64, 2.0, 3.0]),
            short_mm: 0.1 + at as f64 * 0.01,
        })
        .collect();
    let state = with_warnings(&[("Contour1", &warnings)]);
    let summary = from_refusal(&state.world, &mounted(found("Contour1", &warnings))).expect("findings");
    assert_eq!(
        summary.findings,
        ["Contour1: shank/holder collides with uncut stock on moves 4-9 (6 moves)"],
    );
}

#[test]
fn post_refusal_groups_only_equivalent_findings_on_the_same_operation() {
    let contour = [
        Warning::ShankHit { at: 8, part: false, point: None, short_mm: 0.0 },
        Warning::ShankHit { at: 4, part: false, point: None, short_mm: 0.0 },
        Warning::ShankHit { at: 5, part: false, point: None, short_mm: 0.0 },
        Warning::ShankHit { at: 4, part: false, point: None, short_mm: 0.0 },
        Warning::ShankHit { at: 4, part: true, point: None, short_mm: 0.0 },
        Warning::HolderHit {
            at: 4,
            part: false,
            short_mm: 0.5,
        },
        Warning::HolderHit {
            at: 5,
            part: false,
            short_mm: 0.7,
        },
        Warning::Crossing { moves: [4, 8] },
    ];
    let finishing = [
        Warning::ShankHit { at: 4, part: false, point: None, short_mm: 0.0 },
        Warning::ShankHit { at: 5, part: false, point: None, short_mm: 0.0 },
    ];
    let name = "Contour2: finishing";
    let state = with_warnings(&[("Contour1", &contour), (name, &finishing)]);
    let mut findings = found("Contour1", &contour);
    findings.extend(found(name, &finishing));
    findings.push("Post engine: unsupported setting".into());
    let summary = from_refusal(&state.world, &mounted(findings)).expect("findings");
    assert_eq!(
        summary.findings,
        [
            "Contour1: shank/holder collides with uncut stock on moves 4-5, 8 (3 moves, 4 findings)",
            "Contour1: shank/holder at move 4 collides with the part or an island",
            "Contour1: holder body at move 4 rubs the uncut stock - 0.500 mm short of clearance",
            "Contour1: holder body at move 5 rubs the uncut stock - 0.700 mm short of clearance",
            "Contour1: feed moves 4 and 8 cross in XY at shared depth",
            "Contour2: finishing: shank/holder collides with uncut stock on moves 4-5 (2 moves)",
            "Post engine: unsupported setting",
        ]
    );
}

#[test]
fn post_refusal_requires_a_reported_body_hit_to_use_the_flute_cause() {
    let flute = Warning::FluteShort {
        at: 4,
        flute_mm: 15.0,
        depth_mm: 32.0,
    };
    let shank = Warning::ShankHit { at: 4, part: false, point: None, short_mm: 0.0 };
    let earlier_hit = Warning::ShankHit { at: 3, part: false, point: None, short_mm: 0.0 };
    let rapid = Warning::RapidInStock { at: 4 };
    let state = with_warnings(&[
        ("Contour1", &[flute, shank, earlier_hit, rapid]),
        ("Contour2", &[shank]),
    ]);
    let report = mounted([found("Contour1", &[rapid, earlier_hit]), found("Contour2", &[shank])].concat());
    let summary = from_refusal(&state.world, &report).expect("the post reported three findings");
    assert!(summary.cause.is_none());
}

/// #5645: an enclosure reading of the shank is a body finding. It takes
/// the flute cause and groups by move, as a shank hit does.
#[test]
fn post_refusal_reads_a_shank_enclosure_as_a_body_finding() {
    let flute = Warning::FluteShort {
        at: 4,
        flute_mm: 15.0,
        depth_mm: 32.0,
    };
    let enclosure = |at| Warning::ShankEnclosure {
        at,
        part: false,
        over_mm: 1.5,
    };
    let first = enclosure(4);
    let state = with_warnings(&[("Contour1", &[flute, first, enclosure(5)])]);
    let report = mounted(found("Contour1", &[first, enclosure(5)]));
    let summary = from_refusal(&state.world, &report).expect("findings");
    assert!(
        summary.cause.is_some_and(|cause| cause.contains("15 mm flute")),
        "the flute cause explains the enclosure"
    );
    assert_eq!(
        summary.findings,
        [format!("Contour1: {first} — moves 4-5 (2 moves)")]
    );
}

#[test]
fn post_refusal_keeps_compound_diagnostics_and_names_with_the_separator() {
    let chamfer = Warning::StockChamferGouge { at: 4 };
    let deburr = Warning::StockDeburrGouge { at: 4 };
    let rest = Warning::RestUnjudged {
        at: 5,
        cells: 400,
        claims: 10,
    };
    let shank = Warning::ShankHit { at: 4, part: false, point: None, short_mm: 0.0 };
    let warnings = [
        chamfer,
        Warning::StockChamferGouge { at: 5 },
        deburr,
        Warning::StockDeburrGouge { at: 5 },
        rest,
        shank,
        Warning::ShankHit { at: 5, part: false, point: None, short_mm: 0.0 },
    ];
    let state = with_warnings(&[("Contour1", &warnings)]);
    let summary = from_refusal(&state.world, &mounted(found("Contour1", &warnings))).expect("findings");
    assert_eq!(
        summary.findings,
        [
            format!("Contour1: {chamfer} — moves 4-5 (2 moves)"),
            format!("Contour1: {deburr} — moves 4-5 (2 moves)"),
            format!("Contour1: {rest}"),
            "Contour1: shank/holder collides with uncut stock on moves 4-5 (2 moves)".to_owned(),
        ]
    );

    // The joined text of these two has three pieces, and reading it back gave
    // nothing: a post's own warning stays whole beside the finding.
    let raw = "Post engine: one clause; another clause";
    let report = mounted([found("Contour1", &[shank]), vec![raw.into()]].concat());
    let summary = from_refusal(&state.world, &report).expect("the finding names a move");
    assert_eq!(summary.findings, [format!("Contour1: {shank}"), raw.to_owned()]);

    // The name holds the whole text of the other operation's finding, so the
    // joined text can be cut in two ways. The data names one operation.
    let name = format!("Contour1: {shank}; finishing");
    let next = Warning::ShankHit { at: 5, part: false, point: None, short_mm: 0.0 };
    let state = with_warnings(&[("Contour1", &[shank]), (&name, &[shank, next])]);
    let summary = from_refusal(&state.world, &mounted(found(&name, &[shank, next]))).expect("findings");
    assert_eq!(
        summary.findings,
        [format!("{name}: shank/holder collides with uncut stock on moves 4-5 (2 moves)")]
    );
}

/// #5859: the words say one thing and the data another. The data decides
/// the operation, the kind and the moves, and the reason is not read.
#[test]
fn post_refusal_groups_by_the_data_when_the_words_disagree() {
    let shank = |at| Warning::ShankHit { at, part: false, point: None, short_mm: 0.0 };
    let state = with_warnings(&[("Contour1", &[shank(1), shank(2)]), ("Contour2", &[])]);
    let mut report = mounted(
        [1, 2].map(|k| post_warning("Contour2", format!("Contour1: {}", shank(k)), &shank(k + 7))).to_vec(),
    );
    report.reason = "post blocked - 1 warning(s): Contour1: something else".to_owned();
    let summary = from_refusal(&state.world, &report).expect("findings");
    assert_eq!(
        summary.findings,
        ["Contour2: shank/holder collides with uncut stock on moves 8-9 (2 moves)"]
    );
}

/// #5859: a warning that a post script wrote has no data. Alone it leaves
/// the whole reason on show; a script's text is never read as a finding,
/// not even one that has a finding's words.
#[test]
fn post_refusal_keeps_a_script_warning_as_its_text() {
    let shank = |at| Warning::ShankHit { at, part: false, point: None, short_mm: 0.0 };
    let state = with_warnings(&[("Contour1", &[shank(4), shank(5)])]);
    let copy = format!("Contour1: {}", shank(5));
    let alone = mounted(vec![copy.as_str().into(), "custom: refused".into()]);
    assert!(from_refusal(&state.world, &alone).is_none(), "the whole reason stays on show");
    let report = mounted([found("Contour1", &[shank(4)]), vec![copy.as_str().into(), "custom: refused".into()]].concat());
    let summary = from_refusal(&state.world, &report).expect("findings");
    assert_eq!(summary.findings, [format!("Contour1: {}", shank(4)), copy, "custom: refused".to_owned()]);
}

/// #4422: the offer that the reason ends with stays in the open list. #6126:
/// a reason that already gives its warnings in groups stays as it is.
#[test]
fn post_refusal_keeps_the_offer_and_a_reason_already_in_groups() {
    let shank = |at| Warning::ShankHit { at, part: false, point: None, short_mm: 0.0 };
    let state = with_warnings(&[("Contour1", &[shank(4)])]);
    let mut report = mounted([found("Contour1", &[shank(4)]), vec!["tilted move commands A".into()]].concat());
    report.hint = ". You can select another post.".to_owned();
    let summary = from_refusal(&state.world, &report).expect("findings");
    assert_eq!(summary.findings[1], "tilted move commands A. You can select another post.");

    let many: Vec<_> = (0..400).map(shank).collect();
    let report = mounted(found("Contour1", &many));
    assert!(report.reason.contains("400 warning(s) in 1 group(s)"), "{}", report.reason);
    assert!(from_refusal(&state.world, &report).is_none(), "the grouped reason stays on show");
}

/// #7820, #5859: a refusal that says more than its warnings has them beside
/// `findings`; its whole reason stays on show.
#[test]
fn post_refusal_shows_the_whole_reason_when_the_warnings_are_beside_it() {
    let shank = |at| Warning::ShankHit { at, part: false, point: None, short_mm: 0.0 };
    let state = with_warnings(&[("Contour1", &[shank(4)])]);
    let reason = "post blocked - onCommand swallowed 2 record(s): the program is incomplete and was not written";
    let refused = Refusal { beside: found("Contour1", &[shank(4)]), ..Refusal::from(reason) };
    assert!(from_refusal(&state.world, &refused).is_none(), "no group replaces the reason");
}

#[test]
fn post_refusal_summarizes_live_first_traverse_fixture_warning() {
    let mut state = State::new();
    crate::egui_app::world::seed(&mut state);
    let clamp = testkit::model(&state.world, "Clamp1");
    let facets = camcraft_app::geometry::cube(
        camcraft_app::geometry::Point3::new(150.0, 150.0, 0.0),
        camcraft_app::geometry::Point3::new(160.0, 160.0, 100.0),
    )
    .facets
    .to_vec();
    testkit::land_facets(&state.world, &clamp, facets.into());
    testkit::pin_rev(&state.world, &clamp, 1);
    let tag = camcraft_app::commands::TagFixture::new(&state.world, "Clamp1", None).expect("tag clamp");
    state.history.execute(&state.world, tag);

    let reason = camcraft_app::posting::refusal::post_setup_unwritten(&state.world)
        .expect_err("tall fixture must block post without regeneration");
    let summary = from_refusal(&state.world, &reason).expect("live FirstTraverseLow must be summarized");
    assert!(
        summary
            .findings
            .iter()
            .any(|line| line.contains("Contour1:") && line.contains("Z100.000")),
        "{:?}",
        summary.findings
    );
}
