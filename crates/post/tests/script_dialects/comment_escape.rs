//! #594: every text a post writes inside a comment - the machine's
//! name, the setup, the operation, the tool - is cleaned to the
//! dialect's comment-legal characters, so a name holding `(`, `)`, `;`,
//! `*` or a LinuxCNC active-comment keyword (`MSG,` and kin) never
//! ends, nests or arms a comment. Names without such characters post
//! byte-identical (the conformance and post goldens lock that).
//! Provenance: our own fixtures; comment forms from RS-274 / ISO 6983
//! `( )`, DIN 66025 / Sinumerik `;`, the TNC ISO manual's `; ..*`
//! blocks, and the LinuxCNC G-code manual's active comments.
//!
//! Gate map (#594): covers post::post (the seven assets/posts/*.cps
//! header and comment helpers, the PRELUDE's writeComment default; #5421:
//! the grbl, grblhal, fluidnc and carvera cleaners).
//! Lane shape (M4.4): all tests here run in milliseconds.

use camcraft_post::cl::{Move, MoveKind, Toolpath};
use camcraft_post::geometry::Point3;
use camcraft_post::machine::{parse_mch, Coolant, Machine};
use camcraft_post::post::{cnc, dump, engine, machine, Dump, ProgramId};
use serde_json::json;
use std::path::Path;

/// A machine name opening with a LinuxCNC active keyword, holding both
/// parentheses, the DIN line comment and the TNC block end.
const MACHINE: &str = "MSG, Mill (A); B*";
const OP: &str = "Op (1); debug*";
const TOOL: &str = "EM(6);*";
const SETUP: &str = "Set(up);1";

fn read(rel: &str) -> String {
    let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../").join(rel);
    std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("{rel}: {e}"))
}

fn mill(name: &str) -> serde_json::Value {
    let mut m: serde_json::Value =
        serde_json::from_str(&read("assets/machines/3axis-vmc.mch")).expect("machine json");
    m["name"] = json!(name);
    m
}

fn path() -> Toolpath {
    let p = |x, y, z| Point3 { x, y, z };
    Toolpath::new(vec![
        Move::new(MoveKind::Rapid, p(0.0, 0.0, 10.0), p(5.0, 5.0, 10.0), None),
        Move::new(MoveKind::Plunge, p(5.0, 5.0, 10.0), p(5.0, 5.0, -1.0), Some(200.0)),
        Move::new(MoveKind::Feed, p(5.0, 5.0, -1.0), p(25.0, 5.0, -1.0), Some(800.0)),
        Move::new(MoveKind::Rapid, p(25.0, 5.0, -1.0), p(25.0, 5.0, 10.0), None),
    ])
}

fn mill_stream(rpm: f64) -> String {
    let d = Dump {
        op_name: OP,
        op_kind: "2D Contour",
        setup_name: SETUP,
        tool_number: 3,
        tool_name: TOOL,
        tool_kind: "flat",
        tool_diameter: 6.0,
        rpm,
        clearance_z: 10.0,
        retract_z: 5.0,
        ..Default::default()
    };
    cnc::serialize(&dump(&path(), &d))
}

fn post(stem: &str, m: &serde_json::Value, stream: &str) -> String {
    let out = engine::run(&read(&format!("assets/posts/{stem}.cps")), m, stream)
        .unwrap_or_else(|e| panic!("{stem}: must post: {e}"));
    assert!(out.warnings.is_empty(), "{stem}: {:?}", out.warnings);
    out.program
}

/// A `( )` dialect's line: at most one comment, opened before it closes,
/// running to the end of the line, and no `;` anywhere.
fn assert_paren_line(stem: &str, l: &str) {
    let (o, c) = (l.matches('(').count(), l.matches(')').count());
    assert!(o == c && o <= 1, "{stem}: unbalanced or nested comment {l:?}");
    if let (Some(a), Some(b)) = (l.find('('), l.find(')')) {
        assert!(a < b && b + 1 == l.len(), "{stem}: comment not closed at the end {l:?}");
    }
    assert!(!l.contains(';') && l.is_ascii(), "{stem}: stray delimiter {l:?}");
}

/// LinuxCNC's active comments: a comment opening with one of these
/// keywords is a command, not a note.
fn assert_inert(stem: &str, l: &str) {
    if let Some(i) = l.find('(') {
        let text = l[i + 1..].trim_start().to_ascii_uppercase();
        for k in ["MSG", "DEBUG", "PRINT", "LOG", "PROBEOPEN", "PROBECLOSE", "ABORT"] {
            let armed = text
                .strip_prefix(k)
                .is_some_and(|r| !r.starts_with(|ch: char| ch.is_ascii_alphanumeric()));
            assert!(!armed, "{stem}: active comment {l:?}");
        }
    }
}

#[test]
fn hostile_names_post_well_formed_comments_in_every_mill_dialect() {
    let stream = mill_stream(8000.0);
    let m = mill(MACHINE);
    for stem in ["fanuc", "haas", "mazak", "doosan-dnm", "tormach", "grblhal", "tinyg", "grbl", "mach3"] {
        let nc = post(stem, &m, &stream);
        for l in nc.lines() {
            assert_paren_line(stem, l);
            if stem == "tormach" || stem == "grblhal" {
                assert_inert(stem, l);
            }
        }
        let header = match stem {
            "fanuc" | "mazak" | "doosan-dnm" => "O0001 (MSG, Mill A B*)",
            "haas" => "(MSG, Mill A B*)",
            _ => "(- MSG, Mill A B*)",
        };
        // #4531: the Mazak ISO tape code has upper case letters only.
        let iso = |s: &str| if stem == "mazak" { s.to_uppercase() } else { s.to_string() };
        assert!(nc.lines().any(|l| l == iso(header)), "{stem}: no {header:?}\n{nc}");
        assert!(nc.contains(&iso("OPERATION: Op 1 debug*")), "{stem}:\n{nc}");
        assert!(nc.contains(&iso("SETUP: Set up 1")), "{stem}:\n{nc}");
        assert!(nc.contains(" EM 6 *"), "{stem}: the tool's name, cleaned\n{nc}");
    }

    let nc = post("sinumerik", &m, &stream);
    assert!(nc.lines().any(|l| l == "; MSG, Mill A B*"), "{nc}");
    for l in nc.lines().filter(|l| l.contains(';')) {
        // A line comment: one `;`, and nothing a reader takes for code.
        let b = l.split_once(' ').filter(|(n, _)| n.starts_with('N')).map_or(l, |(_, r)| r);
        assert!(b.starts_with("; ") && b.matches(';').count() == 1, "sinumerik: {l:?}");
        assert!(!b.contains('(') && !b.contains(')') && b.is_ascii(), "sinumerik: {l:?}");
    }

    let nc = post("heidenhain", &m, &stream);
    for l in nc.lines() {
        // Every TNC block ends at its one `*`; a comment opens at one `;`.
        assert!(l.ends_with('*') && l.matches('*').count() == 1, "heidenhain: {l:?}");
        assert!(l.matches(';').count() <= 1 && l.is_ascii(), "heidenhain: {l:?}");
        assert!(!l.contains('(') && !l.contains(')'), "heidenhain: {l:?}");
    }
    assert!(nc.starts_with("%MSG__Mill__A___B_ G71 *\n"), "{nc}");
}

/// #5421: Grbl takes `!` (feed hold) and `~` (cycle start) out of the
/// stream anywhere, a comment included. No name or note keeps one.
#[test]
fn grbl_family_comments_hold_no_real_time_character() {
    let d = Dump {
        op_name: "Rough!~pass", op_kind: "2D Contour", setup_name: "Fix!ture~A", tool_number: 3,
        tool_name: "EM!6~", tool_kind: "flat", tool_diameter: 6.0, rpm: 8000.0,
        clearance_z: 10.0, retract_z: 5.0, ..Default::default()
    };
    let mut m = mill("Sheet 1! go~");
    m["safeRetractZ"] = json!(150.0);
    let id = ProgramId { notes: vec!["Hold! then~ resume".into()], ..Default::default() };
    let options = json!({ "writeMachine": true, "writeToolList": true });
    for stem in ["grbl", "grblhal", "fluidnc", "carvera"] {
        let mut records = dump(&path(), &d);
        // Carvera declares no afterModes: the engine refuses a setup change there by name.
        let mut kept = vec!["(Sheet 1 go)", "(MACHINE: Sheet 1 go)", "SETUP: Fix ture A", "OPERATION: Rough pass", " EM 6", "(Hold then resume)"];
        if stem != "carvera" {
            for (name, value) in [("AfterOperation", "stop"), ("SetupChange", "Flip!~B")] {
                records.insert(0, cnc::Record::Param { name: name.into(), value: json!(value) });
            }
            kept.push("(SETUP CHANGE - NEXT: Flip B)");
        }
        let script = read(&format!("assets/posts/{stem}.cps"));
        let out = engine::run_program_with(&script, &m, &cnc::serialize(&records), &options, &id)
            .unwrap_or_else(|e| panic!("{stem}: must post: {e}"));
        assert!(out.warnings.is_empty(), "{stem}: {:?}", out.warnings);
        let nc = out.program;
        for l in nc.lines() {
            assert!(!l.contains(['!', '~']), "{stem}: a real-time character in {l:?}\n{nc}");
        }
        for text in kept {
            assert!(nc.contains(text), "{stem}: no {text:?}\n{nc}");
        }
        assert!(nc.matches(" EM 6").count() >= 2, "{stem}: the tool list and the tool note\n{nc}");
    }
}

/// #4349: the Doosan DNM header cleans the machine name (a `%` in it
/// would end the tape), and a program number outside O0001-O9999 is
/// refused by name, never clamped onto O9999, another program.
#[test]
fn doosan_dnm_header_cleans_the_name_and_refuses_a_number_past_o9999() {
    let cps = read("assets/posts/doosan-dnm.cps");
    let stream = mill_stream(8000.0);
    let nc = post("doosan-dnm", &mill("DNM 5700 (5AX) 100%"), &stream);
    assert_eq!(nc.lines().nth(1), Some("O0001 (DNM 5700 5AX 100)"), "{nc}");
    assert_eq!(nc.matches('%').count(), 2, "only the tape's own two %: {nc}");
    let m = mill("DNM");
    let id = |number| ProgramId { number, ..Default::default() };
    let ok = engine::run_program_with(&cps, &m, &stream, &json!({}), &id(9999)).expect("O9999 posts");
    assert_eq!(ok.program.lines().nth(1), Some("O9999 (DNM)"), "{}", ok.program);
    for n in [0, 10000] {
        let err = engine::run_program_with(&cps, &m, &stream, &json!({}), &id(n))
            .err()
            .unwrap_or_else(|| panic!("program number {n} must be refused"));
        let text = err.to_string();
        assert!(text.contains(&format!("program number {n} is outside O0001-O9999")), "{text}");
    }
}

#[test]
fn hostile_names_post_well_formed_comments_on_the_lathe() {
    let m = machine::mirror(&Machine {
        model: MACHINE.into(),
        kind: Some("lathe".into()),
        spindle_max: Some(12000.0),
        coolants: vec![Coolant { name: "Flood".into(), m_code: "M8".into() }],
        ..Default::default()
    });
    let mv = |kind, x, z, feed| {
        cnc::Record::Move(cnc::MoveRec {
            kind, x, y: 0.0, z, feed, center: None, ccw: false, plane: Default::default(), abc: None,
        })
    };
    let records = vec![
        cnc::Record::Param { name: "SetupName".into(), value: json!(SETUP) },
        cnc::Record::Param { name: "OperationName".into(), value: json!(OP) },
        cnc::Record::Param { name: "SpindleSpeed".into(), value: json!(1000.0) },
        cnc::Record::Param { name: "WorkOffset".into(), value: json!("G54") },
        cnc::Record::Tool { number: 1, name: TOOL.into() },
        cnc::Record::Section { begin: true },
        mv(MoveKind::Rapid, 20.0, 5.0, None),
        mv(MoveKind::Feed, 20.0, -10.0, Some(200.0)),
        cnc::Record::Section { begin: false },
    ];
    let nc = post("fanuc-lathe", &m, &cnc::serialize(&records));
    for l in nc.lines() {
        assert_paren_line("fanuc-lathe", l);
    }
    assert!(nc.lines().any(|l| l == "O0001 (MSG, Mill A B*)"), "{nc}");
    assert!(nc.contains("(OPERATION: Op 1 debug*"), "{nc}");
    assert!(nc.contains("(T0101 EM 6 *"), "{nc}");

    // The lathe voices a warning through the PRELUDE's writeComment: the
    // (refused) program still parses, its parentheses gone.
    let mut warned = records.clone();
    warned.insert(5, cnc::Record::warn("check (this); now"));
    let out = engine::run(&read("assets/posts/fanuc-lathe.cps"), &m, &cnc::serialize(&warned))
        .expect("runs");
    assert_eq!(out.warnings.len(), 1, "{:?}", out.warnings);
    for l in out.program.lines() {
        let (o, c) = (l.matches('(').count(), l.matches(')').count());
        assert!(o == c && o <= 1, "fanuc-lathe warning echo: {l:?}");
    }
    assert!(out.program.contains("(check  this ; now)"), "{}", out.program);
}

#[test]
fn every_bundled_machine_name_posts_a_single_header_comment() {
    // Shipped files name machines `Tormach 770MX (ML)`, `... (Series I)`.
    // 2000 rpm: inside every Tormach's spindle range.
    let stream = mill_stream(2000.0);
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/machines");
    let mut seen = 0;
    for e in std::fs::read_dir(&dir).expect("machines dir").flatten() {
        let p = e.path();
        if p.extension().and_then(|x| x.to_str()) != Some("mch") {
            continue;
        }
        let text = std::fs::read_to_string(&p).expect("reads");
        let Ok(mch) = parse_mch(&text) else { continue };
        if mch.kind.as_deref() != Some("mill") || !mch.model.starts_with("Tormach") {
            continue;
        }
        let nc = post("tormach", &machine::mirror(&mch), &stream);
        let first = nc.lines().next().unwrap_or_default();
        assert_paren_line(&mch.model, first);
        assert!(first.starts_with("(Tormach "), "{}: {first:?}", mch.model);
        seen += 1;
    }
    assert!(seen >= 10, "the Tormach library posts: {seen}");
}

/// Keep each executable and comment body. A cycle parameter continues the preceding numbered block.
fn klartext_blocks(nc: &str) -> Vec<&str> {
    let mut blocks = Vec::new();
    let mut number = 0;
    for line in nc.lines() {
        if line.starts_with(' ') {
            assert!(blocks.last().is_some_and(|previous: &&str| previous.ends_with('~')), "{line}");
            assert_eq!(line.trim(), "Q339=+2", "the sample's preset cycle continuation");
            blocks.push(line);
            continue;
        }
        let (label, body) = line.split_once(' ').expect("numbered Klartext block");
        assert_eq!(label, number.to_string(), "{line}");
        number += 1;
        if let Some(text) = body.strip_prefix("; ") {
            assert!(text.is_ascii() && !text.contains(['(', ')', ';', '*', '~']), "{line}");
        }
        blocks.push(body);
    }
    blocks
}

fn assert_klartext_header_notes(script: &str, id: &ProgramId, note: &str) {
    let mch = machine::mirror(&parse_mch(include_str!("../../../../assets/machines/fehlmann-picomax55.mch")).unwrap());
    let stream = include_str!("../klartext/contour.cnc");
    let run = |id: &ProgramId| {
        let out = engine::run_program_with(script, &mch, stream, &json!(null), id).unwrap();
        assert!(out.warnings.is_empty(), "{:?}", out.warnings);
        out.program
    };
    let baseline = run(&ProgramId::default());
    let with_notes = run(id);
    let baseline = klartext_blocks(&baseline);
    let with_notes = klartext_blocks(&with_notes);
    let header: Vec<_> = with_notes[1..].iter().map_while(|line| line.strip_prefix("; ")).collect();
    assert!(header.iter().all(|l| l.len() <= 72), "no header block is longer than 72: {header:?}"); // #6547
    assert_eq!(header.join(" "), format!("{note} Reduced accuracy: model bad G0 X999 M3 checked to 0.024 mm"));
    // The only difference allowed is the numbered header comments immediately after BEGIN PGM.
    assert_eq!(with_notes[0], baseline[0]);
    assert_eq!(with_notes[1 + header.len()..], baseline[1..]);
}

#[test]
fn header_notes_use_each_shipped_dialect_and_keep_the_full_surface_bound() {
    let note = "Reduced accuracy: model brick was checked to 0.024 mm, not 0.010 mm";
    let hostile = "Reduced accuracy: model bad) (G0 X999;*\nM3 checked to 0.024 mm";
    let id = ProgramId { notes: vec![note.into(), hostile.into()], ..Default::default() };
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/posts");
    let mut text_posts = 0;
    let mut native_refusals = 0;
    let mut shipped = Vec::new();
    for entry in std::fs::read_dir(dir).expect("shipped posts").flatten() {
        let p = entry.path();
        if p.extension().and_then(|s| s.to_str()) != Some("cps") { continue; }
        let stem = p.file_stem().and_then(|s| s.to_str()).expect("post name");
        shipped.push(stem.to_owned());
        if stem == "heidenhain-klartext" {
            assert_klartext_header_notes(&std::fs::read_to_string(&p).unwrap(), &id, note);
            text_posts += 1;
            continue;
        }
        let mut mch = mill("Test mill");
        if stem.contains("lathe") { mch["kind"] = json!("lathe"); }
        if stem.contains("wire") { mch["kind"] = json!("wire-edm"); }
        if stem.contains("sinker") { mch["kind"] = json!("sinker-edm"); }
        if stem.contains("plasma") { mch["kind"] = json!("plasma"); }
        if stem.contains("waterjet") { mch["kind"] = json!("waterjet"); }
        let result = engine::run_program_with(
            &std::fs::read_to_string(&p).expect("post reads"), &mch, "", &json!(null), &id,
        );
        if stem == "agie-native" {
            let error = result.expect_err("the native Agie job must refuse a single-file program");
            assert!(
                matches!(&error, camcraft_post::post::PostError::Script(message) if message.contains(
                    "The Agie Wire EDM job requires the desktop or CLI One program post to a new job directory"
                )),
                "{stem}: {error}"
            );
            native_refusals += 1;
            continue;
        }
        let out = result.unwrap_or_else(|e| panic!("{stem}: {e}"));
        // #4531: the Mazak ISO tape code has upper case letters only.
        // #7518: the Brother HS wire post writes its notes in upper case
        // too, as the example programs of the Brother manuals do.
        let iso = |s: &str| if matches!(stem, "mazak" | "brother-hs-wire") { s.to_uppercase() } else { s.to_string() };
        let note = &iso(note);
        let line = out.program.lines().find(|l| l.contains(note.as_str()))
            .unwrap_or_else(|| panic!("{stem}: full bound absent\n{}", out.program));
        if matches!(stem, "sinumerik" | "sinumerik-lathe" | "centroid-mill" | "centroid-lathe") {
            assert_eq!(line, format!("; {note}"), "{stem}");
        } else if stem == "heidenhain" {
            assert!(line.contains(&format!("; {note}")) && line.ends_with('*'), "{stem}: {line}");
        } else {
            assert_paren_line(stem, line);
            assert!(line.contains(&format!("({note})")), "{stem}: {line}");
        }
        let hostile_line = out.program.lines().find(|l| l.contains(&iso("model bad")))
            .unwrap_or_else(|| panic!("{stem}: hostile name lost\n{}", out.program));
        assert!(hostile_line.contains(&iso("M3 checked to 0.024 mm")), "{stem}: a control character split the note: {hostile_line}");
        if matches!(stem, "sinumerik" | "sinumerik-lathe" | "centroid-mill" | "centroid-lathe") {
            assert!(hostile_line.starts_with("; ") && hostile_line.matches(';').count() == 1, "{stem}: {hostile_line}");
        } else if stem == "heidenhain" {
            assert!(hostile_line.contains("; ") && hostile_line.ends_with('*') && hostile_line.matches('*').count() == 1, "{stem}: {hostile_line}");
        } else {
            let comment = hostile_line.split_once(' ')
                .filter(|(n, _)| n.starts_with('N') && n[1..].bytes().all(|b| b.is_ascii_digit()))
                .map_or(hostile_line, |(_, comment)| comment);
            assert!(comment.starts_with('(') && comment.ends_with(')'), "{stem}: {hostile_line}");
            assert_eq!(hostile_line.matches('(').count(), 1, "{stem}: {hostile_line}");
            assert_eq!(hostile_line.matches(')').count(), 1, "{stem}: {hostile_line}");
        }
        text_posts += 1;
    }
    // #3461: the count comes from the folder, not from a number that each
    // new post must raise. Two new-post branches that each raised a fixed
    // count merged with no conflict to a count one too low.
    assert!(shipped.iter().any(|s| s == "fanuc"), "the read found the shipped posts folder: {shipped:?}");
    assert_eq!(native_refusals, 1, "the native Agie dispatcher refused the notes");
    assert_eq!(text_posts, shipped.len() - native_refusals, "every shipped text post writes both notes: {shipped:?}");
}

#[test]
fn g_edm_comments_hold_no_real_time_character() {
    let cps = read("assets/posts/g-edm.cps");
    let m = json!({ "name": "G-EDM! ~Wire", "kind": "wire_edm", "edm": { "awt": false } });
    let p = |name: &str, value: serde_json::Value| cnc::Record::Param { name: name.into(), value };
    let mv = cnc::MoveRec {
        kind: MoveKind::Feed, x: -20.0, y: 0.0, z: 0.0,
        feed: None, center: None, ccw: false, plane: Default::default(), abc: None,
    };
    let records = vec![
        p("StartX", json!(-30.0)), p("StartY", json!(0.0)),
        p("OperationName", json!("Op! ~1")), p("OperationKind", json!("Wire! ~Contour")),
        p("SetupName", json!("Set! ~up")), p("WireSide", json!("Punch! ~Side")),
        p("EdmCondition", json!("R1! ~rough")),
        cnc::Record::Section { begin: true }, cnc::Record::Move(mv), cnc::Record::Section { begin: false },
    ];
    let id = ProgramId { notes: vec!["Note! ~check".into()], ..Default::default() };
    let out = engine::run_program_with(&cps, &m, &cnc::serialize(&records), &json!({}), &id).expect("posts");
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    for l in out.program.lines() {
        assert_paren_line("g-edm", l);
        assert!(!l.contains('!') && !l.contains('~'), "g-edm real-time char in {l:?}");
    }
    for expected in [
        "(G-EDM Wire)", "(Note check)", "(Op 1 - Wire Contour)", "(SETUP Set up)",
        "(SIDE PUNCH SIDE - KERF IN THE PATH)", "(CONDITION R1 rough - SET ITS POWER AT THE CONTROLLER)",
    ] {
        assert!(out.program.contains(expected), "missing {expected:?} in:\n{}", out.program);
    }
}
