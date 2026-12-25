//! Text forms of a lint report (brief, text, markdown, JSON), made in the core so that each
//! caller prints the same report. Our own design for the CamCraft fold-in (#6873).

use std::fmt::Write as _;

use super::CommandError;
use super::dto::{FindingReport, LintReport};

/// The output form of a report.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ReportFormat {
    /// One line for each finding, and a total line.
    #[default]
    Brief,
    /// Each finding with its fact, block and guidance.
    Text,
    /// A Markdown table for each program.
    Markdown,
    /// The [`LintReport`] as pretty JSON.
    Json,
}

impl ReportFormat {
    /// The names that `--format` takes.
    pub const NAMES: [&'static str; 4] = ["brief", "text", "markdown", "json"];

    /// Reads a format name; `None` for an unknown name.
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "brief" => Some(ReportFormat::Brief),
            "text" => Some(ReportFormat::Text),
            "markdown" | "md" => Some(ReportFormat::Markdown),
            "json" => Some(ReportFormat::Json),
            _ => None,
        }
    }
}

fn total(r: &LintReport) -> String {
    format!(
        "{}: {} error(s), {} warning(s) in {} program(s)",
        r.control,
        r.errors,
        r.warnings,
        r.programs.len()
    )
}

fn brief_line(out: &mut String, name: &str, f: &FindingReport) {
    let _ = writeln!(
        out,
        "{name}:{}: {} {}: {} [{}]",
        f.line,
        f.level.as_str(),
        f.rule,
        f.message,
        f.citation
    );
}

fn brief(r: &LintReport) -> String {
    let mut out = String::new();
    for p in &r.programs {
        for f in &p.findings {
            brief_line(&mut out, &p.name, f);
        }
    }
    let _ = writeln!(out, "{}", total(r));
    out
}

fn text(r: &LintReport) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "Rule set: {} ({})", r.title, r.control);
    for p in &r.programs {
        let _ = writeln!(
            out,
            "\n{}: {} error(s), {} warning(s)",
            p.name, p.errors, p.warnings
        );
        for f in &p.findings {
            brief_line(&mut out, &p.name, f);
            let _ = writeln!(out, "    block: {}", f.block);
            let _ = writeln!(out, "    fact:  {}", f.fact);
            if let (Some(m), Some(l)) = (&f.measured, &f.limit) {
                let _ = writeln!(out, "    value: {m} (limit {l})");
            }
            if let Some(why) = &f.why {
                let _ = writeln!(out, "    why:   {why}");
            }
            for s in &f.suggest {
                let sure = if s.sure {
                    ""
                } else {
                    " (check that it suits the job)"
                };
                let _ = writeln!(
                    out,
                    "    fix:   {}{sure}; trade-off: {}",
                    s.fix, s.trade_off
                );
            }
            if let Some(n) = &f.no_safe_suggestion {
                let _ = writeln!(out, "    no safe fix: {n}");
            }
        }
    }
    let _ = writeln!(out, "\n{}", total(r));
    out
}

/// Escapes the characters that break a Markdown table cell.
fn cell(s: &str) -> String {
    s.replace('\\', "\\\\")
        .replace('|', "\\|")
        .replace(['\r', '\n'], " ")
}

fn markdown(r: &LintReport) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "# nclint: {} (`{}`)\n", cell(&r.title), r.control);
    let _ = writeln!(out, "{}\n", total(r));
    for p in &r.programs {
        let _ = writeln!(
            out,
            "## {}\n\n{} error(s), {} warning(s)\n",
            cell(&p.name),
            p.errors,
            p.warnings
        );
        if p.findings.is_empty() {
            continue;
        }
        let _ = writeln!(out, "| Line | Level | Rule | Message | Block | Source |");
        let _ = writeln!(out, "|---:|---|---|---|---|---|");
        for f in &p.findings {
            let _ = writeln!(
                out,
                "| {} | {} | {} | {} | `{}` | {} |",
                f.line,
                f.level.as_str(),
                cell(&f.rule),
                cell(&f.message),
                cell(&f.block).replace('`', "'"),
                cell(&f.citation)
            );
        }
        out.push('\n');
    }
    out
}

/// Renders a report in a format. Only the JSON form can fail (a serializer error).
pub fn render(report: &LintReport, format: ReportFormat) -> Result<String, CommandError> {
    Ok(match format {
        ReportFormat::Brief => brief(report),
        ReportFormat::Text => text(report),
        ReportFormat::Markdown => markdown(report),
        ReportFormat::Json => {
            let mut s = serde_json::to_string_pretty(report)
                .map_err(|e| CommandError::Serialize(e.to_string()))?;
            s.push('\n');
            s
        }
    })
}
