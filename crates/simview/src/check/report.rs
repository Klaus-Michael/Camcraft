//! The report of `camcraft-sim check` (#2586): one finding for each pass,
//! each problem found and each check that was not judged, and the exit
//! code that they give. A check that did not run never reads as a pass.
//! The findings are data (#2587): a caller reads each one with its kind,
//! check, NC lines and position; the text report is a formatter over them.
//! Provenance: our own report format.

use crate::{EXIT_FAILED, EXIT_NOT_JUDGED, EXIT_OK};

/// The most findings kept for one check; the count of the rest is kept
/// and printed, so the count never lies.
pub const CAP: usize = 40;

/// What a finding says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A check ran and found nothing.
    Pass,
    /// A check found a problem.
    Fail,
    /// A check (or a part of it) did not run.
    NotJudged,
    /// A fact for the reader that judges nothing.
    Note,
}

impl Kind {
    /// The label that starts the line of the text report, padded to 12.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Kind::Pass => "PASS        ",
            Kind::Fail => "FAIL        ",
            Kind::NotJudged => "NOT JUDGED  ",
            Kind::Note => "note        ",
        }
    }
}

/// The NC lines (1-based) that a finding names.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NcLines {
    /// `line 13`
    One(usize),
    /// `lines 4-9`: a block of lines, both ends included.
    Block(usize, usize),
    /// `lines 3, 5, 7`
    List(Vec<usize>),
}

impl NcLines {
    /// The first line named: where a reader jumps to.
    #[must_use]
    pub fn first(&self) -> Option<usize> {
        match self {
            NcLines::One(l) | NcLines::Block(l, _) => Some(*l),
            NcLines::List(v) => v.first().copied(),
        }
    }

    /// The lines that start `message`, in the one form that each check
    /// writes (`line N: `, `lines A-B: `, `lines A, B: `, each also with a
    /// ` (...)` before the colon). Anything else is `None`: no line is guessed.
    #[must_use]
    pub fn of_message(message: &str) -> Option<Self> {
        let (head, rest) = if let Some(r) = message.strip_prefix("line ") {
            (false, r)
        } else {
            (true, message.strip_prefix("lines ")?)
        };
        let end = rest.find([':', '('])?;
        let list = rest[..end].trim_end();
        let num = |s: &str| s.trim().parse::<usize>().ok().filter(|n| *n > 0);
        if !head {
            return num(list).map(NcLines::One);
        }
        if let Some((a, b)) = list.split_once('-') {
            let (a, b) = (num(a)?, num(b)?);
            return (a <= b).then_some(NcLines::Block(a, b));
        }
        let v: Option<Vec<usize>> = list.split(',').map(num).collect();
        v.filter(|v| !v.is_empty()).map(NcLines::List)
    }
}

/// The frame of a [`Position`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Frame {
    /// The frame of `--stock`: the work offset of the first section.
    Stock,
    /// The part frame of a section cut at an indexed A (#5120), in degrees.
    Part { a: f64 },
    /// Machine coordinates.
    Machine,
}

/// Where a finding happened, in mm.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Position {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub frame: Frame,
}

/// One finding of a check run.
#[derive(Clone, Debug, PartialEq)]
pub struct Finding {
    pub kind: Kind,
    /// The check that speaks; `None` for a note.
    pub check: Option<String>,
    /// The NC lines that the message names, when it names them.
    pub lines: Option<NcLines>,
    /// The position of a collision or a hit, when the check knows it.
    pub at: Option<Position>,
    /// The message as the text report prints it after `check: `.
    pub message: String,
}

impl Finding {
    fn new(kind: Kind, check: Option<&str>, message: &str, at: Option<Position>) -> Self {
        let lines = check.and(NcLines::of_message(message));
        Self { kind, check: check.map(str::to_owned), lines, at, message: message.to_owned() }
    }

    /// The line of the text report.
    #[must_use]
    pub fn text(&self) -> String {
        match &self.check {
            Some(c) => format!("{}{c}: {}", self.kind.label(), self.message),
            None => format!("{}{}", self.kind.label(), self.message),
        }
    }
}

#[derive(Debug, Default)]
pub struct Report {
    findings: Vec<Finding>,
    /// (check, findings withheld past the cap)
    withheld: Vec<(String, usize)>,
    failed: bool,
    unjudged: bool,
}

impl Report {
    /// A check ran and found nothing.
    pub fn pass(&mut self, check: &str, what: &str) {
        self.findings.push(Finding::new(Kind::Pass, Some(check), what, None));
    }

    /// A check found a problem: `what` names the NC line.
    pub fn fail(&mut self, check: &str, what: &str) {
        self.push_fail(check, what, None);
    }

    /// A check found a problem at a known position: `what` names the NC
    /// line and states the position in words too.
    pub fn fail_at(&mut self, check: &str, what: &str, at: Position) {
        self.push_fail(check, what, Some(at));
    }

    fn push_fail(&mut self, check: &str, what: &str, at: Option<Position>) {
        self.failed = true;
        let shown = self.findings.iter().filter(|f| f.kind == Kind::Fail && f.check.as_deref() == Some(check)).count();
        if shown < CAP {
            self.findings.push(Finding::new(Kind::Fail, Some(check), what, at));
        } else if let Some(w) = self.withheld.iter_mut().find(|(c, _)| c == check) {
            w.1 += 1;
        } else {
            self.withheld.push((check.to_owned(), 1));
        }
    }

    /// A check (or a part of it) did not run, and why.
    pub fn not_judged(&mut self, check: &str, why: &str) {
        self.unjudged = true;
        self.findings.push(Finding::new(Kind::NotJudged, Some(check), why, None));
    }

    /// A fact for the reader that judges nothing.
    pub fn note(&mut self, what: &str) {
        self.findings.push(Finding::new(Kind::Note, None, what, None));
    }

    /// Each finding, in the order of the text report.
    #[must_use]
    pub fn findings(&self) -> &[Finding] {
        &self.findings
    }

    /// For each check that failed more than [`CAP`] times: the check and
    /// the count of the failures past the cap, which are not kept.
    #[must_use]
    pub fn withheld(&self) -> &[(String, usize)] {
        &self.withheld
    }

    #[must_use]
    pub fn failed(&self) -> bool {
        self.failed
    }

    /// 2 when a check failed, else 3 when one was not judged, else 0.
    #[must_use]
    pub fn exit_code(&self) -> u8 {
        if self.failed {
            EXIT_FAILED
        } else if self.unjudged {
            EXIT_NOT_JUDGED
        } else {
            EXIT_OK
        }
    }

    /// The report text, the result line last.
    #[must_use]
    pub fn text(&self) -> String {
        let mut out: Vec<String> = self.findings.iter().map(Finding::text).collect();
        for (check, n) in &self.withheld {
            out.push(format!("FAIL        {check}: {n} more findings are not printed"));
        }
        out.push(
            match self.exit_code() {
                EXIT_FAILED => "result: FAILED",
                EXIT_NOT_JUDGED => "result: NOT JUDGED (each check that did not run is named above)",
                _ => "result: ok (each check ran and passed)",
            }
            .to_owned(),
        );
        out.join("\n")
    }
}
