//! The post driver: records in, hooks out, lines back.
//!
//! Provenance: the call order below is the lifecycle contract of the
//! published Fusion 360 post architecture (behavior only, per the
//! Clean-Room Protocol); this Rust is ours, and so is the intermediate
//! it reads. The control dialect lives in the script, never here.

use super::cnc::Record;
use super::js::{is_false, is_true, ProgramId, Script};
use super::machine;
use super::PostError;
use crate::cl::MoveKind;
use serde_json::{json, Value};
use std::collections::BTreeMap;

// #5859: the output type, and each warning's data next to its text.
mod output;
pub use output::{extension_from, format_script_text, sanitize_script_text, PostOutput, SCRIPT_MESSAGE_PREFIX};
pub mod warn_info;
pub use warn_info::{PostWarning, Stream, WarnInfo};

/// One program line, and which stream record wrote it (None for lines
/// outside any record - the header block a post emits in `onOpen`).
#[derive(Clone, Debug, PartialEq)]
pub struct LineInfo {
    pub line: usize,
    pub record: Option<usize>,
}

/// One toolpath record's stretch of program lines (M3.3 stage D,
/// post debugging): the block the trace pane selects and `--trace`
/// logs. `first..last` is half-open into the program's line numbers;
/// `record` is `None` for the header `onOpen` wrote and the footer
/// `onClose` wrote - lines no toolpath record owns.
#[derive(Clone, Debug)]
pub struct TraceBlock {
    pub record: Option<usize>,
    pub label: String,
    pub first: usize,
    pub last: usize,
}

/// Post a stream text with one script. The machine value is the raw
/// `.mch` JSON (flattened here); pass `Value::Null` for none.
pub fn run(cps: &str, mch: &Value, stream: &str) -> Result<PostOutput, PostError> {
    run_with(cps, mch, stream, &Value::Null)
}

/// The file extension the script's manifest states (`extension`), or
/// `nc` when it states none - what a program written by it is named.
pub fn extension_of(cps: &str) -> Result<String, PostError> {
    extension_from(&mut Script::load(cps)?)
}

/// [`run`] as program number `program` (#111): one file per operation
/// numbers its programs 1, 2, 3..., and a dialect with an O-word
/// writes it; everything else posts exactly as [`run`].
pub fn run_numbered(cps: &str, mch: &Value, stream: &str, program: u32) -> Result<PostOutput, PostError> {
    run_numbered_with(cps, mch, stream, &Value::Null, program)
}

/// [`run`] with the document's post options (issue #34): a JSON object
/// the script reads as the global `postOptions` - the user's choices
/// for this post (e.g. `{"Threading": "G76"}`). `Value::Null` (or any
/// non-object) leaves the PRELUDE's empty object: every default.
pub fn run_with(cps: &str, mch: &Value, stream: &str, options: &Value) -> Result<PostOutput, PostError> {
    run_numbered_with(cps, mch, stream, options, 1)
}

/// The whole seam: post options (issue #34) and the program number
/// (#111) together - what one file per operation posts each op with.
pub fn run_numbered_with(
    cps: &str,
    mch: &Value,
    stream: &str,
    options: &Value,
    program: u32,
) -> Result<PostOutput, PostError> {
    let id = ProgramId { number: program, ..ProgramId::default() };
    run_program_with(cps, mch, stream, options, &id)
}

/// The whole seam with the document's program identity (#258): the
/// number, whether it was stated, and the program comment - what the
/// script reads as its `program` global.
pub fn run_program_with<'a>(
    cps: &str,
    mch: &Value,
    stream: impl Into<Stream<'a>>,
    options: &Value,
    id: &ProgramId,
) -> Result<PostOutput, PostError> {
    // The transforms and callbacks must see the same checked machine as the CLI.
    let input = super::machine_installation::checked_input(mch).map_err(PostError::Refused)?;
    let mch = input.as_ref();
    let records = super::normalize_program_order(stream.into().records()?);
    let notices = super::example_condition::notices(&records, mch); // #3596
    // #5614: a tool above the machine's tool table, for every post, before the script loads.
    super::tool_number::machine_refusal(&records, mch)?;
    let operation = records.iter().find_map(|record| match record {
        Record::Param { name, value } if name == "OperationName" => value.as_str(),
        _ => None,
    }).unwrap_or("unnamed operation");
    let mut s = Script::load_for_program(cps, records.len(), operation)?.watched(); // #7054: a stop ends it
    let fail_on_warning = is_true(&s.eval_src("typeof failOnWarning !== 'undefined' && failOnWarning === true")?);
    let mut tool_macros = super::tool_change::Macros::read(&mut s)?;
    let manual_load_voiced = super::manual_load::voiced(&mut s)?;
    // #902: an inch document on a script that cannot write inch.
    if let Some(why) = super::units::refusal(&mut s, options)? {
        return Err(PostError::Refused(why));
    }
    // #2189: EndUnits on a script that declares no endUnits manifest.
    if let Some(why) = super::end_units::refusal(&mut s, options)? {
        return Err(PostError::Refused(why));
    }
    // #4085: a manual tool change machine on a script that writes no stop for it.
    if let Some(why) = super::manual_change::refusal(&mut s, mch)? {
        return Err(PostError::Refused(why));
    }
    // #4088: a work offset past the machine's last preset row, by setup name.
    if let Some(why) = super::work_offset::machine_refusal(&records, mch).map_err(PostError::Refused)? {
        return Err(PostError::Refused(why));
    }
    let wo = super::work_offset::Manifest::read(&mut s);
    // #1386: Explain G-code on a script that states no comment form is
    // refused by name here, before any hook runs.
    let explain_form = super::explain::form(&mut s, options)?;
    // #4486: a part-in-spindle section is checked, and a +X table
    // station mirrored in X, before any other frame pass reads it.
    let records = super::table_station::apply(records, &mut s)?;
    // #1649 / #2476: mirror each flipped WCS section and express its yaw
    // in that frame. The rotation below then gives R(-yaw') F = F R(-yaw).
    let records = super::wcs_flip::apply(records, &s)?;
    // #760: a Z-rotated work offset transforms coordinates into WCS XY
    // (before machine axis inversion so Bake mirrors in WCS slides), and
    // checks Control mode declarations (`coordinateRotation`, `wcsRotation`).
    let records = super::wcs_rotate::apply(records, mch, &s, options)?;
    // #374: an inverted machine axis - the one place the stream is
    // mirrored into the controller's frame, or refused by name.
    let records = super::invert::apply(records, mch, &s)?;
    let (records, trunnion, came) = super::trunnion_ik::apply(records, mch, &mut s)?; // #3590 non-RTCP AC
    let stream_record = |i: usize| came.get(i).copied().unwrap_or(i); // the pass drops, splits, adds: name the STREAM record
    // #3477: a section that opens upright after a tilted section, on a
    // script that does not declare the return - refused by name below.
    let upright = super::upright_after_tilt::refusal(&mut s, mch, &records)?;
    // #3592: a setup's trunnion pivot or work datum on a script that does
    // not read it would post on the machine file's datum - refused by name.
    let mount = super::trunnion_mount::refusal(&mut s, mch, &records)?;
    s.set_machine(&machine::flatten(mch))?;
    // #1882: the cut XY box, published before `onOpen`.
    s.eval_src(&format!("programBounds = {}; var programTurnsInCut = {};", super::program_bounds::bounds(&records)?, super::program_bounds::turns_in_cut(&records)))?; // #8076
    // #542: whether the manifest's `serves` (#1266) names a sinker EDM -
    // the one script that may voice a sinker section (below).
    let serves_sinker = s
        .words_global("serves")?
        .is_some_and(|w| w.iter().any(|k| crate::machine::Kind::from_word(k) == Some(crate::machine::Kind::SinkerEdm)));
    // #4076: which sections engage the control's offset, before `onOpen`.
    s.eval_src(&format!("var programOffsets = {};", super::wire_offset::sections(&records)))?;
    s.eval_src(&format!("var programFirstSectionTilted = {};", super::upright_after_tilt::first_section_tilted(&records)))?; // #3364
    s.set_program(id)?;
    let tools_src = super::options::program_tools_js(&records)?;
    s.eval_src(&tools_src)?;
    if options.is_object() {
        s.set_options(options)?;
    }
    if let Some(f) = explain_form {
        s.arm_explain(f)?;
    }
    s.call("onOpen", "")?;
    // #2996: the header notes (a model checked at reduced accuracy) are
    // part of the header, in the script's own comment form.
    for note in &id.notes {
        s.call("onComment", &json!(note).to_string())?;
    }
    // #1882: chords for a control without G2/G3, read after `onOpen` so
    // a declared option may choose them.
    let chord_tol = super::program_bounds::linearize_tolerance(&mut s)?;
    let head = s.out_len()?;

    let mut warnings = Vec::new();
    let mut found = warn_info::Found::default();
    let mut base: BTreeMap<String, Value> = BTreeMap::new();
    let mut pos = (0.0f64, 0.0f64, 0.0f64);
    // #4680: `pos` falls back to nominal points; this tracks what is known.
    let mut known = super::arc_start::ArcStart::default();
    let mut line_map: Vec<LineInfo> = Vec::new();
    let mut blocks: Vec<TraceBlock> = Vec::new();
    if head > 0 {
        blocks.push(TraceBlock { record: None, label: "header".into(), first: 0, last: head });
    }
    let mut swallowed = 0usize;
    // #174: the operations already refused for want of onProbeGuard -
    // one named refusal per operation, not one per positioning move.
    let mut unguarded: Vec<String> = Vec::new();
    // #671: the plasma header in force and the lit contour.
    let mut torch = super::cnc_torch::TorchLaw::default();
    // #1882: the waterjet header in force and the open contour.
    let mut jet = super::cnc_jet::JetLaw::default();
    let mut taper = super::cnc_thread::TaperLaw::default(); // #5565: PARAM or THREAD TAPER

    let mut written = super::repeat_move::Written::new(super::units::asks_inch(options)?);
    for (i, r) in records.iter().enumerate() {
        let before = s.at_record(i, records.len())?;
        let mut swallow = false;
        if !matches!(r, Record::Move(_)) {
            written.clear(); // #3454
        }
        match r {
            Record::Param { name, value } => 'param: {
                // #931: the work offset reaches the script as its number
                // (flagged) or its legacy word (1-6), or is refused by name.
                let translated;
                let value = if name == "WorkOffset" {
                    match wo.translate(value, &base) {
                        Ok(v) => {
                            translated = v;
                            &translated
                        }
                        Err(w) => {
                            warnings.push(w);
                            break 'param;
                        }
                    }
                } else {
                    value
                };
                base.insert(name.clone(), value.clone());
                known.param(name, value.as_f64());
                match name.as_str() {
                    "StartX" => pos.0 = super::wcs_rotate::read_finite(value, "StartX")?,
                    "StartY" => pos.1 = super::wcs_rotate::read_finite(value, "StartY")?,
                    "StartZ" => pos.2 = super::wcs_rotate::read_finite(value, "StartZ")?,
                    _ => {}
                }
                // Publish the running param set so `onParameter` (and
                // `onSpindleSpeed` just below) can actually read the
                // value the hook names.
                // A post that does not declare `coolantModes` would post an
                // Off / Mist / Through-tool ask as its own flood (#150):
                // refused by name, a counted warning, never silent.
                if name == "Coolant" && !s.reads_coolant() {
                    let op = base.get("OperationName").and_then(Value::as_str).unwrap_or("");
                    let who = if op.is_empty() { String::new() } else { format!("operation {op}: ") };
                    warnings.push(format!(
                        "{who}asks {} coolant, but this post script does not declare coolantModes (it does not read PARAM Coolant) - set the operation's coolant to Flood or use a post that reads it",
                        value.as_str().unwrap_or("non-flood")
                    ));
                }
                // A post that does not declare `afterModes` would run
                // straight on past an operator's stop or trip home (#110):
                // refused by name, a counted warning, never silent.
                // #1532: the stop of a setup change (its PARAM SetupChange
                // rides just ahead of the AfterOperation ask) is refused
                // in the re-clamp's own words, once, not as an op's stop.
                let setup_change = i > 0
                    && matches!(records.get(i - 1), Some(Record::Param { name: n, .. }) if n == "SetupChange");
                if name == "SetupChange" && !s.reads_after_operation() {
                    let op = base.get("OperationName").and_then(Value::as_str).unwrap_or("");
                    let who = if op.is_empty() { String::new() } else { format!("operation {op}: ") };
                    warnings.push(format!(
                        "{who}the program changes to setup '{}' after it, and this post script does not declare afterModes, so it cannot stop for the re-clamp - choose Run straight on or One file per setup under Between setups, or use a post that reads it",
                        value.as_str().unwrap_or("")
                    ));
                }
                if name == "AfterOperation" && !s.reads_after_operation() && !setup_change {
                    let op = base.get("OperationName").and_then(Value::as_str).unwrap_or("");
                    let who = if op.is_empty() { String::new() } else { format!("operation {op}: ") };
                    warnings.push(format!(
                        "{who}asks {} after it, but this post script does not declare afterModes (it does not read PARAM AfterOperation) - set the operation to Continue or use a post that reads it",
                        super::AfterOperation::describe_word(value.as_str().unwrap_or(""))
                    ));
                }
                if name == "Pallet" && let Some(w) = super::pallet::check(&mut s, &base, value)? { warnings.push(w); }
                // A C-axis live-tool section (issue #33) posted through a
                // script that cannot voice it would come out as XYZ for
                // a tool that is not there: refused by name.
                if name == "LiveTool" && !s.voices_live_tooling() {
                    let op = base.get("OperationName").and_then(Value::as_str).unwrap_or("");
                    let who = if op.is_empty() { String::new() } else { format!("operation {op}: ") };
                    warnings.push(format!(
                        "{who}is C-axis live-tool work (the spindle turns as C under a radial live tool), but this post script does not declare liveTooling - use a lathe post that voices the C axis"
                    ));
                }
                // A wire EDM section (#533) through a script that does not
                // voice one would post the wire path as a cutting move.
                if name == "EdmCondition" && !s.voices_wire_edm() {
                    let op = base.get("OperationName").and_then(Value::as_str).unwrap_or("");
                    let who = if op.is_empty() { String::new() } else { format!("operation {op}: ") };
                    warnings.push(format!("{who}is wire EDM work, but this post script does not declare wireEdm - use a wire EDM post"));
                }
                // A sinker burn (#542) through a script that does not
                // serve a sinker would post the burn as a cutting plunge.
                if name == "SinkerCondition" && !serves_sinker {
                    let op = base.get("OperationName").and_then(Value::as_str).unwrap_or("");
                    let who = if op.is_empty() { String::new() } else { format!("operation {op}: ") };
                    warnings.push(format!(
                        "{who}is sinker EDM work, but this post script does not serve a sinker EDM (serves = [\"sinker_edm\"]) - use a sinker EDM post"
                    ));
                }
                // A thread whose hand needs the spindle reversed (#629),
                // posted through a script that cannot voice it, would
                // come out under M03 - the other hand: refused by name.
                if name == "SpindleDirection" && value.as_str() == Some("reverse") && !s.voices_thread_hands() {
                    let op = base.get("OperationName").and_then(Value::as_str).unwrap_or("");
                    let who = if op.is_empty() { String::new() } else { format!("operation {op}: ") };
                    warnings.push(format!(
                        "{who}cuts a thread that needs the spindle reversed (M04) for its hand, but this post script does not declare threadHands - it would cut the other hand; use a lathe post that states the thread's hand"
                    ));
                }
                // #7127: a tool loaded by hand through a script that would
                // call the changer for it.
                if name == super::manual_load::PARAM && !manual_load_voiced {
                    warnings.push(super::manual_load::unvoiced(&base));
                }
                taper.param(name, &mut s, &base, &mut warnings); // #419 chip-break dips, #5565 a taper
                // A left-hand-cut mill (#988) through a script that
                // cannot start M04 would turn the cutter backwards.
                if name == "MillSpindle" && value.as_str() == Some("reverse") && !s.voices_mill_spindle_reverse() {
                    let op = base.get("OperationName").and_then(Value::as_str).unwrap_or("");
                    let who = if op.is_empty() { String::new() } else { format!("operation {op}: ") };
                    warnings.push(format!(
                        "{who}runs a left-hand-cut mill that needs the spindle reversed (M04), but this post script does not declare millSpindleReverse - it would turn the cutter backwards"
                    ));
                }
                // #5137: a left-hand tap through a script that cannot
                // write a left-hand cycle would tap right-hand (G84).
                if name == super::tap_hand::PARAM && super::tap_hand::asks_left(value) && !s.voices_left_hand_tapping() {
                    warnings.push(super::tap_hand::unvoiced(base.get("OperationName").and_then(Value::as_str).unwrap_or("")));
                }
                s.set_properties(&merged(&base, &BTreeMap::new(), pos))?;
                s.call("onParameter", &format!("{}, {}", json!(name), value))?;
                if name == "SpindleSpeed" {
                    s.call("onSpindleSpeed", "")?;
                }
            }
            Record::Warn { text, info } => {
                found.push(&mut warnings, text, info.as_ref());
                // The comment contract (M3.3 A): a warning is also
                // commentary the script may want to voice. The
                // PRELUDE's `onComment` default echoes it verbatim -
                // and the echo only ever lands in a REFUSED output,
                // because the warning count that blocks the write
                // (`posting::post_setup`) reads the same list this
                // arm grows. So the released program is byte-for-byte
                // what it was; a script that overrides `onComment`
                // can restyle or silence its comments, but the data
                // is never withheld from it.
                s.call("onComment", &json!(text).to_string())?;
            }
            Record::Tool { number, name } => {
                // #7127: the mark belongs to this tool only.
                let manual = super::manual_load::take(&mut base);
                base.insert("ToolNumber".into(), json!(*number));
                base.insert("ToolName".into(), json!(name));
                s.set_properties(&merged(&base, &BTreeMap::new(), pos))?;
                tool_macros.call(&mut s, *number, name, manual)?;
            }
            Record::Section { begin } => {
                // #1882: `onSection` reads this section's properties, not the
                // last record's (a header the previous ENDSECTION cleared).
                if *begin {
                    s.set_properties(&merged(&base, &BTreeMap::new(), pos))?;
                    // #4417: nothing is held at a section's start, as the
                    // machine check starts each toolpath (`JointTrack`).
                    s.eval_src("_tiltHeld = null;")?;
                }
                s.call(if *begin { "onSection" } else { "onSectionEnd" }, "")?;
                if !*begin {
                    torch.section_end(&mut base, &mut warnings);
                    jet.section_end(&mut base, &mut warnings);
                }
            }
            Record::Plasma(p) => {
                // The plasma header (#671): its properties hold for the
                // section; `onPlasma` may read them at once.
                torch.header(&s, &base, &mut warnings);
                base.extend(p.props());
                s.set_properties(&merged(&base, &BTreeMap::new(), pos))?;
                s.call("onPlasma", "")?;
            }
            Record::Torch(t) => {
                // A lifecycle record like COMP: `onCommand` never sees
                // it, and the law refuses what the stream cannot mean.
                if torch.torch(t, &base, &mut warnings) && s.hook_exists("onTorchOn") {
                    s.set_properties(&merged(&base, &t.props(), pos))?;
                    s.set_current(pos.0, pos.1, pos.2)?;
                    super::cnc_torch::fire(&mut s, t)?;
                }
            }
            Record::Mark => {
                // #4587: a mark at the point the last motion ended at.
                if torch.mark(&s, &base, &mut warnings) {
                    s.set_properties(&merged(&base, &BTreeMap::new(), pos))?;
                    s.set_current(pos.0, pos.1, pos.2)?;
                    s.call("onMark", "")?;
                }
            }
            Record::TorchDwell(secs) => {
                // #5053: the lit torch stands still where the last move ended.
                if torch.dwell(*secs, &s, &base, &mut warnings) {
                    s.set_properties(&merged(&base, &BTreeMap::new(), pos))?;
                    s.set_current(pos.0, pos.1, pos.2)?;
                    s.call("onTorchDwell", &json!(secs).to_string())?;
                }
            }
            Record::Signal(g) => {
                // #4583: a THC lock or a named signal inside a lit span.
                if torch.signal(g, &s, &base, &mut warnings) {
                    s.set_properties(&merged(&base, &g.props(), pos))?;
                    s.set_current(pos.0, pos.1, pos.2)?;
                    super::cnc_signal::fire_signal(&mut s, g)?;
                }
            }
            // #4680: a saved stream can hold an arc that the writer
            // refuses. Its start is a nominal point at best, so a short
            // arc could post as a full circle. Refuse it, never guess.
            Record::Move(m) if m.center.is_some() && known.start().is_none() => {
                warnings.push(super::arc_start::warning(i + 1));
                swallow = true;
            }
            Record::Move(m) => {
                if m.kind == MoveKind::Rapid {
                    torch.rapid(&base, &mut warnings);
                    jet.rapid(&base, &mut warnings);
                }
                let pieces = super::program_bounds::pieces(pos, m, chord_tol)?; // #1882
                let mut at = pos;
                for (k, piece) in pieces.iter().enumerate() {
                    let mut p = piece.props();
                    // A chord must retain the complete move's Z change for
                    // posts that refuse a non-planar cut before writing XY.
                    p.insert("OriginalZChange".into(), json!(m.z - pos.2));
                    super::trunnion_ik::extend(&mut p, &trunnion, i);
                    s.set_properties(&merged(&base, &p, at))?;
                    s.set_current(at.0, at.1, at.2)?;
                    let cmd = p.get("command").cloned().unwrap_or(Value::Null);
                    if k == 0 && is_false(&s.call("onCommand", &cmd.to_string())?) {
                        swallowed += 1;
                        swallow = true;
                        written.clear();
                        warnings.push(super::swallow::move_warning(cmd.as_str().unwrap_or("motion")));
                        break;
                    }
                    let hook = if piece.center.is_some() {
                        "onCircular"
                    } else if piece.kind == MoveKind::Rapid {
                        "onRapid"
                    } else if piece.kind == MoveKind::Plunge && s.hook_exists("onPlunge") {
                        "onPlunge"
                    } else {
                        "onLinear"
                    };
                    let extra = trunnion.get(i);
                    if !written.repeats(piece, extra) {
                        let lines = s.out_len()?;
                        s.call(hook, "")?;
                        written.saw(piece, extra, s.out_len()? > lines);
                    }
                    at = (piece.x, piece.y, piece.z);
                }
                if !swallow { pos = (m.x, m.y, m.z); known.reach([m.x, m.y, m.z]); }
            }
            Record::Waterjet(w) => {
                jet.header(&s, &base, &mut warnings);
                base.extend(w.props());
                s.set_properties(&merged(&base, &BTreeMap::new(), pos))?;
            }
            Record::Jet(j) => {
                if jet.jet(j, &base, &mut warnings) {
                    s.set_properties(&merged(&base, &j.props(), pos))?;
                    s.set_current(pos.0, pos.1, pos.2)?;
                    super::cnc_jet::fire(&mut s, j)?;
                }
            }
            Record::Cycle(c) => {
                let op = base.get("OperationName").and_then(Value::as_str).unwrap_or("");
                if c.kind == crate::cl::CycleKind::FloatingTap && !s.voices_floating_tapping() {
                    warnings.push(format!("operation {op}: floating-holder tapping is not supported by this post (floatingTapping is not declared)"));
                }
                warnings.extend(super::tap_chip_break::refusal(&mut s, c, op)); // #3482: a tap with a peck backs out inside its thread
                let mut props = c.props();
                if c.kind == crate::cl::CycleKind::FineBore {
                    // #1445: refused for a script without `fineBoring`;
                    // the shift is read from the chain itself.
                    super::fine_bore::voice(s.voices_fine_boring(), c, &records[i + 1..], op, &mut props, &mut warnings);
                }
                super::fine_bore::chain_props(c, &records[i + 1..], &mut props); // ChainFeedRate, ChainBottomZ, HopZ (#6547)
                s.set_properties(&merged(&base, &props, pos))?;
                s.set_current(pos.0, pos.1, pos.2)?;
                if is_false(&s.call("onCommand", &json!("Drilling").to_string())?) {
                    swallowed += 1;
                    swallow = true;
                    warnings.push(super::swallow::cycle_warning());
                } else {
                    s.call("onCycle", "")?;
                    s.call("onCyclePoint", "")?;
                    if c.dwell > 0.0 {
                        s.call("onDwell", &json!(c.dwell).to_string())?;
                    }
                    s.call("onCycleEnd", "")?;
                }
                // Expanded moves start at (X, Y, R) even if the cycle was swallowed (#7820).
                pos = (c.x, c.y, c.r_z);
                known.reach([c.x, c.y, c.r_z]);
            }
            Record::Part { loading, advance } => {
                // A lifecycle event, like SECTION: it commands no
                // motion, so `onCommand` never sees it - the script's
                // onPartLoading/onPartUnloading is the whole contract,
                // and the PRELUDE's defaults voice the intent as a
                // comment so a program from a bare script still says
                // what it asks the machine to do.
                let mut p = BTreeMap::new();
                p.insert(
                    "command".into(),
                    json!(if *loading { "PartLoading" } else { "PartUnloading" }),
                );
                if *loading {
                    p.insert("Advance".into(), json!(advance));
                }
                s.set_properties(&merged(&base, &p, pos))?;
                s.call(if *loading { "onPartLoading" } else { "onPartUnloading" }, "")?;
            }
            Record::Transfer { from, to } => {
                // The handoff step (M5.3 C): same lifecycle law as
                // the feeder records - no motion, so `onCommand`
                // never sees it, and the script's onPartTransfer is
                // the whole contract. The stations ride as From/To
                // so a dialect can name its own handshake; the
                // engine invents nothing.
                let mut p = BTreeMap::new();
                p.insert("command".into(), json!("PartTransfer"));
                p.insert("From".into(), json!(from));
                p.insert("To".into(), json!(to));
                s.set_properties(&merged(&base, &p, pos))?;
                s.call("onPartTransfer", "")?;
            }
            Record::Comp { side, radius_mm, wear } => {
                // Cutter compensation (M13.11): a lifecycle record like
                // its siblings - no motion, `onCommand` never sees it -
                // but NOT comment-only by default: the records after it
                // are the part contour, and a script that cannot say
                // G41/G42 would post them as the centre path - an
                // undersize part. So a script without the hook is
                // refused here, by name, as a counted warning.
                if !s.hook_exists("onRadiusCompensation") {
                    warnings.push(
                        "control cutter compensation: this post script does not define \
                         onRadiusCompensation - it cannot write G41/G42, so the program is refused"
                            .into(),
                    );
                } else {
                    let mut p = BTreeMap::new();
                    p.insert("command".into(), json!("RadiusCompensation"));
                    let word = match side {
                        Some(crate::cl::CompSide::Left) => "left",
                        Some(crate::cl::CompSide::Right) => "right",
                        None => "off",
                    };
                    p.insert("Compensation".into(), json!(word));
                    p.insert("CompensationRadius".into(), json!(radius_mm));
                    // #38: "wear" - the records between are the centre
                    // path and the register holds the wear delta only;
                    // "control" - they are the part contour.
                    p.insert("CompensationType".into(), json!(if *wear { "wear" } else { "control" }));
                    s.set_properties(&merged(&base, &p, pos))?;
                    s.call("onRadiusCompensation", &json!(word).to_string())?;
                }
            }
            Record::Touch(t) => {
                // A probing move (#108): no PRELUDE default - a script
                // that cannot write a probing block is refused by name,
                // because the only fallback (a feed) drives the stylus
                // through the part.
                if !s.hook_exists("onProbeMove") {
                    warnings.push(
                        "probing: this post script does not define onProbeMove - it cannot write a \
                         probing (skip) move, so the probe operation is refused"
                            .into(),
                    );
                } else {
                    s.set_properties(&merged(&base, &t.props(), pos))?;
                    s.call("onProbeMove", "")?;
                }
                // The machine stops where the stylus trips: nominally
                // the expected point the chain continues from.
                pos = (t.expect[0], t.expect[1], t.expect[2]);
                known.probe();
            }
            Record::Retreat(r) => {
                if !s.hook_exists("onProbeRetreat") {
                    warnings.push(format!(
                        "probing: {}: this post script does not define onProbeRetreat - it cannot back \
                         off a probe trip incrementally, so the probe operation is refused",
                        op_name(&base)
                    ));
                } else {
                    s.set_properties(&merged(&base, &r.props(), pos))?;
                    s.call("onProbeRetreat", "")?;
                }
                pos = (r.expect[0], r.expect[1], r.expect[2]);
                known.probe();
            }
            Record::Guard(g) => {
                // A protected positioning move (#174): no PRELUDE
                // default - a plain feed would drive the stylus into an
                // unexpected obstacle, so a script without the hook is
                // refused by name (once per operation).
                if s.hook_exists("onProbeGuard") {
                    s.set_properties(&merged(&base, &g.props(), pos))?;
                    s.call("onProbeGuard", "")?;
                } else {
                    let op = op_name(&base);
                    if !unguarded.contains(&op) {
                        warnings.push(format!(
                            "probing: {op}: this post script does not define onProbeGuard - it cannot write \
                             a protected (stop-on-contact) positioning move, so the probe operation is refused"
                        ));
                        unguarded.push(op);
                    }
                }
                pos = (g.to[0], g.to[1], g.to[2]);
                known.probe();
            }
            Record::Found(f) => {
                if !s.hook_exists("onProbeResult") {
                    warnings.push(
                        "probing: this post script does not define onProbeResult - it cannot set a \
                         work offset or stop on a probing result, so the probe operation is refused"
                            .into(),
                    );
                } else {
                    s.set_properties(&merged(&base, &f.props(), pos))?;
                    s.call("onProbeResult", "")?;
                }
            }
            Record::Thread(t) => {
                // A threading cycle (issue #34): a lifecycle record like
                // COMP - no motion, `onCommand` never sees it. A script
                // without the hooks posts the explicit passes that
                // follow, exactly as before the record existed.
                match t {
                    Some(t) if taper.refuses(t, &mut s, &base, &mut warnings) => {}
                    Some(t) => {
                        s.set_properties(&merged(&base, &t.props(), pos))?;
                        s.set_current(pos.0, pos.1, pos.2)?;
                        s.call("onThreadCycle", "")?;
                    }
                    None => {
                        s.call("onThreadCycleEnd", "")?;
                    }
                }
            }
            Record::Probe { tol_mm } => {
                // The fourth lifecycle name (M5.3 D): the measurement
                // ask rides as a property, the same law as its
                // siblings - no motion, `onCommand` never sees it,
                // and onProbe is the whole contract. What protocol
                // the probe speaks is the script's dialect; the
                // engine only says that a measurement was asked for,
                // against what budget.
                let mut p = BTreeMap::new();
                p.insert("command".into(), json!("Probe"));
                p.insert("Tolerance".into(), json!(tol_mm));
                s.set_properties(&merged(&base, &p, pos))?;
                s.call("onProbe", "")?;
            }
        }
        let after = s.out_len()?;
        for line in before..after {
            line_map.push(LineInfo { line, record: Some(stream_record(i)) });
        }
        // A swallowed motion record writes nothing, and the trace
        // still shows it - the loss is the story.
        if after > before || swallow {
            let mut label = r.trace_label();
            if after == before {
                label.push_str(" (no output)");
            }
            blocks.push(TraceBlock { record: Some(stream_record(i)), label, first: before, last: after });
        }
    }

    torch.close(&mut base, &mut warnings);
    jet.close(&mut base, &mut warnings);
    let before = s.out_len()?;
    s.call("onClose", "")?;
    let after = s.out_len()?;
    for line in before..after {
        line_map.push(LineInfo { line, record: None });
    }
    if after > before {
        blocks.push(TraceBlock { record: None, label: "end".into(), first: before, last: after });
    }

    output::finish_output(
        s,
        warnings,
        upright,
        mount,
        fail_on_warning,
        output::FinishTrace { line_map, blocks, notices, swallowed, found },
    )
}

/// Params + this record's properties + the live position keys.
fn merged(
    base: &BTreeMap<String, Value>,
    rec: &BTreeMap<String, Value>,
    pos: (f64, f64, f64),
) -> BTreeMap<String, Value> {
    let mut m = base.clone();
    m.insert("StartX".into(), json!(pos.0));
    m.insert("StartY".into(), json!(pos.1));
    m.insert("StartZ".into(), json!(pos.2));
    for (k, v) in rec {
        m.insert(k.clone(), v.clone());
    }
    m
}

/// The operation a record belongs to, by the section's `OperationName`
/// PARAM - what a probing refusal names (#108).
fn op_name(base: &BTreeMap<String, Value>) -> String {
    base.get("OperationName")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .map_or_else(|| "the probe operation".to_string(), |s| format!("operation {s:?}"))
}
