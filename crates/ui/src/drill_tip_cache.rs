//! #6370: the Drill page's depth summary - the deepest tip Z that the posted
//! program cuts over the listed holes - and its frame cache. The depth comes
//! from the generator's own `drilling::through_tip_run`, the same call the
//! cycle makes; a blind hole stops at its floor. Provenance: our own UI over
//! the motion kernel's drill depth rule (the through-hole rule of machining
//! handbooks); no vendor material.
//! #7909: the lines are in the frame of the page's height rows - the program
//! Z of the setup's work offset that the post writes, or world Z, said so,
//! where those rows claim no work offset. The caller passes their one
//! conversion in.

use std::sync::Arc;

use camcraft_app::drilling::{self as d, BreakThroughFrom, CycleChoice, Hole};
use camcraft_app::tools::{Tool, ToolKind};
use camcraft_app::units::{self, Unit};

/// What the Drill page's inputs say about the deepest tip.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct TipSummary {
    /// The Z the deepest tip reaches.
    pub tip_z: f64,
    /// The floor Z of the hole that sets it.
    pub floor_z: f64,
    /// That hole runs through; a blind hole has no break-through or point.
    pub through: bool,
    /// The break-through run as stated (or the default), mm.
    pub run: f64,
    /// The basis the run is measured from.
    pub from: BreakThroughFrom,
    /// The drill point length added to the run, mm (0 from the tip).
    pub point: f64,
}

/// The page's inputs, as the generator reads them.
#[derive(Clone, Copy)]
pub(crate) struct TipInput<'a> {
    pub holes: &'a [Hole],
    /// No radial hole is listed (a mixed list is refused at generate).
    pub cross_empty: bool,
    pub bottom_set: bool,
    pub lathe: bool,
    pub cycle: CycleChoice,
    pub tool: Option<&'a Tool>,
    pub break_through: Option<f64>,
    pub from: BreakThroughFrom,
}

/// The summary, or `None` where the program's depth is not this rule: no
/// holes, a radial hole in the list, a stated Bottom, a cycle that spots
/// (it stops at the entry dimple), an unknown tool or a refused tip angle.
pub(crate) fn tip_summary(i: &TipInput<'_>) -> Option<TipSummary> {
    // The kernel's one spotting rule. Only Auto asks for the tool's kind: an
    // unknown tool reads as a drill, which never spots on Auto.
    let kind = i.tool.map_or(camcraft_app::tools::ToolKind::Drill, |t| t.kind);
    if i.holes.is_empty() || !i.cross_empty || i.bottom_set || d::spots(i.cycle, kind) {
        return None;
    }
    // A lathe's axial drill always measures to the tip, and refuses a stated run.
    let from = if i.lathe { BreakThroughFrom::Tip } else { i.from };
    let run = if i.lathe { None } else { i.break_through };
    let run = run.unwrap_or(d::THROUGH_CLEAR);
    let clear = if run.is_finite() { run.max(0.0) } else { 0.0 };
    let tip_run = i.tool.and_then(|t| d::through_tip_run(t, i.cycle, run, from).ok());
    let mut deepest: Option<TipSummary> = None;
    for h in i.holes.iter().filter(|h| h.floor_z.is_finite()) {
        let (tip_z, point) = if h.through {
            let tip_run = tip_run?;
            (h.floor_z - tip_run, tip_run - clear)
        } else {
            (h.floor_z, 0.0)
        };
        if deepest.is_none_or(|b| tip_z < b.tip_z) {
            deepest = Some(TipSummary { tip_z, floor_z: h.floor_z, through: h.through, run: clear, from, point });
        }
    }
    deepest
}

/// The two lines of the summary, in the document unit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct TipLines {
    /// "Deepest tip Z ..." - the value a shop checks.
    pub tip: String,
    /// What makes it up.
    pub detail: String,
    /// The Z values are program Z (#7909); `false`: world Z.
    pub claim: bool,
}

/// The lines in the frame of `to_program`: the program Z of a world Z, or
/// `None` where no work offset may be claimed (the lines then say world Z).
pub(crate) fn lines(s: &TipSummary, u: Unit, to_program: &dyn Fn(f64) -> Option<f64>) -> TipLines {
    let (tip_z, floor_z, claim) = match (to_program(s.tip_z), to_program(s.floor_z)) {
        (Some(tip), Some(floor)) => (tip, floor, true),
        _ => (s.tip_z, s.floor_z, false),
    };
    let z = if claim { "Z" } else { "world Z" };
    let basis = match s.from {
        BreakThroughFrom::FullDiameter => "full diameter",
        BreakThroughFrom::Tip => "tip",
    };
    let detail = if s.through {
        format!(
            "Floor {z} {}, break-through {} from the {basis}, point extension {}",
            units::len(floor_z, u, 3),
            units::len(s.run, u, 3),
            units::len(s.point, u, 3)
        )
    } else {
        format!("Floor {z} {}, a blind hole: the tip stops at its floor", units::len(floor_z, u, 3))
    };
    TipLines { tip: format!("Deepest tip {z} {}", units::len(tip_z, u, 3)), detail, claim }
}

/// What the lines were built from (#2238: the cache key is the input).
struct Key {
    holes: Vec<Hole>,
    cross_empty: bool,
    bottom_set: bool,
    lathe: bool,
    cycle: CycleChoice,
    tool: Option<(ToolKind, u64, u64)>,
    break_through: Option<u64>,
    from: BreakThroughFrom,
    unit: Unit,
    /// #7909: the conversion's value at Z 0. The program Z is world Z less
    /// the work zero's Z, so this value names the frame.
    zero: Option<u64>,
}

fn tool_key(t: Option<&Tool>) -> Option<(ToolKind, u64, u64)> {
    t.map(|t| (t.kind, t.diameter.to_bits(), t.tip_angle.to_bits()))
}

impl Key {
    fn is(&self, i: &TipInput<'_>, unit: Unit, zero: Option<u64>) -> bool {
        self.holes == i.holes
            && self.cross_empty == i.cross_empty
            && self.bottom_set == i.bottom_set
            && self.lathe == i.lathe
            && self.cycle == i.cycle
            && self.tool == tool_key(i.tool)
            && self.break_through == i.break_through.map(f64::to_bits)
            && self.from == i.from
            && self.unit == unit
            && self.zero == zero
    }
}

/// The summary lines of the page's draft, held on `State` (frame cache):
/// a still frame compares the inputs and builds nothing.
#[derive(Default)]
pub(crate) struct DrillTipCache {
    entry: Option<(Key, Option<Arc<TipLines>>)>,
    builds: usize,
}

impl DrillTipCache {
    pub(crate) fn read(&mut self, i: &TipInput<'_>, unit: Unit, to_program: &dyn Fn(f64) -> Option<f64>) -> Option<Arc<TipLines>> {
        let _span = crate::frame_cost::span("ui/properties.op.fields.drill_tip");
        let zero = to_program(0.0).map(f64::to_bits);
        if let Some((key, lines)) = &self.entry
            && key.is(i, unit, zero)
        {
            return lines.clone();
        }
        let lines = tip_summary(i).map(|s| Arc::new(lines(&s, unit, to_program)));
        let key = Key {
            holes: i.holes.to_vec(),
            cross_empty: i.cross_empty,
            bottom_set: i.bottom_set,
            lathe: i.lathe,
            cycle: i.cycle,
            tool: tool_key(i.tool),
            break_through: i.break_through.map(f64::to_bits),
            from: i.from,
            unit,
            zero,
        };
        self.entry = Some((key, lines.clone()));
        self.builds += 1;
        lines
    }

    /// How many times the lines were built (a still frame adds none).
    #[cfg(test)]
    pub(crate) fn builds(&self) -> usize {
        self.builds
    }
}
