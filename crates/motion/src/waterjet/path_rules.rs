//! The path rules of the waterjet and laser profiles (#5052): the door
//! that admits the rule set of `crate::sheet::rules` on a cut with no
//! torch height control. `super::emit` lays the admitted feed factors
//! on the jet's (or beam's) lit pieces.
//!
//! Provenance: see `crate::sheet::rules` (LinuxCNC Plasma Primer,
//! SheetCam's manual, behaviour only); a jet and a beam slow at sharp
//! corners and at the cut end as a torch does, but have no THC. Our own
//! code.

use crate::machining2d::GenError;
use crate::sheet::rules::PathRules;
use crate::sheet::Voice;

/// The door of the rules on a cut that has no THC and no signal record:
/// the numbers by name (the shared door), then every THC lock, every
/// named signal, and any rule under control compensation (G41/G42) -
/// each refused by name, never dropped.
pub fn rules_door(r: &PathRules, v: Voice, control_comp: bool) -> Result<(), GenError> {
    r.door(v)?;
    let bad = |w: String| Err(v.invalid(format!("path rules: {w}")));
    let no_thc = |rule: &str| {
        bad(format!(
            "the {rule} locks the THC, but the {} has no torch height control - clear the THC lock",
            v.tool
        ))
    };
    if r.small_hole_thc_lock {
        return no_thc("small-hole rule");
    }
    if r.corner.as_ref().is_some_and(|c| c.thc_lock) {
        return no_thc("corner rule");
    }
    // #5053: the corner dwell reaches only the plasma's record; the
    // jet's (or beam's) cut has none, so it is refused, never dropped.
    if r.corner.as_ref().is_some_and(|c| c.dwell.is_some()) {
        return bad(format!(
            "the corner rule dwells at each corner, but the {} path carries no dwell record - clear the corner dwell",
            v.short
        ));
    }
    if r.cut_end.as_ref().is_some_and(|c| c.thc_lock) {
        return no_thc("cut end rule");
    }
    if r.lead_in.as_ref().is_some_and(|c| c.thc_lock) {
        return no_thc("lead-in rule");
    }
    for (i, a) in r.actions.iter().enumerate() {
        let n = i + 1;
        if a.thc_lock {
            return no_thc(&format!("action point A{n}"));
        }
        if let Some(s) = &a.signal {
            return bad(format!(
                "action point A{n} asks for signal {s}, but the {} path carries no signal record yet - clear the signal",
                v.short
            ));
        }
    }
    if control_comp && !r.is_empty() {
        return bad(
            "the rules and action points need the computer's kerf offset - under control compensation (G41/G42) the post writes the part contour, so the slowed stretches would not reach the program; compensate in the computer or clear the rules".into(),
        );
    }
    Ok(())
}
