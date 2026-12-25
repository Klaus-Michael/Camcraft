//! Provenance: Autodesk DXF SECTION, HEADER, CLASSES, THUMBNAILIMAGE, ACDSDATA, TABLES and ENTITIES structure.
use crate::drawing::Units;
use super::blocks::Blocks;
use super::curves::{EVALUATION_BUDGET, ellipse, spline};
use super::dictionaries;
use super::entities::{is_entity_kind, layer_name, simple};
use super::insert::{self, Definitions};
use super::pairs::{Pairs, Record, integer};
use super::polyline::{legacy, lightweight};
use super::types::{DxfError, State, error};
use crate::drawing::{Drawing, ImportLimits, Layer, TextAnnotation};
use crate::geo2d::Point2;
use std::collections::BTreeSet;

pub fn parse(bytes: &[u8]) -> Result<Drawing, DxfError> {
    parse_with_limits(bytes, ImportLimits::default())
}

/// Parse an in-memory ASCII DXF. Callers must also cap file reads before calling this API.
pub fn parse_with_limits(bytes: &[u8], limits: ImportLimits) -> Result<Drawing, DxfError> {
    if bytes.starts_with(b"AutoCAD Binary DXF") {
        return Err(error("Binary DXF", "unsupported; use ASCII DXF"));
    }
    if bytes.len() > limits.max_bytes {
        return Err(error("file", "size exceeds limit"));
    }
    let text = std::str::from_utf8(bytes).map_err(|_| error("text", "invalid UTF-8 ASCII DXF"))?;
    let mut input = Pairs { rest: text };
    let mut state = State {
        doc: Drawing::default(),
        limits,
        curve_work: EVALUATION_BUDGET,
        inserts: Vec::new(),
        defer_curves: false,
        curves: Vec::new(),
    };
    let mut blocks = Blocks::default();
    let mut definitions = Definitions::default();
    let mut sections = BTreeSet::new();
    loop {
        let record = input
            .record()?
            .ok_or_else(|| error("stream", "missing EOF"))?;
        match record.kind {
            "EOF" => {
                record.empty()?;
                if input.next()?.is_some() {
                    return Err(error("EOF", "data after EOF"));
                }
                blocks.check_owners()?;
                insert::expand(&definitions, &mut state)?;
                return Ok(state.doc);
            }
            "SECTION" => {
                let mut fields = record.pairs();
                let name = fields
                    .next()?
                    .ok_or_else(|| error("SECTION", "missing name"))?;
                if name.code != 2 {
                    return Err(error("SECTION", "expected name in group 2"));
                }
                let name = name.value.trim();
                if !sections.insert(name) {
                    return Err(error(name, "duplicate SECTION"));
                }
                if name == "HEADER" {
                    header(fields, &mut state.doc)?;
                    end_section(&mut input, "HEADER")?;
                } else if matches!(name, "CLASSES" | "THUMBNAILIMAGE" | "ACDSDATA") {
                    skip_inert(&mut input, name)?;
                } else {
                    if fields.next()?.is_some() {
                        return Err(error(name, "unexpected SECTION fields"));
                    }
                    match name {
                        "ENTITIES" => entity_list(&mut input, &mut state, Some("ENDSEC"))?,
                        "TABLES" => tables(&mut input, &mut state, &mut blocks)?,
                        "BLOCKS" => blocks.read(&mut input, &mut definitions, limits.max_entities)?,
                        "OBJECTS" => dictionaries::read(&mut input, limits.max_entities)?,
                        _ => return Err(error(name, "unsupported SECTION")),
                    }
                }
            }
            _ => return Err(error(record.kind, "expected SECTION or EOF")),
        }
    }
}

/// CLASSES, THUMBNAILIMAGE and ACDSDATA carry no geometry. Their content is opaque,
/// including group pairs right after the name: consume records to the matching ENDSEC.
fn skip_inert(input: &mut Pairs<'_>, name: &str) -> Result<(), DxfError> {
    loop {
        let record = input
            .record()?
            .ok_or_else(|| error(name, "missing ENDSEC"))?;
        match record.kind {
            "ENDSEC" => return record.empty(),
            "EOF" | "SECTION" => return Err(error(name, "missing ENDSEC")),
            kind if is_entity_kind(kind) => {
                return Err(error(
                    name,
                    &format!("{kind} entity in a section without geometry"),
                ));
            }
            _ => {}
        }
    }
}

fn end_section(input: &mut Pairs<'_>, context: &str) -> Result<(), DxfError> {
    let record = input
        .record()?
        .ok_or_else(|| error(context, "missing ENDSEC"))?;
    if record.kind != "ENDSEC" {
        return Err(error(
            context,
            "expected ENDSEC; section content is unsupported",
        ));
    }
    record.empty()
}

fn header(mut fields: Pairs<'_>, doc: &mut Drawing) -> Result<(), DxfError> {
    let mut seen_units = false;
    let mut variable = None;
    let mut units_value = false;
    while let Some(pair) = fields.next()? {
        if pair.code == 9 {
            if variable == Some("$INSUNITS") && !units_value {
                return Err(error("$INSUNITS", "missing group 70 value"));
            }
            variable = Some(pair.value.trim());
            if variable == Some("$INSUNITS") {
                if seen_units {
                    return Err(error("$INSUNITS", "duplicate header variable"));
                }
                seen_units = true;
            }
        } else if variable == Some("$INSUNITS") {
            if pair.code != 70 {
                return Err(error("$INSUNITS", "expected group 70"));
            }
            if units_value {
                return Err(error("$INSUNITS", "duplicate group 70 value"));
            }
            doc.units = Units::from_code(integer(pair.value, "$INSUNITS")?);
            units_value = true;
        } else if variable.is_none() {
            return Err(error("HEADER", "value without a header variable"));
        }
    }
    if seen_units && !units_value {
        return Err(error("$INSUNITS", "missing group 70 value"));
    }
    Ok(())
}

/// Read entity records up to `end` (ENDSEC of ENTITIES), or to the end of `input` when `end`
/// is `None` (a block body, which holds no ENDBLK).
pub(super) fn entity_list(
    input: &mut Pairs<'_>,
    state: &mut State,
    end: Option<&str>,
) -> Result<(), DxfError> {
    loop {
        let Some(record) = input.record()? else {
            return match end {
                Some(_) => Err(error("ENTITIES", "missing ENDSEC")),
                None => Ok(()),
            };
        };
        if end == Some(record.kind) {
            return record.empty();
        }
        state.entity(record.kind)?;
        match record.kind {
            "LINE" | "ARC" | "CIRCLE" => simple(record, state)?,
            "LWPOLYLINE" => lightweight(record, state)?,
            "POLYLINE" => legacy(record, input, state)?,
            "SPLINE" => spline(record, state)?,
            "ELLIPSE" => ellipse(record, state)?,
            "INSERT" => insert::read(record, input, state)?,
            "TEXT" | "MTEXT" | "DIMENSION" | "HATCH" | "POINT" => {
                record.validate()?;
                if matches!(record.kind, "TEXT" | "MTEXT") {
                    let layer = record.field(8)?.unwrap_or("0");
                    layer_name(layer, record.kind)?;
                    if let Some(text) = record.field(1)? {
                        let x = record.number(10, Some(0.0))?;
                        let y = record.number(20, Some(0.0))?;
                        if x.is_finite() && y.is_finite() {
                            state.doc.annotations.push(TextAnnotation {
                                layer: layer.into(),
                                text: text.trim().to_owned(),
                                pos: Point2::new(x, y),
                            });
                        }
                    }
                }
                *state
                    .doc
                    .summary
                    .skipped
                    .entry(record.kind.into())
                    .or_default() += 1;
            }
            "EOF" | "SECTION" => return Err(error("ENTITIES", "missing ENDSEC")),
            _ => return Err(error(record.kind, "unsupported entity")),
        }
    }
}

fn tables(input: &mut Pairs<'_>, state: &mut State, blocks: &mut Blocks) -> Result<(), DxfError> {
    let mut table = None;
    let mut names = BTreeSet::new();
    loop {
        let record = input
            .record()?
            .ok_or_else(|| error("TABLES", "missing ENDSEC"))?;
        match record.kind {
            "ENDSEC" => {
                if table.is_some() {
                    return Err(error("TABLES", "missing ENDTAB"));
                }
                return record.empty();
            }
            "TABLE" => {
                if table.is_some() {
                    return Err(error("TABLES", "nested TABLE"));
                }
                table = Some(record.required(2)?);
            }
            "ENDTAB" => {
                if table.take().is_none() {
                    return Err(error("TABLES", "unexpected ENDTAB"));
                }
                record.empty()?;
            }
            "EOF" | "SECTION" => return Err(error("TABLES", "missing ENDSEC")),
            kind => {
                if table != Some(kind) {
                    return Err(error(kind, "entry does not match TABLE"));
                }
                if kind == "BLOCK_RECORD" {
                    blocks.table_record(record, state.limits.max_entities)?;
                }
                if kind == "LAYER" {
                    if state.doc.layers.len() >= state.limits.max_entities {
                        return Err(error("LAYER", "entity count exceeds limit"));
                    }
                    let name = record.required(2)?;
                    layer_name(name, "LAYER")?;
                    if !names.insert(name) {
                        return Err(error("LAYER", "duplicate layer name"));
                    }
                    state.doc.layers.push(read_layer(record, name)?);
                }
            }
        }
    }
}

fn read_layer(record: Record<'_>, name: &str) -> Result<Layer, DxfError> {
    Ok(Layer {
        name: name.into(),
        flags: record.integer(70, 0)?,
        color: record.integer(62, 7)?,
        line_type: record.field(6)?.unwrap_or("CONTINUOUS").into(),
    })
}
