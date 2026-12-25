//! #3919: the CAT30 holders match the recorded table
//! (docs/decisions/3919-standard-holders-5.md) and draw the flange
//! whole, at the gauge line's standoff.

use super::super::{find, library, Clamp, HolderEntry};
use super::*;
use crate::spun::SpunProfile;

fn entry(name: &str) -> HolderEntry {
    find(name).expect("a library entry")
}

fn close(a: &[(f64, f64)], b: &[(f64, f64)]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(p, q)| (p.0 - q.0).abs() < 1e-9 && (p.1 - q.1).abs() < 1e-9)
}

fn names() -> Vec<String> {
    library().into_iter().filter(|e| e.taper == Some(CAT30) && !matches!(e.clamp, Clamp::DrillChuck { .. })).map(|e| e.name()).collect()
}

/// The dimension table, as recorded (mm): 1.250 in gauge, 1.812 in
/// flange, 0.125 in standoff, 0.750 in to the flange front.
#[test]
fn the_cat30_taper_matches_the_recorded_table() {
    let t = CAT30;
    assert_eq!((t.name, t.gauge_d, t.flange_d, t.standoff, t.flange_t, t.ring), ("CAT30", 31.75, 46.0248, 3.175, 15.875, "flange"));
    assert!((t.gauge_d - 1.250 * 25.4).abs() < 1e-9 && (t.flange_d - 1.812 * 25.4).abs() < 1e-9);
    assert!((t.standoff - 0.125 * 25.4).abs() < 1e-9);
    assert!((t.front_face() - 0.750 * 25.4).abs() < 1e-9, "0.750 in");
}

/// ER16-ER32, then the inch and metric Weldon bores up to 1/2 in and 16
/// mm, each at 60 mm; no shrink-fit chuck and no ER11/ER40/ER50.
#[test]
fn the_cat30_entries_are_listed() {
    let want = [
        "CAT30 ER16",
        "CAT30 ER20",
        "CAT30 ER25",
        "CAT30 ER32",
        "CAT30 Weldon 1/4 in",
        "CAT30 Weldon 3/8 in",
        "CAT30 Weldon 1/2 in",
        "CAT30 Weldon 6 mm",
        "CAT30 Weldon 8 mm",
        "CAT30 Weldon 10 mm",
        "CAT30 Weldon 12 mm",
        "CAT30 Weldon 16 mm",
    ];
    assert_eq!(names(), want.map(String::from));
    assert!(library().iter().filter(|e| e.taper == Some(CAT30) && !matches!(e.clamp, Clamp::DrillChuck { .. })).all(|e| (e.gauge_len - 60.0).abs() < 1e-9));
    assert!(library().iter().filter(|e| e.taper == Some(CAT30)).all(|e| !matches!(e.clamp, Clamp::Shrink { .. })));
    for gone in ["CAT30 ER11", "CAT30 ER40", "CAT30 ER50", "CAT30 Weldon 5/8 in", "CAT30 Weldon 20 mm"] {
        assert!(find(gone).is_err(), "{gone}");
    }
}

/// CAT30 ER20, point by point: nut, body, 45-degree flare to the flange
/// front (19.05 below the gauge line), the Ø46.0248 flange, the 3.175
/// standoff at the 7/24 cone's radius, the gauge line.
#[test]
fn the_cat30_er20_outline_is_the_table() {
    let e = entry("CAT30 ER20");
    let zr: Vec<(f64, f64)> = e.points(0.0, 60.0).expect("draws").iter().map(|p| (p.z, p.r)).collect();
    let (gauge, front, fr, nr) = (60.0, 60.0 - 19.05, 46.0248 / 2.0, 17.5);
    let sr = (31.75 + 3.175 * 7.0 / 24.0) / 2.0;
    let want = [
        (0.0, 0.0),
        (0.0, nr),                   // nut face, Ø35
        (19.5, nr),                  // nut top, 19.5 long
        (front - (fr - nr), nr),     // body up to the flare foot
        (front, fr),                 // the flange front
        (gauge - 3.175, fr),         // 0.625 in thick
        (gauge - 3.175, sr),         // the standoff
        (gauge, sr),
        (gauge, 0.0), // the gauge line
    ];
    assert!(close(&zr, &want), "{zr:?}");
    let s = SpunProfile::new(e.points(0.0, 60.0).expect("draws")).expect("valid");
    assert!((s.max_radius() - fr).abs() < 1e-9);
}

/// CAT30 Weldon 1/2 in: the Ø46.0248 flange from 19.05 to 3.175 below
/// the gauge line.
#[test]
fn the_cat30_weldon_flange_sits_at_the_cat_standoff() {
    let e = entry("CAT30 Weldon 1/2 in");
    let pts: Vec<(f64, f64)> = e.points(0.0, 60.0).expect("draws").iter().map(|p| (p.z, p.r)).collect();
    let fr = 46.0248 / 2.0;
    assert!(pts.iter().any(|p| (p.0 - (60.0 - 19.05)).abs() < 1e-9 && (p.1 - fr).abs() < 1e-9), "{pts:?}");
    assert!(pts.iter().any(|p| (p.0 - (60.0 - 3.175)).abs() < 1e-9 && (p.1 - fr).abs() < 1e-9), "{pts:?}");
}
