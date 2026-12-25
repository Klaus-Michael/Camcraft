//! The two values that a finding compares, as data next to its message (#5859): what the plan says and what the posted program says.
//! Provenance: clean-room, CamCraft's own read-back contract (plan of #5761). Data for a client only: no rule reads it and no verdict depends on it.

/// What the two values of a finding are about.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Quantity {
    /// The unit word of the program (`G20`, `G21`).
    ProgramUnit,
    /// The Z of a cut, against the nearest planned pass of the operation.
    PassDepth,
    /// The Z of the bottom of a hole.
    HoleBottom,
    /// The tool number (`T`).
    ToolNumber,
    /// The tool length offset number (`H`).
    LengthOffset,
    /// The work offset word (`G54` to `G59`).
    WorkOffset,
    /// The cycle word of a hole.
    Cycle,
    /// The spindle direction word of a tap (`M3`, `M4`).
    SpindleDirection,
    /// The Z of travel into an operation; the planned value is the lowest Z allowed.
    ClearanceHeight,
    /// The Z of travel inside an operation; the planned value is the lowest Z allowed.
    RetractHeight,
}

impl Quantity {
    pub const ALL: [Quantity; 10] = [
        Quantity::ProgramUnit,
        Quantity::PassDepth,
        Quantity::HoleBottom,
        Quantity::ToolNumber,
        Quantity::LengthOffset,
        Quantity::WorkOffset,
        Quantity::Cycle,
        Quantity::SpindleDirection,
        Quantity::ClearanceHeight,
        Quantity::RetractHeight,
    ];

    /// The stable text id of the quantity, as the MCP shows it.
    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Quantity::ProgramUnit => "program-unit",
            Quantity::PassDepth => "pass-depth",
            Quantity::HoleBottom => "hole-bottom",
            Quantity::ToolNumber => "tool-number",
            Quantity::LengthOffset => "length-offset",
            Quantity::WorkOffset => "work-offset",
            Quantity::Cycle => "cycle",
            Quantity::SpindleDirection => "spindle-direction",
            Quantity::ClearanceHeight => "clearance-height",
            Quantity::RetractHeight => "retract-height",
        }
    }

    /// The axis that the values lie on, in the work frame; `None` for a value that is no position.
    #[must_use]
    pub const fn axis(self) -> Option<char> {
        match self {
            Quantity::PassDepth | Quantity::HoleBottom | Quantity::ClearanceHeight | Quantity::RetractHeight => Some('Z'),
            Quantity::ProgramUnit
            | Quantity::ToolNumber
            | Quantity::LengthOffset
            | Quantity::WorkOffset
            | Quantity::Cycle
            | Quantity::SpindleDirection => None,
        }
    }

    /// The unit of the values: a position is in mm, also for an inch program.
    #[must_use]
    pub const fn unit(self) -> Option<&'static str> {
        if self.axis().is_some() { Some("mm") } else { None }
    }
}

/// One side of a compare.
#[derive(Clone, Debug, PartialEq)]
pub enum PlanValue {
    /// A finite position, mm, not rounded (the message rounds it).
    Mm(f64),
    /// A tool or offset number.
    Number(u32),
    /// A program word, or the allowed words joined by ` or `.
    Word(String),
}

/// The planned and the posted value of one finding.
#[derive(Clone, Debug, PartialEq)]
pub struct Compared {
    pub quantity: Quantity,
    /// `None`: no word of this kind can write what the plan asks for.
    pub planned: Option<PlanValue>,
    /// `None`: the program states no such word.
    pub posted: Option<PlanValue>,
}

impl Compared {
    /// Two positions. `None` when one of them is not a finite number: the message still names it.
    pub(crate) fn mm(quantity: Quantity, planned: f64, posted: f64) -> Option<Compared> {
        (planned.is_finite() && posted.is_finite()).then_some(Compared {
            quantity,
            planned: Some(PlanValue::Mm(planned)),
            posted: Some(PlanValue::Mm(posted)),
        })
    }

    pub(crate) fn numbers(quantity: Quantity, planned: u32, posted: Option<u32>) -> Option<Compared> {
        Some(Compared { quantity, planned: Some(PlanValue::Number(planned)), posted: posted.map(PlanValue::Number) })
    }

    pub(crate) fn words(quantity: Quantity, planned: Option<String>, posted: Option<String>) -> Option<Compared> {
        Some(Compared { quantity, planned: planned.map(PlanValue::Word), posted: posted.map(PlanValue::Word) })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_position_that_is_not_finite_gives_no_pair_and_a_large_one_does() {
        for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            assert_eq!(Compared::mm(Quantity::PassDepth, -2.0, bad), None);
            assert_eq!(Compared::mm(Quantity::PassDepth, bad, -2.0), None);
        }
        let large = Compared::mm(Quantity::PassDepth, -2.0, -1.0e300).expect("a finite pair");
        assert_eq!((large.planned, large.posted), (Some(PlanValue::Mm(-2.0)), Some(PlanValue::Mm(-1.0e300))));
    }

    #[test]
    fn each_quantity_has_its_own_stable_id_and_only_a_position_has_an_axis_and_a_unit() {
        let ids: Vec<_> = Quantity::ALL.iter().map(|q| (q.id(), q.axis(), q.unit())).collect();
        let z = (Some('Z'), Some("mm"));
        assert_eq!(ids, [
            ("program-unit", None, None),
            ("pass-depth", z.0, z.1),
            ("hole-bottom", z.0, z.1),
            ("tool-number", None, None),
            ("length-offset", None, None),
            ("work-offset", None, None),
            ("cycle", None, None),
            ("spindle-direction", None, None),
            ("clearance-height", z.0, z.1),
            ("retract-height", z.0, z.1),
        ]);
    }
}
