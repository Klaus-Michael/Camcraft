//! #7019: the lead of a STEP solid refusal - the refused count, the gap
//! and the tolerance or limit in mm, read from the importer's own words -
//! and the recovery advice, so the notice opens with what a user can act
//! on and keeps the kernel's diagnostic for the details. A refusal for any
//! other cause has no lead: its whole reason stays in the open.
//! Provenance: our own reading of our own importer's messages
//! (crates/kernel/src/solidcore_step_import.rs `refused`,
//! crates/kernel/src/solidcore_step/record.rs) and of solidcore's
//! validity line; no HSMWorks material.

/// The advice under the lead.
pub(crate) const ADVICE: &str = "Export a fresh STEP file from the CAD system and import it again. \
     An STL file keeps no exact surfaces, so it is not an equal substitute.";

/// The readings of one refusal.
#[derive(Debug, PartialEq)]
pub(crate) struct Lead {
    refused: String,
    total: String,
    /// The gap (mm), the bound (mm) and whether the bound is the kernel's
    /// tolerance (else the file's vertex gap limit).
    gap: (f64, f64, bool),
}

impl Lead {
    /// The first sentence: count, gap and bound.
    pub(crate) fn sentence(&self) -> String {
        let count = format!("{} of {} solids refused", self.refused, self.total);
        let (gap, bound, tolerance) = self.gap;
        let word = if tolerance { "tolerance" } else { "limit" };
        let what = if tolerance { "a gap" } else { "a vertex gap" };
        if self.refused == "1" {
            format!("{count}: {what} of {} mm is over the {} mm {word}.", mm(gap), mm(bound))
        } else {
            format!("{count}; the first has {what} of {} mm, over the {} mm {word}.", mm(gap), mm(bound))
        }
    }
}

/// The lead of `reason`, when it is a refusal of STEP solid items for a gap
/// that the reason states. `None` for each other refusal, so that the
/// caller shows the reason, and with it the cause, whole.
pub(crate) fn lead(reason: &str) -> Option<Lead> {
    const COUNT: &str = " solid item(s) refused";
    let at = reason.find(COUNT)?;
    let head = &reason[..at];
    let (refused, total) = head.rsplit_once(" of ")?;
    let refused = refused.rsplit(|c: char| !c.is_ascii_digit()).next()?;
    let total = total.trim();
    if refused.is_empty() || total.is_empty() || !total.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let rest = &reason[at + COUNT.len()..];
    // The refusal of the first item: after "first #<id> at <stage>: ".
    let item = rest.find(": ").map_or(rest, |i| &rest[i + 2..]);
    Some(Lead { refused: refused.to_owned(), total: total.to_owned(), gap: readings(item)? })
}

fn readings(item: &str) -> Option<(f64, f64, bool)> {
    const FAILED: &str = "validation failed: ";
    if let Some(i) = item.rfind(FAILED) {
        return kernel_pair(&item[i + FAILED.len()..]).map(|(g, t)| (g, t, true));
    }
    let pair = between(item, "The source endpoint gap is ", " mm, above the ", " mm limit")
        .or_else(|| between(item, "a vertex sits ", " mm off its edges (limit ", " mm;"))?;
    Some((pair.0, pair.1, false))
}

/// The kernel checks whose offset is a gap in mm. Its other checks print
/// the same pair for a different fault (a tolerance reach, a curve cusp).
const GAP_CHECKS: [&str; 4] = [" Edge/Edge Gap: ", " Edge/Vertex Gap: ", " Bad Gap: ", " Bad Vertex Gap: "];

/// The one distinct "(offset=<g>, tolerance=<t>)" pair of `line`, when each
/// pair is the reading of a gap check.
fn kernel_pair(line: &str) -> Option<(f64, f64)> {
    let mut found: Option<(f64, f64)> = None;
    let mut from = 0;
    for (i, _) in line.match_indices("(offset=") {
        if !GAP_CHECKS.iter().any(|check| line[from..i].contains(check)) {
            return None;
        }
        from = i;
        let pair = between(&line[i..], "(offset=", ", tolerance=", ")")?;
        match found {
            Some(seen) if seen != pair => return None,
            _ => found = Some(pair),
        }
    }
    found
}

/// The two numbers in "<a><x><b><y><c>" at the first `a`, both finite and positive.
fn between(s: &str, a: &str, b: &str, c: &str) -> Option<(f64, f64)> {
    let s = &s[s.find(a)? + a.len()..];
    let (x, s) = s.split_once(b)?;
    let (y, _) = s.split_once(c)?;
    Some((positive(x)?, positive(y)?))
}

fn positive(text: &str) -> Option<f64> {
    text.trim().parse::<f64>().ok().filter(|v| v.is_finite() && *v > 0.0)
}

/// A length for the lead: up to six decimals, trailing zeros dropped;
/// scientific when six decimals would show zero.
fn mm(x: f64) -> String {
    let s = format!("{x:.6}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "0" { format!("{x:e}") } else { s.to_owned() }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HEAD: &str = "solidcore: import_step produced an invalid result: 1 of 1 solid item(s) refused; first #7 at check: ";

    fn sentence(reason: &str) -> Option<String> {
        lead(reason).map(|l| l.sentence())
    }

    #[test]
    fn kernel_line_pair_after_validation_failed() {
        let reason = format!(
            "{HEAD}before healing: 13 edges, maximum vertex-to-endpoint gap {:.3e} mm; after healing: 12 edges, \
             maximum gap {:.3e} mm; source validation failed: SmTrimmingTools::Test #0 Edge/Edge Gap: \
             Gap between edge endPoints exceeds tolerance (offset=0.005693, tolerance=0.002461) [owner Edge]",
            0.0013_f64, 0.001965_f64
        );
        assert_eq!(
            sentence(&reason).as_deref(),
            Some("1 of 1 solids refused: a gap of 0.005693 mm is over the 0.002461 mm tolerance.")
        );
    }

    #[test]
    fn several_pairs_take_the_refusing_segment() {
        let reason = format!(
            "{HEAD}The healing removed 1 edge(s) (offset=0.0001, tolerance=0.0002): validation failed: \
             X::Test #0 Edge/Edge Gap: g (offset=0.004, tolerance=0.003)"
        );
        assert_eq!(
            sentence(&reason).as_deref(),
            Some("1 of 1 solids refused: a gap of 0.004 mm is over the 0.003 mm tolerance.")
        );
    }

    #[test]
    fn disagreeing_pairs_in_the_refusing_segment_give_no_lead() {
        let reason = format!(
            "{HEAD}source validation failed: X::Test #0 Edge/Edge Gap: a (offset=0.004, tolerance=0.003) \
             X::Test #0 Edge/Edge Gap: b (offset=0.005, tolerance=0.003)"
        );
        assert_eq!(sentence(&reason), None);
    }

    #[test]
    fn source_endpoint_gap_reads_as_limit() {
        let reason = format!(
            "{HEAD}The source endpoint gap is {} mm, above the {} mm limit. Input-record edge index 3 (zero-based).",
            "0.001300", "0.001"
        );
        assert_eq!(
            sentence(&reason).as_deref(),
            Some("1 of 1 solids refused: a vertex gap of 0.0013 mm is over the 0.001 mm limit.")
        );
    }

    #[test]
    fn healed_vertex_gap_reads_as_limit() {
        let reason = format!(
            "{HEAD}a vertex sits {:.3e} mm off its edges ({})",
            0.0013_f64, "limit 0.001 mm; the file states no tolerance"
        );
        assert_eq!(
            sentence(&reason).as_deref(),
            Some("1 of 1 solids refused: a vertex gap of 0.0013 mm is over the 0.001 mm limit.")
        );
    }

    #[test]
    fn several_refused_items_say_first() {
        let reason = "solidcore: import_step produced an invalid result: 2 of 3 solid item(s) refused; first #9 at check: \
                      source validation failed: X::Test #0 Edge/Edge Gap: g (offset=0.004, tolerance=0.003)";
        assert_eq!(
            sentence(reason).as_deref(),
            Some("2 of 3 solids refused; the first has a gap of 0.004 mm, over the 0.003 mm tolerance.")
        );
    }

    #[test]
    fn no_count_phrase_gives_none() {
        assert_eq!(lead("the file has no solid"), None);
        assert_eq!(lead("x of y solid item(s) refused"), None);
    }

    #[test]
    fn a_non_numeric_value_gives_no_lead() {
        let reason = format!("{HEAD}source validation failed: X::Test #0 Edge/Edge Gap: g (offset=nan, tolerance=0.003)");
        assert_eq!(sentence(&reason), None);
    }

    #[test]
    fn a_refusal_that_is_not_a_gap_gives_no_lead() {
        for cause in [
            "a surface model of open shells, not a closed solid",
            "its context #902 states no length unit, but the file states [25.4] mm per unit",
            "body #394 'Stock' is placed 2 times by the file's assembly: placed copies are not imported yet",
            "3 edge(s) without a 3D curve: gaps cannot be judged",
        ] {
            assert_eq!(sentence(&format!("{HEAD}{cause}")), None, "{cause}");
        }
    }

    #[test]
    fn a_kernel_check_that_is_not_a_gap_gives_no_lead() {
        // solidcore's own lines: the pair is a reading, but not of a gap in mm.
        for line in [
            "SmBrep::Test #82 Tolerance: Vertex tolerance reaches a non-adjacent face (offset= 0.015, tolerance=  0.01) [owner SmVertex]",
            "SmBSplineCurve::Test #14 Bad CurveCusp: 3D BSplineCurve Warning: Extremely small radius of curvature \
             (offset=1.4592911e-07, tolerance=8.9843954e-05) [owner SmBSplineCurve]",
            "SmTrimmingTools::Test #1 UVEdge/UVEdge Gap: too large U Dir gap between loop Edge endPoints that are \
             not on a singularity (offset=0.004, tolerance=0.003) [owner SmLoop]",
        ] {
            assert_eq!(sentence(&format!("{HEAD}source validation failed: {line}")), None, "{line}");
        }
    }
}
