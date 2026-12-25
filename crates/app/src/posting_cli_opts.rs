//! CLI `--post-option key=value` parsing (#258), split out of `posting.rs`.
//!
//! Provenance: our own CLI option parser over `camcraft_post::options`.

use crate::post::options;
use serde_json::Value;
use std::collections::BTreeMap;

fn scalar_from_cli(raw: &str) -> Value {
    match raw {
        "true" => Value::Bool(true),
        "false" => Value::Bool(false),
        _ => {
            if let Ok(i) = raw.parse::<i64>() {
                Value::Number(i.into())
            } else if let Ok(f) = raw.parse::<f64>()
                && f.is_finite()
                && let Some(n) = serde_json::Number::from_f64(f)
            {
                Value::Number(n)
            } else {
                Value::String(raw.to_owned())
            }
        }
    }
}

/// The one shape check of a `--post-option key=value` spec (#6896): the CLI argument loop and
/// [`parse_cli_post_options`] both call it, so both refuse with the same words.
/// Returns the trimmed key and the raw value.
pub fn split_cli_post_option(spec: &str) -> Result<(&str, &str), String> {
    let (key, raw) = spec
        .split_once('=')
        .ok_or_else(|| format!("--post-option expects key=value, got '{spec}'"))?;
    let key = key.trim();
    if key.is_empty() {
        return Err(format!("--post-option key must not be empty in '{spec}'"));
    }
    Ok((key, raw))
}

/// Parse repeatable CLI `key=value` post option specs, validating early against `cps` when known (#258).
pub fn parse_cli_post_options(
    specs: &[String],
    cps: Option<&str>,
) -> Result<serde_json::Map<String, Value>, String> {
    if specs.is_empty() {
        return Ok(serde_json::Map::new());
    }
    if let Some(cps_spec) = cps {
        let src = super::resolve_cps_text(cps_spec)?;
        let schema = options::declared_options(&src).map_err(|e| e.to_string())?;
        let mut parsed = BTreeMap::new();
        for spec in specs {
            split_cli_post_option(spec)?;
            let (k, v) = options::parse_cli_override(&schema, spec)?;
            parsed.insert(k, v);
        }
        return Ok(parsed.into_iter().map(|(k, v)| (k, v.to_json())).collect());
    }
    let mut out = serde_json::Map::new();
    for spec in specs {
        let (key, raw) = split_cli_post_option(spec)?;
        if options::RESERVED_KEYS.contains(&key) {
            return Err(format!("post option '{key}' is reserved by host settings"));
        }
        out.insert(key.to_owned(), scalar_from_cli(raw));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_post_option_check_refuses_by_name_for_cli_and_parser() {
        assert_eq!(split_cli_post_option(" feed = 5"), Ok(("feed", " 5")));
        let no_eq = split_cli_post_option("feed").unwrap_err();
        assert_eq!(no_eq, "--post-option expects key=value, got 'feed'");
        let empty = split_cli_post_option(" =5").unwrap_err();
        assert_eq!(empty, "--post-option key must not be empty in ' =5'");
        // The parser refuses with the same words as the shared check.
        assert_eq!(parse_cli_post_options(&["feed".to_owned()], None).unwrap_err(), no_eq);
        assert_eq!(parse_cli_post_options(&[" =5".to_owned()], None).unwrap_err(), empty);
    }
}
