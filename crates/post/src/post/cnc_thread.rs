//! The `THREAD` record of the intermediate stream (issue #34): the
//! threading cycle `cl::ThreadCycle` states, in stream clothing.
//!
//! Provenance: our own line format (`docs/CNC-INTERMEDIATE.md`); the
//! quantities are the ones public lathe programming references list
//! for a multi-pass threading cycle (behaviour only). `THREAD ...`
//! opens the span of explicit passes the record stands for and
//! `THREAD END` closes it; the passes between stay ordinary `MOVE`
//! records, so a post with no cycle hook posts them as it always did.
//! `HAND right|left` (#629) states the thread's hand; a record without
//! it is refused by name.

use serde_json::{json, Value};
use std::collections::BTreeMap;

use super::cnc::Record;
use super::js::{is_true, Script};
use crate::cl::ThreadHand;

/// One threading-cycle record. Points and lengths are millimeters
/// (lengths on the µm lattice in the text), radial quantities radius
/// values; `lead` and `infeed_angle` ride as 6-decimal reals - a
/// lead of 24 TPI is not a whole number of microns.
#[derive(Clone, Debug, PartialEq)]
pub struct ThreadRec {
    pub start: [f64; 3],
    pub end: [f64; 3],
    pub major_diameter: f64,
    pub minor_diameter: f64,
    pub lead: f64,
    pub height: f64,
    pub first_depth: f64,
    pub min_depth: f64,
    pub finish_allowance: f64,
    pub infeed_angle: f64,
    pub spring_passes: u32,
    pub pull_out: f64,
    /// The hand the passes cut (#629): `HAND right|left`, required.
    pub hand: ThreadHand,
    /// Alternating flank infeed (issue #417): written `ALT 1` only when
    /// set, so every earlier stream reads and writes the same bytes.
    pub alternating: bool,
    /// Every roughing depth cut twice (issue #418): written `REP 1`
    /// only when set, the `ALT` precedent.
    pub repeat_each_depth: bool,
    /// The passes carry chip-break dips (issue #419): written `DIP 1`
    /// only when set, the `ALT` precedent.
    pub chip_break_dips: bool,
    /// The cycle's rapid infeed stands completely in free air (issue
    /// #2878): written `AIR 1` only when set, so older streams without
    /// it read false and refuse G76 by name.
    pub start_in_air: bool,
    /// The thread's taper (issue #5565), diameter per length along the
    /// cut: written `TAPER t` (6 decimals) only when not 0, so every
    /// straight thread's stream reads and writes the same bytes.
    pub taper: f64,
}

/// µm-integer text, the stream's length law.
fn q(v: f64) -> String {
    if !v.is_finite() {
        return "nan".into();
    }
    ((v * 1000.0).round() as i64).to_string()
}

impl ThreadRec {
    /// From the CL record (the dump's one door).
    #[must_use]
    pub fn from_cycle(t: &crate::cl::ThreadCycle) -> Self {
        ThreadRec {
            start: [t.start.x, t.start.y, t.start.z],
            end: [t.end.x, t.end.y, t.end.z],
            major_diameter: t.major_diameter,
            minor_diameter: t.minor_diameter,
            lead: t.lead,
            height: t.height,
            first_depth: t.first_depth,
            min_depth: t.min_depth,
            finish_allowance: t.finish_allowance,
            infeed_angle: t.infeed_angle,
            spring_passes: t.spring_passes,
            pull_out: t.pull_out,
            hand: t.hand,
            alternating: t.alternating,
            repeat_each_depth: t.repeat_each_depth,
            chip_break_dips: t.chip_break_dips,
            start_in_air: t.start_in_air,
            taper: t.taper,
        }
    }

    /// The property object the script's `onThreadCycle` reads.
    #[must_use]
    pub fn props(&self) -> BTreeMap<String, Value> {
        let mut m = BTreeMap::new();
        m.insert("command".into(), json!("Threading"));
        m.insert("X".into(), json!(self.start[0]));
        m.insert("Y".into(), json!(self.start[1]));
        m.insert("Z".into(), json!(self.start[2]));
        m.insert("EndX".into(), json!(self.end[0]));
        m.insert("EndY".into(), json!(self.end[1]));
        m.insert("EndZ".into(), json!(self.end[2]));
        m.insert("MajorDiameter".into(), json!(self.major_diameter));
        m.insert("MinorDiameter".into(), json!(self.minor_diameter));
        m.insert("Lead".into(), json!(self.lead));
        m.insert("ThreadHeight".into(), json!(self.height));
        m.insert("FirstDepth".into(), json!(self.first_depth));
        m.insert("MinimumDepth".into(), json!(self.min_depth));
        m.insert("FinishAllowance".into(), json!(self.finish_allowance));
        m.insert("InfeedAngle".into(), json!(self.infeed_angle));
        m.insert("SpringPasses".into(), json!(self.spring_passes));
        m.insert("PullOut".into(), json!(self.pull_out));
        m.insert("Hand".into(), json!(self.hand.word()));
        m.insert("Alternating".into(), json!(self.alternating));
        m.insert("RepeatEachDepth".into(), json!(self.repeat_each_depth));
        m.insert("ChipBreakDips".into(), json!(self.chip_break_dips));
        m.insert("StartInAir".into(), json!(self.start_in_air));
        // #5565: only on a tapered thread, so a straight one's script
        // sees exactly the properties it always did.
        if self.taper != 0.0 {
            m.insert("Taper".into(), json!(self.taper));
        }
        m
    }

    /// The canonical `THREAD` line (newline-terminated).
    #[must_use]
    pub fn line(&self) -> String {
        format!(
            "THREAD X {} Y {} Z {} EX {} EY {} EZ {} MAJOR {} MINOR {} LEAD {:.6} HEIGHT {} \
             FIRST {} MIN {} FINISH {} ANGLE {:.6} SPRING {} PULLOUT {} HAND {}{}{}{}{}{}\n",
            q(self.start[0]),
            q(self.start[1]),
            q(self.start[2]),
            q(self.end[0]),
            q(self.end[1]),
            q(self.end[2]),
            q(self.major_diameter),
            q(self.minor_diameter),
            self.lead,
            q(self.height),
            q(self.first_depth),
            q(self.min_depth),
            q(self.finish_allowance),
            self.infeed_angle,
            self.spring_passes,
            q(self.pull_out),
            self.hand.word(),
            if self.alternating { " ALT 1" } else { "" },
            if self.repeat_each_depth { " REP 1" } else { "" },
            if self.chip_break_dips { " DIP 1" } else { "" },
            if self.start_in_air { " AIR 1" } else { "" },
            if self.taper != 0.0 { format!(" TAPER {:.6}", self.taper) } else { String::new() },
        )
    }

    /// The trace pane's name for the record.
    #[must_use]
    pub fn label(&self) -> String {
        format!(
            "thread cycle · {}-hand · lead {:.4} · Z {:.3} → {:.3}",
            self.hand.word(), self.lead, self.start[2], self.end[2]
        )
    }
}

/// Parse the words after `THREAD`: `Ok(None)` is `THREAD END`. Every
/// key but `ALT` (issue #417), `REP` (issue #418), `DIP` (issue
/// #419), `AIR` (#2878) and `TAPER` (#5565) - absent is 0 -
/// is required, each once; a
/// missing, repeated, unknown or non-finite word is refused by name - a cycle the parser guessed at
/// is a thread cut to the wrong depth.
pub fn parse<'a>(mut it: impl Iterator<Item = &'a str>) -> Result<Option<ThreadRec>, String> {
    const KEYS: [&str; 21] = [
        "X", "Y", "Z", "EX", "EY", "EZ", "MAJOR", "MINOR", "LEAD", "HEIGHT", "FIRST", "MIN", "FINISH", "ANGLE",
        "SPRING", "PULLOUT", "ALT", "REP", "DIP", "AIR", "TAPER",
    ];
    let mut seen: BTreeMap<&str, f64> = BTreeMap::new();
    let mut hand: Option<ThreadHand> = None;
    let mut first = true;
    while let Some(k) = it.next() {
        if first && k == "END" {
            return match it.next() {
                None => Ok(None),
                Some(w) => Err(format!("THREAD END takes no words, found {w:?}")),
            };
        }
        first = false;
        if k == "HAND" {
            let v = it.next().ok_or("THREAD HAND needs a value")?;
            let h = ThreadHand::from_word(v).ok_or_else(|| format!("THREAD HAND {v:?} is not right or left"))?;
            if hand.replace(h).is_some() {
                return Err("THREAD HAND given twice".into());
            }
            continue;
        }
        let Some(key) = KEYS.iter().find(|&&c| c == k) else {
            return Err(format!("THREAD: unknown word {k:?}"));
        };
        let v = it.next().ok_or_else(|| format!("THREAD {k} needs a value"))?;
        let n = v
            .parse::<f64>()
            .ok()
            .filter(|n| n.is_finite())
            .ok_or_else(|| format!("THREAD {k} {v:?} is not a number"))?;
        if seen.insert(key, n).is_some() {
            return Err(format!("THREAD {k} given twice"));
        }
    }
    let get = |k: &str| seen.get(k).copied().ok_or_else(|| format!("THREAD needs {k}"));
    let um = |k: &str| get(k).map(|v| v / 1000.0);
    // The hand is never guessed (#629): a record without it would
    // post its cycle under whichever spindle sense the script assumed.
    let hand = hand.ok_or("THREAD needs HAND")?;
    let spring = get("SPRING")?;
    if !(spring >= 0.0 && spring.fract() == 0.0 && spring <= f64::from(u32::MAX)) {
        return Err(format!("THREAD SPRING {spring} is not a pass count"));
    }
    let flag = |k: &str| match seen.get(k).copied() {
        None => Ok(false),
        Some(v) if v.to_bits() == 0.0_f64.to_bits() => Ok(false),
        Some(v) if v.to_bits() == 1.0_f64.to_bits() => Ok(true),
        Some(v) => Err(format!("THREAD {k} {v} is not 0 or 1")),
    };
    let alternating = flag("ALT")?;
    let repeat_each_depth = flag("REP")?;
    let chip_break_dips = flag("DIP")?;
    let start_in_air = flag("AIR")?;
    let taper = seen.get("TAPER").copied().unwrap_or(0.0);
    if taper.abs() >= 1.0 {
        return Err(format!("THREAD TAPER {taper} is past a diameter change as large as the thread's travel"));
    }
    Ok(Some(ThreadRec {
        start: [um("X")?, um("Y")?, um("Z")?],
        end: [um("EX")?, um("EY")?, um("EZ")?],
        major_diameter: um("MAJOR")?,
        minor_diameter: um("MINOR")?,
        lead: get("LEAD")?,
        height: um("HEIGHT")?,
        first_depth: um("FIRST")?,
        min_depth: um("MIN")?,
        finish_allowance: um("FINISH")?,
        infeed_angle: get("ANGLE")?,
        spring_passes: spring as u32,
        pull_out: um("PULLOUT")?,
        hand,
        alternating,
        repeat_each_depth,
        chip_break_dips,
        start_in_air,
        taper,
    }))
}

/// The refusal of a section carrying chip-break dips (issue #419,
/// `PARAM ChipBreakDips`) through a script that does not declare
/// `continuousThreading`: such a script would post a dip's radius
/// change as a move its control may not keep in sync with the spindle,
/// or would restart the thread mid-pass - a gouge either way.
#[must_use]
pub fn dips_unvoiced(op: &str) -> String {
    let who = if op.is_empty() { String::new() } else { format!("operation {op}: ") };
    format!(
        "{who}carries chip-break dips inside its thread passes, but this post script does not \
         declare continuousThreading (a cited continuous G32 chain) - turn the dips off or use a \
         post that declares it"
    )
}

/// The section parameter a tapered thread raises (issue #5565).
pub const TAPER_PARAM: &str = "TaperThread";

/// The refusal of a tapered thread (`PARAM TaperThread`) through a script
/// that does not declare `taperThreading`: it has no taper word to write,
/// and a straight thread in its place is the wrong part.
#[must_use]
pub fn taper_unvoiced(op: &str) -> String {
    let who = if op.is_empty() { String::new() } else { format!("operation {op}: ") };
    format!(
        "{who}cuts a tapered thread, but this post script does not declare taperThreading (it has \
         no taper word for its control) - it would not cut the taper; set the taper to 0 or use a \
         post that declares it"
    )
}

/// The section parameters a thread raises, in order: `ChipBreakDips`
/// for chip-break dips (issue #419), [`TAPER_PARAM`] for a taper
/// (issue #5565). The section says so, and [`unvoiced`] refuses it by
/// name through a script that does not declare it.
pub(super) fn section_params(threads: &[crate::cl::ThreadCycle]) -> Vec<Record> {
    let mut out = Vec::new();
    if threads.iter().any(|r| r.chip_break_dips) {
        out.push(Record::Param { name: "ChipBreakDips".into(), value: json!(1.0) });
    }
    if threads.iter().any(|r| r.taper != 0.0) {
        out.push(Record::Param { name: TAPER_PARAM.into(), value: json!(1.0) });
    }
    out
}

/// The refusal of a thread section parameter `name` through a script
/// that does not declare it (`continuousThreading` for chip-break
/// dips, `taperThreading` for a taper - never a straight thread in
/// its place), or None.
pub(super) fn unvoiced(name: &str, s: &mut Script, base: &BTreeMap<String, Value>) -> Option<String> {
    let op = base.get("OperationName").and_then(Value::as_str).unwrap_or("");
    if name == "ChipBreakDips" && !s.voices_continuous_threading() {
        return Some(dips_unvoiced(op));
    }
    (name == TAPER_PARAM && !taper_voiced(s)).then(|| taper_unvoiced(op))
}

fn taper_voiced(s: &mut Script) -> bool {
    s.eval_src("typeof taperThreading !== 'undefined' && taperThreading === true").is_ok_and(|v| is_true(&v))
}

/// The taper law of a program (#5565): a tapered thread through a script
/// that does not declare `taperThreading` is refused whether the section's
/// `PARAM TaperThread` or the `THREAD ... TAPER` record itself says so -
/// the record is the canonical one, the PARAM optional - once per
/// operation when both do.
#[derive(Default)]
pub(super) struct TaperLaw {
    refused: Vec<String>,
}

impl TaperLaw {
    /// A section parameter: [`unvoiced`]'s refusal, a taper's once per
    /// operation.
    pub(super) fn param(&mut self, name: &str, s: &mut Script, base: &BTreeMap<String, Value>, w: &mut Vec<String>) {
        if let Some(why) = unvoiced(name, s, base)
            && (name != TAPER_PARAM || self.first(base))
        {
            w.push(why);
        }
    }

    /// A `THREAD` record: true when its taper is refused - the script's
    /// `onThreadCycle` must not run, or it writes a straight cycle.
    pub(super) fn refuses(
        &mut self,
        t: &ThreadRec,
        s: &mut Script,
        base: &BTreeMap<String, Value>,
        w: &mut Vec<String>,
    ) -> bool {
        if t.taper == 0.0 || taper_voiced(s) {
            return false;
        }
        if self.first(base) {
            w.push(taper_unvoiced(base.get("OperationName").and_then(Value::as_str).unwrap_or("")));
        }
        true
    }

    fn first(&mut self, base: &BTreeMap<String, Value>) -> bool {
        let op = base.get("OperationName").and_then(Value::as_str).unwrap_or("").to_string();
        let first = !self.refused.contains(&op);
        if first {
            self.refused.push(op);
        }
        first
    }
}
