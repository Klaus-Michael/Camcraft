//! Standard screw-thread library (#5564): ISO metric coarse/fine
//! (ISO 261 / ISO 724 / ISO 965-1) and Unified UNC, UNF, UNEF (ASME B1.1).
//!
//! Shared pure-Rust catalog (no flecs, no I/O) designed to serve both
//! Lathe Threading (#5564) and future Thread Milling forms (#987).
//! Every row cites its public standard; diameter limits and thread depths
//! are derived directly from the published analytical formulas in
//! ISO 68-1, ISO 724, ISO 965-1 (classes 6g/6H) and ASME B1.1 (classes 2A/2B).
//! No vendor or third-party CAM table was consulted.

#[path = "thread_library_math.rs"]
pub mod math;
#[path = "thread_library_metric.rs"]
mod metric;
#[cfg(test)]
#[path = "thread_library_tests.rs"]
mod tests;
#[path = "thread_library_unified.rs"]
mod unified;

/// Standard thread series supported by the built-in library.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ThreadSeries {
    /// ISO metric coarse pitch series (ISO 261 / ISO 724).
    MetricCoarse,
    /// ISO metric fine pitch series (ISO 261 / ISO 724).
    MetricFine,
    /// Unified National Coarse (ASME B1.1).
    Unc,
    /// Unified National Fine (ASME B1.1).
    Unf,
    /// Unified National Extra Fine (ASME B1.1).
    Unef,
}

impl ThreadSeries {
    /// All standard series in display order.
    pub const ALL: [ThreadSeries; 5] = [
        ThreadSeries::MetricCoarse,
        ThreadSeries::MetricFine,
        ThreadSeries::Unc,
        ThreadSeries::Unf,
        ThreadSeries::Unef,
    ];

    /// Human-readable label for UI pickers.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            ThreadSeries::MetricCoarse => "Metric coarse (ISO)",
            ThreadSeries::MetricFine => "Metric fine (ISO)",
            ThreadSeries::Unc => "UNC (ASME B1.1)",
            ThreadSeries::Unf => "UNF (ASME B1.1)",
            ThreadSeries::Unef => "UNEF (ASME B1.1)",
        }
    }

    /// True for inch-based Unified series whose pitch is stated in TPI.
    #[must_use]
    pub const fn is_unified(self) -> bool {
        matches!(self, ThreadSeries::Unc | ThreadSeries::Unf | ThreadSeries::Unef)
    }
}

/// External (bolt/shaft) or internal (nut/bore) thread.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ThreadSide {
    #[default]
    External,
    Internal,
}

impl ThreadSide {
    /// Stable wire word for serialization and display.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            ThreadSide::External => "external",
            ThreadSide::Internal => "internal",
        }
    }
}

/// One standard thread entry from ISO 261 / ISO 724 or ASME B1.1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ThreadEntry {
    /// Standard designation, e.g. `"M20x2.5"` or `"1/2-13 UNC"`.
    pub designation: &'static str,
    /// Thread series.
    pub series: ThreadSeries,
    /// Basic major diameter in mm (for unified threads, `nominal_in * 25.4`).
    pub basic_major_mm: f64,
    /// Pitch in mm (for unified threads, `25.4 / tpi`).
    pub pitch_mm: f64,
    /// Threads per inch for unified threads (`None` for metric).
    pub tpi: Option<f64>,
    /// Included thread form angle in degrees (60.0 for ISO metric and Unified).
    pub form_angle_deg: f64,
    /// Public standard citation for this row.
    pub standard: &'static str,
}

/// Class diameter limits in mm for a thread entry and side.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ThreadLimits {
    /// Standard tolerance class name (`"6g"`, `"6H"`, `"2A"`, `"2B"`).
    pub class: &'static str,
    /// Minimum major diameter (mm). For internal threads (6H/2B), basic major diameter.
    pub major_min_mm: f64,
    /// Maximum major diameter (mm). For external threads (6g/2A), `D - es`.
    pub major_max_mm: f64,
    /// Minimum pitch diameter (mm).
    pub pitch_min_mm: f64,
    /// Maximum pitch diameter (mm).
    pub pitch_max_mm: f64,
    /// Minimum minor diameter (mm).
    pub minor_min_mm: f64,
    /// Maximum minor diameter (mm).
    pub minor_max_mm: f64,
}

/// Resolved lathe threading values computed from a library entry, side,
/// and insert included angle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ThreadValues {
    pub entry: ThreadEntry,
    pub side: ThreadSide,
    /// Lead pitch in mm.
    pub pitch_mm: f64,
    /// Threads per inch for unified threads (`None` for metric).
    pub tpi: Option<f64>,
    /// Recommended major diameter in mm (class max for external, basic min for internal).
    pub major_diameter_mm: f64,
    /// Recommended minor diameter in mm (design root max for external, basic min for internal).
    pub minor_diameter_mm: f64,
    /// Radial thread depth in mm, respecting the insert's included form angle.
    pub depth_mm: f64,
    /// Full tolerance-class diameter limits.
    pub limits: ThreadLimits,
}

/// Selected library thread stored on a Threading operation.
///
/// Selecting a library thread populates `pitch`, `depth`, `major_diameter`,
/// and `minor_diameter`. The operator may still override any value. The lathe
/// threading kernel cuts `depth` radially at `pitch` from the modeled bar's
/// crest radius; `major_diameter` and `minor_diameter` are stored as editable
/// reference dimensions from the selected standard class.
#[derive(Clone, Debug, PartialEq)]
pub struct ThreadSpec {
    /// Standard designation, e.g. `"M20x2.5"` or `"1/2-13 UNC"`.
    pub designation: String,
    /// External (6g / 2A) or internal (6H / 2B).
    pub side: ThreadSide,
    /// Major diameter in mm (populated from library, editable).
    pub major_diameter: f64,
    /// Minor diameter in mm (populated from library, editable).
    pub minor_diameter: f64,
}

impl ThreadSpec {
    /// True when the stored designation names a library thread and diameters
    /// are finite, positive, and ordered (`minor_diameter < major_diameter`).
    /// A name that the library does not have is refused: the page cannot show
    /// it, and it would read as manual entry.
    #[must_use]
    pub fn is_sane(&self) -> bool {
        self.entry().is_some()
            && self.major_diameter.is_finite()
            && self.minor_diameter.is_finite()
            && self.major_diameter > 0.0
            && self.minor_diameter > 0.0
            && self.minor_diameter < self.major_diameter
    }

    /// Look up the matching standard library entry, if any.
    #[must_use]
    pub fn entry(&self) -> Option<ThreadEntry> {
        find_thread(&self.designation)
    }

    /// True if this spec refers to a Unified (TPI-based) standard thread.
    #[must_use]
    pub fn is_unified(&self) -> bool {
        self.entry().is_some_and(|e| e.series.is_unified())
    }
}

/// All standard thread entries in a given series.
#[must_use]
pub fn threads_in_series(series: ThreadSeries) -> &'static [ThreadEntry] {
    match series {
        ThreadSeries::MetricCoarse => metric::METRIC_COARSE,
        ThreadSeries::MetricFine => metric::METRIC_FINE,
        ThreadSeries::Unc => unified::UNC,
        ThreadSeries::Unf => unified::UNF,
        ThreadSeries::Unef => unified::UNEF,
    }
}

/// Iterate over every thread entry across all standard series.
pub fn all_threads() -> impl Iterator<Item = ThreadEntry> {
    ThreadSeries::ALL
        .into_iter()
        .flat_map(|s| threads_in_series(s).iter().copied())
}

/// Look up a standard thread by designation (case-insensitive, trimmed).
/// Accepts both `"M20x2.5"` and `"M20 x 2.5"`, or `"1/2-13 UNC"`.
#[must_use]
pub fn find_thread(designation: &str) -> Option<ThreadEntry> {
    let needle = normalize_key(designation);
    if needle.is_empty() {
        return None;
    }
    all_threads().find(|e| normalize_key(e.designation) == needle)
}

fn normalize_key(s: &str) -> String {
    s.trim()
        .chars()
        .filter(|c| !c.is_whitespace())
        .map(|c| c.to_ascii_uppercase())
        .collect()
}

/// Compute standard pitch, diameter limits, and radial thread depth for
/// `entry` on `side` using `insert_form_angle_deg` (falling back to the
/// entry's standard `form_angle_deg` when `None` or non-valid).
#[must_use]
pub fn compute_values(
    entry: ThreadEntry,
    side: ThreadSide,
    insert_form_angle_deg: Option<f64>,
) -> ThreadValues {
    let angle = insert_form_angle_deg
        .filter(|a| a.is_finite() && *a > 0.0 && *a < 180.0)
        .unwrap_or(entry.form_angle_deg);
    let limits = match entry.series {
        ThreadSeries::MetricCoarse | ThreadSeries::MetricFine => {
            math::iso_limits(entry.basic_major_mm, entry.pitch_mm, side)
        }
        ThreadSeries::Unc | ThreadSeries::Unf | ThreadSeries::Unef => {
            let tpi = entry.tpi.unwrap_or(25.4 / entry.pitch_mm);
            let major_in = entry.basic_major_mm / 25.4;
            math::unified_limits(major_in, tpi, entry.series, side)
        }
    };
    let (major_diameter_mm, minor_diameter_mm) = match side {
        ThreadSide::External => (limits.major_max_mm, limits.minor_max_mm),
        ThreadSide::Internal => (limits.major_min_mm, limits.minor_min_mm),
    };
    let depth_mm = math::thread_depth_mm(entry.pitch_mm, side, angle);
    ThreadValues {
        entry,
        side,
        pitch_mm: entry.pitch_mm,
        tpi: entry.tpi,
        major_diameter_mm,
        minor_diameter_mm,
        depth_mm,
        limits,
    }
}
