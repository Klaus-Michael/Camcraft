//! A wire thread insert's prep bore (STI) in the program verdict: the
//! columns between the model's drawn wall and the declared major circle
//! that the thread operation cuts by design.
//!
//! Provenance: our own reading of the STI basic profile (the tapped hole
//! of a helical wire insert is the 60-degree thread of diameter
//! D + 2 x 3/4 H, about 0.65 x pitch past the insert's nominal radius)
//! onto this codebase's own column deviation (`deviate`) and the shared
//! declared-floor walk of [`super::edge_break`]. No vendor material
//! consulted.
//!
//! CAD draws a hole for a wire insert at the insert's NOMINAL size; the
//! thread operation that declares the insert cuts the larger STI hole -
//! its core to the declared minor circle, its teeth to the declared
//! major (the solid law's insert reading, `verify::thread_bore`). So the
//! verdict sees the columns between the drawn wall and the cut wall
//! emptied below the model's top: by the model, a gouge; by the
//! declaration, the hole the insert needs.
//!
//! The law: a convicted column is judged against the bore's own floor -
//! the deepest the thread is cut - instead of the model's top only when
//! ALL hold:
//! - its centre lies in the annulus between the drawn wall (the nominal
//!   radius, less the verdict's tolerance) and the declared major radius;
//! - the model's top there stands no higher than the bore's entry (a
//!   feature over the hole keeps its verdict) and above the bore's floor
//!   (the hole's own floor is never the wall's material);
//! - the bore is sane ([`InsertBore::is_sane`]).
//!
//! Cut down to that floor (within the tolerance) the column is the
//! finished part; cut below it, a gouge charged at its depth under the
//! floor. Nothing else changes: a column outside the annulus, a bore with
//! no declaration, or a lattice that does not match the verdict keeps the
//! model's verdict - stricter, never looser.

use super::deviate::Deviation;
use super::dexel::Dexel;
use super::edge_break::credit_floors;

use crate::geometry::Triangle;

/// One declared insert bore, in the verdict's own frame: the axis at
/// `(x, y)`, the insert's nominal radius the model draws (`nominal`), the
/// declared major radius the thread is cut to (`major`), the entry
/// height (`top`) and the deepest the thread's cutter goes (`floor`: a
/// blind thread's floor, or a through thread's exit less its run-out).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct InsertBore {
    pub x: f64,
    pub y: f64,
    pub nominal: f64,
    pub major: f64,
    pub top: f64,
    pub floor: f64,
}

impl InsertBore {
    /// Finite, a positive nominal inside the major circle, and a floor
    /// under the entry.
    #[must_use]
    pub fn is_sane(&self) -> bool {
        [self.x, self.y, self.nominal, self.major, self.top, self.floor].iter().all(|v| v.is_finite())
            && self.nominal > 0.0
            && self.major > self.nominal
            && self.floor < self.top
    }
}

/// Re-judge `dev`'s gouge columns that stand in a declared insert bore's
/// annulus (module doc) against that bore's floor; returns how many
/// columns changed. `dex` is the verdict's own lattice and `facets` the
/// part it judged; a lattice that does not match `dev` credits nothing.
pub fn credit_insert_bores(dev: &mut Deviation, dex: &Dexel, facets: &[Triangle], bores: &[InsertBore]) -> usize {
    let bores: Vec<&InsertBore> = bores.iter().filter(|b| b.is_sane()).collect();
    if bores.is_empty() {
        return 0;
    }
    credit_floors(dev, dex, facets, |ix, iy, p, tol| {
        let c = dex.center(ix, iy);
        bores
            .iter()
            .filter(|b| {
                let d = (c.x - b.x).hypot(c.y - b.y);
                d >= b.nominal - tol && d <= b.major && p <= b.top + tol && p > b.floor + tol
            })
            .map(|b| b.floor)
            .fold(f64::INFINITY, f64::min)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::Point3;
    use crate::stock_sim::deviate;

    /// The plate's top at Z 15 round a hole drawn at the insert's
    /// nominal r 1.5 (96 sides), out to r 6.
    const TOP: f64 = 15.0;
    const NOMINAL: f64 = 1.5;
    /// The declared STI minor and major of a synthetic M3 x 0.5 insert.
    const MINOR: f64 = 1.5648;
    const MAJOR: f64 = 1.8354;
    const FLOOR: f64 = 7.0;
    const TOL: f64 = 0.005;

    fn top_ring(r: f64) -> Vec<Triangle> {
        let n = 96;
        let at = |rr: f64, k: usize| {
            let t = std::f64::consts::TAU * (k % n) as f64 / n as f64;
            Point3::new(rr * t.cos(), rr * t.sin(), TOP)
        };
        let mut f = Vec::new();
        for k in 0..n {
            f.push(Triangle::new(at(r, k), at(6.0, k), at(6.0, k + 1)));
            f.push(Triangle::new(at(r, k), at(6.0, k + 1), at(r, k + 1)));
        }
        f
    }

    /// The lattice after a flat core of the thread mill orbits the axis
    /// out to `reach`, from the top down to `low`.
    fn cut(reach: f64, low: f64) -> Dexel {
        let mut d = Dexel::block(-3.0, -3.0, 3.0, 3.0, TOP, 0.01).expect("lattice");
        let core = 0.6;
        let rho = reach - core;
        let n = 180;
        for k in 0..n {
            let (a, b) = (std::f64::consts::TAU * k as f64 / n as f64, std::f64::consts::TAU * (k + 1) as f64 / n as f64);
            // The chord's middle dips inside the circle; push it out so
            // the swept disc still reaches `reach` everywhere.
            let r = rho / (std::f64::consts::PI / n as f64).cos();
            d.cut_chord(Point3::new(r * a.cos(), r * a.sin(), low), Point3::new(r * b.cos(), r * b.sin(), low), core);
        }
        d
    }

    fn bore() -> InsertBore {
        InsertBore { x: 0.0, y: 0.0, nominal: NOMINAL, major: MAJOR, top: TOP, floor: FLOOR }
    }

    fn judged(dex: &Dexel, bores: &[InsertBore]) -> (usize, Deviation) {
        let facets = top_ring(NOMINAL);
        let mut dev = deviate(dex, &facets, TOL).expect("verdict");
        let before = dev.gouge_cells;
        credit_insert_bores(&mut dev, dex, &facets, bores);
        (before, dev)
    }

    #[test]
    fn the_sti_cut_round_a_nominal_wall_is_the_declared_hole() {
        let (before, dev) = judged(&cut(MINOR, FLOOR), &[bore()]);
        assert!(before > 0, "the fixture convicts the cut without the declaration");
        assert_eq!(dev.gouge_cells, 0, "{dev:?}");
        assert!(dev.max_gouge_at.is_none() && dev.gouge_volume.abs() < 1e-12);
    }

    #[test]
    fn without_a_declaration_the_cut_still_gouges() {
        let (before, dev) = judged(&cut(MINOR, FLOOR), &[]);
        assert!(before > 0);
        assert_eq!(dev.gouge_cells, before);
    }

    #[test]
    fn a_cut_past_the_declared_major_or_under_the_floor_still_gouges() {
        // Past the major: the columns outside it keep the model's verdict.
        let (_, dev) = judged(&cut(MAJOR + 0.2, FLOOR), &[bore()]);
        let at = dev.max_gouge_at.expect("located");
        assert!(at.x.hypot(at.y) > MAJOR, "{at:?}");
        // Under the floor: charged at its depth under the floor.
        let (_, dev) = judged(&cut(MINOR, FLOOR - 1.0), &[bore()]);
        assert!(dev.gouge_cells > 0 && (dev.max_gouge - 1.0).abs() < 1e-6, "{dev:?}");
    }

    #[test]
    fn a_bore_off_the_axis_or_insane_credits_nothing() {
        let dex = cut(MINOR, FLOOR);
        let (before, dev) = judged(&dex, &[InsertBore { x: 1.0, ..bore() }]);
        assert!(dev.gouge_cells > 0 && dev.gouge_cells <= before);
        for b in [InsertBore { major: NOMINAL, ..bore() }, InsertBore { floor: TOP, ..bore() }, InsertBore { x: f64::NAN, ..bore() }] {
            let (before, dev) = judged(&dex, &[b]);
            assert_eq!(dev.gouge_cells, before, "{b:?}");
        }
    }

    #[test]
    fn a_part_top_above_the_entry_keeps_its_verdict() {
        let (before, dev) = judged(&cut(MINOR, FLOOR), &[InsertBore { top: TOP - 1.0, ..bore() }]);
        assert_eq!(dev.gouge_cells, before);
    }
}
