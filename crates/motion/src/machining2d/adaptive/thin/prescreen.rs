//! The pre-screen of the thin-wall planner: the polygon calls before the vertex-budget gate.
//!
//! Provenance: our own complexity gate over plain polygon booleans (split from `plan`, #8868).
//!
//! [`prescreen`] gets its regions as [`Counted`] values only. The region inside is private to
//! [`counted`], so a polygon call on such a value counts the points that it reads. Only
//! `into_region` gives the plain region, for the result. A test holds the count to a fixed
//! limit, in place of a wall clock.

use crate::geo2d::Region;
use crate::machining2d::GenError;

pub(super) use counted::Counted;

/// Slices with more part vertices than this decline before feature detection.
pub(super) const MAX_PART_VERTS: usize = 1_200;

/// What the pre-screen says about one slice.
pub(super) enum Prescreen {
    /// No material in reach, or the tool center has no room outside the stock.
    NotApplicable,
    /// Over the vertex budget: the named note.
    Declined(String),
    /// In budget: the material in reach, the part, and the vertex count of the part.
    Fits { mat: Region, part: Region, part_verts: usize },
}

/// Screen one slice before feature detection and rasterization.
pub(super) fn prescreen(center: &Counted, stock: &Counted, r: f64) -> Result<Prescreen, GenError> {
    let reach = center.offset(r)?;
    let mat = reach.intersect(stock)?;
    if mat.is_empty() || center.difference(stock)?.area() <= r * r * 1e-3 {
        return Ok(Prescreen::NotApplicable);
    }

    let part = stock.difference(&reach)?;
    let part_verts = part.verts();
    if part_verts > MAX_PART_VERTS {
        return Ok(Prescreen::Declined(format!(
            "slice exceeds thin-wall vertex budget ({part_verts} part vertices, limit {MAX_PART_VERTS})"
        )));
    }
    Ok(Prescreen::Fits { mat: mat.into_region(), part: part.into_region(), part_verts })
}

/// The points that the pre-screens on this thread have read since it started.
#[cfg(test)]
pub(super) fn points_read() -> usize {
    counted::POINTS_READ.with(std::cell::Cell::get)
}

mod counted {
    use std::borrow::Cow;

    use crate::geo2d::{GeoError, Region};

    #[cfg(test)]
    thread_local! {
        /// Points that the polygon calls of [`Counted`] read on this thread; the tests read it.
        pub(super) static POINTS_READ: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    }

    /// A region whose polygon calls count the points that they read (in tests).
    pub(in super::super) struct Counted<'a>(Cow<'a, Region>);

    impl<'a> Counted<'a> {
        pub(in super::super) fn of(region: &'a Region) -> Self {
            Self(Cow::Borrowed(region))
        }

        pub(super) fn offset(&self, d: f64) -> Result<Counted<'static>, GeoError> {
            self.count_read();
            Ok(Counted(Cow::Owned(self.0.offset(d)?)))
        }

        pub(super) fn intersect(&self, other: &Counted) -> Result<Counted<'static>, GeoError> {
            self.count_read();
            other.count_read();
            Ok(Counted(Cow::Owned(self.0.intersect(&other.0)?)))
        }

        pub(super) fn difference(&self, other: &Counted) -> Result<Counted<'static>, GeoError> {
            self.count_read();
            other.count_read();
            Ok(Counted(Cow::Owned(self.0.difference(&other.0)?)))
        }

        pub(super) fn is_empty(&self) -> bool {
            self.0.is_empty()
        }

        pub(super) fn area(&self) -> f64 {
            self.0.area()
        }

        /// Vertices over all loops.
        pub(super) fn verts(&self) -> usize {
            self.0.loops().iter().map(|l| l.points().len()).sum()
        }

        pub(super) fn into_region(self) -> Region {
            self.0.into_owned()
        }

        #[cfg(test)]
        fn count_read(&self) {
            POINTS_READ.with(|c| c.set(c.get() + self.verts()));
        }

        #[cfg(not(test))]
        fn count_read(&self) {}
    }
}
