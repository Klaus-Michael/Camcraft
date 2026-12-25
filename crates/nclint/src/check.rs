//! Lint engine: applies the rules of a [`RuleSet`] to a program, block by
//! block, with the modal state of RS-274 / ISO 6983 mill controls.
//! Folded in from CamCraftLabs crates/camcraft-nclint (#6873).

use crate::advice::Advice;
use crate::rules::{Check, Rule, RuleSet, Scope, Severity, State, codes};
use crate::state::{Modal, MoveKind, letter_index, moves_axis};
use crate::token::{Block, Code, Dialect, FormatIssue, tokenize_joined};
use crate::trigger::{superseded, triggered};

/// One finding.
#[derive(Debug, Clone, PartialEq)]
pub struct Finding {
    pub line: usize,
    pub rule: String,
    pub severity: Severity,
    pub message: String,
    /// The citation `<document> <edition> p.<printed_page or page>`.
    pub source: String,
    /// The manual document of the rule's fact, and its page.
    pub doc: String,
    pub page: u32,
    /// The rule's fact, in our own words.
    pub fact: String,
    /// The block as written.
    pub block: String,
    /// Measured value and the limit, when the check measures one.
    pub measured: Option<(String, String)>,
    /// The rule's guidance for the user.
    pub advice: Advice,
}

/// Lints a program's text with a rule set.
pub fn lint(text: &str, set: &RuleSet) -> Vec<Finding> {
    let mut modal = Modal::for_control(codes(&set.cycles), codes(&set.motions));
    let mut out = Vec::new();
    let blocks = match set.dialect {
        Dialect::WordAddress => tokenize_joined(text, &set.keywords, set.continuation),
        Dialect::HeidenhainIso => crate::heidenhain::tokenize(text),
    };
    for block in &blocks {
        if block.is_percent {
            continue;
        }
        for rule in &set.rules {
            if let Check::WordFormat {} = rule.check {
                for (issue, raw) in &block.format_issues {
                    let what = match issue {
                        FormatIssue::NoNumber => "address letter with no number",
                        FormatIssue::TwoDecimalPoints => "more than one decimal point",
                        FormatIssue::NoAddress => "number with no address letter",
                    };
                    push(&mut out, rule, block, format!("{what}: `{raw}`"));
                }
            }
        }
        if block.is_macro {
            continue;
        }
        for rule in &set.rules {
            if let Some(msg) = check_before(rule, block, &modal) {
                push(&mut out, rule, block, msg);
            }
        }
        let step = modal.apply(block);
        for rule in &set.rules {
            if let Some(msg) = check_after(rule, block, &modal, step.as_ref()) {
                push(&mut out, rule, block, msg);
            }
        }
    }
    for rule in &set.rules {
        if let Check::ProgramEnd {
            codes: c,
            or_percent,
        } = &rule.check
            && let Some((line, msg)) = crate::frame::program_end(&blocks, c, *or_percent)
        {
            let mut last = blocks.last().cloned().unwrap_or_default();
            last.line = line;
            push(&mut out, rule, &last, msg);
        }
    }
    for rule in &set.rules {
        if let Check::ProgramFrame {} = &rule.check
            && let Some((line, msg)) = crate::frame::program_frame(&blocks)
        {
            let mut last = blocks.last().cloned().unwrap_or_default();
            last.line = line;
            push(&mut out, rule, &last, msg);
        }
    }
    out
}

/// Checks that look at the state before the block.
fn check_before(rule: &Rule, block: &Block, modal: &Modal) -> Option<String> {
    match &rule.check {
        Check::ForbiddenWhile {
            codes: c,
            state,
            same_block,
            plane_change,
            start_plane,
            comp_change,
        } => {
            let mut list = codes(c);
            list.retain(|&c| !*plane_change || c != modal.active_plane(*start_plane));
            list.retain(|&c| !*comp_change || modal.changes_comp(c));
            let (code, here) = forbidden_now(block, modal, &list, *state, *same_block)?;
            let when = if here { " (set in this block)" } else { "" };
            Some(format!("{} while {}{when}", show(code), state.name()))
        }
        Check::AxisAfterCancel { exempt } => {
            let bad = modal.cancelled
                && modal.block_motion(block).is_none()
                && moves_axis(block)
                && !codes(exempt).iter().any(|&c| block.has_code(c));
            bad.then(|| "axis words after G80 without a new motion code".to_string())
        }
        _ => None,
    }
}

fn push(out: &mut Vec<Finding>, rule: &Rule, block: &Block, message: String) {
    out.push(Finding {
        line: block.line,
        rule: rule.id.clone(),
        severity: rule.severity,
        message,
        source: rule.source.citation(),
        doc: rule.source.doc.clone(),
        page: rule.source.page,
        fact: rule.fact.clone(),
        block: block.text.clone(),
        measured: measure(&rule.check, block),
        advice: rule.advice.clone(),
    });
}

/// The measured value and the limit of a check that compares a number.
fn measure(check: &Check, block: &Block) -> Option<(String, String)> {
    match check {
        Check::WordRange { word, min, max, .. } => {
            let w = block.word(*word)?;
            Some((w.raw.clone(), format!("{min}..{max}")))
        }
        Check::MaxPerBlock { letter, max } => {
            let n = block.words.iter().filter(|w| w.letter == *letter).count();
            Some((format!("{n} {letter} words"), format!("at most {max}")))
        }
        Check::ParamRange {
            letter,
            param,
            min,
            max,
        } => {
            let w = block
                .words
                .iter()
                .find(|w| w.letter == *letter && w.param == Some(*param))?;
            Some((w.raw.clone(), format!("{min}..{max}")))
        }
        _ => None,
    }
}

pub(crate) fn show(c: Code) -> String {
    if c.1 % 10 == 0 {
        format!("{}{:02}", c.0, c.1 / 10)
    } else {
        format!("{}{:02}.{}", c.0, c.1 / 10, c.1 % 10)
    }
}

/// A code of `list` in a forbidden state: on before the block, or (`same_block`, true) set in it.
fn forbidden_now(
    block: &Block,
    modal: &Modal,
    list: &[Code],
    state: State,
    same_block: bool,
) -> Option<(Code, bool)> {
    let has = |n| block.has_code(('G', n));
    let before = match state {
        State::CannedCycle => modal.in_cycle() && !has(800),
        State::CutterComp => modal.comp && !has(400),
        State::ArcMotion => matches!(modal.effective_motion(block), Some(('G', 20 | 30))),
        State::InverseTime => modal.inverse_time && !has(940) && !has(950),
        State::ConstantSurfaceSpeed => modal.css && !has(970),
        State::NotXyPlane => modal.plane != 170 && !has(170) && !has(180) && !has(190),
    };
    if before {
        return list
            .iter()
            .copied()
            .find(|c| block.has_code(*c))
            .map(|c| (c, false));
    }
    let setters = state_setters(state);
    if !same_block || !setters.iter().any(|c| block.has_code(*c)) {
        return None;
    }
    // A setter is not forbidden by its own state in its block: "on twice" is a rule of its own.
    list.iter()
        .copied()
        .find(|c| block.has_code(*c) && !setters.contains(c))
        .map(|c| (c, true))
}

/// The codes that turn a state on, for `same_block`.
fn state_setters(state: State) -> &'static [Code] {
    match state {
        State::CutterComp => &[('G', 410), ('G', 420), ('G', 411), ('G', 421)],
        State::InverseTime => &[('G', 930)],
        State::ConstantSurfaceSpeed => &[('G', 960)],
        State::CannedCycle | State::ArcMotion | State::NotXyPlane => &[],
    }
}

/// The state holds after the block (the block's own modal codes count).
fn state_after(modal: &Modal, s: State) -> bool {
    match s {
        State::CannedCycle => modal.in_cycle(),
        State::CutterComp => modal.comp,
        State::ArcMotion => matches!(modal.motion, Some(('G', 20 | 30))),
        State::InverseTime => modal.inverse_time,
        State::ConstantSurfaceSpeed => modal.css,
        State::NotXyPlane => modal.plane != 170,
    }
}

fn check_after(
    rule: &Rule,
    block: &Block,
    modal: &Modal,
    step: Option<&crate::state::Step>,
) -> Option<String> {
    match &rule.check {
        Check::DecimalPoint { words } => {
            let bad: Vec<&str> = block
                .words
                .iter()
                .filter(|w| words.contains(&w.letter) && !w.has_decimal)
                .filter(|w| w.value.is_some_and(|v| v != 0.0))
                .map(|w| w.raw.as_str())
                .collect();
            (!bad.is_empty()).then(|| format!("no decimal point: {}", bad.join(" ")))
        }
        Check::RequiresWord {
            triggers,
            when,
            any_of,
            scope,
            nonzero,
            positive,
            state,
            or_file,
            superseded_by,
        } => {
            if state.is_some_and(|s| !state_after(modal, s)) {
                return None;
            }
            let code = triggered(block, modal, &codes(triggers), *when)?;
            if (*or_file && block.bracketed.contains(&code))
                || superseded(block, code, &codes(superseded_by))
            {
                return None;
            }
            let value = |l: char| match scope {
                Scope::Block => block.word(l).and_then(|w| w.value),
                Scope::Modal => letter_index(l).and_then(|i| modal.seen[i]),
            };
            let ok = any_of.iter().any(|&l| {
                value(l).is_some_and(|v| (!*nonzero || v != 0.0) && (!*positive || v > 0.0))
            });
            let words = any_of
                .iter()
                .map(char::to_string)
                .collect::<Vec<_>>()
                .join("/");
            let place = match scope {
                Scope::Block => "in the block",
                Scope::Modal => "in this or an earlier block",
            };
            let nz = match (*positive, *nonzero) {
                (true, _) => "positive ",
                (false, true) => "non-zero ",
                _ => "",
            };
            (!ok).then(|| format!("{} without a {nz}{words} word {place}", show(code)))
        }
        Check::WordsTogether {
            triggers,
            when,
            first,
            second,
        } => {
            let code = triggered(block, modal, &codes(triggers), *when)?;
            let a = first.iter().find(|&&l| block.has(l))?;
            let b = second.iter().find(|&&l| block.has(l))?;
            Some(format!("{} with both {a} and {b}", show(code)))
        }
        Check::WordRange {
            word,
            min,
            max,
            integer,
        } => {
            let w = block.word(*word)?;
            let v = w.value?;
            let bad = v < *min || v > *max || (*integer && (w.has_decimal || v.fract() != 0.0));
            bad.then(|| format!("`{}` outside {min}..{max}", w.raw))
        }
        Check::MaxPerBlock { letter, max } => {
            let n = block.words.iter().filter(|w| w.letter == *letter).count();
            (n > *max).then(|| format!("{n} {letter} words in one block (at most {max})"))
        }
        Check::SameGroup { groups } => groups.iter().find_map(|g| {
            let g = codes(g);
            let hits: Vec<String> = block
                .words
                .iter()
                .filter_map(|w| w.code())
                .filter(|c| g.contains(c))
                .map(show)
                .collect();
            (hits.len() > 1).then(|| format!("one modal group twice: {}", hits.join(" ")))
        }),
        Check::AllowedCodes { letters, codes: c } => {
            let allowed = codes(c);
            let bad: Vec<String> = block
                .words
                .iter()
                .filter(|w| letters.contains(&w.letter))
                .filter_map(|w| w.code())
                .filter(|code| !allowed.contains(code))
                .map(show)
                .collect();
            (!bad.is_empty())
                .then(|| format!("code not supported by this control: {}", bad.join(" ")))
        }
        Check::OnlyGCode { codes: c } => {
            let own = codes(c);
            let code = own.iter().copied().find(|c| block.has_code(*c))?;
            let others: Vec<String> = block.codes('G').filter(|g| *g != code).map(show).collect();
            (!others.is_empty())
                .then(|| format!("{} shares its block with {}", show(code), others.join(" ")))
        }
        Check::CycleReturnR { cycles } => {
            let cycle = modal.cycle_with_r_return(block, &codes(cycles))?;
            Some(format!("{} while G99 is active", show(cycle)))
        }
        Check::FullCircleR {} => {
            let s = step?;
            if !matches!(s.kind, MoveKind::Arc { .. }) || s.radius.is_none() {
                return None;
            }
            let (a, b) = s.plane_axes();
            let same = |i: usize| match (s.start[i], s.end[i]) {
                (Some(p), Some(q)) => (p - q).abs() < 1e-6,
                _ => false,
            };
            (same(a) && same(b)).then(|| "full circle programmed with R".to_string())
        }
        Check::ParamRange {
            letter,
            param,
            min,
            max,
        } => {
            let w = block
                .words
                .iter()
                .find(|w| w.letter == *letter && w.param == Some(*param))?;
            let v = w.value?;
            (v < *min || v > *max).then(|| format!("`{}` outside {min}..{max}", w.raw))
        }
        Check::ForbiddenWhile { .. }
        | Check::WordFormat {}
        | Check::ProgramFrame {}
        | Check::AxisAfterCancel { .. }
        | Check::ProgramEnd { .. } => None,
    }
}
