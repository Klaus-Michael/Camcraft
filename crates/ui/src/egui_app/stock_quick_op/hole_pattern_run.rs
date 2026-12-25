//! #4476: the Stock page's hole-pattern draft, its cached preview of the
//! hole centres, the profile circles that fill it, and the click that adds
//! the pattern through the app's door `hole_pattern_op::add` - the one the
//! MCP tool `add_hole_pattern` uses - as one undo step.
//!
//! Provenance: our own form state over CamCraft's #3195 hole patterns; no
//! vendor material consulted.

use camcraft_app::geo2d::Point2;
use camcraft_app::hole_pattern_op::{self, CircleSpacing, HoleKind, HolePattern, HolePatternSpec, SpotSpec};
use camcraft_app::units::{self, Unit};

use crate::state::{ErrorScope, State};

pub(super) const SHAPES: [&str; 4] = ["Points", "Line", "Grid", "Bolt circle"];
pub(super) const SPACINGS: [&str; 3] = ["Full circle", "Angle between holes", "Span"];
/// How many centres the preview lists before it says "and N more".
const PREVIEW_LISTED: usize = 12;

/// The pattern's numbers as typed. Lengths are mm (the fields are a unit
/// lens); the point list is text in the document's units; counts are text
/// so that a count of 0 or 2.5 is refused by name, never clamped.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct PatternDraft {
    pub(super) shape: usize,
    pub(super) points: String,
    pub(super) start: [f64; 2],
    pub(super) pitch: f64,
    pub(super) pitch_y: f64,
    pub(super) count: String,
    pub(super) count_y: String,
    pub(super) angle: f64,
    pub(super) centre: [f64; 2],
    pub(super) circle_diameter: f64,
    pub(super) start_angle: f64,
    pub(super) spacing: usize,
    pub(super) step: f64,
    pub(super) span: f64,
}

impl Default for PatternDraft {
    fn default() -> Self {
        Self {
            shape: 0,
            points: String::new(),
            start: [0.0, 0.0],
            pitch: 10.0,
            pitch_y: 10.0,
            count: "4".into(),
            count_y: "2".into(),
            angle: 0.0,
            centre: [0.0, 0.0],
            circle_diameter: 50.0,
            start_angle: 0.0,
            spacing: 0,
            step: 30.0,
            span: 90.0,
        }
    }
}

fn whole(text: &str, what: &str) -> Result<u32, String> {
    let entered = text.trim();
    entered.parse().map_err(|_| format!("the {what} must be a whole number of holes, not '{entered}'"))
}

/// "x, y; x, y; ..." in the document's units, as mm points.
fn point_list(text: &str, unit: Unit) -> Result<Vec<Point2>, String> {
    let number = |s: &str, i: usize| -> Result<f64, String> {
        s.trim().parse::<f64>().map(|v| units::from_display(v, unit)).map_err(|_| format!("point {i} must be two numbers 'x, y', not '{}'", s.trim()))
    };
    text.split(';')
        .filter(|p| !p.trim().is_empty())
        .enumerate()
        .map(|(i, p)| match p.split(',').collect::<Vec<_>>().as_slice() {
            [x, y] => Ok(Point2::new(number(x, i + 1)?, number(y, i + 1)?)),
            _ => Err(format!("point {} must be two numbers 'x, y', not '{}'", i + 1, p.trim())),
        })
        .collect()
}

impl PatternDraft {
    pub(super) fn pattern(&self, unit: Unit) -> Result<HolePattern, String> {
        let p = |xy: [f64; 2]| Point2::new(xy[0], xy[1]);
        Ok(match self.shape {
            0 => HolePattern::Points(point_list(&self.points, unit)?),
            1 => HolePattern::Line { start: p(self.start), pitch: self.pitch, count: whole(&self.count, "count")?, angle_deg: self.angle },
            2 => HolePattern::Grid {
                start: p(self.start),
                pitch_x: self.pitch,
                pitch_y: self.pitch_y,
                count_x: whole(&self.count, "count along X")?,
                count_y: whole(&self.count_y, "count along Y")?,
                angle_deg: self.angle,
            },
            _ => HolePattern::BoltCircle {
                center: p(self.centre),
                diameter: self.circle_diameter,
                count: whole(&self.count, "count")?,
                start_deg: self.start_angle,
                spacing: match self.spacing {
                    0 => CircleSpacing::Full,
                    1 => CircleSpacing::Pitch(self.step),
                    _ => CircleSpacing::Span(self.span),
                },
            },
        })
    }
}

/// The cached preview: the centres of one pattern draft in one unit.
#[derive(Clone, Debug)]
pub(super) struct Preview {
    pattern: PatternDraft,
    unit: Unit,
    pub(super) points: Result<Vec<Point2>, String>,
    pub(super) text: String,
}

impl Preview {
    fn of(pattern: &PatternDraft, unit: Unit) -> Self {
        let points = pattern.pattern(unit).and_then(|p| p.points());
        let text = match &points {
            Ok(pts) => {
                let shown = |v: f64| units::len(v, unit, 3);
                let listed: Vec<String> = pts.iter().take(PREVIEW_LISTED).map(|p| format!("({}, {})", shown(p.x), shown(p.y))).collect();
                let more = pts.len().saturating_sub(PREVIEW_LISTED);
                let tail = if more > 0 { format!(" and {more} more") } else { String::new() };
                format!("{} hole{}: {}{tail}", pts.len(), if pts.len() == 1 { "" } else { "s" }, listed.join(", "))
            }
            Err(e) => format!("No holes yet: {e}"),
        };
        Self { pattern: pattern.clone(), unit, points, text }
    }
}

/// The whole form's draft, kept in egui's temp data under [`draft_id`].
#[derive(Clone, Debug)]
pub(super) struct HoleDraft {
    pub(super) pattern: PatternDraft,
    pub(super) kind: usize,
    pub(super) tool: String,
    pub(super) diameter: f64,
    pub(super) depth: f64,
    pub(super) through: bool,
    pub(super) spot: bool,
    pub(super) spot_tool: String,
    pub(super) spot_depth: f64,
    preview: Option<Preview>,
}

impl Default for HoleDraft {
    fn default() -> Self {
        Self {
            pattern: PatternDraft::default(),
            kind: 0,
            tool: String::new(),
            diameter: 6.0,
            depth: 10.0,
            through: false,
            spot: false,
            spot_tool: String::new(),
            spot_depth: 1.0,
            preview: None,
        }
    }
}

impl HoleDraft {
    /// The preview of the current pattern, computed again only when the
    /// pattern's numbers or the document's units changed.
    pub(super) fn preview(&mut self, unit: Unit) -> &Preview {
        let stale = self.preview.as_ref().is_none_or(|p| p.pattern != self.pattern || p.unit != unit);
        if stale {
            self.preview = Some(Preview::of(&self.pattern, unit));
        }
        self.preview.get_or_insert_with(|| Preview::of(&self.pattern, unit))
    }
}

/// One draft for the form and the profile rows that fill it.
pub(super) fn draft_id(state: &State) -> egui::Id {
    egui::Id::unique(("stock_hole_pattern", state.history.identity()))
}

pub(super) fn load(ctx: &egui::Context, state: &State) -> HoleDraft {
    ctx.data(|d| d.get_temp::<HoleDraft>(draft_id(state))).unwrap_or_default()
}

pub(super) fn store(ctx: &egui::Context, state: &State, draft: HoleDraft) {
    ctx.data_mut(|d| d.insert_temp(draft_id(state), draft));
}

/// The profile's circle centres and diameter, into the form as a point list.
pub(in crate::egui_app) fn fill_from_sketch(ctx: &egui::Context, state: &mut State, profile: &str) {
    let unit = state.units();
    match hole_pattern_op::sketch_circles(&state.world, profile, unit) {
        Ok((centres, diameter)) => {
            let mut draft = load(ctx, state);
            let shown = |v: f64| units::to_display(v, unit);
            let list: Vec<String> = centres.iter().map(|p| format!("{}, {}", shown(p.x), shown(p.y))).collect();
            draft.pattern.shape = 0;
            draft.pattern.points = list.join("; ");
            draft.diameter = diameter;
            store(ctx, state, draft);
            *state.status = format!("{} circle centres of {profile} are in the hole pattern form", centres.len());
        }
        Err(e) => state.refuse(ErrorScope::Setup, format!("Hole pattern not filled: {e}")),
    }
}

/// Add the drafted pattern, its spot drill first, as one undo step.
pub(super) fn run(state: &mut State, draft: &HoleDraft, points: Vec<Point2>) {
    let refuse = |state: &mut State, why: String| state.refuse(ErrorScope::Setup, format!("Hole pattern not added: {why}"));
    let kind = HoleKind::ALL.get(draft.kind).copied().unwrap_or(HoleKind::Drill);
    let top = match hole_pattern_op::default_top(&state.world) {
        Ok(z) => z,
        Err(hole_pattern_op::TopError::NoStock) => {
            return refuse(state, "the active setup has no stock to start the holes on - set the stock first".into());
        }
        Err(hole_pattern_op::TopError::Other(why)) => return refuse(state, why),
    };
    // #6882: the one free-name rule; refused by name when no serial is
    // free, instead of reusing a taken name.
    let Some(name) = camcraft_app::operation::free_name(&state.world, kind.label()) else {
        return refuse(state, format!("no free name for {}", kind.label()));
    };
    let spot = draft.spot.then(|| SpotSpec { tool: draft.spot_tool.clone(), name: format!("{name} spot"), depth: draft.spot_depth });
    let spec = HolePatternSpec {
        kind,
        tool: draft.tool.clone(),
        name: name.clone(),
        points,
        diameter: draft.diameter,
        depth: draft.depth,
        top,
        through: draft.through,
        patch: Default::default(),
        spot,
    };
    match hole_pattern_op::add(&state.world, &mut state.history, spec, &hole_pattern_op::apply_fields) {
        Ok(made) => {
            state.doc_version += 1;
            let mut said = format!("added {}: {} holes", made.operations.join(", "), made.holes);
            if !made.off_stock.is_empty() {
                let shown = |v: f64| units::len(v, state.units(), 3);
                let off: Vec<String> = made.off_stock.iter().map(|p| format!("({}, {})", shown(p.x), shown(p.y))).collect();
                said.push_str(&format!("; {} hole(s) off the stock: {}", off.len(), off.join(", ")));
            }
            for advice in hole_pattern_op::advice(&state.world, &name) {
                said.push_str("; ");
                said.push_str(&advice);
            }
            *state.status = said;
        }
        Err(e) => refuse(state, e),
    }
}
