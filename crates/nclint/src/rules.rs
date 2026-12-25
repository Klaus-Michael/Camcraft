//! Rule data model: control dialect facts from control manuals (cited by manual and page,
//! written in our own words), loaded from JSON files. Our own design (CamCraftLabs#1, #10).
//! Folded in from CamCraftLabs crates/camcraft-nclint (#6873); `load` now reads with a bound.

use std::path::{Path, PathBuf};

use serde::Deserialize;
use serde_json::{Map, Value};
use thiserror::Error;

use crate::advice::{Advice, Impact, SuggestSpec};
use crate::builtin::BUILTIN;
use crate::check::show;
use crate::read::{MAX_RULE_FILE_BYTES, ReadError, read_text};
use crate::source::Source;
use crate::state::{Modal, Plane};
use crate::token::{Code, Dialect, parse_code};

/// A rule file could not be read or does not follow the format.
#[derive(Debug, Error)]
pub enum Error {
    #[error("cannot read {}: {source}", .path.display())]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    /// The text is not valid rule JSON, or a rule breaks a rule of the format.
    #[error("{0}")]
    Rule(String),
}

/// A rule file: the rules of one control (the dialect that `lint` checks against).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RuleSet {
    /// Control id, the same as in the ncfacts data (for example `fanuc-0if-mc`).
    pub control: String,
    pub title: String,
    /// Bare keywords of the control (for example Sinumerik `NORM`) that the tokenizer skips, so
    /// that a block with one is still read word by word. Any other multi-letter word makes the
    /// block a macro statement.
    #[serde(default)]
    pub keywords: Vec<String>,
    /// The dialect of the program text, and with it the tokenizer that reads it (default:
    /// RS-274 / ISO 6983 word-address blocks).
    #[serde(default)]
    pub dialect: Dialect,
    /// The mark at the start of a line that continues the block before it (Okuma OSP `$`).
    #[serde(default)]
    pub continuation: Option<char>,
    /// The canned cycles of this control that mean something else on others (Mazak mill `G75`);
    /// the usual ones (G73, G74, G76, G77, G81 to G89, G84.2, G84.3) need no entry.
    #[serde(default)]
    pub cycles: Vec<String>,
    /// The modal motion codes of this control besides G00 to G03 (KND K0T threading `G32`).
    /// They mean something else on others, such as the `G32` feed mode of the Fagor 8035 T.
    #[serde(default)]
    pub motions: Vec<String>,
    #[serde(rename = "rule")]
    pub rules: Vec<Rule>,
}

/// One rule: one verified fact and the check that applies it. Unknown keys are errors, so a
/// misspelt optional key (`non_zero`, `scop`) cannot quietly weaken a rule: the rule object is
/// split into the common keys ([`RuleHead`]) and the check keys ([`Check`]), and each part
/// denies unknown fields.
#[derive(Debug, Clone, Deserialize)]
#[serde(try_from = "Map<String, Value>")]
pub struct Rule {
    pub id: String,
    pub severity: Severity,
    /// The fact, in our own words.
    pub fact: String,
    pub source: Source,
    /// Guidance for the user (why, impact, fixes).
    pub advice: Advice,
    pub check: Check,
}

/// The keys every rule has, whatever its check.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct RuleHead {
    id: String,
    #[serde(default)]
    severity: Severity,
    fact: String,
    source: Source,
    impact: Option<Impact>,
    why: Option<String>,
    #[serde(default)]
    suggest: Vec<SuggestSpec>,
    no_safe_suggestion: Option<String>,
}

const HEAD_KEYS: [&str; 8] = [
    "id",
    "severity",
    "fact",
    "source",
    "impact",
    "why",
    "suggest",
    "no_safe_suggestion",
];

impl TryFrom<Map<String, Value>> for Rule {
    type Error = String;

    fn try_from(mut object: Map<String, Value>) -> Result<Self, String> {
        let id = object
            .get("id")
            .and_then(Value::as_str)
            .unwrap_or("(no id)")
            .to_string();
        let mut head = Map::new();
        for key in HEAD_KEYS {
            if let Some(v) = object.remove(key) {
                head.insert(key.to_string(), v);
            }
        }
        let head: RuleHead =
            serde_json::from_value(Value::Object(head)).map_err(|e| format!("rule {id}: {e}"))?;
        let check: Check =
            serde_json::from_value(Value::Object(object)).map_err(|e| format!("rule {id}: {e}"))?;
        Ok(Rule {
            id: head.id,
            severity: head.severity,
            fact: head.fact,
            source: head.source,
            advice: Advice {
                impact: head.impact,
                why: head.why,
                suggest: head.suggest,
                no_safe_suggestion: head.no_safe_suggestion,
            },
            check,
        })
    }
}

#[derive(Debug, Clone, Copy, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    #[default]
    Error,
    Warning,
}

/// When a trigger code applies to a block.
#[derive(Debug, Clone, Copy, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum When {
    /// The code is written in the block.
    #[default]
    InBlock,
    /// The code is the active motion mode (written or modal) and the block moves an axis
    /// with it (the axis words of a G92, G28 or G31 block, for example, are not its own).
    Motion,
    /// As `motion`, and also a block with the arc code written, or with it modal and the
    /// arc's I, J, K or radius P, but no endpoint word.
    Arc,
}

/// Where a required word may be.
#[derive(Debug, Clone, Copy, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Scope {
    /// In the same block.
    #[default]
    Block,
    /// In the same block or any earlier block (a modal word such as F or S).
    Modal,
}

/// A modal state of the control before the block.
#[derive(Debug, Clone, Copy, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum State {
    /// A drilling canned cycle is active (not cancelled by G80 in this block).
    CannedCycle,
    /// Cutter radius compensation G41/G42 is active (not cancelled in this block).
    CutterComp,
    /// The block's motion mode is G02 or G03.
    ArcMotion,
    /// Inverse time feed G93 is active.
    InverseTime,
    /// Constant surface speed G96 is active (not ended by G97 in this block).
    ConstantSurfaceSpeed,
    /// An earlier block selected G18 or G19 (and this block selects no plane).
    NotXyPlane,
}

impl State {
    /// The state in a finding's message.
    pub(crate) fn name(self) -> &'static str {
        match self {
            State::CannedCycle => "a canned cycle is active",
            State::CutterComp => "cutter compensation is active",
            State::ArcMotion => "in arc mode (G02/G03)",
            State::InverseTime => "inverse time feed (G93) is active",
            State::ConstantSurfaceSpeed => "constant surface speed (G96) is active",
            State::NotXyPlane => "the active plane is G18 or G19",
        }
    }
}

fn unbounded() -> f64 {
    f64::INFINITY
}

/// The check that a rule makes.
#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Check {
    /// A non-zero whole-number value of these words must have a decimal point.
    DecimalPoint { words: Vec<char> },
    /// A trigger code needs one of these words.
    RequiresWord {
        triggers: Vec<String>,
        #[serde(default)]
        when: When,
        any_of: Vec<char>,
        #[serde(default)]
        scope: Scope,
        /// The word's value must not be zero.
        #[serde(default)]
        nonzero: bool,
        /// The word's value must be greater than zero.
        #[serde(default)]
        positive: bool,
        /// The rule applies only while this state holds (after the block).
        #[serde(default)]
        state: Option<State>,
        /// A bracketed file name after the trigger (Mach3 `M98 (part.tap)`) is the word.
        #[serde(default)]
        or_file: bool,
        /// One-shot codes that cancel the trigger when written after it in the block.
        #[serde(default)]
        superseded_by: Vec<String>,
    },
    /// A trigger code must not have a word of `first` and a word of `second` together.
    WordsTogether {
        triggers: Vec<String>,
        #[serde(default)]
        when: When,
        first: Vec<char>,
        second: Vec<char>,
    },
    /// The value of a word must lie in a range.
    WordRange {
        word: char,
        min: f64,
        /// No upper limit when left out.
        #[serde(default = "unbounded")]
        max: f64,
        #[serde(default)]
        integer: bool,
    },
    /// At most `max` words with this letter in one block.
    MaxPerBlock { letter: char, max: usize },
    /// Two codes of one modal group must not be in one block.
    SameGroup { groups: Vec<Vec<String>> },
    /// These codes must not be commanded in this state. With `same_block`, a code of the block
    /// that turns the state on (G41/G42/G41.1/G42.1 for `cutter_comp`, G93 for `inverse_time`,
    /// G96 for `constant_surface_speed`) counts too: the control runs it before the listed codes.
    ForbiddenWhile {
        codes: Vec<String>,
        state: State,
        #[serde(default)]
        same_block: bool,
        /// The code of the plane that is already active (G17 at the start) is allowed: only a
        /// change of plane is forbidden.
        #[serde(default)]
        plane_change: bool,
        /// For `plane_change`: the control's plane at program start (a lathe starts in G18).
        #[serde(default)]
        start_plane: Plane,
        /// G41 and G42 count only when they start compensation (not a change of side while it
        /// is on), and G40 only when it ends it.
        #[serde(default)]
        comp_change: bool,
    },
    /// These canned cycles must not run while G99 (return to the R point) is active, whichever
    /// of the two comes first: G99 is modal until G98.
    CycleReturnR { cycles: Vec<String> },
    /// Only these codes may be commanded, of every letter in `letters` (for example the G and
    /// M codes that a control supports).
    AllowedCodes {
        letters: Vec<char>,
        codes: Vec<String>,
    },
    /// A block with one of these codes must have no other G code.
    OnlyGCode { codes: Vec<String> },
    /// A full circle (end point equals start point) must not use R.
    FullCircleR {},
    /// Each word is an address letter with a well-formed number.
    WordFormat {},
    /// After G80 cancels the motion mode, a block must not give axis words unless it states a
    /// new motion code or one of the `exempt` codes (codes that take axis words for another
    /// purpose, such as G28 or G92).
    AxisAfterCancel { exempt: Vec<String> },
    /// The program opens with a `%` header line and closes with the `N99999999 %` end block
    /// (the frame of a Heidenhain ISO program).
    ProgramFrame {},
    /// The value of a numbered parameter word (`Q201=-8` in a Heidenhain ISO cycle block) must
    /// lie in a range.
    ParamRange {
        letter: char,
        param: i64,
        min: f64,
        max: f64,
    },
    /// The program must contain one of these codes (M02, M30), or, when `or_percent`, be
    /// wrapped in two `%` lines.
    ProgramEnd {
        codes: Vec<String>,
        #[serde(default)]
        or_percent: bool,
    },
}

impl RuleSet {
    /// Reads a rule file (JSON text) and checks that every code in it parses, and that the modal
    /// state follows each code that a rule looks for in it (the rule could never fire).
    pub fn from_json(text: &str) -> Result<Self, Error> {
        let set: RuleSet =
            serde_json::from_str(text).map_err(|e| Error::Rule(format!("rule file: {e}")))?;
        for c in set.cycles.iter().chain(&set.motions) {
            parse_code(c).map_err(|e| Error::Rule(format!("cycles or motions: {e}")))?;
        }
        let modal = Modal::for_control(codes(&set.cycles), codes(&set.motions));
        for rule in &set.rules {
            if let Check::ForbiddenWhile {
                state: State::CannedCycle | State::ArcMotion | State::NotXyPlane,
                same_block: true,
                ..
            } = rule.check
            {
                return Err(Error::Rule(format!(
                    "rule {}: same_block does not apply to canned_cycle, arc_motion and not_xy_plane",
                    rule.id
                )));
            }
            rule.check
                .code_lists()
                .into_iter()
                .flatten()
                .try_for_each(|c| parse_code(c).map(|_| ()))
                .map_err(|e| Error::Rule(format!("rule {}: {e}", rule.id)))?;
            let lost = codes(rule.check.motion_codes());
            if let Some(&c) = lost.iter().find(|&&c| !modal.follows(c)) {
                return Err(Error::Rule(format!(
                    "rule {}: {} is no motion code or cycle of this set (name it in motions or cycles)",
                    rule.id,
                    show(c)
                )));
            }
        }
        Ok(set)
    }

    /// Loads a rule file from disk (at most [`MAX_RULE_FILE_BYTES`] of UTF-8 text).
    pub fn load(path: &Path) -> Result<Self, Error> {
        let text = read_text(path, MAX_RULE_FILE_BYTES).map_err(|e| match e {
            ReadError::Io { path, source } => Error::Io { path, source },
            other => Error::Rule(other.to_string()),
        })?;
        Self::from_json(&text)
    }

    /// The rule set that ships with the crate for a control id (see [`RuleSet::builtin_controls`]).
    pub fn builtin(control: &str) -> Result<Self, Error> {
        match BUILTIN.iter().find(|(id, _)| *id == control) {
            Some((_, text)) => Self::from_json(text),
            None => Err(Error::Rule(format!("no built-in rule set for {control:?}"))),
        }
    }

    /// The control ids that have a built-in rule set.
    pub fn builtin_controls() -> impl Iterator<Item = &'static str> {
        BUILTIN.iter().map(|(id, _)| *id)
    }
}

/// Parses a list of codes; the list was validated by [`RuleSet::from_json`].
pub fn codes(list: &[String]) -> Vec<Code> {
    list.iter().filter_map(|s| parse_code(s).ok()).collect()
}
