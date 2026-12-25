//! ISO metric coarse and fine screw thread tables (ISO 261 / ISO 724 / ISO 965-1).
//!
//! Clean-room table constructed solely from the public ISO 261 nominal
//! diameter-pitch combinations. No third-party CAM table consulted.

use super::{ThreadEntry, ThreadSeries};

const ISO_STD: &str = "ISO 261 / ISO 724 / ISO 965-1";

const fn coarse(designation: &'static str, basic_major_mm: f64, pitch_mm: f64) -> ThreadEntry {
    ThreadEntry {
        designation,
        series: ThreadSeries::MetricCoarse,
        basic_major_mm,
        pitch_mm,
        tpi: None,
        form_angle_deg: 60.0,
        standard: ISO_STD,
    }
}

const fn fine(designation: &'static str, basic_major_mm: f64, pitch_mm: f64) -> ThreadEntry {
    ThreadEntry {
        designation,
        series: ThreadSeries::MetricFine,
        basic_major_mm,
        pitch_mm,
        tpi: None,
        form_angle_deg: 60.0,
        standard: ISO_STD,
    }
}

/// ISO 261 / ISO 724 metric coarse pitch series (M1 through M64).
pub(super) const METRIC_COARSE: &[ThreadEntry] = &[
    coarse("M1x0.25", 1.0, 0.25),
    coarse("M1.2x0.25", 1.2, 0.25),
    coarse("M1.4x0.3", 1.4, 0.3),
    coarse("M1.6x0.35", 1.6, 0.35),
    coarse("M2x0.4", 2.0, 0.4),
    coarse("M2.5x0.45", 2.5, 0.45),
    coarse("M3x0.5", 3.0, 0.5),
    coarse("M3.5x0.6", 3.5, 0.6),
    coarse("M4x0.7", 4.0, 0.7),
    coarse("M5x0.8", 5.0, 0.8),
    coarse("M6x1", 6.0, 1.0),
    coarse("M7x1", 7.0, 1.0),
    coarse("M8x1.25", 8.0, 1.25),
    coarse("M10x1.5", 10.0, 1.5),
    coarse("M12x1.75", 12.0, 1.75),
    coarse("M14x2", 14.0, 2.0),
    coarse("M16x2", 16.0, 2.0),
    coarse("M18x2.5", 18.0, 2.5),
    coarse("M20x2.5", 20.0, 2.5),
    coarse("M22x2.5", 22.0, 2.5),
    coarse("M24x3", 24.0, 3.0),
    coarse("M27x3", 27.0, 3.0),
    coarse("M30x3.5", 30.0, 3.5),
    coarse("M33x3.5", 33.0, 3.5),
    coarse("M36x4", 36.0, 4.0),
    coarse("M39x4", 39.0, 4.0),
    coarse("M42x4.5", 42.0, 4.5),
    coarse("M45x4.5", 45.0, 4.5),
    coarse("M48x5", 48.0, 5.0),
    coarse("M52x5", 52.0, 5.0),
    coarse("M56x5.5", 56.0, 5.5),
    coarse("M60x5.5", 60.0, 5.5),
    coarse("M64x6", 64.0, 6.0),
];

/// ISO 261 / ISO 724 metric fine pitch series (M3 through M48).
pub(super) const METRIC_FINE: &[ThreadEntry] = &[
    fine("M3x0.35", 3.0, 0.35),
    fine("M4x0.5", 4.0, 0.5),
    fine("M5x0.5", 5.0, 0.5),
    fine("M6x0.75", 6.0, 0.75),
    fine("M8x0.75", 8.0, 0.75),
    fine("M8x1", 8.0, 1.0),
    fine("M10x0.75", 10.0, 0.75),
    fine("M10x1", 10.0, 1.0),
    fine("M10x1.25", 10.0, 1.25),
    fine("M12x1", 12.0, 1.0),
    fine("M12x1.25", 12.0, 1.25),
    fine("M12x1.5", 12.0, 1.5),
    fine("M14x1.25", 14.0, 1.25),
    fine("M14x1.5", 14.0, 1.5),
    fine("M16x1", 16.0, 1.0),
    fine("M16x1.5", 16.0, 1.5),
    fine("M18x1.5", 18.0, 1.5),
    fine("M18x2", 18.0, 2.0),
    fine("M20x1", 20.0, 1.0),
    fine("M20x1.5", 20.0, 1.5),
    fine("M20x2", 20.0, 2.0),
    fine("M22x1.5", 22.0, 1.5),
    fine("M24x1.5", 24.0, 1.5),
    fine("M24x2", 24.0, 2.0),
    fine("M27x1.5", 27.0, 1.5),
    fine("M27x2", 27.0, 2.0),
    fine("M30x1.5", 30.0, 1.5),
    fine("M30x2", 30.0, 2.0),
    fine("M33x2", 33.0, 2.0),
    fine("M36x1.5", 36.0, 1.5),
    fine("M36x2", 36.0, 2.0),
    fine("M36x3", 36.0, 3.0),
    fine("M42x2", 42.0, 2.0),
    fine("M42x3", 42.0, 3.0),
    fine("M48x2", 48.0, 2.0),
    fine("M48x3", 48.0, 3.0),
];
