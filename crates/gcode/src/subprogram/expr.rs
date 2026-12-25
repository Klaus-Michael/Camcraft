//! Bounded FANUC expressions. Operator set from crates/post/tests/macro_b/expr.rs
//! and FANUC B-64304EN/02 §14. Compile once, read variables on every visit.

use std::collections::HashMap;

use super::{GcodeError, syntax};

pub(super) type Locals = [Option<f64>; 34];

pub(super) struct Vars {
    pub locals: Locals,
    pub common: HashMap<u32, f64>,
}

impl Vars {
    fn read(&self, line: usize, n: u32) -> Result<f64, GcodeError> {
        let value = match n {
            0 => None,
            1..=33 => self.locals[n as usize],
            100..=199 | 500..=999 => self.common.get(&n).copied(),
            _ => return Err(syntax(line, format!("unsupported variable #{n}"))),
        };
        value.ok_or_else(|| syntax(line, format!("vacant variable #{n}")))
    }

    pub fn assign(&mut self, line: usize, dst: &Expr, src: &Expr) -> Result<(), GcodeError> {
        let n = index(line, dst.eval(line, self)?)?;
        let value = src.eval(line, self)?;
        match n {
            1..=33 => self.locals[n as usize] = Some(value),
            100..=199 | 500..=999 => {
                self.common.insert(n, value);
            }
            3000 => return Err(syntax(line, format!("FANUC #3000 alarm {value}"))),
            _ => return Err(syntax(line, format!("cannot assign #{n}"))),
        }
        Ok(())
    }
}

fn index(line: usize, x: f64) -> Result<u32, GcodeError> {
    if x.fract() != 0.0 || !(0.0..=99999.0).contains(&x) {
        return Err(syntax(line, format!("invalid variable number #{x}")));
    }
    Ok(x as u32)
}

enum Op {
    Number(f64),
    Read,
    Neg,
    Abs,
    Binary(u8),
}

pub(super) struct Expr(Vec<Op>);

impl Expr {
    pub fn eval(&self, line: usize, vars: &Vars) -> Result<f64, GcodeError> {
        // Only brackets can leave a partial sum and product below the current
        // value. The parser limits nesting to 16. No recursive evaluation.
        let mut values = Vec::new();
        let missing = || syntax(line, "missing operand");
        for op in &self.0 {
            let v: f64 = match *op {
                Op::Number(n) => n,
                Op::Read => vars.read(line, index(line, values.pop().ok_or_else(missing)?)?)?,
                Op::Neg => -values.pop().ok_or_else(missing)?,
                Op::Abs => f64::abs(values.pop().ok_or_else(missing)?),
                Op::Binary(b) => {
                    let y = values.pop().ok_or_else(missing)?;
                    let x = values.pop().ok_or_else(missing)?;
                    match b {
                        b'+' => x + y,
                        b'-' => x - y,
                        b'*' => x * y,
                        _ if y == 0.0 => return Err(syntax(line, "division by zero")),
                        _ => x / y,
                    }
                }
            };
            if !v.is_finite() {
                return Err(syntax(line, "non-finite Macro B result"));
            }
            values.push(v);
        }
        values.pop().ok_or_else(missing)
    }
}

pub(super) struct Condition(Expr, &'static str, Expr);

impl Condition {
    pub fn test(&self, line: usize, vars: &Vars) -> Result<bool, GcodeError> {
        let a = self.0.eval(line, vars)?;
        let b = self.2.eval(line, vars)?;
        Ok(match self.1 {
            "EQ" => a == b,
            "NE" => a != b,
            "LT" => a < b,
            "LE" => a <= b,
            "GT" => a > b,
            _ => a >= b,
        })
    }
}

pub(super) struct Cursor<'a> {
    pub line: usize,
    pub rest: &'a str,
}

impl Cursor<'_> {
    pub fn take(&mut self, token: &str) -> bool {
        if let Some(tail) = self.rest.strip_prefix(token) {
            self.rest = tail.trim_start();
            true
        } else {
            false
        }
    }

    pub fn want(&mut self, token: &str) -> Result<(), GcodeError> {
        if self.take(token) { Ok(()) } else { Err(syntax(self.line, format!("expected {token}"))) }
    }

    pub fn integer(&mut self, name: &str) -> Result<u32, GcodeError> {
        let count = self.rest.bytes().take_while(u8::is_ascii_digit).count();
        let (digits, tail) = self.rest.split_at(count);
        self.rest = tail.trim_start();
        digits.parse().map_err(|_| syntax(self.line, format!("expected integer after {name}")))
    }

    pub fn condition(&mut self) -> Result<Condition, GcodeError> {
        self.want("[")?;
        let a = self.expr()?;
        let op = ["EQ", "NE", "LT", "LE", "GT", "GE"]
            .into_iter()
            .find(|op| self.take(op))
            .ok_or_else(|| syntax(self.line, "expected Macro B comparison"))?;
        let b = self.expr()?;
        self.want("]")?;
        Ok(Condition(a, op, b))
    }

    pub fn expr(&mut self) -> Result<Expr, GcodeError> {
        let mut ops = Vec::new();
        self.sum(&mut ops, 0)?;
        Ok(Expr(ops))
    }

    pub fn destination(&mut self) -> Result<Expr, GcodeError> {
        self.want("#")?;
        let mut ops = Vec::new();
        self.variable(&mut ops, 0)?;
        Ok(Expr(ops))
    }

    pub fn address(&mut self) -> Result<Expr, GcodeError> {
        let mut ops = Vec::new();
        self.factor(&mut ops, 0)?;
        Ok(Expr(ops))
    }

    fn variable(&mut self, ops: &mut Vec<Op>, depth: usize) -> Result<(), GcodeError> {
        if self.take("[") {
            self.sum(ops, depth + 1)?;
            self.want("]")
        } else {
            ops.push(Op::Number(f64::from(self.integer("#")?)));
            Ok(())
        }
    }

    fn sum(&mut self, ops: &mut Vec<Op>, depth: usize) -> Result<(), GcodeError> {
        if depth > 16 {
            return Err(syntax(self.line, "Macro B bracket nesting exceeds 16"));
        }
        self.product(ops, depth)?;
        while let Some(&op @ (b'+' | b'-')) = self.rest.as_bytes().first() {
            self.rest = self.rest[1..].trim_start();
            self.product(ops, depth)?;
            ops.push(Op::Binary(op));
        }
        Ok(())
    }

    fn product(&mut self, ops: &mut Vec<Op>, depth: usize) -> Result<(), GcodeError> {
        self.factor(ops, depth)?;
        while let Some(&op @ (b'*' | b'/')) = self.rest.as_bytes().first() {
            self.rest = self.rest[1..].trim_start();
            self.factor(ops, depth)?;
            ops.push(Op::Binary(op));
        }
        Ok(())
    }

    fn factor(&mut self, ops: &mut Vec<Op>, depth: usize) -> Result<(), GcodeError> {
        let mut negative = false;
        while self.rest.starts_with(['+', '-']) {
            negative ^= self.rest.starts_with('-');
            self.rest = self.rest[1..].trim_start();
        }
        if self.take("#") {
            self.variable(ops, depth)?;
            ops.push(Op::Read);
        } else if self.rest.starts_with('[') || self.rest.starts_with("ABS") {
            let abs = self.take("ABS");
            self.want("[")?;
            self.sum(ops, depth + 1)?;
            self.want("]")?;
            if abs {
                ops.push(Op::Abs);
            }
        } else {
            let n = self.rest.bytes().take_while(|b| b.is_ascii_digit() || *b == b'.').count();
            let value = self.rest[..n].parse().map_err(|_| syntax(self.line, "expected Macro B operand"))?;
            self.rest = self.rest[n..].trim_start();
            ops.push(Op::Number(value));
        }
        if negative {
            ops.push(Op::Neg);
        }
        Ok(())
    }
}
