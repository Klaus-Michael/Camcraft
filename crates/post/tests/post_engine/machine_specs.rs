//! #7285: the published-specification check. `testdata/machine-specs/published.json` holds one record
//! for each value a maker publishes (model, variant, quantity, the value with its unit as printed,
//! the source). This module reads it and compares it with the shipped `.mch` files.
//!
//! - A file that disagrees with a row fails, naming the file, the quantity, both values and the source.
//! - A file with no stroke (or no housing) while the table has the value is listed.
//! - A quantity the table does not have, or a value the file does not state (absent is not zero,
//!   assets/machines/AGENTS.md), is not judged, except the stroke and the housing above.
//! - Units are converted; the tolerance is half of the last printed digit (`762 mm` is +-0.5 mm,
//!   `30.0 in` is +-0.05 in, `3 3/8 in` is +-1/16 in).
//! - A model's variants have their own rows; each machine file is bound to one variant in the table.
//! - `travel` is `-L..L` (the full stroke each way), so a travel row is compared with its maximum.
//!
//! Provenance: our own contract over the shipped `.mch` files and the public maker documents the
//! table cites; no maker file or vendor data was read.
//! Gate map (M4.4): covers post::machine.

use camcraft_post::machine::{parse_mch, AxisLimits, Machine};
use serde_json::Value;
use std::collections::BTreeSet;

const MM_PER_IN: f64 = 25.4;

/// A value as printed: its number, the half of its last digit, its unit.
#[derive(Debug, PartialEq)]
pub enum Printed {
    Number { value: f64, half: f64, unit: String },
    Text(String),
}

pub fn parse_printed(text: &str) -> Result<Printed, String> {
    let words: Vec<&str> = text.split_whitespace().collect();
    let numeric = |w: &str| w.chars().next().is_some_and(|c| c.is_ascii_digit());
    let Some(first) = words.first().filter(|w| numeric(w)) else { return Ok(Printed::Text(text.trim().to_owned())) };
    let (mut value, mut half) = (0.0, 0.5);
    let mut at = 0;
    for (i, w) in words.iter().enumerate() {
        if !numeric(w) {
            break;
        }
        at = i + 1;
        if let Some((n, d)) = w.split_once('/') {
            let (n, d): (f64, f64) = (n.parse().map_err(|_| format!("{text:?}: bad fraction"))?, d.parse().map_err(|_| format!("{text:?}: bad fraction"))?);
            value += n / d;
            half = 0.5 / d;
        } else {
            let w = w.replace(',', "");
            value += w.parse::<f64>().map_err(|_| format!("{text:?}: bad number {first:?}"))?;
            half = 0.5 * 10f64.powi(-(w.split_once('.').map_or(0, |(_, f)| f.len()) as i32));
        }
    }
    let unit = words[at..].join(" ");
    if unit.is_empty() {
        return Err(format!("{text:?}: no unit"));
    }
    Ok(Printed::Number { value, half, unit })
}

/// The unit's size in the checker's own unit (mm, mm/min or rpm), and that unit's name.
fn unit_scale(unit: &str) -> Result<(f64, &'static str), String> {
    match unit.to_ascii_lowercase().as_str() {
        "mm" => Ok((1.0, "mm")),
        "in" => Ok((MM_PER_IN, "mm")),
        "ipm" => Ok((MM_PER_IN, "mm/min")),
        "mm/min" => Ok((1.0, "mm/min")),
        "m/min" => Ok((1000.0, "mm/min")),
        "rpm" => Ok((1.0, "rpm")),
        other => Err(format!("unknown unit {other:?}")),
    }
}

#[derive(Debug)]
pub struct Row {
    pub model: String,
    pub variant: String,
    pub quantity: String,
    pub value: String,
    pub source: String,
}

pub struct Table {
    machines: Vec<(String, String, String)>,
    rows: Vec<Row>,
}

fn field<'a>(v: &'a Value, key: &str, what: &str) -> Result<&'a str, String> {
    v.get(key).and_then(Value::as_str).filter(|s| !s.trim().is_empty()).ok_or_else(|| format!("{what}: no `{key}`"))
}

const QUANTITIES: &[&str] = &[
    "travel_x", "travel_y", "travel_z", "max_feed_x", "max_feed_y", "max_feed_z", "rapid_x", "rapid_y", "rapid_z",
    "spindle_max_speed", "spindle_taper", "spindle_nose_diameter",
];

/// Reads the table; a row it cannot judge is an error, never skipped.
pub fn read_table(json: &str) -> Result<Table, String> {
    let doc: Value = serde_json::from_str(json).map_err(|e| format!("table: {e}"))?;
    let list = |key: &str| doc.get(key).and_then(Value::as_array).ok_or_else(|| format!("table: no `{key}` list"));
    let mut sources = std::collections::BTreeMap::new();
    for s in list("sources")? {
        let id = field(s, "id", "source")?;
        let text = format!("{}, {}, {}", field(s, "title", id)?, field(s, "edition", id)?, field(s, "published", id)?);
        if !field(s, "published", id)?.starts_with("https://") || sources.insert(id.to_owned(), text).is_some() {
            return Err(format!("source {id}: a repeated id or a URL that is not https"));
        }
    }
    let mut machines = Vec::new();
    for m in list("machines")? {
        let file = field(m, "file", "machine")?;
        machines.push((file.to_owned(), field(m, "model", file)?.to_owned(), field(m, "variant", file)?.to_owned()));
    }
    let mut rows = Vec::new();
    let mut seen = BTreeSet::new();
    for r in list("values")? {
        let (model, variant, q) = (field(r, "model", "row")?, field(r, "variant", "row")?, field(r, "quantity", "row")?);
        let what = format!("{model} / {variant} / {q}");
        let value = field(r, "value", &what)?;
        let at = field(r, "at", &what)?;
        let src = field(r, "source", &what)?;
        let cite = sources.get(src).ok_or_else(|| format!("{what}: unknown source {src}"))?;
        if !QUANTITIES.contains(&q) || !seen.insert((model, variant, q)) {
            return Err(format!("{what}: an unknown or repeated quantity"));
        }
        if let Printed::Number { unit, .. } = parse_printed(value).map_err(|e| format!("{what}: {e}"))? {
            unit_scale(&unit).map_err(|e| format!("{what}: {e}"))?;
        }
        if !machines.iter().any(|(_, m, v)| (m, v) == (&model.to_owned(), &variant.to_owned())) {
            return Err(format!("{what}: no machine file is bound to this model and variant"));
        }
        rows.push(Row { model: model.into(), variant: variant.into(), quantity: q.into(), value: value.into(), source: format!("{cite}, {at}") });
    }
    Ok(Table { machines, rows })
}

/// What a check found. `key` is (file, quantity); `quantity` is `stroke_x` for a stroke.
#[derive(Debug, Clone, PartialEq)]
pub struct Finding {
    pub file: String,
    pub quantity: String,
    pub text: String,
}

fn shown(mm_or_rate: f64, printed_unit: &str, base: &str) -> String {
    let (scale, _) = unit_scale(printed_unit).unwrap_or((1.0, ""));
    format!("{:.4} {printed_unit} ({mm_or_rate:.4} {base})", mm_or_rate / scale)
}

fn axis(m: &Machine, letter: char) -> Option<&AxisLimits> {
    m.axes.iter().find(|a| !a.rotary && a.name.eq_ignore_ascii_case(&letter.to_string()))
}

/// Compares one number; `None` when it agrees.
fn differs(file: f64, row: &Row) -> Option<String> {
    let Ok(Printed::Number { value, half, unit }) = parse_printed(&row.value) else { return None };
    let (scale, base) = unit_scale(&unit).ok()?;
    let want = value * scale;
    ((file - want).abs() > half * scale + 1e-6).then(|| format!("the file states {}, the table has {} ({})", shown(file, &unit, base), row.value, row.source))
}

/// Checks every bound file; `read` returns a shipped file's text by name.
pub fn check(table: &Table, read: &dyn Fn(&str) -> String) -> Vec<Finding> {
    let mut out = Vec::new();
    for (file, model, variant) in &table.machines {
        let machine = parse_mch(&read(file)).unwrap_or_else(|e| panic!("{file}: {e}"));
        assert!(machine.model.to_lowercase().starts_with(&model.to_lowercase()), "{file}: its model {:?} is not {model:?}", machine.model);
        let mut push = |quantity: &str, text: String| out.push(Finding { file: file.clone(), quantity: quantity.into(), text: format!("{file}: {quantity}: {text}") });
        for row in table.rows.iter().filter(|r| (&r.model, &r.variant) == (model, variant)) {
            let q = row.quantity.as_str();
            let letter = q.chars().last().unwrap_or('?').to_ascii_uppercase();
            match q {
                "travel_x" | "travel_y" | "travel_z" => {
                    let a = axis(&machine, letter);
                    match a.and_then(|a| a.travel) {
                        Some((_, max)) => differs(max, row).into_iter().for_each(|t| push(q, t)),
                        None => push(q, format!("the file states no travel on {letter}, the table has {} ({})", row.value, row.source)),
                    }
                    let sq = format!("stroke_{}", letter.to_ascii_lowercase());
                    match a.and_then(|a| a.stroke) {
                        Some(s) => differs(s, row).into_iter().for_each(|t| push(&sq, t)),
                        None => push(&sq, format!("the file states no stroke, the table has the travel {} ({})", row.value, row.source)),
                    }
                }
                "max_feed_x" | "max_feed_y" | "max_feed_z" => {
                    if let Some(f) = axis(&machine, letter).and_then(|a| a.feed) {
                        differs(f, row).into_iter().for_each(|t| push(q, t));
                    }
                }
                "rapid_x" | "rapid_y" | "rapid_z" => {
                    if let Some(f) = axis(&machine, letter).and_then(|a| a.rapid) {
                        differs(f, row).into_iter().for_each(|t| push(q, t));
                    }
                }
                "spindle_max_speed" => machine.spindle_max.and_then(|s| differs(s, row)).into_iter().for_each(|t| push(q, t)),
                "spindle_taper" => {
                    if let Some(m) = machine.spindle_mount.as_deref().filter(|m| !m.eq_ignore_ascii_case(&row.value)) {
                        push(q, format!("the file states {m}, the table has {} ({})", row.value, row.source));
                    }
                }
                _ => match machine.spindle_d {
                    Some(d) => differs(d, row).into_iter().for_each(|t| push(q, t)),
                    None => push(q, format!("the file states no spindle housing, the table has {} ({})", row.value, row.source)),
                },
            }
        }
    }
    out
}
