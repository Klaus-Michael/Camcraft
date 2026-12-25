//! Recognize control blocks before the ordinary ISO decoder. Runtime addresses
//! keep their word slots. Expression results never become new G-code text.

use super::expr::{Condition, Cursor, Expr, Vars};
use super::{Action, GcodeError, syntax};
use crate::lexer::{ParsedLine, scan_number, skip_paren_comment, tokenize_line};

/// Removing a comment must not join two numbers or hide a bad comment.
fn visible(line: usize, mut raw: &str) -> Result<String, GcodeError> {
    let mut text = String::new();
    while let Some(at) = raw.find(['(', ';']) {
        text.push_str(&raw[..at]);
        if raw.as_bytes()[at] == b';' {
            raw = "";
            break;
        }
        raw = &raw[skip_paren_comment(line, raw, at)?..];
        text.push(' ');
    }
    text.push_str(raw);
    text.make_ascii_uppercase();
    Ok(text)
}

/// Look ahead before executing any prefix: a later GOTO can jump backwards,
/// and an early canned cycle must already obey the execution move budget.
pub(super) fn needed(raw: &str) -> bool {
    let candidate = raw.contains(['#', '['])
        || (raw.contains(['t', 'T']) && raw.contains(['o', 'O']))
        || (raw.contains('9') && raw.contains('8') && raw.contains(['M', 'm']))
        || (raw.contains('6') && raw.contains('5') && raw.contains(['G', 'g']));
    if !candidate {
        return false;
    }
    let Ok(text) = visible(1, raw) else {
        return false;
    };
    if text.contains(['#', '[']) || text.contains("GOTO") {
        return true;
    }
    tokenize_line(1, &text).is_ok_and(|p| super::call_kind(&p).is_some())
}

pub(super) struct Template {
    pub parsed: ParsedLine,
    values: Vec<(usize, Expr)>,
}

impl Template {
    pub fn evaluate(&self, vars: &Vars) -> Result<ParsedLine, GcodeError> {
        let mut parsed = self.parsed.clone();
        for (slot, expr) in &self.values {
            let value = expr.eval(parsed.line, vars)?;
            let word = &mut parsed.words[*slot];
            word.value = value;
            word.raw = format!("{}{value}", word.letter);
        }
        Ok(parsed)
    }
}

pub(super) enum Statement {
    Plain(ParsedLine),
    Dynamic(Template),
    Set(Option<Condition>, Expr, Expr),
    Jump(Option<Condition>, u32),
    While(Condition, u32),
    End(u32),
}

fn address_block(mut c: Cursor<'_>) -> Result<Statement, GcodeError> {
    let line = c.line;
    if !c.rest.contains(['#', '[']) {
        return tokenize_line(line, c.rest).map(Statement::Plain);
    }
    // Only parse the variable fields here. Let the existing lexer check
    // literal words (including code minors) and the decoder check modal groups.
    let mut words = String::new();
    let mut slot = 0;
    let mut values = Vec::new();
    while let Some(letter) = c.rest.chars().next() {
        if !letter.is_ascii_uppercase() || matches!(letter, 'N' | 'O') {
            return Err(syntax(line, "expected an address before a Macro B value"));
        }
        c.rest = c.rest[1..].trim_start();
        words.push(letter);
        if c.rest.trim_start_matches(['-', '+']).trim_start().starts_with(['#', '[']) {
            if matches!(letter, 'G' | 'M') {
                return Err(syntax(line, "computed G/M codes are unsupported"));
            }
            values.push((slot, c.address()?));
            words.push('0');
        } else {
            let (number, end) = scan_number(line, letter, c.rest, 0)?;
            words.push_str(number);
            c.rest = c.rest[end..].trim_start();
        }
        words.push(' ');
        slot += 1;
    }
    let parsed = tokenize_line(line, &words)?;
    Ok(Statement::Dynamic(Template { parsed, values }))
}

pub(super) fn statement(line: usize, raw: &str) -> Result<(Option<u32>, Statement), GcodeError> {
    let text = visible(line, raw)?;
    let mut c = Cursor { line, rest: text.trim() };
    let label = if c.take("N") { Some(c.integer("N")?) } else { None };
    if c.rest.starts_with('N') {
        return Err(syntax(line, "multiple N labels on one block"));
    }
    if c.rest.len() > 2048 {
        return Err(syntax(line, "Macro B block exceeds 2048 bytes"));
    }
    let op = if c.take("WHILE") {
        let test = c.condition()?;
        c.want("DO")?;
        Statement::While(test, c.integer("DO")?)
    } else if c.take("END") {
        Statement::End(c.integer("END")?)
    } else {
        let test = if c.take("IF") { Some(c.condition()?) } else { None };
        if c.take("GOTO") {
            Statement::Jump(test, c.integer("GOTO")?)
        } else {
            if test.is_some() {
                c.want("THEN")?;
            }
            if test.is_none() && !c.rest.starts_with('#') {
                return Ok((label, address_block(c)?));
            }
            let dst = c.destination()?;
            c.want("=")?;
            Statement::Set(test, dst, c.expr()?)
        }
    };
    if !c.rest.is_empty() {
        return Err(syntax(line, "unexpected text after Macro B statement"));
    }
    Ok((label, op))
}

/// Bind DO/END and N targets inside a single O program. END returns to the
/// WHILE test; no loop counters live on the host stack.
#[derive(Default)]
pub(super) struct Control {
    loops: Vec<(u32, usize)>,
    labels: std::collections::HashMap<u32, (usize, Option<usize>)>,
    jumps: Vec<(usize, u32, Vec<usize>)>,
}

impl Control {
    pub fn label(&mut self, line: usize, label: Option<u32>, pc: usize) -> Result<(), GcodeError> {
        let parent = self.loops.last().map(|&(_, start)| start);
        if let Some(n) = label
            && self.labels.insert(n, (pc, parent)).is_some()
        {
            return Err(syntax(line, format!("duplicate N{n}")));
        }
        Ok(())
    }

    pub fn bind(
        &mut self,
        line: usize,
        op: Statement,
        code: &mut [(usize, Action)],
    ) -> Result<Action, GcodeError> {
        let pc = code.len();
        match op {
            Statement::Set(test, dst, src) => Ok(Action::Set(test, dst, src)),
            Statement::Jump(test, n) => {
                self.jumps.push((pc, n, self.loops.iter().map(|&(_, start)| start).collect()));
                Ok(Action::Jump(test, 0))
            }
            Statement::While(test, id) => {
                if !(1..=3).contains(&id) || self.loops.iter().any(|&(n, _)| n == id) {
                    return Err(syntax(line, format!("invalid or overlapping DO{id}")));
                }
                self.loops.push((id, pc));
                Ok(Action::While(test, 0))
            }
            Statement::End(id) => {
                let Some((n, start)) = self.loops.pop() else {
                    return Err(syntax(line, format!("END{id} without WHILE")));
                };
                if n != id {
                    return Err(syntax(line, format!("END{id} does not match DO{n}")));
                }
                if let Action::While(_, exit) = &mut code[start].1 {
                    *exit = pc + 1;
                }
                Ok(Action::Jump(None, start))
            }
            Statement::Plain(_) | Statement::Dynamic(_) => Err(syntax(line, "expected control statement")),
        }
    }

    pub fn close(&mut self, code: &mut [(usize, Action)]) -> Result<(), GcodeError> {
        if let Some(&(id, start)) = self.loops.last() {
            return Err(syntax(code[start].0, format!("WHILE DO{id} missing END{id}")));
        }
        for (pc, n, active) in self.jumps.drain(..) {
            let (line, op) = &mut code[pc];
            let Some(&(target, parent)) = self.labels.get(&n) else {
                return Err(syntax(*line, format!("GOTO cannot find local N{n}")));
            };
            if parent.is_some_and(|start| !active.contains(&start)) {
                return Err(syntax(*line, format!("GOTO N{n} enters a WHILE body")));
            }
            if let Action::Jump(_, dest) = op {
                *dest = target;
            }
        }
        self.labels.clear();
        Ok(())
    }
}
