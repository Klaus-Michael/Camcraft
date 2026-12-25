//! The 3D Finish link certification of #5837: the stock ceiling that
//! `finishing3d::certify_links` reads over the simulated prior stock, and
//! the scoped stamp salt that makes the 3D Finish caches read Stale once.
//! Provenance: our own design (verify's prior-grid rapid check, the #3704
//! staleness law); no vendor material.

use std::hash::Hasher;

use super::OpParams;
use super::drill_prior::PriorCell;
use crate::cl::Toolpath;
use crate::finishing3d::{self, Finish3DParams};
use crate::geo2d::{Point2, Region};
use crate::geometry::Triangle;
use crate::stock_sim::{Columns, Dexel};

/// Written into the digest of a 3D Finish operation only: its links,
/// plunges and under-plane retracts read the simulated prior stock (#5837),
/// and a link's steep descents take the plunge feed (#8068).
pub(super) const SALT: &[u8] = b"finish3d-links-retract-5837-descent-feed-8068";

/// The salt, for a 3D Finish operation only.
pub(super) fn write(params: &OpParams, h: &mut std::hash::DefaultHasher) {
    if matches!(params, OpParams::Finish3D { .. }) {
        h.write(SALT);
    }
}

/// The remaining-stock ceiling of one 3D Finish run: the prior grid's
/// columns (none when no prior operation left a grid), the tool radius
/// and the raw stock top.
pub(super) struct LinkCeiling<'a> {
    cols: Option<Columns<'a>>,
    r: f64,
    raw_top_z: f64,
}

impl<'a> LinkCeiling<'a> {
    /// The ceiling reads the SURE grid (#6224), the grid that
    /// `clearance_stock::acquit` judges the rapids on: a centre-sampled
    /// grid hides a ridge narrower than its cell, and a link placed over
    /// it is convicted by the verify law.
    pub(super) fn of(prior: &'a mut PriorCell, r: f64, raw_top_z: f64) -> Self {
        Self::of_grid(prior.sure(), r, raw_top_z)
    }

    fn of_grid(prior: Option<&'a Dexel>, r: f64, raw_top_z: f64) -> Self {
        Self { cols: prior.map(Columns::of_grid), r, raw_top_z }
    }

    /// The rapid ceiling reads the same capsule as the verify's prior-grid
    /// rapid check: the tool radius padded by one cell diagonal (#5873).
    /// A narrower read gives a low link that verify convicts.
    fn cylinder(&self, q: Point2) -> Option<f64> {
        let c = self.cols.as_ref()?;
        crate::verify::prior_surface(c, q, self.r + c.cell() * std::f64::consts::SQRT_2)
    }

    /// The hop ceiling reads every column under the capsule that the tool
    /// sweeps from `a` to `b`, with the same pad and the same grid as the
    /// verify's traverse re-read (review 6289838464): a rib between two
    /// samples of a sampled read gives a low hop that verify convicts. No
    /// grid reads the raw stock top, a capsule over no column (off the
    /// grid) too; an unreadable capsule is no proof (`None`).
    fn swept(&self, a: Point2, b: Point2) -> Option<f64> {
        let Some(c) = self.cols.as_ref() else { return Some(self.raw_top_z) };
        crate::verify::prior_capsule_top(c, (a, b), self.r).map(|z| if z == f64::NEG_INFINITY { self.raw_top_z } else { z })
    }

    fn ball(&self, q: Point2) -> Option<f64> {
        crate::verify::prior_ball_surface(self.cols.as_ref()?, q, self.r)
    }

    /// `path` with its links certified against this ceiling.
    pub(super) fn certify(&self, path: Toolpath, drive: &[Triangle], fp: &Finish3DParams, clip: Option<&Region>) -> Toolpath {
        let (cyl, ball, swept) = (|q| self.cylinder(q), |q| self.ball(q), |a, b| self.swept(a, b));
        let stock = finishing3d::StockCeiling { cylinder_at: &cyl, swept_at: &swept, ball_at: &ball, raw_top_z: self.raw_top_z };
        finishing3d::certify_links(path, drive, fp, &stock, clip, camcraft_motion::approach::DEFAULT_PLUNGE_HEIGHT)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_salt_is_for_3d_finish_only() {
        let digest = |kind: super::super::OpType| {
            let mut h = std::hash::DefaultHasher::new();
            write(&super::super::seed_params(kind.ordinal()), &mut h);
            h.finish()
        };
        let (mut salted, empty) = (std::hash::DefaultHasher::new(), std::hash::DefaultHasher::new().finish());
        salted.write(SALT);
        assert_eq!(digest(super::super::OpType::Finish3D), salted.finish());
        assert_eq!(digest(super::super::OpType::Contour), empty);
        assert_eq!(digest(super::super::OpType::Drill), empty);
    }

    /// #8068 changed the feed of a link's steep descents, so a cache stamped
    /// with the salt of #5837 alone must read Stale.
    #[test]
    fn a_finish_cache_from_before_the_link_descent_feed_reads_stale() {
        let (mut now, mut before) = (std::hash::DefaultHasher::new(), std::hash::DefaultHasher::new());
        write(&super::super::seed_params(super::super::OpType::Finish3D.ordinal()), &mut now);
        before.write(b"finish3d-links-retract-5837");
        assert_ne!(now.finish(), before.finish());
    }

    #[test]
    fn no_prior_grid_reads_no_ceiling() {
        let mut none = PriorCell::of_grids(None, None);
        let ceil = LinkCeiling::of(&mut none, 3.0, 10.0);
        assert_eq!(ceil.cylinder(Point2::new(0.0, 0.0)), None);
        assert_eq!(ceil.ball(Point2::new(0.0, 0.0)), None);
    }

    /// A block topped at 10 on a 0.25 cell, cut down to 2 for every
    /// column whose centre lies at `x < edge` (a slab cut): a step at
    /// `edge`.
    fn step_at(edge: f64) -> Dexel {
        let mut d = Dexel::block(-10.0, -10.0, 10.0, 10.0, 10.0, 0.25).expect("block");
        let x = edge - 20.0;
        d.cut_chord(crate::geometry::Point3::new(x, -100.0, 2.0), crate::geometry::Point3::new(x, 100.0, 2.0), 20.0);
        d
    }

    /// Review 6272103185: the ceiling's disc is the tool radius padded by
    /// one whole cell diagonal (#5873). The first standing column centre
    /// (3.375, 0.125) is 3.275 from `q` - past the bare radius 3 and past
    /// a half-diagonal pad (3.177), inside the full one (3.354).
    #[test]
    fn the_cylinder_reads_a_step_one_cell_diagonal_past_the_radius() {
        let dex = step_at(3.25);
        let ceil = LinkCeiling::of_grid(Some(&dex), 3.0, 10.0);
        let q = Point2::new(0.1, 0.125);
        let cols = Columns::of_grid(&dex);
        assert!(crate::verify::prior_surface(&cols, q, 3.0).is_some_and(|z| z < 2.5), "the bare disc misses the step");
        let top = ceil.cylinder(q);
        assert!(top.is_some_and(|z| z > 9.5), "the padded disc reads the step: {top:?}");
    }

    /// #6224: the ceiling reads the sure grid that the verify law judges
    /// the links on, not the centre grid.
    #[test]
    fn the_ceiling_reads_the_sure_grid() {
        let (air, stock) = (step_at(20.0), step_at(-20.0));
        let mut prior = PriorCell::of_grids(Some(air), Some(stock));
        let top = LinkCeiling::of(&mut prior, 3.0, 10.0).cylinder(Point2::new(0.0, 0.0));
        assert!(top.is_some_and(|z| z > 9.5), "the sure grid's stock stands under the link: {top:?}");
    }

    /// Review 6289838464: a 0.25 grid faced to 8.5 over a flat part at 8,
    /// but for one 0.5 wide rib at 16 centred on `rib`.
    fn rib_at(rib: f64) -> Dexel {
        let mut d = Dexel::block(-205.0, -5.0, 205.0, 5.0, 16.0, 0.25).expect("block");
        let (left, right) = (rib - 0.26, rib + 0.26);
        use crate::geometry::Point3;
        d.cut_chord(Point3::new(left - 300.0, -100.0, 8.5), Point3::new(left - 300.0, 100.0, 8.5), 300.0);
        d.cut_chord(Point3::new(right + 300.0, -100.0, 8.5), Point3::new(right + 300.0, 100.0, 8.5), 300.0);
        d
    }

    /// Review 6289838464 blocker 1: a 400 mm hop of a 2 mm tool over a rib
    /// that stands between two of its ceiling's samples. The certified hop
    /// rides over the rib (or at the clearance plane), and the verify law's
    /// prior-grid traverse re-read acquits every lateral rapid it keeps.
    #[test]
    fn a_long_hop_rides_over_a_rib_between_samples_and_verify_acquits_it() {
        use crate::cl::{Move, MoveKind};
        use crate::finishing3d::{FinishPattern, GapLink};
        use crate::geometry::Point3 as P;
        let mv = |kind, from: (f64, f64), z0, to: (f64, f64), z1| Move {
            rotary: None,
            kind,
            from: P::new(from.0, from.1, z0),
            to: P::new(to.0, to.1, z1),
            feed: (kind != MoveKind::Rapid).then_some(300.0),
            arc: None,
            axis: None,
        };
        let raw = Toolpath {
            moves: vec![
                mv(MoveKind::Rapid, (-201.0, 0.0), 47.0, (-201.0, 0.0), 47.0),
                mv(MoveKind::Plunge, (-201.0, 0.0), 47.0, (-201.0, 0.0), 8.0),
                mv(MoveKind::Feed, (-201.0, 0.0), 8.0, (-200.0, 0.0), 8.0),
                mv(MoveKind::Feed, (-200.0, 0.0), 8.0, (-200.0, 0.0), 47.0),
                mv(MoveKind::Rapid, (-200.0, 0.0), 47.0, (200.0, 0.0), 47.0),
                mv(MoveKind::Plunge, (200.0, 0.0), 47.0, (200.0, 0.0), 8.0),
                mv(MoveKind::Feed, (200.0, 0.0), 8.0, (201.0, 0.0), 8.0),
                mv(MoveKind::Rapid, (201.0, 0.0), 8.0, (201.0, 0.0), 47.0),
            ],
            ..Default::default()
        };
        let fp = Finish3DParams {
            pattern: FinishPattern::Parallel,
            stepover: Some(0.5),
            tool_diameter: 2.0,
            tolerance: 0.1,
            chord_tolerance: None,
            clearance_z: 47.0,
            retract_z: None,
            top_z: 16.0,
            bottom_z: 8.0,
            feed: 1500.0,
            plunge_feed: 300.0,
            climb: true,
            ramp: false,
            min_step: None,
            ramp_angle: 45.0,
            entry_ramp: false,
            steep_stepover: None,
            pencil_reference: None,
            gap_link: GapLink::Jump,
            waterlines: true,
        };
        let (a, b, c, d) = (P::new(-210.0, -6.0, 8.0), P::new(210.0, -6.0, 8.0), P::new(210.0, 6.0, 8.0), P::new(-210.0, 6.0, 8.0));
        let part = vec![Triangle::new(a, b, c), Triangle::new(a, c, d)];
        // X0 is a sample of the old 64-interval ceiling (6.25 mm apart);
        // every other rib position lies between two samples.
        for rib in [0.0, 0.75, 1.5, 2.25, 3.0, 3.75, 4.5, 5.25] {
            let dex = rib_at(rib);
            let out = LinkCeiling::of_grid(Some(&dex), 1.0, 16.0).certify(raw.clone(), &part, &fp, None);
            let lateral = |m: &Move| m.kind == MoveKind::Rapid && (m.to.x - m.from.x).abs() > 1.0;
            let mut warns: Vec<crate::verify::Warning> = (0..out.moves.len())
                .filter(|&at| lateral(&out.moves[at]))
                .map(|at| crate::verify::Warning::RapidInStock { at })
                .collect();
            let tr = crate::verify::Traverse { part: &part, tool_r: 1.0, clearance_z: 47.0, z_tol: 1e-3, excess: 0.0, under_plane: true };
            crate::verify::acquit_traverses_by_prior(&out, crate::verify::Mode::Area, &Columns::of_grid(&dex), &tr, &mut warns);
            assert!(warns.is_empty(), "rib at X{rib}: verify convicts the hop: {warns:?} in {:?}", out.moves);
            for m in out.moves.iter().filter(|m| lateral(m)) {
                assert!(m.to.z > 16.0 || m.to.z >= 47.0, "rib at X{rib}: the hop at Z{} runs through the rib", m.to.z);
            }
        }
    }
}
