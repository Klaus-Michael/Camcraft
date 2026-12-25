//! Local O programs and bounded Macro B (#2225). Provenance: FANUC
//! B-64304EN/02 §§13.3, 14 (program structure, variables and argument list I).
//! Only explicit P and L, separate calls and returns, one file per execution.

mod expr;
mod parse;

use std::collections::HashMap;

use crate::block::{DecodedBlock, StopOrEnd, decode_block};
use crate::interp::{Interpreter, check_move_budget};
use crate::lexer::{ParsedLine, Word};
use crate::types::{GcodeError, ParseOptions};
use expr::{Condition, Expr, Locals, Vars};
use parse::{Control, Statement, Template};

const MAX_STEPS: usize = 100_000;
const MAX_DEPTH: usize = 10;

fn syntax(line: usize, message: impl Into<String>) -> GcodeError {
    GcodeError::Syntax { line, message: message.into() }
}

fn limit(line: usize) -> GcodeError {
    GcodeError::OutOfRange { line, message: format!("program exceeds the {MAX_STEPS}-step budget") }
}

fn code(word: &Word, letter: char, number: u32) -> bool {
    word.letter == letter && word.code.as_ref().is_some_and(|c| c.major == number && c.minor.is_none())
}

fn call_kind(parsed: &ParsedLine) -> Option<&'static str> {
    parsed.words.iter().find_map(|w| {
        if code(w, 'M', 98) {
            Some("M98")
        } else if code(w, 'G', 65) {
            Some("G65")
        } else {
            None
        }
    })
}

pub(crate) fn needed(program: &str, options: &ParseOptions) -> bool {
    options.dialect.local_subprograms && program.lines().any(parse::needed)
}

enum Action {
    Block(Box<DecodedBlock>),
    Dynamic(Template),
    Call(Call),
    Return,
    Set(Option<Condition>, Expr, Expr),
    Jump(Option<Condition>, usize),
    While(Condition, usize),
}

struct Call {
    kind: &'static str,
    target: u32,
    repeats: u32,
    args: Option<Box<Locals>>,
}

fn positive(line: usize, word: &Word, kind: &str) -> Result<u32, GcodeError> {
    // A fractional literal can round to an integer as f64.
    word.raw
        .get(1..)
        .filter(|s| s.bytes().all(|b| b.is_ascii_digit()))
        .and_then(|s| s.parse::<u32>().ok())
        .filter(|&n| n > 0)
        .ok_or_else(|| syntax(line, format!("{kind} requires a positive integer for {}", word.letter)))
}

fn call(parsed: &ParsedLine, kind: &'static str) -> Result<Call, GcodeError> {
    let line = parsed.line;
    let mut target = None;
    let mut repeats = None;
    let mut args = (kind == "G65").then(|| Box::new([None; 34]));
    let mut seen = false;
    let mut ijk = 0;
    for w in &parsed.words {
        match w.letter {
            'M' if !seen && code(w, 'M', 98) => seen = true,
            'G' if !seen && code(w, 'G', 65) => seen = true,
            'P' if target.is_none() => target = Some(positive(line, w, kind)?),
            'L' if repeats.is_none() => repeats = Some(positive(line, w, kind)?),
            letter if seen && args.is_some() => {
                // Index by local number. Reject repeated or reordered IJK
                // where argument specification II could change the mapping.
                let slot = match letter {
                    'A'..='C' => 1 + (letter as usize - 'A' as usize),
                    'I'..='K' => 4 + (letter as usize - 'I' as usize),
                    'D'..='F' => 7 + (letter as usize - 'D' as usize),
                    'H' => 11,
                    'M' => 13,
                    'Q'..='Z' => 17 + (letter as usize - 'Q' as usize),
                    _ => return Err(syntax(line, format!("unsupported G65 argument {letter}"))),
                };
                if matches!(letter, 'I' | 'J' | 'K') {
                    if slot <= ijk {
                        return Err(syntax(line, "G65 requires ordered I J K"));
                    }
                    ijk = slot;
                }
                if let Some(locals) = &mut args
                    && locals[slot].replace(w.value).is_some()
                {
                    return Err(syntax(line, format!("duplicate G65 argument {letter}")));
                }
            }
            _ => return Err(syntax(line, format!("unexpected {} on {kind}", w.raw))),
        }
    }
    let target = target.ok_or_else(|| syntax(line, format!("{kind} needs a P program number")))?;
    if target > 9999 {
        return Err(syntax(line, format!("{kind} packed repeats and extended program numbers are unsupported")));
    }
    Ok(Call { kind, target, repeats: repeats.unwrap_or(1), args })
}

fn action(parsed: &ParsedLine, options: &ParseOptions) -> Result<Action, GcodeError> {
    if parsed.words.iter().any(|w| code(w, 'M', 99)) {
        if parsed.words.len() != 1 {
            return Err(syntax(parsed.line, "only a standalone M99 return is supported"));
        }
        return Ok(Action::Return);
    }
    if let Some(kind) = call_kind(parsed) {
        return call(parsed, kind).map(Action::Call);
    }
    Ok(Action::Block(Box::new(decode_block(parsed, options)?)))
}

struct Program {
    code: Vec<(usize, Action)>,
    starts: HashMap<u32, usize>,
}

impl Program {
    fn read(text: &str, options: &ParseOptions) -> Result<Self, GcodeError> {
        let mut blocks = Vec::new();
        let mut starts = HashMap::new();
        let mut control = Control::default();
        let mut main = None;
        let mut sub = None;
        let mut closed = false;
        for (i, raw) in text.lines().enumerate() {
            let line = i + 1;
            let (label, statement) = parse::statement(line, raw)?;
            if let Statement::Plain(parsed) = &statement {
                if let Some(number) = parsed.program_number {
                    if label.is_some() || number == 0 || number > 9999 {
                        return Err(syntax(line, "expected standalone O number in 1..9999"));
                    }
                    if closed {
                        if main == Some(number) || starts.insert(number, blocks.len()).is_some() {
                            return Err(syntax(line, format!("duplicate O{number} program")));
                        }
                        sub = Some((number, line));
                        closed = false;
                        continue;
                    }
                    if main.is_some() || !blocks.is_empty() {
                        return Err(syntax(line, "expected M2/M30 or M99 before the next O program"));
                    }
                    main = Some(number);
                } else if parsed.words.is_empty() && label.is_none() {
                    if parsed.is_percent && !closed && !blocks.is_empty() {
                        return Err(syntax(line, "unexpected % before M2/M30 or M99"));
                    }
                    continue;
                }
            }
            if closed {
                return Err(syntax(line, "expected an O program after M2/M30 or M99"));
            }
            if blocks.len() >= MAX_STEPS {
                return Err(limit(line));
            }
            control.label(line, label, blocks.len())?;
            let op = match statement {
                Statement::Plain(parsed) => action(&parsed, options)?,
                Statement::Dynamic(t) => {
                    if t.parsed.words.iter().any(|w| code(w, 'M', 2) || code(w, 'M', 30) || code(w, 'M', 99)) {
                        return Err(syntax(line, "separate M2/M30/M99 from computed addresses"));
                    }
                    Action::Dynamic(t)
                }
                flow => control.bind(line, flow, &mut blocks)?,
            };
            match &op {
                Action::Return => {
                    if sub.is_none() {
                        return Err(syntax(line, "M99 without a subprogram call"));
                    }
                    closed = true;
                }
                Action::Block(b) if matches!(b.stop_or_end, Some(StopOrEnd::EndM2 | StopOrEnd::EndM30)) => {
                    if sub.is_some() {
                        return Err(syntax(line, "expected M99 in subprogram, found M2/M30"));
                    }
                    closed = true;
                }
                _ => {}
            }
            blocks.push((line, op));
            if closed {
                control.close(&mut blocks)?;
            }
        }
        if let Some((number, line)) = sub
            && !closed
        {
            return Err(syntax(line, format!("O{number} is missing M99")));
        }
        control.close(&mut blocks)?;
        Ok(Self { code: blocks, starts })
    }
}

struct Frame {
    start: usize,
    resume: usize,
    remaining: u32,
    caller: Option<Box<Locals>>,
}

fn enabled(test: &Option<Condition>, line: usize, vars: &Vars) -> Result<bool, GcodeError> {
    test.as_ref().map_or(Ok(true), |c| c.test(line, vars))
}

/// One execution state: only G65 saves local variables. M98 shares them.
/// Common variables and the modal state follow execution across all calls.
pub(crate) fn execute(interp: &mut Interpreter<'_>, text: &str) -> Result<usize, GcodeError> {
    let program = Program::read(text, interp.options)?;
    let mut stack: Vec<Frame> = Vec::new();
    let mut vars = Vars { locals: [None; 34], common: HashMap::new() };
    let mut pc = 0;
    let mut steps = 0;
    let moves = interp.max_moves.unwrap_or(MAX_STEPS).min(MAX_STEPS);
    interp.max_moves = Some(moves);
    while let Some((line, op)) = program.code.get(pc) {
        let line = *line;
        if steps >= MAX_STEPS {
            return Err(limit(line));
        }
        steps += 1;
        pc += 1;
        let evaluated;
        let op = if let Action::Dynamic(t) = op {
            evaluated = action(&t.evaluate(&vars)?, interp.options)?;
            &evaluated
        } else {
            op
        };
        match op {
            Action::Set(test, dst, src) => {
                if enabled(test, line, &vars)? {
                    vars.assign(line, dst, src)?;
                }
            }
            Action::Jump(test, target) => {
                if enabled(test, line, &vars)? {
                    pc = *target;
                }
            }
            Action::While(test, exit) => {
                if !test.test(line, &vars)? {
                    pc = *exit;
                }
            }
            Action::Call(c) => {
                let Some(&start) = program.starts.get(&c.target) else {
                    return Err(GcodeError::UnsupportedCode {
                        line,
                        code: c.kind.to_string(),
                        reason: format!("cannot find local O{}; external programs are unsupported", c.target),
                    });
                };
                if stack.len() >= MAX_DEPTH {
                    return Err(syntax(line, format!("{} exceeds {MAX_DEPTH} call levels", c.kind)));
                }
                if stack.iter().any(|f| f.start == start) {
                    return Err(syntax(line, format!("recursive {} call to O{}", c.kind, c.target)));
                }
                if c.args.is_some() && stack.iter().filter(|f| f.caller.is_some()).count() >= 4 {
                    return Err(syntax(line, "G65 exceeds four local levels"));
                }
                let caller = c.args.as_ref().map(|args| Box::new(std::mem::replace(&mut vars.locals, **args)));
                stack.push(Frame { start, resume: pc, remaining: c.repeats, caller });
                pc = start;
            }
            Action::Return => {
                let Some(frame) = stack.last_mut() else {
                    return Err(syntax(line, "M99 without a subprogram call"));
                };
                if frame.remaining > 1 {
                    frame.remaining -= 1;
                    pc = frame.start;
                } else {
                    pc = frame.resume;
                    if let Some(saved) = frame.caller.take() {
                        vars.locals = *saved;
                    }
                    stack.pop();
                }
            }
            Action::Block(block) => {
                interp.step_block(block)?;
                check_move_budget(line, interp.move_work(), moves)?;
                if matches!(block.stop_or_end, Some(StopOrEnd::EndM2 | StopOrEnd::EndM30)) {
                    return Ok(line);
                }
            }
            Action::Dynamic(_) => return Err(syntax(line, "nested computed block")),
        }
    }
    Ok(program.code.last().map_or(0, |b| b.0))
}
