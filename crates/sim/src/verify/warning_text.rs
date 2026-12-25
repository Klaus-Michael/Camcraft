//! Wording of a [`super::warning::Warning`]. Provenance: our own names for the verify laws.

use super::types::{FallbackCause, FixturePart};
use super::warning::{EnvelopeOver, EnvelopeUnjudgedWhy, Warning};

impl core::fmt::Display for Warning {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Warning::Crossing { moves } => write!(
                f,
                "feed moves {} and {} cross in XY at shared depth",
                moves[0], moves[1]
            ),
            Warning::Gouge { at } => {
                write!(f, "move {at} cuts past the finish surface")
            }
            Warning::StockChamferGouge { at } => {
                write!(
                    f,
                    "move {at} cuts past the finish surface (stock-source chamfer breaks into a part; chamfer with the part as source)"
                )
            }
            Warning::StockDeburrGouge { at } => {
                write!(f, "move {at} cuts past the finish surface (stock-source deburr breaks into a part; use the part as source)")
            }
            Warning::HolderHit { at, part, short_mm } => write!(
                f,
                "holder body at move {at} rubs the {} - {short_mm:.3} mm short of clearance",
                if *part { "part" } else { "uncut stock" }
            ),
            // #6716: where a law reads the spot and the shortfall, the
            // finding names them - the point on the standing material
            // and how far the flute's reach ends short of it. Without
            // them (an axial law, an old cache) the text is the bare one.
            Warning::ShankHit { at, part, point, short_mm } => {
                let spot = match point {
                    Some(p) => format!(" at X{:.3} Y{:.3} Z{:.3}", p[0], p[1], p[2]),
                    None => String::new(),
                };
                let cause = if *short_mm > 0.0 {
                    if *part {
                        format!(" - the flute's reach ends {short_mm:.3} mm short of the part: use a tool with a longer flute, or cut less deep")
                    } else {
                        format!(" - the flute's reach ends {short_mm:.3} mm short of the standing stock: rough it below flute reach first, or use a tool with a longer flute")
                    }
                } else {
                    String::new()
                };
                write!(
                    f,
                    "shank/holder at move {at} collides with the {}{spot}{cause}",
                    if *part { "part or an island" } else { "uncut stock" }
                )
            }
            Warning::ShankEnclosure { at, part, over_mm } => write!(
                f,
                "shank/holder at move {at} may meet the {} - an enclosure reading, up to {over_mm:.3} mm past the cylinder",
                if *part { "part or an island" } else { "uncut stock" }
            ),
            Warning::SweepHit { at, part } => write!(
                f,
                "shank swept through the {} mid-turn at move {at}",
                if *part { "part or an island" } else { "uncut stock" }
            ),
            Warning::RapidInStock { at } => {
                write!(f, "rapid move {at} travels through stock (below the clearance plane, or at it below the stock top)")
            }
            Warning::RapidNotJudged { at } => {
                write!(f, "rapid move {at} was not judged (station budget spent)")
            }
            Warning::PlungeNotJudged { at } => write!(
                f,
                "move {at}: the feed down into stock was not judged (a straight plunge where stock stands only at \
                 the rim of the tool, thinner than the stock probe can read; or a feed that is not straight and is \
                 steeper than a ramp, by a tool that is not centre-cutting)"
            ),
            Warning::RapidInPart { at } => {
                write!(f, "tool meets the part on rapid move {at}")
            }
            Warning::FirstTraverseLow { at, height_mm, top_mm, fixture, tilted: false } => write!(
                f,
                "the first rapid (move {at}) comes from an unknown X/Y at the clearance height Z{height_mm:.3}, under the {} \
                 top at Z{top_mm:.3} - raise the clearance height above Z{top_mm:.3}",
                if *fixture { "fixture" } else { "stock" }
            ),
            // #2991: a 3+2 plane measures its heights along the tilted
            // tool axis, so a Z value would not be one the user can find.
            // The raise is the same in each frame.
            Warning::FirstTraverseLow { at, height_mm, top_mm, fixture, tilted: true } => write!(
                f,
                "the first rapid (move {at}) comes from an unknown position at the clearance height {height_mm:.3} \
                 mm, under the {} top at {top_mm:.3} mm (both measured along the tilted tool axis) - raise the clearance height by at least {:.3} mm",
                if *fixture { "fixture" } else { "stock" },
                top_mm - height_mm
            ),
            // #3148: the axis is always tilted here, so the heights are
            // the user's values along it, never a Z value.
            Warning::FirstTraverseUnderTable { at, height_mm, limit_mm } => write!(
                f,
                "the first rapid (move {at}) runs from the tool-change height along a tool axis that points down toward the \
                 machine table; to the clearance plane at {height_mm:.3} mm it can go under the table top - lower the \
                 clearance plane to {limit_mm:.3} mm or under it (both measured along the tilted tool axis)"
            ),
            Warning::FixtureHit { at, fixture_part } => write!(
                f,
                "{} at move {at} strikes a fixture",
                match fixture_part {
                    FixturePart::Shank => "shank",
                    FixturePart::Holder => "holder",
                    FixturePart::Spindle => "spindle housing",
                    FixturePart::Rapid => "rapid",
                    FixturePart::Flute => "flute",
                }
            ),
            Warning::NonFinite { at } => write!(f, "move {at} has a non-finite coordinate or tool axis"),
            // #7088: only the rest over its gate - lead with the rest and
            // its point; the XY-nearest move can stand far above it.
            Warning::Envelope {
                gouge_mm,
                rest_mm,
                over: Some(EnvelopeOver::Rest { x, y }),
                ..
            } => write!(
                f,
                "finish envelope: {rest_mm:.4} mm rest left at X{x:.3} Y{y:.3} (gouge {gouge_mm:.4} mm, inside tolerance)"
            ),
            Warning::Envelope {
                at,
                gouge_mm,
                rest_mm,
                ..
            } => write!(
                f,
                "finish envelope near move {at}: {gouge_mm:.4} mm gouge, {rest_mm:.4} mm rest"
            ),
            Warning::EnvelopeUnjudged { at, why } => write!(
                f,
                "finish envelope NOT JUDGED from move {at}: {} - gouge and rest are unknown",
                match why {
                    EnvelopeUnjudgedWhy::NoModel => "no model to measure against",
                    EnvelopeUnjudgedWhy::NoTolerance => "the operation states no finish tolerance",
                    EnvelopeUnjudgedWhy::ScanRefused => "the envelope scan refused (a model too dense for its budget, or a non-finite input)",
                    EnvelopeUnjudgedWhy::Unjudgeable => "a move or cutter shape that the law cannot measure (an arc, a tilted move)",
                }
            ),
            Warning::SectionUnjudged { at, z_mm } => write!(
                f,
                "model section at plane Z{z_mm:.3} failed to slice at move {at}: rest and island laws NOT JUDGED"
            ),
            Warning::RestUnjudged { at, cells: 0, claims: 0 } => write!(f, "flat or bull-nose rest unmeasured from move {at}"),
            Warning::RestUnjudged { at, cells, claims } => write!(
                f,
                "finish envelope from move {at}: hidden rest NOT JUDGED - the scan's budget ran out ({cells} cells, {claims} plane claims); material under an overhang may stand unreported"
            ),
            Warning::RestUnformed { at, mm } => write!(
                f,
                "{mm:.3} mm left near move {at} where the flat or bull-nose cannot form the model (a corner tighter than the cutter)"
            ),
            Warning::Scallop { at, mm, gate_mm } => write!(
                f,
                "scallop {mm:.3} mm over the {gate_mm:.3} mm tolerance at move {at} (surface quality - the post is not held)"
            ),
            Warning::BeyondReach { at, mm, x, y } => write!(
                f,
                "{mm:.3} mm left hidden under the part at X{x:.3} Y{y:.3}, near move {at}: an upright ball cannot reach under the part above it (a closed bore or an undercut) - another setup or an undercut cutter must cut it (the post is not held)"
            ),
            Warning::ProbeSearch { at, mm, limit_mm } => write!(
                f,
                "probe distance {mm:.3} mm at move {at}: the search may run that far past the expected contact, beyond the {limit_mm:.3} mm a stylus is trusted to overtravel (the post is not held)"
            ),
            Warning::ProbeReach { at, touch, wall_mm, limit_mm } => {
                let dir = match *touch {
                    0 => "+X",
                    1 => "-X",
                    2 => "+Y",
                    _ => "-Y",
                };
                match wall_mm {
                    Some(wall) => write!(
                        f,
                        "bore {dir} touch at move {at} cannot reach a wall: the nearest wall stands {wall:.3} mm out, past the {limit_mm:.3} mm its search reaches"
                    ),
                    None => write!(
                        f,
                        "bore {dir} touch at move {at} cannot reach a wall: no wall stands within the {limit_mm:.3} mm its search reaches"
                    ),
                }
            }
            Warning::SinkerFinishOrder { at, finish_mm, rough_mm } => write!(
                f,
                "sinker finish at move {at}: its electrode's undersize {finish_mm:.3} mm per side is not smaller than the rough's {rough_mm:.3} mm - the finish electrode is no larger than the rough and takes nothing off its walls (the post is not held)"
            ),
            Warning::UndercutLift { at } => write!(
                f,
                "move {at} moves the undercut cutter in Z with material in or over its head (it must enter and leave sideways, clear of the stock)"
            ),
            Warning::AvoidHit { at, item, part, short_mm } => write!(
                f,
                "{} at move {at} violates protected 'Do not touch' item #{item} ({short_mm:.3} mm short of clearance)",
                match part {
                    FixturePart::Shank => "shank",
                    FixturePart::Holder => "holder",
                    FixturePart::Spindle => "spindle housing",
                    FixturePart::Rapid => "rapid",
                    FixturePart::Flute => "flute",
                }
            ),
            Warning::DrillUndersize { at, hole_mm, drill_mm } => write!(
                f,
                "undersize hole at move {at}: the hole is {hole_mm:.3} mm, and the {drill_mm:.3} mm drill makes it {drill_mm:.3} mm - use a {hole_mm:.3} mm drill, or follow with a Bore or a reamer (the post is not held: a pilot drill is a valid plan)"
            ),
            Warning::StrategyFallback { at, areas, cause: FallbackCause::Adaptive } => write!(
                f,
                "Adaptive fell back to Offset rings on {areas} area{} from move {at}: the notes name each one and why (the post is not held: the rings are verified)",
                if *areas == 1 { "" } else { "s" }
            ),
            Warning::StrategyFallback { at, areas, cause: FallbackCause::PassStart } => write!(
                f,
                "Pass starts at: the selected start side would leave material uncut in {areas} area{}, so the Auto order was used there instead, from move {at}: the notes name each one (the post is not held: the cut is verified)",
                if *areas == 1 { "" } else { "s" }
            ),
            Warning::FluteShort { at, flute_mm, depth_mm } => write!(
                f,
                "the tool's flute length is {flute_mm:.3} mm, but the cut goes {depth_mm:.3} mm below the stock top from move {at}: \
                 above the flutes, the shank or the holder goes into the cut; the findings after this one name the moves where \
                 it meets material - use a tool with a longer flute, or cut less deep (this finding alone does not hold the post)"
            ),
            Warning::PlungeTooDeep { at, mm, limit_mm } => write!(
                f,
                "feed plunge at move {at} reaches {mm:.3} mm below the floor that no level above cut, deeper than one \
                 stepdown ({limit_mm:.3} mm) - cut the levels above first, or plunge in pecks of one stepdown (the post is \
                 not held: the risk is the tool load)"
            ),
            Warning::RampTooSteep { at, deg, limit_deg, mm } => write!(
                f,
                "feed move {at} goes down at {deg:.1} deg into stock, {mm:.3} mm under the cutter's flat, steeper than the \
                 tool's maximum ramp angle ({limit_deg:.1} deg) - set the entry's ramp or helix angle to the tool's limit or \
                 less, or clear the stock under the entry first (the post is not held: the risk is the tool)"
            ),
            Warning::EntryNotRecommended { at, entry, inside } => write!(
                f,
                "{}, from move {at} (the post is not held: the cut is verified)",
                super::entry_advice(*entry, *inside)
            ),
            Warning::EntryStandIn { at, entries } => f.write_str(&super::entry_advice::stand_in(*at, *entries)),
            Warning::StandInDive { at, dives } => f.write_str(&super::entry_advice::stand_in_dive(*at, *dives)),
            Warning::CenterCutPlunge { at } => write!(
                f,
                "move {at}: a tool that is not centre-cutting plunges into stock that the cuts before it left standing - \
                 use a ramp or helix entry, or a centre-cutting tool"
            ),
            Warning::PlungeIntoStock { at } => write!(
                f,
                "Pass starts at: the selected Plunge entry plunges into uncut stock where a pass starts in material, \
                 from move {at}: Arc is recommended, because it enters from the air outside the stock where it fits \
                 (the post is not held: the cut is verified)"
            ),
            Warning::EngagementExceeded { at, measured_deg, limit_deg } => write!(
                f,
                "clean-up engagement measured {measured_deg:.1} deg from move {at}, above the {limit_deg:.1} deg limit - \
                 reduce optimal load or increase the engagement limit (the post is not held: the risk is the tool load)"
            ),
            Warning::GrooveThreadPattern { at } => write!(
                f,
                "move {at}: a Groove tool runs a thread pattern (the post is not held: the cut is verified against the groove tool shape)"
            ),
            Warning::RestMaterialLeft { at, area_mm2 } => write!(
                f,
                "rest Adaptive leaves {area_mm2:.2} mm2 of rest material near move {at} where no pass holds the optimal \
                 load: a finishing pass takes it (the post is not held)"
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// #6716: where a law reads the spot and the shortfall, the finding
    /// names them - the point on the standing material, the depth the
    /// flute's reach ends short, and the fix. Where it does not (an axial
    /// law, a cache saved before #6716), the text is the bare one, byte
    /// for byte - the pane's and the post's exact-string pins rest on it.
    #[test]
    fn the_named_finding_names_the_spot_the_cause_and_the_fix() {
        let bare = Warning::ShankHit { at: 1, part: false, point: None, short_mm: 0.0 }.to_string();
        assert_eq!(bare, "shank/holder at move 1 collides with the uncut stock");
        let bare_part = Warning::ShankHit { at: 1, part: true, point: None, short_mm: 0.0 }.to_string();
        assert_eq!(bare_part, "shank/holder at move 1 collides with the part or an island");
        let named = Warning::ShankHit { at: 4, part: false, point: Some([1.0, 2.0, 3.0]), short_mm: 0.132 }.to_string();
        assert!(named.contains("at X1.000 Y2.000 Z3.000"), "{named}");
        assert!(named.contains("0.132 mm short of the standing stock"), "{named}");
        assert!(named.contains("rough it below flute reach first, or use a tool with a longer flute"), "{named}");
        let on_part = Warning::ShankHit { at: 4, part: true, point: Some([0.0, 0.0, 0.0]), short_mm: 2.5 }.to_string();
        assert!(on_part.contains("part or an island"), "{on_part}");
        assert!(on_part.contains("2.500 mm short of the part"), "{on_part}");
        assert!(on_part.contains("use a tool with a longer flute, or cut less deep"), "{on_part}");
    }
}
