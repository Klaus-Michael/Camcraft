//! Machine inspection logs (#7729): the FN 16: F-PRINT measurement
//! lines a control writes when a probing cycle logs its trips, parsed
//! into `ProbeSample` values that the app command attaches to a Probe
//! operation. The LinuxCNC LOG and Fanuc DPRNT formats (#485) share
//! this sample type; their parsers join this module when they land.
//! Provenance: Heidenhain's published user documentation for FN 16
//! (F-PRINT inspection logging, behaviour only) and general
//! touch-probe practice (a measuring trip is logged as the machine
//! coordinates at the trip); our own line grammar and record names,
//! specced here - no vendor text or asset is involved.
//!
//! Line grammar - one measurement per line, whitespace-separated,
//! keys case-insensitive, every field required, fields in any order:
//!
//! ```text
//! OP <cycle> K <measure> X <x> Y <y> Z <z>
//! ```
//!
//! A line whose first token starts with `;` is a comment (the F-PRINT
//! header convention) and is skipped; empty lines are skipped too.
//!
//! Refusals are by name and never a panic: a malformed line, a missing
//! or repeated field, a coordinate that is not finite or beyond
//! `COORD_LIMIT`, a repeated measurement number and a file with no
//! measurement line each give one clear error. A file of another
//! format is refused as foreign.

use std::collections::HashMap;

/// One measured trip from a machine log: the probe cycle `op`, the
/// measurement number `k`, and the machine coordinates X Y Z the
/// control reported at the trip.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ProbeSample {
    pub op: u32,
    pub k: u32,
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

/// A coordinate this far from zero is beyond any machine: the parser
/// refuses it instead of passing an absurd number on.
pub const COORD_LIMIT: f64 = 1.0e6;

/// Parse an FN 16: F-PRINT inspection log. Every non-blank line must
/// be a measurement line of the grammar above; the samples come back
/// in log order. One clear error names the first bad line.
pub fn parse_fn16_log(text: &str) -> Result<Vec<ProbeSample>, String> {
    // A controller log saved as UTF-8 may carry a leading byte order
    // mark (the #7744 review nit): it is not part of the first line, so
    // strip it instead of refusing the log by name.
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut out: Vec<ProbeSample> = Vec::new();
    let mut seen: HashMap<u32, usize> = HashMap::new();
    for (i, line) in text.lines().enumerate() {
        let n = i + 1;
        let toks: Vec<&str> = line.split_whitespace().collect();
        if toks.is_empty() {
            continue;
        }
        // A comment line (the F-PRINT header convention) is not a measurement.
        if toks[0].starts_with(';') {
            continue;
        }
        let s = parse_line(n, &toks)?;
        if let Some(first) = seen.get(&s.k) {
            return Err(format!(
                "line {n}: measurement k={} is logged twice (also on line {first})",
                s.k
            ));
        }
        seen.insert(s.k, n);
        out.push(s);
    }
    if out.is_empty() {
        return Err("the log has no measurement lines".into());
    }
    Ok(out)
}

fn parse_line(n: usize, toks: &[&str]) -> Result<ProbeSample, String> {
    let upper: Vec<String> = toks.iter().map(|t| t.to_ascii_uppercase()).collect();
    if !upper.iter().any(|t| is_field(t)) {
        return Err(format!("line {n}: not an FN 16 measurement line ({:?})", toks[0]));
    }
    let mut op: Option<u32> = None;
    let mut k: Option<u32> = None;
    let mut xyz: [Option<f64>; 3] = [None, None, None];
    let mut i = 0;
    while i < upper.len() {
        let key = upper[i].as_str();
        let val = toks
            .get(i + 1)
            .ok_or_else(|| format!("line {n}: field {key} has no value"))?;
        match key {
            "OP" => {
                if op.replace(parse_index(n, key, val)?).is_some() {
                    return Err(format!("line {n}: field OP appears twice"));
                }
            }
            "K" => {
                if k.replace(parse_index(n, key, val)?).is_some() {
                    return Err(format!("line {n}: field K appears twice"));
                }
            }
            "X" | "Y" | "Z" => {
                let slot = match key {
                    "X" => 0,
                    "Y" => 1,
                    _ => 2,
                };
                if xyz[slot].replace(parse_coord(n, key, val)?).is_some() {
                    return Err(format!("line {n}: field {key} appears twice"));
                }
            }
            other => return Err(format!("line {n}: unknown field {other:?}")),
        }
        i += 2;
    }
    Ok(ProbeSample {
        op: need(op, n, "OP")?,
        k: need(k, n, "K")?,
        x: need(xyz[0], n, "X")?,
        y: need(xyz[1], n, "Y")?,
        z: need(xyz[2], n, "Z")?,
    })
}

fn need<T>(v: Option<T>, n: usize, name: &str) -> Result<T, String> {
    v.ok_or_else(|| format!("line {n}: field {name} is missing"))
}

fn is_field(t: &str) -> bool {
    matches!(t, "OP" | "K" | "X" | "Y" | "Z")
}

fn parse_index(n: usize, key: &str, val: &str) -> Result<u32, String> {
    let v: u32 = val
        .parse()
        .map_err(|_| format!("line {n}: field {key} value {val:?} is not a whole number"))?;
    Ok(v)
}

fn parse_coord(n: usize, key: &str, val: &str) -> Result<f64, String> {
    let v: f64 = val
        .parse()
        .map_err(|_| format!("line {n}: field {key} value {val:?} is not a number"))?;
    if !v.is_finite() {
        return Err(format!("line {n}: field {key} value {val:?} is not finite"));
    }
    if v.abs() > COORD_LIMIT {
        return Err(format!(
            "line {n}: field {key} value {val:?} is beyond the coordinate limit {COORD_LIMIT}"
        ));
    }
    Ok(v)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn one(line: &str) -> ProbeSample {
        parse_fn16_log(line).unwrap_or_else(|e| panic!("one good line refused: {e}"))
            .into_iter()
            .next()
            .expect("one sample")
    }

    #[test]
    fn a_log_of_measurement_lines_parses_in_order() {
        let text = "OP 1 K 0 X 123.456 Y -20.0 Z 5.5\nOP 1 K 1 X 123.5 Y -20.1 Z 5.6\n";
        let s = parse_fn16_log(text).unwrap();
        assert_eq!(s.len(), 2);
        assert_eq!(s[0], ProbeSample { op: 1, k: 0, x: 123.456, y: -20.0, z: 5.5 });
        assert_eq!(s[1].k, 1);
    }

    #[test]
    fn keys_are_case_insensitive_and_spacing_is_free() {
        let s = one("op\t1   k 0  x 1.0 y 2.0 z 3.0");
        assert_eq!((s.op, s.k), (1, 0));
        let s = one("X -1.5 Y 2.5 Z -3.5 K 7 OP 9");
        assert_eq!((s.op, s.k, s.x, s.y, s.z), (9, 7, -1.5, 2.5, -3.5));
    }

    #[test]
    fn blank_lines_are_skipped() {
        let s = parse_fn16_log("\n   \nOP 0 K 0 X 0 Y 0 Z 0\n\n").unwrap();
        assert_eq!(s.len(), 1);
    }

    #[test]
    fn a_byte_order_mark_is_stripped_not_refused() {
        let s = one("\u{feff}OP 1 K 0 X 1.0 Y 2.0 Z 3.0");
        assert_eq!((s.op, s.k, s.x, s.y, s.z), (1, 0, 1.0, 2.0, 3.0));
    }

    #[test]
    fn a_value_that_is_not_a_number_is_refused_by_line() {
        let e = parse_fn16_log("OP 1 K 0 X abc Y 2 Z 3").unwrap_err();
        assert!(e.contains("line 1"), "{e}");
        assert!(e.contains("not a number"), "{e}");
    }

    #[test]
    fn a_missing_field_is_refused_by_name() {
        for (line, field) in [
            ("K 0 X 1 Y 2 Z 3", "OP"),
            ("OP 1 X 1 Y 2 Z 3", "K"),
            ("OP 1 K 0 Y 2 Z 3", "X"),
            ("OP 1 K 0 X 1 Z 3", "Y"),
            ("OP 1 K 0 X 1 Y 2", "Z"),
        ] {
            let e = parse_fn16_log(line).unwrap_err();
            assert!(e.contains(field), "{line}: {e}");
        }
    }

    #[test]
    fn a_repeated_measurement_number_is_refused_with_both_lines() {
        let e = parse_fn16_log("OP 1 K 2 X 1 Y 0 Z 0\nOP 1 K 2 X 2 Y 0 Z 0").unwrap_err();
        assert!(e.contains("twice"), "{e}");
        assert!(e.contains("line 1") && e.contains("line 2"), "{e}");
    }

    #[test]
    fn a_repeated_field_on_one_line_is_refused() {
        let e = parse_fn16_log("OP 1 K 0 K 1 X 1 Y 2 Z 3").unwrap_err();
        assert!(e.contains("twice"), "{e}");
    }

    #[test]
    fn a_key_without_its_value_is_refused() {
        let e = parse_fn16_log("OP 1 K 0 X 1 Y 2 Z").unwrap_err();
        assert!(e.contains("no value"), "{e}");
    }

    #[test]
    fn a_non_finite_or_out_of_range_coordinate_is_refused() {
        for v in ["nan", "inf", "-inf", "1e30", "-2.0e6"] {
            let e = parse_fn16_log(&format!("OP 1 K 0 X {v} Y 0 Z 0")).unwrap_err();
            assert!(e.contains("line 1"), "{v}: {e}");
        }
    }

    #[test]
    fn a_k_beyond_u32_is_refused_without_a_panic() {
        let e = parse_fn16_log("OP 1 K 99999999999 X 0 Y 0 Z 0").unwrap_err();
        assert!(e.contains("not a whole number"), "{e}");
    }

    #[test]
    fn a_foreign_log_is_refused_clearly() {
        let e = parse_fn16_log("total garbage here\nand more words").unwrap_err();
        assert!(e.contains("not an FN 16 measurement line"), "{e}");
        let e = parse_fn16_log("G1 X10 Y20 F100").unwrap_err();
        assert!(e.contains("line 1"), "{e}");
    }

    #[test]
    fn a_log_without_measurements_is_refused() {
        assert!(parse_fn16_log("").unwrap_err().contains("no measurement lines"));
        assert!(parse_fn16_log("\n \n").unwrap_err().contains("no measurement lines"));
    }

    #[test]
    fn edge_inputs_never_panic() {
        // Deterministic edge sweep: every input gives a Result, and no
        // input panics (the parser has no index or unwrap on input).
        let edges = [
            "", " ", "\t", "K", "K x", "OP", "X", "Z 3", "OP 1 K 0 X 1 Y 2 Z 3 extra",
            "OP -1 K 0 X 1 Y 2 Z 3", "OP 1 K 0 X 1e-8 Y 2 Z 3", "😀", "OP 1 K 0 X 1 Y 2 Z 3\n",
            &"OP 1 K 0 X 1 Y 2 Z 3\n".repeat(500),
        ];
        for e in edges {
            let _ = parse_fn16_log(e);
        }
    }
}