//! The region-free verify laws and the machine limits over an external NC
//! program's world moves (#2218), each finding mapped to its 1-based NC
//! line. Provenance: CamCraft's own verify laws (`sim::verify::laws`,
//! `solid`) and machine check (`post::machine::check`); RS-274 line numbers.

use crate::cl::Toolpath;
use crate::fixture::MeshedFixture;
use crate::geometry::Triangle;
use crate::machine::{Machine, MachineCheck, SourceLocation};
use crate::verify::{self, Cutter, SolidLaw, Warning};
use camcraft_sim::fixture::FixtureBox;
use camcraft_tools::holder_profile::HolderStack;

use super::tools::NcTool;
use super::{NcFinding, NcFindingKind};

/// Move-position tolerance for rapid-vs-stock probing, mm.
pub(super) const Z_TOL: f64 = 1e-6;

/// Sample spacing of the solid law along a vertical-plane arc, mm (the
/// value the operation solid laws use).
const SOLID_STEP: f64 = 0.25;

/// The one cutter every NC law judges a tool by (#5883): the installed
/// tool's tip with the installed body bands and neck, the stack the CAM
/// laws read (`operation::generate`), never the stored cylinder. The
/// rapid-in-stock check and the solid law both read it.
pub(super) fn judged_cutter(tool: &NcTool) -> Cutter {
    installed_cutter(tool, &tool.installed.stack(&tool.tool))
}

/// [`judged_cutter`] over a stack the caller already built.
fn installed_cutter(tool: &NcTool, holder: &HolderStack) -> Cutter {
    let geom = tool.installed.judged.geom();
    Cutter::judged(&geom, Some(Cutter::of(&tool.installed.judged).with_body(&geom, holder)))
}

/// One section, resolved: its world path, its tool, its frame and its NC lines.
pub(super) struct Resolved<'a> {
    pub index: usize,
    pub path: Toolpath,
    pub tool: &'a NcTool,
    pub lines: &'a [usize],
    pub rpm: Option<f64>,
    pub origin: [f64; 3],
    pub flip: [bool; 3],
}

/// The move index a warning points at, and its kind. Exhaustive on
/// purpose: a new warning kind fails to compile here until it says what it is.
fn kind_at(w: &Warning) -> (NcFindingKind, usize) {
    use NcFindingKind as K;
    match w {
        Warning::Crossing { moves } => (K::Path, moves[0]),
        Warning::Gouge { at } | Warning::StockChamferGouge { at } | Warning::StockDeburrGouge { at } => (K::Gouge, *at),
        Warning::RapidInPart { at } => (K::RapidInPart, *at),
        Warning::ShankHit { at, .. }
        | Warning::ShankEnclosure { at, .. }
        | Warning::HolderHit { at, .. }
        | Warning::SweepHit { at, .. } => (K::Body, *at),
        Warning::FixtureHit { at, .. } | Warning::FirstTraverseUnderTable { at, .. } => (K::Fixture, *at),
        Warning::RapidInStock { at } => (K::RapidInStock, *at),
        Warning::RapidNotJudged { at } => (K::RapidNotJudged, *at),
        Warning::PlungeNotJudged { at } => (K::PlungeNotJudged, *at),
        Warning::CenterCutPlunge { at } | Warning::PlungeTooDeep { at, .. } => (K::Plunge, *at),
        Warning::FirstTraverseLow { at, .. }
        | Warning::AvoidHit { at, .. }
        | Warning::NonFinite { at }
        | Warning::Envelope { at, .. }
        | Warning::RestUnjudged { at, .. }
        | Warning::EnvelopeUnjudged { at, .. }
        | Warning::SectionUnjudged { at, .. }
        | Warning::RestUnformed { at, .. }
        | Warning::Scallop { at, .. }
        | Warning::BeyondReach { at, .. }
        | Warning::ProbeSearch { at, .. }
        | Warning::ProbeReach { at, .. }
        | Warning::SinkerFinishOrder { at, .. }
        | Warning::DrillUndersize { at, .. }
        | Warning::UndercutLift { at }
        | Warning::StrategyFallback { at, .. }
        | Warning::FluteShort { at, .. }
        | Warning::RampTooSteep { at, .. }
        | Warning::EntryNotRecommended { at, .. }
        | Warning::EntryStandIn { at, .. }
        | Warning::PlungeIntoStock { at }
        | Warning::StandInDive { at, .. }
        | Warning::EngagementExceeded { at, .. }
        | Warning::GrooveThreadPattern { at } => (K::Path, *at),
        | Warning::RestMaterialLeft { at, .. } => (K::Path, *at),
    }
}

fn line_of(s: &Resolved<'_>, at: usize) -> usize {
    // The lines are checked 1-to-1 with the moves before any law runs, so
    // a missing entry cannot happen; 0 is the "no line" fallback.
    s.lines.get(at).copied().unwrap_or(0)
}

pub(super) fn push_warnings(s: &Resolved<'_>, warns: Vec<Warning>, out: &mut Vec<NcFinding>) {
    for w in warns {
        let (kind, at) = kind_at(&w);
        out.push(NcFinding { line: line_of(s, at), section: s.index, kind, message: super::entry::text(&w).unwrap_or_else(|| w.to_string()) });
    }
}

/// The solid law against the target and the two fixture laws, per section.
/// A fixture with no mesh in `meshes` is judged by its box alone.
pub(super) fn verify_sections(
    sections: &[Resolved<'_>],
    target: &[Triangle],
    (fixtures, meshes): (&[FixtureBox], &[MeshedFixture]),
    spindle: Option<(f64, f64)>,
    tol: f64,
) -> Vec<NcFinding> {
    let mut out = Vec::new();
    for s in sections {
        let installed = &s.tool.installed;
        // #4824, #5854: the stack the post gate reads (`fixture_struck`):
        // the installed body bands and neck (a plain cylinder with none).
        let holder = installed.stack(&s.tool.tool);
        let mut warns = Vec::new();
        if !target.is_empty() {
            // #5883: the stack the CAM keep law reads - the judged tool's
            // tip with the same installed bands, never the stored cylinder.
            let cutter = installed_cutter(s.tool, &holder);
            let law = SolidLaw { step: SOLID_STEP, allow: tol, hole_walls: false };
            warns.extend(verify::solid_hits(&s.path, target, &cutter, &law));
        }
        if !fixtures.is_empty() {
            // #4824: an electrode reaches its farthest corner, a lollipop its pole.
            let steel = crate::undercut::fixture_geom(&installed.judged);
            // #7191: the post gate's law - a closed mesh can clear a box hit.
            // No NC move is posed or rotary, so no axis, no fixed steel and no chain.
            let wh = verify::Workholding { a_turn_short: false, turning: fixtures, fixed: &[], axis: None, chain: None };
            warns.extend(crate::fixture_struck::path_hits_at(&s.path, (&steel, &holder), &wh, spindle, meshes, tol));
        }
        push_warnings(s, warns, &mut out);
    }
    crate::fixture::log_mesh_refusals(meshes);
    out.sort_by_key(|f| (f.line, f.section));
    out
}

/// The machine's limits: the tool count, each tool's size and spindle
/// speed, and each move's feed and travel, named by NC line.
pub(super) fn machine_findings(machine: &Machine, sections: &[Resolved<'_>]) -> (Vec<NcFinding>, Vec<String>) {
    let mut program = MachineCheck::default();
    // #7127: a tool loaded by hand takes no changer pocket.
    let mut names: Vec<&str> =
        sections.iter().filter(|s| !s.tool.tool.manual_load).map(|s| s.tool.name.as_str()).collect();
    names.dedup();
    program.check_tool_count(machine, &names);
    let mut out = Vec::new();
    for s in sections {
        let first = s.lines.first().copied().unwrap_or(0);
        // #368, #5903: the installed tool, as `machine::check_ops` reads it:
        // a holder body sets the length that the magazine and the Z slide see.
        let t = &s.tool.installed.judged;
        let mut c = MachineCheck::default();
        c.check_tool_size(machine, Some(SourceLocation::NcLine(first)), &s.tool.name, t.flute_len + t.shank_len + t.holder_len, t.diameter);
        if let Some(rpm) = s.rpm {
            c.check_spindle(machine, Some(SourceLocation::NcLine(first)), &s.tool.name, rpm);
        }
        push(&mut out, s.index, first, c);
        for (i, mv) in s.path.moves.iter().enumerate() {
            let line = line_of(s, i);
            let mut c = MachineCheck::default();
            c.check_path(machine, Some(SourceLocation::NcLine(line)), &Toolpath::new(vec![*mv]), s.origin, s.flip, true);
            push(&mut out, s.index, line, c);
        }
    }
    // #5767: the span of each set-up (one frame) against each stated slide
    // length, named at the first line of its first section.
    let mut frames: Vec<(&Resolved<'_>, camcraft_post::machine::Extent)> = Vec::new();
    for s in sections {
        let at = frames.iter().position(|(f, _)| f.origin == s.origin && f.flip == s.flip);
        let at = at.unwrap_or_else(|| {
            frames.push((s, camcraft_post::machine::Extent::new()));
            frames.len() - 1
        });
        // #5903: the Z slide reaches the gauge line, tip plus the length of
        // the installed tool (the stored record misses a holder body).
        let t = &s.tool.installed.judged;
        frames[at].1.add_path(&s.path, &s.tool.name, t.flute_len + t.shank_len + t.holder_len);
    }
    for (s, extent) in &frames {
        let line = s.lines.first().copied().unwrap_or(0);
        let mut c = MachineCheck::default();
        c.check_span(machine, &format!("line {line}"), extent);
        program.notes.append(&mut c.notes);
        push(&mut out, s.index, line, c);
    }
    let mut notes = program.problems;
    notes.extend(program.notes);
    (out, notes)
}

fn push(out: &mut Vec<NcFinding>, section: usize, line: usize, c: MachineCheck) {
    out.extend(c.problems.into_iter().map(|message| NcFinding { line, section, kind: NcFindingKind::Machine, message }));
}
