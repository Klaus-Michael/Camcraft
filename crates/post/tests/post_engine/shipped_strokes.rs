//! #5817: the shipped machine files that state a slide `stroke`. Each
//! stated stroke is the travel of its axis (`travel` is `-L..L`, the full
//! stroke each way, assets/machines/AGENTS.md; the wire EDM files too,
//! #7293), and the files whose description names a public
//! source for the travel state it on each linear X, Y and Z axis. The
//! files left out are listed with their reason in
//! docs/decisions/5817-machine-strokes.md. The Tormach files state it from
//! their published travel (#7250, docs/decisions/7250-tormach-strokes.md),
//! except the lathes and the plasma table, whose kind no span check reads.
//!
//! Provenance: our own contract over the shipped `.mch` files; the
//! lengths come from the public sources each file's description names.
//! Gate map: covers post::machine (parse_mch, stated_stroke).

use camcraft_post::machine::parse_mch;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// The shipped files that state `stroke` on each linear axis with a travel.
const STATED: &[&str] = &[
    "doosan-dnm-3axis.mch",
    "doosan-dnm.mch",
    "emco-vmc-200.mch",
    "fehlmann-picomax55.mch",
    // #8057: the Haas documents each description names.
    "haas-dt1.mch",
    "haas-mini-mill.mch",
    "haas-vf2-hrt210.mch",
    "haas-vf2.mch",
    "haas-vf2ss.mch",
    "haas-vf2ssyt.mch",
    // #7522: the travels that the game's player stated (docs/decisions/7522-horizontal-ab-mms2.md).
    "horizontal-ab-5axis-g550style.mch",
    "maxicam-s0609.mch",
    "mikron-wf3-dcm-linuxcnc.mch",
    "sodick-alc400g.mch",
    "sodick-aq600l.mch",
    "tormach-1100m-plus.mch",
    "tormach-1100m.mch",
    "tormach-1100mx.mch",
    "tormach-1500mx.mch",
    "tormach-24r.mch",
    "tormach-770m-plus.mch",
    "tormach-770m.mch",
    "tormach-770mx-microarc4-right.mch",
    "tormach-770mx-microarc4.mch",
    "tormach-770mx-ml.mch",
    "tormach-770mx.mch",
    "tormach-pcnc1100-s1.mch",
    "tormach-pcnc1100-s2.mch",
    "tormach-pcnc1100-s3.mch",
    "tormach-pcnc440.mch",
    "tormach-pcnc770-s3.mch",
    "tormach-pcnc770.mch",
    "tormach-xstech-pro.mch",
    "tormach-xstech.mch",
];

/// The files that state a stroke with no travel, and the strokes by axis:
/// the Agie post refuses a stated X/Y travel, and the AGIE technical data
/// that its description names gives the X/Y stroke lengths.
const STROKE_ONLY: &[(&str, &[(&str, f64)])] = &[("agiecut-classic-2s.mch", &[("X", 350.0), ("Y", 250.0), ("Z", 256.0)])];

/// The sourced files that state no stroke because no span check reads one
/// on their kind (#7250): a lathe's slides are judged for each operation
/// against the travel, and the plasma table check judges no span. Each
/// description names the source of the travel and says why.
const NO_SPAN_CHECK: &[&str] = &[
    "tormach-1300pl.mch",
    "tormach-15l-slant-pro.mch",
    "tormach-15lx-slant-pro.mch",
    "tormach-8l.mch",
];

/// The published X, Y and Z length in inches of each Tormach file in
/// STATED (#7250 review): a travel and stroke edit together must also
/// change this table. Where two Tormach documents disagree, the smaller
/// value is kept (PCNC 1100 Z, xsTECH Pro Y and Z), as each description says.
const TORMACH_INCHES: &[(&str, [f64; 3])] = &[
    ("tormach-1100m-plus.mch", [18.0, 11.0, 16.25]),
    ("tormach-1100m.mch", [18.0, 11.0, 16.25]),
    ("tormach-1100mx.mch", [18.0, 11.0, 16.25]),
    ("tormach-1500mx.mch", [19.7, 13.8, 14.0]),
    ("tormach-24r.mch", [24.75, 55.75, 6.7]),
    ("tormach-770m-plus.mch", [14.0, 7.5, 13.25]),
    ("tormach-770m.mch", [14.0, 7.5, 13.25]),
    ("tormach-770mx-microarc4-right.mch", [14.0, 7.5, 13.25]),
    ("tormach-770mx-microarc4.mch", [14.0, 7.5, 13.25]),
    ("tormach-770mx-ml.mch", [14.0, 7.5, 13.25]),
    ("tormach-770mx.mch", [14.0, 7.5, 13.25]),
    ("tormach-pcnc1100-s1.mch", [18.0, 9.5, 16.25]),
    ("tormach-pcnc1100-s2.mch", [18.0, 9.5, 16.25]),
    ("tormach-pcnc1100-s3.mch", [18.0, 9.5, 16.25]),
    ("tormach-pcnc440.mch", [10.0, 6.25, 10.0]),
    ("tormach-pcnc770-s3.mch", [14.0, 7.5, 13.25]),
    ("tormach-pcnc770.mch", [14.0, 7.5, 13.25]),
    ("tormach-xstech-pro.mch", [10.2, 7.9, 6.3]),
    ("tormach-xstech.mch", [8.6, 6.3, 2.4]),
];

/// The slides that `check_span` judges.
fn is_xyz(name: &str) -> bool {
    matches!(name.to_ascii_uppercase().as_str(), "X" | "Y" | "Z")
}

fn machines_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/machines")
}

fn shipped() -> Vec<(String, String)> {
    let dir = machines_dir();
    let mut out: Vec<(String, String)> = std::fs::read_dir(&dir)
        .unwrap_or_else(|e| panic!("{}: {e}", dir.display()))
        .filter_map(|entry| {
            let path = entry.ok()?.path();
            let name = path.file_name()?.to_str()?.to_owned();
            name.ends_with(".mch").then_some((name, path))
        })
        .map(|(name, path)| {
            let text = std::fs::read_to_string(&path)
                .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
            (name, text)
        })
        .collect();
    out.sort();
    assert!(out.len() > STATED.len(), "no shipped machine files read from {}", dir.display());
    out
}

#[test]
fn each_stated_stroke_is_the_travel_of_its_linear_axis() {
    for (name, text) in shipped() {
        let machine = parse_mch(&text).unwrap_or_else(|e| panic!("{name}: {e}"));
        let stroke_only = STROKE_ONLY.iter().find(|(n, _)| *n == name).map(|(_, s)| *s);
        for axis in &machine.axes {
            let Some(stroke) = axis.stroke else { continue };
            assert!(!axis.rotary, "{name}: rotary axis {} states a stroke", axis.name);
            let Some((min, max)) = axis.travel else {
                let want = stroke_only
                    .and_then(|s| s.iter().find(|(a, _)| a.eq_ignore_ascii_case(&axis.name)))
                    .unwrap_or_else(|| panic!("{name}: axis {} states stroke {stroke} but no travel", axis.name));
                assert!((want.1 - stroke).abs() < 1e-9, "{name}: axis {} stroke {stroke}, the source gives {}", axis.name, want.1);
                continue;
            };
            // #7293: no file is exempt; a centred X/Y band refuses a legal span.
            assert!(
                (max - stroke).abs() < 1e-9 && (min + stroke).abs() < 1e-9,
                "{name}: axis {} stroke {stroke} is not its travel {min}..{max} (-L..L)",
                axis.name
            );
        }
        if let Some(strokes) = stroke_only {
            for (letter, want) in strokes {
                let axis = machine.axes.iter().find(|a| a.name.eq_ignore_ascii_case(letter));
                assert_eq!(axis.and_then(|a| a.stroke), Some(*want), "{name}: axis {letter} must state its stroke");
            }
        }
    }
}

#[test]
fn the_sourced_machine_files_state_a_stroke_on_each_linear_axis() {
    let mut stating = BTreeSet::new();
    for (name, text) in shipped() {
        let machine = parse_mch(&text).unwrap_or_else(|e| panic!("{name}: {e}"));
        let listed = STATED.contains(&name.as_str());
        let linear: Vec<_> = machine
            .axes
            .iter()
            .filter(|a| !a.rotary && a.travel.is_some() && is_xyz(&a.name))
            .collect();
        if listed {
            assert!(!linear.is_empty(), "{name}: no linear axis with a travel");
            for axis in &linear {
                assert!(axis.stroke.is_some(), "{name}: axis {} states no stroke", axis.name);
            }
        }
        if machine.axes.iter().any(|a| a.stroke.is_some()) {
            stating.insert(name);
        }
    }
    let expected: BTreeSet<String> =
        STATED.iter().copied().chain(STROKE_ONLY.iter().map(|(n, _)| *n)).map(str::to_owned).collect();
    assert_eq!(
        stating, expected,
        "the files that state a stroke differ from STATED / STROKE_ONLY; update the list and \
         docs/decisions/5817-machine-strokes.md"
    );
}

#[test]
fn each_tormach_file_states_its_stroke_or_says_why_it_has_none() {
    let shipped = shipped();
    for (name, text) in shipped.iter().filter(|(n, _)| n.starts_with("tormach-")) {
        let stated = STATED.contains(&name.as_str());
        let unjudged = NO_SPAN_CHECK.contains(&name.as_str());
        assert!(stated != unjudged, "{name}: list it in STATED or in NO_SPAN_CHECK, not in both or neither");
        let machine = parse_mch(text).unwrap_or_else(|e| panic!("{name}: {e}"));
        // `parse_mch` keeps no description; these phrases are only in it.
        assert!(
            text.contains("\"description\": ") && (text.contains("from Tormach") || text.contains("from the Tormach")),
            "{name}: the description names no Tormach source for the travel"
        );
        if unjudged {
            assert!(machine.axes.iter().all(|a| a.stroke.is_none()), "{name}: states a stroke that no check reads");
            assert!(text.contains("No stroke is stated"), "{name}: the description does not say why no stroke is stated");
        }
    }
    for name in NO_SPAN_CHECK {
        assert!(shipped.iter().any(|(n, _)| n == name), "{name}: listed in NO_SPAN_CHECK but not shipped");
    }
}

#[test]
fn each_tormach_stroke_is_its_published_length() {
    let shipped = shipped();
    for (name, text) in shipped.iter().filter(|(n, _)| STATED.contains(&n.as_str()) && n.starts_with("tormach-")) {
        let inches = TORMACH_INCHES
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, l)| *l)
            .unwrap_or_else(|| panic!("{name}: no published length in TORMACH_INCHES"));
        let machine = parse_mch(text).unwrap_or_else(|e| panic!("{name}: {e}"));
        for (letter, want_in) in ["X", "Y", "Z"].iter().zip(inches) {
            let axis = machine.axes.iter().find(|a| a.name.eq_ignore_ascii_case(letter));
            let stroke = axis.and_then(|a| a.stroke).unwrap_or_else(|| panic!("{name}: axis {letter} states no stroke"));
            assert!(
                (stroke - want_in * 25.4).abs() < 1e-6,
                "{name}: axis {letter} stroke {stroke} mm, the published length is {want_in} in"
            );
        }
    }
    for (name, _) in TORMACH_INCHES {
        assert!(STATED.contains(name), "{name}: in TORMACH_INCHES but not in STATED");
    }
}
