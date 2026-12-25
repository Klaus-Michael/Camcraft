//! Unit tests for the clean-room thread library (#5564): pins ISO 724 /
//! ISO 965-1 (M20x2.5, M20x1.5) and ASME B1.1 (1/2-13 UNC, 1/2-20 UNF,
//! 1/2-28 UNEF) against published standard values, and verifies table
//! invariants and insert-angle scaling (#893).

use std::collections::HashSet;

use super::math::MM_PER_INCH;
use super::{all_threads, compute_values, find_thread, ThreadSeries, ThreadSide, ThreadSpec};

fn approx(actual: f64, expected: f64, tol: f64, label: &str) {
    assert!(
        (actual - expected).abs() <= tol,
        "{label}: got {actual:.6}, expected {expected:.6} (tol {tol})"
    );
}

#[test]
fn metric_m20x2_5_external_6g_and_internal_6h_match_iso_standards() {
    let entry = find_thread("M20x2.5").expect("M20x2.5 in library");
    assert_eq!(entry.series, ThreadSeries::MetricCoarse);
    assert_eq!(entry.standard, "ISO 261 / ISO 724 / ISO 965-1");
    assert_eq!(entry.tpi, None);

    // External 6g (ISO 965-1):
    // d_max = 19.958, d_min = 19.623 (formula ~19.628 within R40 rounding 0.01)
    // d2_max = 18.334, d3_max = 16.891, radial depth = 17/24 H = 1.5336 mm.
    let ext = compute_values(entry, ThreadSide::External, Some(60.0));
    assert_eq!(ext.limits.class, "6g");
    approx(ext.pitch_mm, 2.5, 1e-9, "M20x2.5 pitch");
    approx(ext.limits.major_max_mm, 19.9575, 0.002, "M20x2.5 6g d_max");
    approx(ext.limits.major_min_mm, 19.623, 0.01, "M20x2.5 6g d_min");
    approx(ext.limits.pitch_max_mm, 18.334, 0.002, "M20x2.5 6g d2_max");
    approx(ext.limits.minor_max_mm, 16.891, 0.002, "M20x2.5 6g d3_max");
    approx(ext.depth_mm, 1.5336, 0.001, "M20x2.5 external depth");

    // Internal 6H (ISO 724 / ISO 965-1):
    // D_min = 20.000, D1_min = 17.294, D1_max = 17.744 (formula ~17.731 within R40),
    // radial depth = 5/8 H = 1.3532 mm.
    let int = compute_values(entry, ThreadSide::Internal, Some(60.0));
    assert_eq!(int.limits.class, "6H");
    approx(int.limits.major_min_mm, 20.0, 1e-9, "M20x2.5 6H D_min");
    approx(int.limits.minor_min_mm, 17.294, 0.002, "M20x2.5 6H D1_min");
    approx(int.limits.minor_max_mm, 17.744, 0.02, "M20x2.5 6H D1_max");
    approx(int.depth_mm, 1.3532, 0.001, "M20x2.5 internal depth");
}

#[test]
fn unified_half_13_unc_external_2a_and_internal_2b_match_asme_b1_1() {
    let entry = find_thread("1/2-13 UNC").expect("1/2-13 UNC in library");
    assert_eq!(entry.series, ThreadSeries::Unc);
    assert_eq!(entry.standard, "ASME B1.1");
    assert_eq!(entry.tpi, Some(13.0));

    // External 2A (ASME B1.1 Table 2, converted to mm):
    // d_max = 0.4985 in (12.6619 mm), d_min = 0.4876 in (12.3850 mm),
    // d2_max = 0.4485 in (11.3919 mm), d2_min = 0.4435 in (11.2649 mm),
    // d3_max = 0.4041 in (10.2641 mm), pitch = 25.4 / 13 = 1.953846 mm,
    // radial depth = 17/24 H = 1.198557 mm.
    let ext = compute_values(entry, ThreadSide::External, Some(60.0));
    assert_eq!(ext.limits.class, "2A");
    approx(ext.pitch_mm, MM_PER_INCH / 13.0, 1e-9, "1/2-13 UNC pitch");
    approx(ext.limits.major_max_mm / MM_PER_INCH, 0.4985, 0.0002, "1/2-13 UNC 2A d_max (in)");
    approx(ext.limits.major_min_mm / MM_PER_INCH, 0.4876, 0.0002, "1/2-13 UNC 2A d_min (in)");
    approx(ext.limits.pitch_max_mm / MM_PER_INCH, 0.4485, 0.0002, "1/2-13 UNC 2A d2_max (in)");
    approx(ext.limits.pitch_min_mm / MM_PER_INCH, 0.4435, 0.0002, "1/2-13 UNC 2A d2_min (in)");
    approx(ext.limits.minor_max_mm / MM_PER_INCH, 0.4041, 0.0002, "1/2-13 UNC 2A d3_max (in)");
    approx(ext.depth_mm, 1.198557, 0.0005, "1/2-13 UNC external depth");

    // Internal 2B (ASME B1.1 Table 2):
    // D_min = 0.5000 in, D1_min = 0.4167 in, D1_max = 0.4336 in,
    // radial depth = 5/8 H = 1.05755 mm.
    let int = compute_values(entry, ThreadSide::Internal, Some(60.0));
    assert_eq!(int.limits.class, "2B");
    approx(int.limits.major_min_mm / MM_PER_INCH, 0.5000, 1e-9, "1/2-13 UNC 2B D_min (in)");
    approx(int.limits.minor_min_mm / MM_PER_INCH, 0.4167, 0.0005, "1/2-13 UNC 2B D1_min (in)");
    approx(int.limits.minor_max_mm / MM_PER_INCH, 0.4336, 0.0005, "1/2-13 UNC 2B D1_max (in)");
    approx(int.depth_mm, 1.05755, 0.0005, "1/2-13 UNC internal depth");
}

#[test]
fn metric_fine_unf_and_unef_entries_resolve_and_respect_insert_angle() {
    let mf = find_thread("m20 x 1.5").expect("case/space-insensitive M20x1.5");
    assert_eq!(mf.series, ThreadSeries::MetricFine);
    approx(mf.pitch_mm, 1.5, 1e-9, "M20x1.5 pitch");

    let unf = find_thread("1/2-20 UNF").expect("1/2-20 UNF");
    assert_eq!(unf.series, ThreadSeries::Unf);
    assert_eq!(unf.tpi, Some(20.0));

    let unef = find_thread("1/2-28 UNEF").expect("1/2-28 UNEF");
    assert_eq!(unef.series, ThreadSeries::Unef);
    assert_eq!(unef.tpi, Some(28.0));

    // #893: depth follows the insert's included angle (sharper 55 deg is deeper than 60 deg).
    let d60 = compute_values(mf, ThreadSide::External, Some(60.0)).depth_mm;
    let d55 = compute_values(mf, ThreadSide::External, Some(55.0)).depth_mm;
    assert!(d55 > d60, "55 deg insert cuts deeper than 60 deg ({d55} vs {d60})");
    let expected_55 = (17.0 / 24.0) * (1.5 / (2.0 * (27.5_f64).to_radians().tan()));
    approx(d55, expected_55, 1e-9, "55 deg insert depth");
}

/// The refusals of `ThreadSpec::is_sane`: a name that the library does not
/// have, and diameters that are not positive, finite and in order.
#[test]
fn a_spec_with_an_unknown_name_or_bad_diameters_is_not_sane() {
    let spec = |designation: &str, major_diameter: f64, minor_diameter: f64| ThreadSpec {
        designation: designation.to_owned(),
        side: ThreadSide::External,
        major_diameter,
        minor_diameter,
    };
    assert!(spec("M20x2.5", 19.958, 16.891).is_sane());
    assert!(spec(" m20 x 2.5 ", 19.958, 16.891).is_sane(), "case and spaces do not matter");
    for name in ["", "   ", "M20x2.7", "1/2-13"] {
        assert!(!spec(name, 19.958, 16.891).is_sane(), "name {name:?}");
    }
    for (major, minor) in [
        (16.0, 16.0),
        (16.0, 20.0),
        (0.0, -1.0),
        (20.0, 0.0),
        (20.0, -1.0),
        (f64::NAN, 16.0),
        (20.0, f64::NAN),
        (f64::INFINITY, 16.0),
    ] {
        assert!(!spec("M20x2.5", major, minor).is_sane(), "major {major}, minor {minor}");
    }
}

#[test]
fn every_library_entry_is_unique_cited_and_geometrically_sane() {
    let mut seen = HashSet::new();
    for entry in all_threads() {
        assert!(
            seen.insert(entry.designation),
            "duplicate designation {}",
            entry.designation
        );
        assert!(!entry.standard.is_empty(), "{} missing standard citation", entry.designation);
        assert!(entry.basic_major_mm > 0.0 && entry.pitch_mm > 0.0);
        assert_eq!(entry.tpi.is_some(), entry.series.is_unified());
        for side in [ThreadSide::External, ThreadSide::Internal] {
            let v = compute_values(entry, side, None);
            assert!(v.depth_mm > 0.0 && v.depth_mm < entry.basic_major_mm * 0.5);
            assert!(v.limits.minor_min_mm > 0.0);
            assert!(v.limits.minor_min_mm <= v.limits.minor_max_mm);
            assert!(v.limits.pitch_min_mm <= v.limits.pitch_max_mm);
            assert!(v.limits.major_min_mm <= v.limits.major_max_mm);
            assert!(v.minor_diameter_mm < v.major_diameter_mm);
            let spec = ThreadSpec {
                designation: entry.designation.to_owned(),
                side,
                major_diameter: v.major_diameter_mm,
                minor_diameter: v.minor_diameter_mm,
            };
            assert!(spec.is_sane(), "{} {side:?} spec must be sane", entry.designation);
        }
    }
}
