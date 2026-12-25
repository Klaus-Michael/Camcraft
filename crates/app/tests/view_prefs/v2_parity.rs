//! #8186: the V2 parity table (`docs/design/v2-parity.md`) names each
//! parameter of the kinds that have a V2 planner or an open V2 wiring
//! issue, and has one section for each phase-1 kind. Provenance: our own
//! tests over our own design table.

use std::collections::BTreeSet;

use camcraft_app::machining2d::PocketStrategy;
use camcraft_app::operation::{OpParams, OpType, PHASE1_KINDS, PickCapability};

/// The field names of one `OpParams` variant. The pattern has no `..`: a
/// new field of the variant does not compile until its author names it
/// here, and then the test reads the table for it.
macro_rules! fields {
    ($kind:ident { $($f:ident),* $(,)? }) => {{
        #[allow(dead_code)]
        fn named(p: &OpParams) {
            if let OpParams::$kind { $($f: _),* } = p {}
        }
        &[$(stringify!($f)),*][..]
    }};
}

/// The kinds whose table has one row for each field.
fn field_kinds() -> [(OpType, &'static [&'static str]); 7] {
    [(OpType::Circular, fields!(Circular { center, radius, vault, pass_start, stepover, stock_to_leave, clearance_z, retract_z, top_z, bottom_z, stepdown, feed, plunge_feed, climb, entry, helix_radius, links, tilt, picks })), (OpType::Face, fields!(Face { floor_stock, stepover, clearance_z, cut_z, top_z, stepdown, feed, plunge_feed, climb, blend_turns, blend_radius, holes, tilt, picks })),
        (
            OpType::Contour,
            fields!(Contour {
                floor_stock,
                stock_to_leave,
                clearance_z,
                retract_z,
                top_z,
                bottom_z,
                stepdown,
                feed,
                plunge_feed,
                climb,
                side,
                lead,
                tolerance,
                tab_count,
                tab_width,
                tab_height,
                entry,
                helix_radius,
                blend_turns,
                blend_radius,
                links,
                tilt,
                chain_overrides,
                finish,
                finish_feed,
                picks,
            }),
        ),
        (
            OpType::Pocket,
            fields!(Pocket {
                floor_stock,
                stepover,
                stock_to_leave,
                clearance_z,
                retract_z,
                top_z,
                bottom_z,
                stepdown,
                feed,
                plunge_feed,
                climb,
                strategy,
                entry,
                helix_radius,
                links,
                optimal_load,
                blend_turns,
                blend_radius,
                rest,
                corner_relief,
                tilt,
                pass_start,
                picks,
            }),
        ),
        (
            OpType::Adaptive2D,
            fields!(Adaptive2D {
                stepover,
                stock_to_leave,
                clearance_z,
                retract_z,
                top_z,
                bottom_z,
                stepdown,
                feed,
                plunge_feed,
                climb,
                entry,
                helix_radius,
                links,
                optimal_load,
                method,
                troch,
                blend_turns,
                blend_radius,
                rest,
                corner_relief,
                tilt,
                pass_start,
                picks,
            }),
        ),
        (
            OpType::Offset2D,
            fields!(Offset2D {
                stepover,
                stock_to_leave,
                clearance_z,
                retract_z,
                top_z,
                bottom_z,
                stepdown,
                feed,
                plunge_feed,
                climb,
                entry,
                helix_radius,
                links,
                blend_turns,
                blend_radius,
                corner_relief,
                tilt,
                pass_start,
                picks,
            }),
        ),
        (
            OpType::TrochoidalSlot,
            fields!(TrochoidalSlot {
                a,
                b,
                width,
                loop_width,
                step,
                max_engagement,
                ret,
                smoothing,
                stock_to_leave,
                clearance_z,
                retract_z,
                top_z,
                bottom_z,
                stepdown,
                feed,
                return_feed,
                plunge_feed,
                climb,
                picks,
            }),
        ),
    ]
}

/// The V2 states that a row can have (#8186 "Wanted"; `ignored` from the
/// review of #8202).
const STATES: [&str; 5] = ["planned", "partly planned", "refused by name", "ignored", "not wired"];

/// The job inputs of 2D Contour that are not fields, one row each. A row
/// that is missing or new is red until this list and the table agree.
const CONTOUR_INPUTS: [&str; 9] = [
    "A whole model or the stock as the source",
    "Open chains",
    "A DXF sketch source",
    "Boundary settings",
    "'Do not touch' items",
    "A tool that is not a flat end mill",
    "A rotated WCS",
    "Compensation In control or Wear",
    "Cleared material of the earlier passes",
];

/// The directory of the V2 planner modules of the application.
const V2_DIR: &str = "crates/app/src/operation/generate/v2";

/// The kind of each V2 planner module (its file stem). A new module is red
/// until it is named here.
fn v2_module_kind(stem: &str) -> Option<OpType> {
    match stem {
        "contour" => Some(OpType::Contour),
        "pocket" => Some(OpType::Pocket),
        "adaptive" | "adaptive2d" => Some(OpType::Adaptive2D),
        "trochoid" => Some(OpType::TrochoidalSlot), "face" => Some(OpType::Face), "circular" => Some(OpType::Circular),
        _ => None,
    }
}

fn root() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

pub(super) fn table() -> String {
    let path = root().join("docs/design/v2-parity.md");
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()))
}

/// The text under the `## <kind>` heading, up to the next `## ` heading.
pub(super) fn section(doc: &str, kind: OpType) -> Option<String> {
    let head = format!("## {kind}");
    let mut lines = doc.lines().skip_while(|l| l.trim_end() != head);
    lines.next()?;
    Some(lines.take_while(|l| !l.starts_with("## ")).collect::<Vec<_>>().join("\n"))
}

fn cells(line: &str) -> Vec<String> {
    line.trim().trim_matches('|').split('|').map(|c| c.trim().to_string()).collect()
}

/// The cells of each parameter row: a table line whose first cell is a
/// name in backticks.
pub(super) fn rows(text: &str) -> Vec<Vec<String>> {
    text.lines().filter(|l| l.starts_with("| `")).map(cells).collect()
}

/// The cells of each row of the job-input table: the table after the line
/// that starts with "Inputs of the job", header and rule left out.
fn input_rows(text: &str) -> Vec<Vec<String>> {
    text.lines()
        .skip_while(|l| !l.starts_with("Inputs of the job"))
        .filter(|l| l.starts_with("| ") && !l.starts_with("| Input ") && !l.starts_with("|---"))
        .map(cells)
        .collect()
}

fn has_issue(text: &str) -> bool {
    text.split('#').skip(1).any(|t| t.starts_with(|c: char| c.is_ascii_digit()))
}

/// The file of a short path of the table.
fn short_path(path: &str) -> std::path::PathBuf {
    let path = path.trim_matches('`');
    match path.split_once(' ') {
        Some(("app", rest)) => root().join("crates/app/src/operation/generate").join(rest),
        Some(("motion", rest)) => root().join("crates/motion/src/machining2d").join(rest),
        _ => root().join(path),
    }
}

/// The line count of `file`, or the reason that the record is not real.
fn line_count(file: &std::path::Path) -> Result<usize, String> {
    std::fs::read_to_string(file).map(|t| t.lines().count()).map_err(|e| format!("{}: {e}", file.display()))
}

/// Checks one line range `a` or `a-b` against the length of a file.
fn check_range(range: &str, len: usize) -> Result<(), String> {
    let (a, b) = range.split_once('-').unwrap_or((range, range));
    let (a, b): (usize, usize) = (a.parse().map_err(|_| format!("bad line {range:?}"))?, b.parse().map_err(|_| format!("bad line {range:?}"))?);
    if a == 0 || a > b || b > len {
        return Err(format!("line range {range} is not in a file of {len} lines"));
    }
    Ok(())
}

/// Checks a test or a function `module::name` (`v2::face::check` in the application): a `fn name(` in its file.
fn check_test(test: &str) -> Result<(), String> {
    let (module, name) = test.rsplit_once("::").ok_or_else(|| format!("{test:?} is not module::name"))?;
    let dirs = ["crates/motion/src/machining2d", "crates/app/tests/view_prefs", "crates/app/src/operation/generate"];
    let file = dirs.iter().map(|d| root().join(d).join(format!("{}.rs", module.replace("::", "/")))).find(|f| f.is_file()).ok_or_else(|| format!("no file of the test module {module}"))?;
    let text = std::fs::read_to_string(&file).map_err(|e| format!("{}: {e}", file.display()))?;
    if text.contains(&format!("fn {name}(")) { Ok(()) } else { Err(format!("{} has no fn {name}", file.display())) }
}

/// Checks a record: `-`, or parts split by ", ", each a test in backticks,
/// a file with `:lines`, or more lines of the file before it.
fn check_record(record: &str) -> Result<(), String> {
    if record == "-" {
        return Ok(());
    }
    let mut last: Option<usize> = None;
    for part in record.split(", ") {
        let part = part.trim();
        if part.starts_with('`') && part.contains("::") {
            check_test(part.trim_matches('`'))?;
        } else if part.starts_with(|c: char| c.is_ascii_digit()) {
            check_range(part, last.ok_or_else(|| format!("line {part} names no file"))?)?;
        } else {
            let (file, range) = part.trim_matches('`').rsplit_once(':').ok_or_else(|| format!("{part:?} is no file:line and no test"))?;
            let len = line_count(&short_path(file))?;
            check_range(range, len)?;
            last = Some(len);
        }
    }
    Ok(())
}

fn state_of(cell: &str) -> Option<&'static str> {
    STATES.into_iter().find(|s| cell == *s || cell.starts_with(&format!("{s}:")))
}

#[test]
fn each_field_of_a_parity_kind_has_one_row_and_each_row_a_field() {
    let doc = table();
    for (kind, names) in field_kinds() {
        let text = section(&doc, kind).unwrap_or_else(|| panic!("v2-parity.md has no section `## {kind}`"));
        let named: Vec<String> = rows(&text).iter().map(|r| r[0].trim_matches('`').to_string()).collect();
        let set: BTreeSet<&str> = named.iter().map(String::as_str).collect();
        assert_eq!(set.len(), named.len(), "{kind}: a parameter has two rows");
        let fields: BTreeSet<&str> = names.iter().copied().collect();
        let missing: Vec<_> = fields.difference(&set).collect();
        let stale: Vec<_> = set.difference(&fields).collect();
        assert!(missing.is_empty(), "{kind}: the parity table names no row for {missing:?}");
        assert!(stale.is_empty(), "{kind}: the parity table has rows for no field: {stale:?}");
    }
}

#[test]
fn each_row_has_a_state_and_a_record() {
    let doc = table();
    for (kind, _) in field_kinds() {
        let text = section(&doc, kind).unwrap_or_default();
        for row in rows(&text) {
            assert_eq!(row.len(), 6, "{kind}: row {row:?} needs the six columns of the table");
            assert!(row[1] == "yes" || row[1] == "no", "{kind}: {}: the old planner column is yes or no", row[0]);
            assert!(STATES.contains(&row[2].as_str()), "{kind}: {}: V2 state {:?} is not one of {STATES:?}", row[0], row[2]);
            if let Err(why) = check_record(&row[4]) {
                panic!("{kind}: {}: the record {:?} is not real: {why}", row[0], row[4]);
            }
            assert!(row[4] != "-" || has_issue(&row[5]), "{kind}: {}: no file and line, test or issue", row[0]);
            if row[2] != "planned" {
                assert!(has_issue(&row[5]), "{kind}: {}: a row that V2 does not plan names its issue", row[0]);
            }
        }
    }
}

#[test]
fn each_contour_job_input_has_a_row_with_a_state_and_a_record() {
    let doc = table();
    let text = section(&doc, OpType::Contour).unwrap_or_default();
    let rows = input_rows(&text);
    let named: Vec<&str> = rows.iter().map(|r| r[0].as_str()).collect();
    assert_eq!(named, CONTOUR_INPUTS, "2D Contour: the job-input rows differ from the list of the test");
    for row in &rows {
        assert_eq!(row.len(), 4, "2D Contour input row {row:?} needs four columns");
        let state = state_of(&row[1]).unwrap_or_else(|| panic!("2D Contour input {}: state {:?} is not one of {STATES:?}", row[0], row[1]));
        if let Err(why) = check_record(&row[2]) {
            panic!("2D Contour input {}: the record {:?} is not real: {why}", row[0], row[2]);
        }
        assert!(row[2] != "-" || has_issue(&row[3]), "2D Contour input {}: no file and line, test or issue", row[0]);
        if state != "planned" {
            assert!(has_issue(&row[3]), "2D Contour input {}: a row that V2 does not plan names its issue", row[0]);
        }
    }
}

#[test]
fn the_old_planner_picks_cell_follows_the_pick_capability_of_the_kind() {
    let doc = table();
    for (kind, _) in field_kinds() {
        let text = section(&doc, kind).unwrap_or_default();
        let row = rows(&text).into_iter().find(|r| r[0] == "`picks`").unwrap_or_else(|| panic!("{kind}: no `picks` row"));
        let takes = !matches!(kind.info().pick(), PickCapability::NotTaken(_));
        let cell = if takes { "yes" } else { "no" };
        assert_eq!(row[1], cell, "{kind}: the `picks` cell of the old planner must read {cell}, by KindInfo::pick()");
    }
}

#[test]
fn each_phase1_kind_has_a_section_and_a_wired_kind_never_reads_not_wired() {
    let doc = table();
    let with_fields: Vec<OpType> = field_kinds().iter().map(|(k, _)| *k).collect();
    let dir = root().join(V2_DIR);
    let mut wired = Vec::new();
    for entry in std::fs::read_dir(&dir).unwrap_or_else(|e| panic!("read {}: {e}", dir.display())) {
        let path = entry.unwrap_or_else(|e| panic!("read {}: {e}", dir.display())).path();
        let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else { continue };
        if path.extension().and_then(|e| e.to_str()) != Some("rs") || stem == "mod" {
            continue;
        }
        let kind = v2_module_kind(stem).unwrap_or_else(|| panic!("the V2 planner module {stem}.rs has no kind in v2_module_kind"));
        assert!(with_fields.contains(&kind), "{kind} has a V2 planner module: give it a field list and one row for each field");
        wired.push(kind);
    }
    assert!(wired.contains(&OpType::Contour), "the V2 2D Contour module was not found in {V2_DIR}");
    for kind in PHASE1_KINDS {
        let text = section(&doc, kind).unwrap_or_else(|| panic!("v2-parity.md has no section `## {kind}`"));
        assert!(has_issue(&text), "{kind}: the section names no issue");
        if wired.contains(&kind) {
            assert!(!text.contains("not wired"), "{kind} has a V2 planner module, and its section still reads \"not wired\"");
        } else if !with_fields.contains(&kind) {
            assert!(text.contains("not wired"), "{kind}: a kind with no V2 planner reads \"not wired\"");
        }
    }
}

/// The old-planner cell of `field` in the section of `kind`.
pub(super) fn old_cell(kind: OpType, field: &str) -> String {
    let text = section(&table(), kind).unwrap_or_else(|| panic!("v2-parity.md has no section `## {kind}`"));
    let row = rows(&text).into_iter().find(|r| r[0] == format!("`{field}`")).unwrap_or_else(|| panic!("{kind}: no `{field}` row"));
    row[1].clone()
}

#[test]
fn the_old_planner_step_cells_follow_steps_by_load() {
    let yes = |b: bool| if b { "yes" } else { "no" };
    // 2D Adaptive plans as `PocketStrategy::Adaptive` (generate.rs, the Adaptive2D arm).
    let adaptive = PocketStrategy::Adaptive.steps_by_load();
    assert_eq!(old_cell(OpType::Adaptive2D, "stepover"), yes(!adaptive), "2D Adaptive `stepover`, by steps_by_load()");
    assert_eq!(old_cell(OpType::Adaptive2D, "optimal_load"), yes(adaptive), "2D Adaptive `optimal_load`, by steps_by_load()");
    // 2D Pocket picks its strategy: a field is read when some strategy reads it.
    let all = [PocketStrategy::Zigzag, PocketStrategy::Waterline, PocketStrategy::OffsetRings, PocketStrategy::Auto];
    assert_eq!(old_cell(OpType::Pocket, "stepover"), yes(all.iter().any(|s| !s.steps_by_load())), "2D Pocket `stepover`");
    assert_eq!(old_cell(OpType::Pocket, "optimal_load"), yes(all.iter().any(|s| s.steps_by_load())), "2D Pocket `optimal_load`");
}
