//! #1186: `Tool::why_not_sane` names the first rule broken, and its
//! verdict is the law's verdict before #1186, byte for byte: the old
//! `is_sane` body is kept here as an oracle and swept against it.
//! Provenance: our own tests over our own law.

use super::*;
use crate::tools::catalog;
use crate::turning_data::TurningData;

/// `TurningData::is_sane` before #1186, verbatim.
fn old_turning_sane(t: &TurningData) -> bool {
    t.vc.is_finite()
        && t.vc > 0.0
        && t.vc <= MAX_VC
        && t.feed_per_rev.is_finite()
        && t.feed_per_rev > 0.0
        && t.feed_per_rev <= MAX_FEED_PER_REV
        && t.max_rpm.is_none_or(|m| m.is_finite() && m > 0.0 && m <= MAX_RPM_CLAMP)
}

/// `Tool::is_sane` before #1186, verbatim (comments dropped).
#[allow(clippy::float_cmp)]
fn old_is_sane(t: &Tool) -> bool {
    let fin = [
        t.diameter,
        t.corner_r,
        t.tip_angle,
        t.pitch,
        t.pitch_min,
        t.nose_radius,
        t.width,
        t.flute_len,
        t.shank_d,
        t.shank_len,
        t.holder_d,
        t.holder_len,
        t.rpm,
        t.feed,
    ]
    .into_iter()
    .all(|v| v.is_finite());
    fin && t.diameter > 0.0
        && t.diameter <= 500.0
        && t.corner_r >= 0.0
        && t.corner_r <= t.diameter * 0.5
        && if t.kind == ToolKind::Drill { t.tip_angle <= 180.0 } else { t.tip_angle < 180.0 }
        && t.pitch >= 0.0
        && t.pitch_min >= 0.0
        && t.nose_radius >= 0.0
        && t.width >= 0.0
        && t.flute_len > 0.0
        && t.shank_d >= 0.0
        && t.shank_len >= 0.0
        && t.holder_d >= 0.0
        && t.holder_len >= 0.0
        && (if matches!(t.kind, ToolKind::Torch | ToolKind::Electrode | ToolKind::Waterjet | ToolKind::Laser | ToolKind::Wire) {
            t.rpm == 0.0
        } else {
            t.rpm > 0.0
        })
        && t.feed > 0.0
        && t.flutes.is_none_or(|z| (1..=32).contains(&z))
        && t.orientation.is_none_or(crate::orientation::is_valid)
        && t.catalog.refusal().is_none()
        && crate::cutting_rows::refusal_for_kind(&t.cutting, t.kind).is_none()
        && t.turning.is_none_or(|d| old_turning_sane(&d) && d.max_rpm.is_none_or(|m| t.rpm <= m))
        && match t.kind {
            ToolKind::Drill => t.tip_angle > 60.0,
            ToolKind::Tap => t.pitch > 0.0,
            ToolKind::Turning => {
                t.nose_radius > 0.0 && t.nose_radius <= t.diameter * 0.5
            }
            // #8424 adds the blade's corner rules (`groove_tests`).
            ToolKind::Groove => {
                t.width > 0.0
                    && t.width < t.diameter
                    && t.corner_r <= 0.5 * t.width
                    && t.corner_r <= 0.5 * t.flute_len
            }
            ToolKind::Thread => {
                t.width > 0.0
                    && t.width < t.diameter
                    && t.tip_angle > 0.0
                    && t.tip_angle < 180.0
            }
            ToolKind::Form => {
                t.width > 0.0
                    && t.width < t.diameter
                    && t.nose_radius > 0.0
                    && t.width <= 2.0 * t.nose_radius
            }
            ToolKind::Taper => t.tip_angle > 0.0,
            ToolKind::Probe => {
                (t.corner_r - t.diameter * 0.5).abs() < 1e-9
                    && t.flute_len >= t.diameter
            }
            ToolKind::Torch => t.corner_r == 0.0,
            ToolKind::Waterjet => crate::waterjet::refusal(t).is_none(),
            ToolKind::Laser => crate::laser::refusal(t).is_none(),
            ToolKind::Wire => crate::wire::refusal(t).is_none(),
            ToolKind::Electrode => crate::electrode::is_sane(t),
            ToolKind::ThreadMill | ToolKind::ThreadMillSingle => crate::thread_mill::is_sane(t),
            ToolKind::TSlot | ToolKind::Keyseat | ToolKind::Dovetail | ToolKind::Lollipop => {
                crate::undercut::refusal(t).is_none()
            }
            _ => true,
        }
}

const KINDS: [ToolKind; 23] = [
    ToolKind::EndMill,
    ToolKind::BallNose,
    ToolKind::BullNose,
    ToolKind::Drill,
    ToolKind::Tap,
    ToolKind::Bore,
    ToolKind::Turning,
    ToolKind::Groove,
    ToolKind::Thread,
    ToolKind::Form,
    ToolKind::Taper,
    ToolKind::Probe,
    ToolKind::Torch,
    ToolKind::Waterjet,
    ToolKind::Wire,
    ToolKind::Electrode,
    ToolKind::ThreadMill,
    ToolKind::ThreadMillSingle,
    ToolKind::TSlot,
    ToolKind::Keyseat,
    ToolKind::Dovetail,
    ToolKind::Lollipop,
    ToolKind::Laser,
];

/// Each kind's place, with no catch-all: a new `ToolKind` does not compile
/// until it gets a slot here, and then `KINDS` must hold it, or the test
/// below fails (#2505).
fn kind_slot(kind: ToolKind) -> usize {
    match kind {
        ToolKind::EndMill => 0,
        ToolKind::BallNose => 1,
        ToolKind::BullNose => 2,
        ToolKind::Drill => 3,
        ToolKind::Tap => 4,
        ToolKind::Bore => 5,
        ToolKind::Turning => 6,
        ToolKind::Groove => 7,
        ToolKind::Thread => 8,
        ToolKind::Form => 9,
        ToolKind::Taper => 10,
        ToolKind::Probe => 11,
        ToolKind::Torch => 12,
        ToolKind::Waterjet => 13,
        ToolKind::Wire => 14,
        ToolKind::Electrode => 15,
        ToolKind::ThreadMill => 16,
        ToolKind::ThreadMillSingle => 17,
        ToolKind::TSlot => 18,
        ToolKind::Keyseat => 19,
        ToolKind::Dovetail => 20,
        ToolKind::Lollipop => 21,
        // #3369: the form mill's law is new (no old verdict to agree
        // with); `form_mill_tests` pins it, so it stays out of KINDS.
        ToolKind::Laser => 22,
        ToolKind::FormMill => 23,
        // #3573: the reamer's and counterbore's laws are new too;
        // `hole_kinds_tests` pins them.
        ToolKind::Reamer => 24,
        ToolKind::Counterbore => 25,
        // #897: the spot drill's and center drill's laws are new too;
        // `spot_kinds_tests` pins them.
        ToolKind::SpotDrill => 26,
        ToolKind::CenterDrill => 27,
    }
}

#[test]
fn the_sweep_list_holds_each_kind_once() {
    let mut seen = [0usize; KINDS.len()];
    for kind in KINDS {
        let slot = kind_slot(kind);
        assert!(slot < seen.len(), "{kind:?} has slot {slot}: add it to KINDS");
        seen[slot] += 1;
    }
    assert!(seen.iter().all(|&n| n == 1), "each kind once in KINDS: {seen:?}");
}

fn agree(t: &Tool, what: &str) {
    let why = t.why_not_sane();
    assert_eq!(why.is_none(), old_is_sane(t), "{what}: {why:?} on {t:?}");
    assert_eq!(t.is_sane(), old_is_sane(t), "{what}");
}

#[test]
fn the_named_law_gives_the_old_verdict_everywhere() {
    let values = [0.0, -1.0, 0.25, 1.0, 3.0, 6.0, 59.0, 61.0, 179.0, 180.0, 501.0, f64::NAN, f64::INFINITY];
    let mut n = 0usize;
    // #3368: a flat or ball tip is new; `taper_tests` pins its rules.
    // #3369: a form mill is new too; `form_mill_tests` pins its rules.
    // #3573: a reamer and a counterbore are new too; `hole_kinds_tests` pins their rules.
    let old = |t: &Tool| t.tip_form.is_sharp() && t.form.is_none() && !crate::hole_kinds::reads_tip_diameter(t.kind);
    for (name, base) in catalog().into_iter().filter(|(_, t)| old(t)) {
        for kind in KINDS {
            let tool = Tool { kind, ..base.clone() };
            agree(&tool, name);
            for &v in &values {
                let fields: [fn(&mut Tool, f64); 14] = [
                    |t, v| t.diameter = v,
                    |t, v| t.corner_r = v,
                    |t, v| t.tip_angle = v,
                    |t, v| t.pitch = v,
                    |t, v| t.pitch_min = v,
                    |t, v| t.nose_radius = v,
                    |t, v| t.width = v,
                    |t, v| t.flute_len = v,
                    |t, v| t.shank_d = v,
                    |t, v| t.shank_len = v,
                    |t, v| t.holder_d = v,
                    |t, v| t.holder_len = v,
                    |t, v| t.rpm = v,
                    |t, v| t.feed = v,
                ];
                for (k, set) in fields.iter().enumerate() {
                    let mut t = tool.clone();
                    set(&mut t, v);
                    agree(&t, &format!("{name} as {kind:?}, field {k} = {v}"));
                    n += 1;
                }
            }
            for flutes in [None, Some(0), Some(1), Some(32), Some(33)] {
                agree(&Tool { flutes, ..tool.clone() }, &format!("{name} flutes {flutes:?}"));
            }
            for orientation in [None, Some(0), Some(1), Some(9), Some(10)] {
                agree(&Tool { orientation, ..tool.clone() }, &format!("{name} orientation {orientation:?}"));
            }
            for (vc, f, m) in [(150.0, 0.2, None), (0.0, 0.2, None), (2001.0, 0.2, None), (150.0, 0.0, None), (150.0, 3.5, None), (150.0, 0.2, Some(0.0)), (150.0, 0.2, Some(1.0)), (150.0, 0.2, Some(1e6)), (f64::NAN, 0.2, None)] {
                let turning = Some(TurningData { vc, feed_per_rev: f, max_rpm: m });
                agree(&Tool { turning, ..tool.clone() }, &format!("{name} turning {vc} {f} {m:?}"));
            }
        }
    }
    assert!(n > 1000, "the sweep ran: {n}");
}

#[test]
fn a_turning_field_is_named() {
    let (_, base) = catalog().into_iter().next().expect("catalog");
    let t = Tool { turning: Some(TurningData { vc: 0.0, feed_per_rev: 0.2, max_rpm: None }), ..base };
    assert_eq!(
        t.why_not_sane().as_deref(),
        Some("turning surface speed 0 m/min is outside 0..2000 m/min (it must be over 0)")
    );
}

#[test]
fn a_milling_field_is_named() {
    let (_, base) = catalog().into_iter().find(|(_, t)| t.kind == ToolKind::EndMill).expect("an end mill");
    let t = Tool { corner_r: base.diameter, ..base.clone() };
    assert_eq!(
        t.why_not_sane(),
        Some(format!("corner radius {} mm is more than half the {} mm diameter", base.diameter, base.diameter))
    );
    let t = Tool { feed: -5.0, ..base };
    assert_eq!(t.why_not_sane().as_deref(), Some("feed -5 mm/min must be over 0"));
}

#[test]
fn the_newer_kinds_are_named() {
    let (_, base) = catalog().into_iter().find(|(_, t)| t.kind == ToolKind::EndMill).expect("an end mill");
    let t = Tool { kind: ToolKind::Electrode, rpm: 1000.0, ..base.clone() };
    assert_eq!(t.why_not_sane().as_deref(), Some("a sinker electrode turns no spindle: its spindle speed must be 0, not 1000 rpm"));
    let t = Tool { kind: ToolKind::ThreadMillSingle, tip_angle: 60.0, pitch: 1.5, pitch_min: 2.0, ..base };
    assert_eq!(
        t.why_not_sane().as_deref(),
        Some("a single-form thread mill's finest pitch 2 mm must be over 0 and at most its 1.5 mm coarsest pitch")
    );
}

#[test]
fn a_bad_wire_is_named() {
    let base = crate::wire::wire_tool(0.25);
    let t = Tool { rpm: 1000.0, ..base.clone() };
    assert_eq!(t.why_not_sane().as_deref(), Some("a wire turns no spindle: its spindle speed must be 0, not 1000 rpm"));
    assert!(!t.is_sane());
    let t = Tool { diameter: 2.0, shank_d: 2.0, ..base.clone() };
    assert_eq!(t.why_not_sane().as_deref(), Some("wire diameter 2 mm is outside [0.02, 1] mm"));
    assert!(!t.is_sane());
    let t = Tool { corner_r: 0.05, ..base };
    assert_eq!(
        t.why_not_sane().as_deref(),
        Some("an EDM wire has no corner radius (it states 0.05) - its diameter is the wire diameter")
    );
    agree(&t, "wire corner");
}

#[test]
fn a_valid_wire_is_accepted() {
    for d in [crate::wire::MIN_WIRE_MM, 0.25, crate::wire::MAX_WIRE_MM] {
        let t = crate::wire::wire_tool(d);
        assert_eq!(t.why_not_sane(), None, "wire {d} mm");
        assert!(t.is_sane());
        agree(&t, "valid wire");
    }
}

/// #3902: a flat-bottom drill carries a 180-degree point; angles over 180
/// and other tool kinds at 180 still refuse by name.
#[test]
fn flat_bottom_drill_180_is_sane_and_other_kinds_stay_under_180() {
    let (_, drill) = catalog().into_iter().find(|(_, t)| t.kind == ToolKind::Drill).expect("a drill");
    let flat = Tool { tip_angle: 180.0, ..drill.clone() };
    assert_eq!(flat.why_not_sane(), None);
    assert!(flat.is_sane());

    for valid in [180.0 - 1e-10, 179.5] {
        let t = Tool { tip_angle: valid, ..drill.clone() };
        assert_eq!(t.why_not_sane(), None, "drill tip_angle={valid} should be sane");
    }

    let eps_over = Tool { tip_angle: 180.0 + 1e-10, ..drill.clone() };
    assert!(eps_over.why_not_sane().is_some(), "180 + 1e-10 must refuse");

    let over = Tool { tip_angle: 180.1, ..drill.clone() };
    assert_eq!(over.why_not_sane().as_deref(), Some("tip angle 180.1 degrees must be at most 180"));
    assert!(!over.is_sane());

    let shallow = Tool { tip_angle: 60.0, ..drill };
    assert_eq!(shallow.why_not_sane().as_deref(), Some("a drill's tip angle 60 degrees must be over 60"));

    for kind in [ToolKind::Taper, ToolKind::EndMill, ToolKind::Thread, ToolKind::ThreadMill, ToolKind::Reamer] {
        let (_, base) = catalog().into_iter().find(|(_, t)| t.kind == ToolKind::EndMill).expect("end mill");
        let bad = Tool { kind, tip_angle: 180.0, ..base };
        assert_eq!(bad.why_not_sane().as_deref(), Some("tip angle 180 degrees must be under 180"), "{kind:?}");
    }
}

/// #3902: `Tool::is_flat_drill` and `is_flat_drill_angle` agree on the 180-degree
/// tolerance band and stay false for non-drills, conical drills, and non-finite angles.
#[test]
fn is_flat_drill_matches_only_drills_within_180_tolerance() {
    let (_, drill) = catalog().into_iter().find(|(_, t)| t.kind == ToolKind::Drill).expect("a drill");
    for angle in [180.0, 180.0 - 1e-10, 180.0 - FLAT_DRILL_ANGLE_TOL, 180.0 + 1e-10] {
        assert!(is_flat_drill_angle(angle), "angle {angle} should be flat");
        assert!(Tool { tip_angle: angle, ..drill.clone() }.is_flat_drill(), "drill at {angle} should be flat");
    }
    for angle in [180.0 - 1e-8, 179.5, 118.0, 0.0, -180.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert!(!is_flat_drill_angle(angle), "angle {angle} should not be flat");
        assert!(!Tool { tip_angle: angle, ..drill.clone() }.is_flat_drill(), "drill at {angle} should not be flat");
    }
    for kind in KINDS {
        if kind == ToolKind::Drill {
            continue;
        }
        let non_drill = Tool { kind, tip_angle: 180.0, ..drill.clone() };
        assert!(!non_drill.is_flat_drill(), "non-drill {kind:?} at 180 must not be flat_drill");
    }
}

/// #7153: a source without a pitch column (the PathPilot table) lands a
/// thread mill with the pitch not set. The pitch-unknown check holds the
/// pitch rules and the project load holds the mill; `why_not_sane` still
/// refuses it by the same word, and every other rule still refuses.
#[test]
fn the_pitch_unknown_check_holds_only_the_not_set_pitch() {
    let (_, base) = catalog().into_iter().find(|(_, t)| t.kind == ToolKind::EndMill).expect("an end mill");
    let mill = Tool { kind: ToolKind::ThreadMillSingle, tip_angle: 60.0, pitch: 0.0, pitch_min: 0.0, ..base };
    // The strict law refuses the not-set pitch, by the same word as before.
    assert_eq!(mill.why_not_sane().as_deref(), Some("a thread mill's pitch 0 mm must be over 0"));
    // The source-aware check holds the pitch rules: the mill passes.
    assert_eq!(mill.why_not_sane_with_the_pitch_unknown(), None);
    // Project load holds it: a held tool loads with a note, and the
    // operation that uses it asks for the pitch (thread_mill pins that).
    assert_eq!(mill.why_not_sane_for_project_load(), None);
    // Every other rule still runs: the form angle refuses first.
    let no_form = Tool { tip_angle: 0.0, ..mill.clone() };
    assert_eq!(
        no_form.why_not_sane_with_the_pitch_unknown().as_deref(),
        Some("a thread mill's form angle 0 degrees must be over 0 and under 180")
    );
    // A mill that states its pitch is checked in full, even under the
    // check: a finest pitch above the coarsest still refuses.
    let bad_range = Tool { pitch: 1.5, pitch_min: 2.0, ..mill };
    assert_eq!(
        bad_range.why_not_sane_with_the_pitch_unknown().as_deref(),
        Some("a single-form thread mill's finest pitch 2 mm must be over 0 and at most its 1.5 mm coarsest pitch")
    );
}
