//! A wire thread insert declared on a Thread operation (STI): the hole
//! the model draws at the insert's NOMINAL size is the insert's prep
//! bore, and the thread is cut to the larger STI tapped hole the insert
//! screws into.
//!
//! Provenance: our own reading of the STI basic profile - the tapped hole
//! of a helical wire insert is the 60-degree thread of diameter
//! D + 2 x 3/4 H (H = 0.866 x pitch the fundamental triangle), so its
//! basic minor diameter stands 2 x 1/8 H = 0.2165 x pitch past the
//! insert's nominal D - and the ISO 965-1 6H minor-diameter tolerance
//! TD1 (`camcraft_tools::thread_table`) the tap-drill pair already
//! reads. No vendor or insert-maker material consulted.
//!
//! The declaration is a grant, so it is bounded before any verdict reads
//! it ([`ThreadInsert::refusal`]): an internal thread of the 60-degree
//! form, at the insert's own pitch, whose every declared (minor) hole
//! lies in the STI minor band - no smaller than the insert's nominal, no
//! larger than the STI basic minor plus TD1. The verdicts then grant the
//! cut out to the declared major circle round a model wall on the
//! nominal circle and nothing else (`verify::thread_bore`,
//! `thread_rims::major_rims`, `tap_pair`, the program sim's
//! `credit_insert_bores`).

use crate::drilling::Hole;

/// The STI basic minor radius past the insert's nominal radius, per mm
/// of pitch: 1/8 of the fundamental triangle, H / 8 = sqrt(3) / 16.
pub const STI_MINOR_RISE_PER_PITCH: f64 = 0.108_253_175_473_054_83;

/// How far the insert's pitch may stand off the thread's, mm: float
/// noise in a typed number, not a second pitch.
const PITCH_TOL: f64 = 1e-6;

/// The insert a Thread operation's holes are prepared for: its nominal
/// (thread) diameter and pitch, mm - "M3 x 0.5" is `3.0` and `0.5`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ThreadInsert {
    pub nominal_diameter: f64,
    pub pitch: f64,
}

impl ThreadInsert {
    /// The nominal radius the model draws the hole at.
    #[must_use]
    pub fn nominal_radius(&self) -> f64 {
        self.nominal_diameter * 0.5
    }

    /// The largest declared minor radius the STI minor band holds at
    /// this insert's size, or `None` when ISO 965-1 has no TD1 for its
    /// pitch.
    #[must_use]
    pub fn minor_band_top(&self) -> Option<f64> {
        let td1 = camcraft_tools::thread_table::td1_6h(self.pitch).filter(|v| v.is_finite())?;
        Some(self.nominal_radius() + STI_MINOR_RISE_PER_PITCH * self.pitch + 0.5 * td1)
    }

    /// Why this insert cannot be declared on a thread of `pitch` (the
    /// operation's resolved pitch), `form`, internal unless `external`,
    /// over `holes`, by name; `None` when it can.
    #[must_use]
    pub fn refusal(&self, pitch: f64, form: crate::machining2d::ThreadForm, external: bool, holes: &[Hole]) -> Option<String> {
        let (d, p) = (self.nominal_diameter, self.pitch);
        if !(d.is_finite() && d > 0.0 && p.is_finite() && p > 0.0) {
            return Some(format!("the thread insert's nominal diameter {d} mm and pitch {p} mm must both be positive lengths"));
        }
        if external {
            return Some("a thread insert is declared on an internal thread only - an external thread has no insert".into());
        }
        if !form.is_iso60() {
            return Some(format!("a wire thread insert's hole is a 60-degree thread - this mill cuts the {} form", form.name()));
        }
        if (p - pitch).abs() > PITCH_TOL {
            return Some(format!("the thread insert's pitch {p} mm is not the {pitch} mm pitch the thread is cut at"));
        }
        let Some(top) = self.minor_band_top() else {
            return Some(format!("ISO 965-1 has no minor-diameter tolerance for a {p} mm pitch, so the insert's hole has no band to hold"));
        };
        let low = self.nominal_radius();
        holes.iter().find(|h| !(h.radius >= low - 1e-9 && h.radius <= top + 1e-9)).map(|h| {
            format!(
                "the hole at ({}, {}) is declared at minor diameter {:.4} mm - an insert of {d} x {p} needs its STI minor between Ø{:.4} and Ø{:.4} mm",
                h.xy.x + 0.0,
                h.xy.y + 0.0,
                2.0 * h.radius,
                2.0 * low,
                2.0 * top
            )
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geo2d::Point2;
    use crate::machining2d::ThreadForm;

    fn hole(radius: f64) -> Hole {
        Hole { xy: Point2::new(5.0, 5.0), radius, entry_z: 0.0, floor_z: -8.0, through: false, stepped: false }
    }

    /// A synthetic M3 x 0.5 insert.
    const M3: ThreadInsert = ThreadInsert { nominal_diameter: 3.0, pitch: 0.5 };

    #[test]
    fn an_m3_sti_minor_lies_in_the_band() {
        assert_eq!(M3.refusal(0.5, ThreadForm::Iso60, false, &[hole(1.5648)]), None);
        // The band: nominal r 1.5 up to the basic minor 1.5541 + TD1/2
        // (6H at 0.5 pitch: TD1 0.14).
        let top = M3.minor_band_top().expect("TD1 for 0.5");
        assert!((top - (1.5 + 0.054_126_587_736_527_4 + 0.07)).abs() < 1e-9, "{top}");
    }

    #[test]
    fn a_mismatched_or_out_of_band_insert_is_refused_by_name() {
        let pitch = M3.refusal(0.45, ThreadForm::Iso60, false, &[hole(1.5648)]).expect("pitch");
        assert!(pitch.contains("pitch 0.5 mm is not the 0.45 mm"), "{pitch}");
        assert!(M3.refusal(0.5, ThreadForm::Whitworth55, false, &[hole(1.5648)]).is_some());
        assert!(M3.refusal(0.5, ThreadForm::Iso60, true, &[hole(1.5648)]).is_some());
        // A declared minor past the band would grant a cut past the STI hole.
        let wide = M3.refusal(0.5, ThreadForm::Iso60, false, &[hole(1.5648), hole(1.65)]).expect("wide");
        assert!(wide.contains("minor diameter 3.3000 mm"), "{wide}");
        // Under the nominal the hole is not the insert's.
        assert!(M3.refusal(0.5, ThreadForm::Iso60, false, &[hole(1.45)]).is_some());
        for bad in [ThreadInsert { nominal_diameter: 0.0, ..M3 }, ThreadInsert { pitch: f64::NAN, ..M3 }] {
            assert!(bad.refusal(0.5, ThreadForm::Iso60, false, &[hole(1.5648)]).is_some(), "{bad:?}");
        }
    }

    fn thread(insert: Option<ThreadInsert>) -> crate::operation::OpParams {
        crate::operation::OpParams::Thread {
            break_through: None,
            clearance_z: crate::operation::Height::fixed(10.0),
            retract_z: None,
            top_z: crate::operation::Height::fixed(0.0),
            bottom_z: None,
            infeed: 0.1,
            feed: 300.0,
            plunge_feed: 100.0,
            climb: true,
            holes: vec![hole(1.5648)],
            pitch: Some(0.5),
            hand: crate::cl::ThreadHand::Right,
            external: false,
            passes: crate::machining2d::ThreadPasses::default(),
            insert,
            picks: Default::default(),
        }
    }

    #[test]
    fn an_old_thread_without_the_key_reads_and_writes_unchanged() {
        let old = crate::project::params_to_json(&thread(None));
        assert!(old["thread"].get("insert").is_none(), "none declared, none written: {old}");
        assert_eq!(crate::project::params_from_stored_json(&old), Ok(thread(None)));
        let new = crate::project::params_to_json(&thread(Some(M3)));
        assert_eq!(new["thread"]["insert"], serde_json::json!({ "nominal_diameter": 3.0, "pitch": 0.5 }));
        assert_eq!(crate::project::params_from_stored_json(&new), Ok(thread(Some(M3))));
        // A misspelt key is refused, never read as no insert.
        let mut bad = new.clone();
        bad["thread"]["insert"] = serde_json::json!({ "nominal": 3.0, "pitch": 0.5 });
        assert!(crate::project::params_from_stored_json(&bad).is_err());
    }
}
