//! The law an NC-program finding comes from (#2218, #6030).
//! Provenance: our own names for the verify and machine laws the program hits.

/// The law a finding comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NcFindingKind {
    /// A cutting move in the target model.
    Gouge,
    /// A rapid move in the target model.
    RapidInPart,
    /// A rapid move in the remaining stock.
    RapidInStock,
    /// A rapid the station budget did not finish (#6030).
    RapidNotJudged,
    /// A straight plunge into standing stock that the tool cannot make (#7967).
    Plunge,
    /// A straight plunge at a rim that the stock probe cannot read (#7967).
    PlungeNotJudged,
    /// The shank or holder in the target model.
    Body,
    /// The tool, holder or spindle in a fixture or the table.
    Fixture,
    /// A machine limit: travel, feed, spindle speed, tool size.
    Machine,
    /// A feed, an arc or a cycle that cuts stock while the spindle is stopped (#7966).
    SpindleStopped,
    /// Any other path law.
    Path,
}
