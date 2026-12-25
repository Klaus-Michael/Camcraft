//! Clean-room thread profile and tolerance-class formulas.
//!
//! Provenance:
//! - ISO 68-1: basic 60-degree profile (`H = P / (2 * tan(alpha / 2))`).
//! - ISO 724: basic dimensions (`D2 = D - 3/4 H`, `D1 = D - 5/4 H`).
//! - ISO 965-1: metric tolerance classes `6g` (external) and `6H` (internal):
//!   `es_g = -(15 + 11 P)` um, `Td(6) = 180 P^(2/3) - 3.15 / sqrt(P)` um,
//!   `Td2(6) = 90 P^0.4 D^0.1` um, `TD2(6) = 1.32 Td2(6)`,
//!   `TD1(6) = 433 P - 190 P^1.22` um (`P <= 0.8`) or `230 P^0.7` um (`P >= 1.0`).
//! - ASME B1.1: Unified inch screw thread tolerance classes `2A` (external)
//!   and `2B` (internal): `Td2(2A) = 0.0015 D^(1/3) + 0.0015 sqrt(LE) + 0.015 P^(2/3)`,
//!   `es_2A = 0.300 Td2(2A)`, `Td(2A) = 0.060 P^(2/3)`, `TD2(2B) = 1.300 Td2(2A)`,
//!   and `TD1(2B)` per Section 5.8.2.
//!
//! No vendor or third-party CAM table was consulted.

use super::{ThreadLimits, ThreadSeries, ThreadSide};

/// Millimeters per international inch (exact definition).
pub const MM_PER_INCH: f64 = 25.4;

/// Fundamental triangle height `H` for pitch `pitch_mm` and included flank
/// angle `form_angle_deg` (ISO 68-1 / ASME B1.1: at 60 deg, `H = sqrt(3)/2 * P`).
#[must_use]
pub fn fundamental_height_mm(pitch_mm: f64, form_angle_deg: f64) -> f64 {
    let half_rad = (form_angle_deg * 0.5).to_radians();
    pitch_mm / (2.0 * half_rad.tan())
}

/// Radial thread depth in mm for `pitch_mm`, `side`, and insert included
/// form angle `form_angle_deg` (#893: depth follows the insert form angle).
///
/// - External: `17/24 * H` (ISO 965-1 / ASME B1.1 design root `H/6` truncation,
///   equals `0.613435 * P` at 60 deg).
/// - Internal: `5/8 * H` (ISO 724 / ASME B1.1 basic minor flat `H/4`,
///   equals `0.541266 * P` at 60 deg).
#[must_use]
pub fn thread_depth_mm(pitch_mm: f64, side: ThreadSide, form_angle_deg: f64) -> f64 {
    let h = fundamental_height_mm(pitch_mm, form_angle_deg);
    match side {
        ThreadSide::External => (17.0 / 24.0) * h,
        ThreadSide::Internal => (5.0 / 8.0) * h,
    }
}

/// ISO 965-1 tolerance class limits (`6g` external, `6H` internal) in mm.
#[must_use]
pub fn iso_limits(basic_major_mm: f64, pitch_mm: f64, side: ThreadSide) -> ThreadLimits {
    let h = fundamental_height_mm(pitch_mm, 60.0);
    let basic_pitch = basic_major_mm - 0.75 * h;
    let td2_mm = (90.0 * pitch_mm.powf(0.4) * basic_major_mm.powf(0.1)) / 1000.0;

    match side {
        ThreadSide::External => {
            let es_mm = (15.0 + 11.0 * pitch_mm) / 1000.0;
            let td_mm = (180.0 * pitch_mm.powf(2.0 / 3.0) - 3.15 / pitch_mm.sqrt()).max(0.0) / 1000.0;
            let major_max = basic_major_mm - es_mm;
            let major_min = (major_max - td_mm).max(0.0);
            let pitch_max = basic_pitch - es_mm;
            let pitch_min = (pitch_max - td2_mm).max(0.0);
            // ISO 965-1 external design minor diameter:
            // d3_max = d2_max - 2/3 H = basic_major - es - 17/12 H
            // d3_min = d2_min - (H - 0.25 * P)  (minimum root radius 0.125 P)
            let minor_max = (pitch_max - (2.0 / 3.0) * h).max(0.0);
            let minor_min = (pitch_min - (h - 0.25 * pitch_mm)).max(0.0);
            ThreadLimits {
                class: "6g",
                major_min_mm: major_min,
                major_max_mm: major_max,
                pitch_min_mm: pitch_min,
                pitch_max_mm: pitch_max,
                minor_min_mm: minor_min,
                minor_max_mm: minor_max,
            }
        }
        ThreadSide::Internal => {
            let td2_int_mm = 1.32 * td2_mm;
            let td1_mm = if pitch_mm <= 0.8 {
                (433.0 * pitch_mm - 190.0 * pitch_mm.powf(1.22)).max(0.0) / 1000.0
            } else {
                (230.0 * pitch_mm.powf(0.7)) / 1000.0
            };
            let minor_min = (basic_major_mm - 1.25 * h).max(0.0);
            let minor_max = minor_min + td1_mm;
            ThreadLimits {
                class: "6H",
                major_min_mm: basic_major_mm,
                major_max_mm: basic_major_mm,
                pitch_min_mm: basic_pitch,
                pitch_max_mm: basic_pitch + td2_int_mm,
                minor_min_mm: minor_min,
                minor_max_mm: minor_max,
            }
        }
    }
}

/// ASME B1.1 tolerance class limits (`2A` external, `2B` internal), returned in mm.
#[must_use]
pub fn unified_limits(
    basic_major_in: f64,
    tpi: f64,
    series: ThreadSeries,
    side: ThreadSide,
) -> ThreadLimits {
    let p_in = 1.0 / tpi;
    let h_in = fundamental_height_mm(p_in, 60.0);
    // Standard length of engagement: 1D for UNC/UNF, 9P for UNEF (ASME B1.1).
    let le_in = match series {
        ThreadSeries::Unef => 9.0 * p_in,
        _ => basic_major_in,
    };
    let td2_2a = 0.0015 * basic_major_in.cbrt()
        + 0.0015 * le_in.sqrt()
        + 0.015 * (p_in * p_in).cbrt();
    let basic_pitch_in = basic_major_in - 0.75 * h_in;

    let to_mm = |v_in: f64| v_in * MM_PER_INCH;

    match side {
        ThreadSide::External => {
            let es_in = 0.300 * td2_2a;
            let td_in = 0.060 * (p_in * p_in).cbrt();
            let major_max = basic_major_in - es_in;
            let major_min = (major_max - td_in).max(0.0);
            let pitch_max = basic_pitch_in - es_in;
            let pitch_min = (pitch_max - td2_2a).max(0.0);
            // ASME B1.1 UNR/UN design minor diameter max: D - 17/12 H - es
            let minor_max = (basic_major_in - (17.0 / 12.0) * h_in - es_in).max(0.0);
            let minor_min = (pitch_min - (h_in - 0.25 * p_in)).max(0.0);
            ThreadLimits {
                class: "2A",
                major_min_mm: to_mm(major_min),
                major_max_mm: to_mm(major_max),
                pitch_min_mm: to_mm(pitch_min),
                pitch_max_mm: to_mm(pitch_max),
                minor_min_mm: to_mm(minor_min),
                minor_max_mm: to_mm(minor_max),
            }
        }
        ThreadSide::Internal => {
            let td2_2b = 1.300 * td2_2a;
            let minor_min = (basic_major_in - 1.25 * h_in).max(0.0);
            let td1_in = if basic_major_in < 0.25 {
                let raw = 0.05 * (p_in * p_in).cbrt() + 0.03 * p_in / basic_major_in - 0.002;
                let lo = 0.25 * p_in - 0.4 * p_in * p_in;
                let hi = 0.394 * p_in;
                raw.clamp(lo, hi)
            } else if tpi >= 4.0 {
                0.25 * p_in - 0.4 * p_in * p_in
            } else {
                0.15 * p_in
            };
            let minor_max = minor_min + td1_in;
            ThreadLimits {
                class: "2B",
                major_min_mm: to_mm(basic_major_in),
                major_max_mm: to_mm(basic_major_in),
                pitch_min_mm: to_mm(basic_pitch_in),
                pitch_max_mm: to_mm(basic_pitch_in + td2_2b),
                minor_min_mm: to_mm(minor_min),
                minor_max_mm: to_mm(minor_max),
            }
        }
    }
}
