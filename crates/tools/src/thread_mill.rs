//! Thread mills (#894): what the single-form and multi-form cutter records mean, their sanity law and the pitch door a thread-milling operation asks.
//!
//! Provenance: the ISO general-purpose metric thread profile (ISO 68-1
//! basic profile; ISO 724 basic dimensions: internal thread depth
//! 5/8 H = 0.5413 x pitch; ISO 965-1 / DIN 13 external design root:
//! 17/24 H = 0.6134 x pitch, H = 0.866 x pitch) and the thread-milling
//! chapters of public machine-tool handbooks (Machinery's Handbook,
//! "Thread milling"; Smid, "CNC Programming Handbook", helical milling):
//! a multi-form cutter carries rows of teeth at one pitch and finishes
//! the thread in one helical revolution, a single-form cutter carries one
//! row and rides one turn per thread, so it cuts a range of pitches. No
//! vendor catalog or CAM product material consulted. The forms beside
//! the ISO one, and their depth laws, are in [`crate::thread_form`] (#987).
//!
//! Pure module: no flecs, no I/O. A thread mill is a [`Tool`] of kind
//! [`ToolKind::ThreadMill`] (multi-form) or [`ToolKind::ThreadMillSingle`]
//! reading `diameter` (across the tooth crests), `tip_angle` (the form's
//! included flank angle), `thread_form` (the profile the teeth are
//! ground to), `pitch` (the multi-form's one pitch, the
//! single-form's coarsest), `pitch_min` (the single-form's finest),
//! `flute_len` (the cutting length: rows x pitch on a multi-form, the
//! tooth's height on a single-form) and `flutes` (cutting edges around).
//! A neck rides the drawn cutter outline ([`crate::cutter_profile`]).

pub use crate::thread_form::ThreadForm;
use crate::tools::{Tool, ToolKind};

/// Radial depth of an internal ISO metric / unified thread per mm of
/// pitch: minor cylinder to major, 5/8 H (ISO 724).
pub const INTERNAL_DEPTH_PER_PITCH: f64 = 0.5413;

/// Radial depth of an external ISO metric thread per mm of pitch: major
/// cylinder to the design root, 17/24 H (ISO 965-1, DIN 13). It is also
/// the tooth height a thread mill must carry to cut either thread.
pub const EXTERNAL_DEPTH_PER_PITCH: f64 = 0.6134;

/// The form angle of the default form: the 60-degree included angle of
/// ISO metric and unified threads ([`ThreadForm::Iso60`]).
pub const FORM_ANGLE: f64 = 60.0;

/// Agreement slack between a stated pitch and a tool's, mm: a typed
/// value, not float dust.
const PITCH_AGREE: f64 = 1e-6;

/// Is `kind` one of the two thread-mill kinds?
#[must_use]
pub fn is_thread_mill(kind: ToolKind) -> bool {
    matches!(kind, ToolKind::ThreadMill | ToolKind::ThreadMillSingle)
}

/// The kind-scoped half of [`Tool::is_sane`] for a thread mill: a
/// positive pitch (a real range on a single-form), a form angle that is
/// a V, a core left under the teeth at the coarsest pitch, and - on a
/// multi-form - a cutting length holding at least one row.
#[must_use]
pub fn is_sane(t: &Tool) -> bool {
    let form = t.tip_angle > 0.0 && t.tip_angle < 180.0;
    let core = t.diameter * 0.5 > t.thread_form.tooth_height(t.pitch);
    let pitches = match t.kind {
        ToolKind::ThreadMill => t.pitch > 0.0 && t.flute_len >= t.pitch,
        ToolKind::ThreadMillSingle => t.pitch > 0.0 && t.pitch_min > 0.0 && t.pitch_min <= t.pitch,
        _ => return false,
    };
    form && core && pitches
}

/// Rows of teeth along the axis: the cutting length over the pitch on a
/// multi-form (at least one), one on a single-form and on anything else.
#[must_use]
pub fn rows(t: &Tool) -> u32 {
    if t.kind != ToolKind::ThreadMill || !(t.pitch > 0.0 && t.flute_len.is_finite()) {
        return 1;
    }
    let n = (t.flute_len / t.pitch + 1e-9).floor();
    if n.is_finite() && n >= 1.0 { n.min(4096.0) as u32 } else { 1 }
}

/// The pitch a thread-milling operation cuts with `t`, or the refusal by
/// name. `stated` is the operation's own pitch: a multi-form mill cuts
/// only its one pitch (unstated reads it), a single-form mill needs the
/// pitch stated and inside its range. #7153: a mill whose pitch is not
/// set (a controller table without a pitch column landed it so) refuses
/// by name and asks for the pitch on the tool - never a silent 0.
pub fn resolve_pitch(t: &Tool, stated: Option<f64>) -> Result<f64, String> {
    if let Some(p) = stated
        && !(p.is_finite() && p > 0.0)
    {
        return Err(format!("the thread pitch must be positive (it states {p} mm)"));
    }
    match t.kind {
        ToolKind::ThreadMill if t.pitch <= 0.0 => Err(
            "a multi-form thread mill states no pitch - set the mill's pitch on the tool, or mount a single-form thread mill and state the thread's pitch on the operation".into(),
        ),
        ToolKind::ThreadMill => match stated {
            None => Ok(t.pitch),
            Some(p) if (p - t.pitch).abs() <= PITCH_AGREE => Ok(t.pitch),
            Some(p) => Err(format!(
                "a multi-form thread mill cuts only its own {} mm pitch - the operation states {p} mm (mount a mill ground to that pitch, or a single-form thread mill)",
                t.pitch
            )),
        },
        ToolKind::ThreadMillSingle if t.pitch <= 0.0 => Err(
            "a single-form thread mill states no pitch - set the mill's pitch and its finest pitch on the tool".into(),
        ),
        ToolKind::ThreadMillSingle => match stated {
            None => Err(format!(
                "a single-form thread mill cuts any pitch from {} to {} mm - state the thread's pitch on the operation",
                t.pitch_min, t.pitch
            )),
            Some(p) if p >= t.pitch_min - PITCH_AGREE && p <= t.pitch + PITCH_AGREE => Ok(p),
            Some(p) => Err(format!(
                "a {p} mm pitch is outside this single-form thread mill's {} to {} mm range",
                t.pitch_min, t.pitch
            )),
        },
        other => Err(format!("a {other} is not a thread mill - mount a thread mill or a single-form thread mill")),
    }
}

/// #3662: a stored single-form record whose file states no finest pitch
/// (the key left out) reads as a range of its one stated pitch.
/// A converter that reads only the tooth knows the pitch the tooth is
/// ground for, not the finest pitch its tip can cut. So the operation
/// cuts that one pitch and refuses every other pitch by name: the reader
/// states the narrowest range, never a wider one. Every other record,
/// and a single-form that states a range, is left as it is. The file
/// readers call it only when the key is absent; a stated 0, and an
/// in-memory edit with no range, stay refused by the sanity law.
pub fn read_unstated_range(t: &mut Tool) {
    if t.kind == ToolKind::ThreadMillSingle && t.pitch_min == 0.0 {
        t.pitch_min = t.pitch;
    }
}

/// The form door (#987): the operation cuts the forms that have a depth
/// law ([`ThreadForm`]), and only with teeth ground to the angle of the
/// form that the record states. A mill ground to another angle (30-degree
/// trapezoidal, 29-degree ACME), and a mill whose angle does not agree
/// with its stated form (a 55-degree record that states no form reads as
/// the ISO form), is refused by name instead of cutting a wrong flank or
/// a wrong depth.
#[must_use]
pub fn form_refusal(t: &Tool) -> Option<String> {
    let form = t.thread_form;
    let agrees = |f: ThreadForm| (t.tip_angle - f.angle_deg()).abs() <= 1e-6;
    (!agrees(form)).then(|| {
        let hint = ThreadForm::ALL
            .into_iter()
            .find(|f| agrees(*f))
            .map(|f| format!(" (state the thread form {} on the tool, if it is a {} mill)", f.word(), f.name()))
            .unwrap_or_default();
        format!(
            "thread milling cuts the 60-degree ISO metric / unified form and the 55-degree Whitworth form - this thread mill states the {} form, and its teeth are ground to {} degrees{hint}",
            form.name(),
            t.tip_angle
        )
    })
}

/// The radius a thread mill removes with certainty: its tooth roots,
/// crest radius minus the internal thread depth of its form at its
/// (coarsest) pitch - the reading a tap already has. `None` when no core
/// is left.
#[must_use]
pub fn core_radius(t: &Tool) -> Option<f64> {
    let core = t.diameter * 0.5 - t.thread_form.depth(t.pitch, false);
    (core.is_finite() && core > 0.0).then_some(core)
}

/// A thread mill of crest diameter `d` for the starter numbers tests and
/// the editor's draft use: multi-form at `pitch`, or single-form over
/// `pitch_min..=pitch` when `pitch_min` is positive. Carbide, 3 flutes,
/// a shank of the crest diameter rounded up to a common gauge.
#[must_use]
pub fn thread_mill(d: f64, pitch: f64, pitch_min: f64, cutting_len: f64) -> Tool {
    let single = pitch_min > 0.0;
    Tool {
        kind: if single { ToolKind::ThreadMillSingle } else { ToolKind::ThreadMill },
        diameter: d,
        corner_r: 0.0,
        tip_angle: FORM_ANGLE,
        thread_form: ThreadForm::Iso60,
        pitch,
        pitch_min: if single { pitch_min } else { 0.0 },
        thread_hand: Default::default(),
        cutter_hand: Default::default(),
        nose_radius: 0.0,
        width: 0.0,
        flute_len: cutting_len,
        shank_d: d,
        shank_len: 40.0,
        holder_d: 44.0,
        holder_len: 35.0,
        material_group: "aluminum".into(),
        rpm: 6000.0,
        feed: 300.0,
        tool_material: Some(crate::tools::ToolMaterial::Carbide),
        flutes: Some(3),
        center_cutting: false,
        orientation: None,
        turning: None,
        catalog: crate::catalog_fields::ToolCatalog::default(),
        cutting: Vec::new(),
        outline: Vec::new(),
        tip_form: Default::default(),
        tip_diameter: 0.0,
        form: None,
        indexable: None,
        manual_load: false,
        max_chip_load: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_multi_form_mill_cuts_only_its_own_pitch() {
        let t = thread_mill(8.0, 1.5, 0.0, 12.0);
        assert!(t.is_sane());
        assert_eq!(rows(&t), 8);
        assert_eq!(resolve_pitch(&t, None), Ok(1.5));
        assert_eq!(resolve_pitch(&t, Some(1.5)), Ok(1.5));
        let err = resolve_pitch(&t, Some(1.0)).unwrap_err();
        assert!(err.contains("only its own 1.5 mm pitch") && err.contains("1 mm"), "{err}");
    }

    #[test]
    fn a_single_form_mill_cuts_its_range_and_needs_the_pitch_stated() {
        let t = thread_mill(6.0, 1.5, 0.5, 2.0);
        assert!(t.is_sane());
        assert_eq!(rows(&t), 1);
        assert_eq!(resolve_pitch(&t, Some(0.5)), Ok(0.5));
        assert_eq!(resolve_pitch(&t, Some(1.5)), Ok(1.5));
        assert!(resolve_pitch(&t, None).unwrap_err().contains("state the thread's pitch"));
        let err = resolve_pitch(&t, Some(2.0)).unwrap_err();
        assert!(err.contains("outside") && err.contains("0.5 to 1.5 mm"), "{err}");
        for bad in [0.0, -1.0, f64::NAN] {
            assert!(resolve_pitch(&t, Some(bad)).unwrap_err().contains("must be positive"));
        }
    }

    #[test]
    fn nonsense_thread_mills_are_refused() {
        let multi = thread_mill(8.0, 1.5, 0.0, 12.0);
        assert!(!Tool { pitch: 0.0, ..multi.clone() }.is_sane(), "no pitch");
        assert!(!Tool { tip_angle: 0.0, ..multi.clone() }.is_sane(), "no form");
        assert!(!Tool { flute_len: 1.0, ..multi.clone() }.is_sane(), "not one row of teeth");
        assert!(!Tool { diameter: 1.5, ..multi.clone() }.is_sane(), "teeth deeper than the cutter's radius");
        assert!(!Tool { pitch_min: -0.1, ..multi.clone() }.is_sane());
        let single = thread_mill(6.0, 1.5, 0.5, 2.0);
        assert!(!Tool { pitch_min: 0.0, ..single.clone() }.is_sane(), "a range needs its finest pitch");
        assert!(!Tool { pitch_min: 2.0, ..single }.is_sane(), "finest above coarsest");
        // Another kind never reads as a thread mill.
        let tap = Tool { kind: ToolKind::Tap, ..multi };
        assert!(resolve_pitch(&tap, None).unwrap_err().contains("not a thread mill"));
    }

    #[test]
    fn an_unstated_range_reads_as_the_one_stated_pitch() {
        let mut t = Tool { pitch_min: 0.0, ..thread_mill(6.0, 1.5, 0.5, 2.0) };
        assert!(!t.is_sane(), "in memory, no range is still refused");
        read_unstated_range(&mut t);
        assert_eq!(t.pitch_min, 1.5);
        assert!(t.is_sane());
        assert_eq!(resolve_pitch(&t, Some(1.5)), Ok(1.5));
        assert!(resolve_pitch(&t, Some(1.0)).unwrap_err().contains("outside"), "a finer pitch is refused");
        assert!(resolve_pitch(&t, Some(2.0)).unwrap_err().contains("outside"), "a coarser pitch is refused");
        // A stated range and every other kind stay as they are.
        let mut ranged = thread_mill(6.0, 1.5, 0.5, 2.0);
        read_unstated_range(&mut ranged);
        assert_eq!(ranged.pitch_min, 0.5);
        let mut multi = thread_mill(8.0, 1.5, 0.0, 12.0);
        read_unstated_range(&mut multi);
        assert_eq!(multi.pitch_min, 0.0);
    }

    #[test]
    fn the_form_door_names_another_angle() {
        let t = thread_mill(8.0, 1.5, 0.0, 12.0);
        assert_eq!(form_refusal(&t), None);
        let w = Tool { tip_angle: 55.0, ..t.clone() };
        assert!(w.is_sane(), "a 55-degree mill is a real tool");
        assert!(form_refusal(&w).is_some_and(|m| m.contains("55 degrees")));
        assert!((core_radius(&t).unwrap() - (4.0 - 0.5413 * 1.5)).abs() < 1e-12);
    }

    /// #987: a 55-degree mill that states the Whitworth form passes the
    /// door, and its readings take the BS 84 depth.
    #[test]
    fn whitworth_thread_mill_has_a_supported_form() {
        let w = Tool { tip_angle: 55.0, thread_form: ThreadForm::Whitworth55, ..thread_mill(8.0, 1.5, 0.0, 12.0) };
        assert_eq!(form_refusal(&w), None);
        assert!(w.is_sane());
        assert!((core_radius(&w).unwrap() - (4.0 - 0.640327 * 1.5)).abs() < 1e-12);
        // The tooth is 0.640327 x pitch high: a 1.9 mm mill at 1.5 mm
        // pitch keeps an ISO core (0.9201) and no Whitworth core (0.9605).
        let thin = Tool { diameter: 1.9, ..thread_mill(8.0, 1.5, 0.0, 12.0) };
        assert!(thin.is_sane());
        let thin_w = Tool { tip_angle: 55.0, thread_form: ThreadForm::Whitworth55, ..thin };
        assert!(!thin_w.is_sane(), "the Whitworth tooth leaves no core");
        assert!(thin_w.why_not_sane().is_some_and(|m| m.contains("leaves no core")));
    }

    /// #7153: a mill that a table without a pitch column landed states
    /// no pitch; the operation asks for the pitch on the tool by name,
    /// and never cuts a silent 0. A mill that states its pitch reads as
    /// before.
    #[test]
    fn a_mill_with_no_pitch_set_asks_for_the_pitch_by_name() {
        let multi = thread_mill(8.0, 0.0, 0.0, 12.0);
        let err = resolve_pitch(&multi, None).unwrap_err();
        assert!(err.contains("states no pitch") && err.contains("set the mill's pitch on the tool"), "{err}");
        // A stated pitch on a mill that states none is refused by name too.
        let err = resolve_pitch(&multi, Some(1.5)).unwrap_err();
        assert!(err.contains("states no pitch"), "{err}");
        let single = Tool { pitch: 0.0, pitch_min: 0.0, ..thread_mill(6.0, 1.5, 0.5, 2.0) };
        assert_eq!(single.kind, ToolKind::ThreadMillSingle);
        let err = resolve_pitch(&single, None).unwrap_err();
        assert!(err.contains("states no pitch") && err.contains("finest pitch"), "{err}");
        let err = resolve_pitch(&single, Some(1.5)).unwrap_err();
        assert!(err.contains("states no pitch"), "{err}");
        // A mill that states its pitch reads as before #7153.
        assert_eq!(resolve_pitch(&thread_mill(8.0, 1.5, 0.0, 12.0), None), Ok(1.5));
        assert_eq!(resolve_pitch(&thread_mill(6.0, 1.5, 0.5, 2.0), Some(1.0)), Ok(1.0));
    }

    /// #987: the angle and the stated form must agree, and a form with no
    /// depth law stays refused by name.
    #[test]
    fn a_form_that_the_angle_does_not_agree_with_is_refused_by_name() {
        let iso = thread_mill(8.0, 1.5, 0.0, 12.0);
        // A 60-degree mill that states the Whitworth form.
        let m = form_refusal(&Tool { thread_form: ThreadForm::Whitworth55, ..iso.clone() }).unwrap_or_default();
        assert!(m.contains("states the 55-degree Whitworth form") && m.contains("ground to 60 degrees"), "{m}");
        // A 55-degree record that states no form: refused as before #987,
        // and the message names the form to state.
        let m = form_refusal(&Tool { tip_angle: 55.0, ..iso.clone() }).unwrap_or_default();
        assert!(m.contains("ground to 55 degrees") && m.contains("whitworth55"), "{m}");
        // Trapezoidal (30), ACME (29) and any other angle: no form to state.
        for (angle, form) in [(30.0, ThreadForm::Iso60), (29.0, ThreadForm::Iso60), (30.0, ThreadForm::Whitworth55), (43.6, ThreadForm::Iso60)] {
            let m = form_refusal(&Tool { tip_angle: angle, thread_form: form, ..iso.clone() }).unwrap_or_default();
            assert!(m.contains(&format!("ground to {angle} degrees")), "{angle}: {m}");
            assert!(!m.contains("state the thread form"), "{angle}: {m}");
        }
    }
}
