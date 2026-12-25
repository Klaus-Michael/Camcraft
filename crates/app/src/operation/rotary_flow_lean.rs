//! Rotary Flow's lean or shift (#7342), judged at generate. The tool
//! lead/lag angles and the lateral shift (#6037) both pose the tool off
//! the radial, and the kernel would stack them: a lead leans it in the
//! plane the part turns in (as the shift does), a lag leans it out of
//! that plane. So an operation states a lean or a shift, never a lean
//! and a shift together; a project that states both is refused by name.
//! The page holds the same rule (`off_tip` in the ui, #8249: one choice).
//!
//! On a machine whose one rotary is a table's (a 4-axis A or B), the
//! only lean the machine makes is a turn about that rotary. The lead is
//! realised as that turn (the kernel's `lean_about_axis`), so it posts.
//! A lag tilts the tool toward the rotary axis, which no turn about it
//! reaches: it is refused here, by name, before a move is planned -
//! never posted as moves the post refuses one by one. A mill-turn whose
//! one rotary is the spindle's C turns the part, and its C stamp
//! (`cl::stamp_c`) holds the live tool on its radial station, so any
//! lead or lag is refused here by name too, not after the whole path is
//! planned with only a move number.
//!
//! Provenance: our own parameter law (the reporter's decision on #7342);
//! no vendor material.

use crate::machine::AxisLimits;
use crate::machining2d::GenError;

/// The refusal of a project that states both a lean and a shift.
pub(crate) const BOTH: &str = "Rotary Flow: lead/side tilt and shift both set; pick one - the program takes a \
     tool lean or a lateral shift, never a lean and a shift together; set the lateral shift to 0, or set \
     the tool lead and side tilt angles to 0";

/// Refuses a lean that the operation or the machine cannot hold, and
/// answers whether the lean turns about the part axis only (a machine
/// with one rotary): `lead`/`lag` in degrees, `shift` in mm, `machine`
/// the mounted machine's model and rotaries (None: nothing to judge).
pub(super) fn gate(lead: f64, lag: f64, shift: f64, machine: Option<&(String, Vec<AxisLimits>)>) -> Result<bool, GenError> {
    if (lead != 0.0 || lag != 0.0) && shift != 0.0 {
        return Err(GenError::Invalid(BOTH.into()));
    }
    let Some((model, [one])) = machine.map(|(m, r)| (m, r.as_slice())) else {
        return Ok(false);
    };
    if (lead != 0.0 || lag != 0.0) && one.name.eq_ignore_ascii_case("C") {
        return Err(GenError::Invalid(format!(
            "Rotary Flow: {model}'s one rotary is the spindle's C, which turns the part; its C stamp holds the \
             live tool on its radial station (no Y offset), and a tool lead or side tilt angle leans the tool off \
             that station; set the lead and the side tilt to 0, or mount a machine with a table rotary (A or B)"
        )));
    }
    if lag != 0.0 {
        return Err(GenError::Invalid(format!(
            "Rotary Flow: {model} has one rotary ({}), and a side tilt angle of {lag:.3} deg tilts the tool \
             across the feed, toward the rotary axis - no turn about the rotary reaches that pose, and its \
             post cannot write it; set the side tilt to 0 (a lead, or a lateral shift, leans the tool about the \
             rotary), or mount a machine with a second rotary",
            one.name
        )));
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rotary(name: &str) -> AxisLimits {
        AxisLimits { name: name.into(), rotary: true, axis: Some([1.0, 0.0, 0.0]), ..AxisLimits::default() }
    }

    fn refusal(r: Result<bool, GenError>) -> String {
        match r {
            Err(GenError::Invalid(m)) => m,
            other => panic!("expected a refusal by name, got {other:?}"),
        }
    }

    #[test]
    fn a_lean_and_a_shift_both_set_are_refused_by_name_on_any_machine() {
        let five = ("5-axis".to_owned(), vec![rotary("A"), rotary("C")]);
        for (lead, lag) in [(5.0, 0.0), (0.0, -3.0), (2.0, 2.0)] {
            for m in [None, Some(&five)] {
                let msg = refusal(gate(lead, lag, 1.0, m));
                assert!(msg.contains("lead/side tilt and shift both set; pick one"), "{msg}");
            }
        }
    }

    #[test]
    fn one_alone_passes_on_a_machine_with_two_rotaries_or_none() {
        let five = ("5-axis".to_owned(), vec![rotary("A"), rotary("C")]);
        for m in [None, Some(&five)] {
            assert!(gate(10.0, 0.0, 0.0, m).is_ok());
            assert!(gate(0.0, 10.0, 0.0, m).is_ok());
            assert!(gate(0.0, 0.0, 1.5, m).is_ok());
            assert!(gate(0.0, 0.0, 0.0, m).is_ok());
        }
    }

    #[test]
    fn a_one_rotary_machine_leans_about_its_rotary_and_refuses_a_lag() {
        let four = ("Tormach 770MX".to_owned(), vec![rotary("A")]);
        assert_eq!(gate(10.0, 0.0, 0.0, Some(&four)).ok(), Some(true), "the lead turns about A");
        assert_eq!(gate(0.0, 0.0, 1.0, Some(&four)).ok(), Some(true));
        for (lead, lag) in [(0.0, 4.0), (5.0, 4.0)] {
            let msg = refusal(gate(lead, lag, 0.0, Some(&four)));
            assert!(msg.contains("Tormach 770MX has one rotary (A)") && msg.contains("side tilt angle of 4.000"), "{msg}");
        }
        let five = ("5-axis".to_owned(), vec![rotary("A"), rotary("C")]);
        assert_eq!(gate(10.0, 4.0, 0.0, Some(&five)).ok(), Some(false), "the free lean");
    }

    #[test]
    fn a_spindle_c_alone_refuses_any_lean_by_name() {
        let turn = ("Mill-turn".to_owned(), vec![rotary("C")]);
        for (lead, lag) in [(10.0, 0.0), (0.0, 4.0), (-2.0, 1.0)] {
            let msg = refusal(gate(lead, lag, 0.0, Some(&turn)));
            assert!(msg.contains("Mill-turn's one rotary is the spindle's C") && msg.contains("its C stamp holds the live tool on its radial station"), "{msg}");
        }
        assert_eq!(gate(0.0, 0.0, 0.0, Some(&turn)).ok(), Some(true), "no lean: nothing to refuse");
    }
}
