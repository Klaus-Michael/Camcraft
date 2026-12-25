//! ASME B1.1 Unified inch screw thread tables (UNC, UNF, UNEF).
//!
//! Clean-room table constructed solely from the public ASME B1.1 standard
//! nominal diameter and TPI series. No third-party CAM table consulted.

use super::math::MM_PER_INCH;
use super::{ThreadEntry, ThreadSeries};

const ASME_STD: &str = "ASME B1.1";

const fn unified(
    designation: &'static str,
    series: ThreadSeries,
    basic_major_in: f64,
    tpi: f64,
) -> ThreadEntry {
    ThreadEntry {
        designation,
        series,
        basic_major_mm: basic_major_in * MM_PER_INCH,
        pitch_mm: MM_PER_INCH / tpi,
        tpi: Some(tpi),
        form_angle_deg: 60.0,
        standard: ASME_STD,
    }
}

/// ASME B1.1 Unified Coarse (UNC) series (#1-64 through 2-4.5).
pub(super) const UNC: &[ThreadEntry] = &[
    unified("#1-64 UNC", ThreadSeries::Unc, 0.073, 64.0),
    unified("#2-56 UNC", ThreadSeries::Unc, 0.086, 56.0),
    unified("#3-48 UNC", ThreadSeries::Unc, 0.099, 48.0),
    unified("#4-40 UNC", ThreadSeries::Unc, 0.112, 40.0),
    unified("#5-40 UNC", ThreadSeries::Unc, 0.125, 40.0),
    unified("#6-32 UNC", ThreadSeries::Unc, 0.138, 32.0),
    unified("#8-32 UNC", ThreadSeries::Unc, 0.164, 32.0),
    unified("#10-24 UNC", ThreadSeries::Unc, 0.190, 24.0),
    unified("#12-24 UNC", ThreadSeries::Unc, 0.216, 24.0),
    unified("1/4-20 UNC", ThreadSeries::Unc, 0.250, 20.0),
    unified("5/16-18 UNC", ThreadSeries::Unc, 0.3125, 18.0),
    unified("3/8-16 UNC", ThreadSeries::Unc, 0.375, 16.0),
    unified("7/16-14 UNC", ThreadSeries::Unc, 0.4375, 14.0),
    unified("1/2-13 UNC", ThreadSeries::Unc, 0.500, 13.0),
    unified("9/16-12 UNC", ThreadSeries::Unc, 0.5625, 12.0),
    unified("5/8-11 UNC", ThreadSeries::Unc, 0.625, 11.0),
    unified("3/4-10 UNC", ThreadSeries::Unc, 0.750, 10.0),
    unified("7/8-9 UNC", ThreadSeries::Unc, 0.875, 9.0),
    unified("1-8 UNC", ThreadSeries::Unc, 1.000, 8.0),
    unified("1-1/8-7 UNC", ThreadSeries::Unc, 1.125, 7.0),
    unified("1-1/4-7 UNC", ThreadSeries::Unc, 1.250, 7.0),
    unified("1-3/8-6 UNC", ThreadSeries::Unc, 1.375, 6.0),
    unified("1-1/2-6 UNC", ThreadSeries::Unc, 1.500, 6.0),
    unified("1-3/4-5 UNC", ThreadSeries::Unc, 1.750, 5.0),
    unified("2-4.5 UNC", ThreadSeries::Unc, 2.000, 4.5),
];

/// ASME B1.1 Unified Fine (UNF) series (#0-80 through 1-1/2-12).
pub(super) const UNF: &[ThreadEntry] = &[
    unified("#0-80 UNF", ThreadSeries::Unf, 0.060, 80.0),
    unified("#1-72 UNF", ThreadSeries::Unf, 0.073, 72.0),
    unified("#2-64 UNF", ThreadSeries::Unf, 0.086, 64.0),
    unified("#3-56 UNF", ThreadSeries::Unf, 0.099, 56.0),
    unified("#4-48 UNF", ThreadSeries::Unf, 0.112, 48.0),
    unified("#5-44 UNF", ThreadSeries::Unf, 0.125, 44.0),
    unified("#6-40 UNF", ThreadSeries::Unf, 0.138, 40.0),
    unified("#8-36 UNF", ThreadSeries::Unf, 0.164, 36.0),
    unified("#10-32 UNF", ThreadSeries::Unf, 0.190, 32.0),
    unified("#12-28 UNF", ThreadSeries::Unf, 0.216, 28.0),
    unified("1/4-28 UNF", ThreadSeries::Unf, 0.250, 28.0),
    unified("5/16-24 UNF", ThreadSeries::Unf, 0.3125, 24.0),
    unified("3/8-24 UNF", ThreadSeries::Unf, 0.375, 24.0),
    unified("7/16-20 UNF", ThreadSeries::Unf, 0.4375, 20.0),
    unified("1/2-20 UNF", ThreadSeries::Unf, 0.500, 20.0),
    unified("9/16-18 UNF", ThreadSeries::Unf, 0.5625, 18.0),
    unified("5/8-18 UNF", ThreadSeries::Unf, 0.625, 18.0),
    unified("3/4-16 UNF", ThreadSeries::Unf, 0.750, 16.0),
    unified("7/8-14 UNF", ThreadSeries::Unf, 0.875, 14.0),
    unified("1-12 UNF", ThreadSeries::Unf, 1.000, 12.0),
    unified("1-1/8-12 UNF", ThreadSeries::Unf, 1.125, 12.0),
    unified("1-1/4-12 UNF", ThreadSeries::Unf, 1.250, 12.0),
    unified("1-3/8-12 UNF", ThreadSeries::Unf, 1.375, 12.0),
    unified("1-1/2-12 UNF", ThreadSeries::Unf, 1.500, 12.0),
];

/// ASME B1.1 Unified Extra Fine (UNEF) series (#12-32 through 1-1/2-18).
pub(super) const UNEF: &[ThreadEntry] = &[
    unified("#12-32 UNEF", ThreadSeries::Unef, 0.216, 32.0),
    unified("1/4-32 UNEF", ThreadSeries::Unef, 0.250, 32.0),
    unified("5/16-32 UNEF", ThreadSeries::Unef, 0.3125, 32.0),
    unified("3/8-32 UNEF", ThreadSeries::Unef, 0.375, 32.0),
    unified("7/16-28 UNEF", ThreadSeries::Unef, 0.4375, 28.0),
    unified("1/2-28 UNEF", ThreadSeries::Unef, 0.500, 28.0),
    unified("9/16-24 UNEF", ThreadSeries::Unef, 0.5625, 24.0),
    unified("5/8-24 UNEF", ThreadSeries::Unef, 0.625, 24.0),
    unified("11/16-24 UNEF", ThreadSeries::Unef, 0.6875, 24.0),
    unified("3/4-20 UNEF", ThreadSeries::Unef, 0.750, 20.0),
    unified("13/16-20 UNEF", ThreadSeries::Unef, 0.8125, 20.0),
    unified("7/8-20 UNEF", ThreadSeries::Unef, 0.875, 20.0),
    unified("15/16-20 UNEF", ThreadSeries::Unef, 0.9375, 20.0),
    unified("1-20 UNEF", ThreadSeries::Unef, 1.000, 20.0),
    unified("1-1/16-18 UNEF", ThreadSeries::Unef, 1.0625, 18.0),
    unified("1-1/8-18 UNEF", ThreadSeries::Unef, 1.125, 18.0),
    unified("1-1/4-18 UNEF", ThreadSeries::Unef, 1.250, 18.0),
    unified("1-3/8-18 UNEF", ThreadSeries::Unef, 1.375, 18.0),
    unified("1-1/2-18 UNEF", ThreadSeries::Unef, 1.500, 18.0),
];
