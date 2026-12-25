//! #6555 (S2): one reader of the stock at the start of an operation for the 2D depth ladders - the carried top (#1559), the lowered top (#5641) and the level read with its named reason - in place of three generator macros; our own design notes, no vendor material consulted.

use super::super::drill_prior::PriorCell;
use super::super::{Loop, Point2, Region, Triangle};
#[cfg(test)]
#[path = "level_stock_tests.rs"]
mod tests;
#[path = "band_read.rs"]
mod band_read;
#[path = "air_pass.rs"]
mod air_pass;
pub use air_pass::AIR_PASS_NOTE;
use crate::cl::{ArcPlane, Move, Toolpath};
use crate::stock_sim::{LevelTop, Unproven};

/// What one generation knows about its stock, read once before the arms.
pub(in crate::operation) struct LevelStock<'a> {
    /// No 3+2 frame stands (a tilted plane's top is not a world-Z height).
    pub upright: bool,
    /// The setup's stock box is known.
    pub boxed: bool,
    /// The setup's stock facets, when declared (or carried).
    pub declared: Option<&'a [Triangle]>,
    /// The part's facets: the stock when none is declared.
    pub part: &'a [Triangle],
    /// The stock is analytic (a box or a carried grid), not a mesh.
    pub analytic: bool,
    /// The operation's Top (local Z).
    pub top: Option<f64>,
    pub tool_r: f64,
    /// Why the program ahead cannot be read, set by the job only when a
    /// cutting operation is ahead ([`Unproven`]).
    pub doubt: Option<Unproven>,
}

impl LevelStock<'_> {
    fn stock(&self) -> &[Triangle] {
        self.declared.unwrap_or(self.part)
    }

    /// #1559: the material standing over `region` above the Top, lowered
    /// by the program ahead (an analytic stock only).
    pub fn carried(&self, region: &Region, prior: &mut PriorCell) -> Option<f64> {
        if !(self.upright && self.boxed) {
            return None;
        }
        super::carried(self.top, region, self.stock(), self.analytic.then_some(prior))
    }

    /// #5641: only a readable prior over the whole cutting region can
    /// lower the stock top that chooses a 2D ladder's first level.
    pub fn remaining(&self, region: &Region, prior: &mut PriorCell) -> Option<f64> {
        if !(self.upright && self.analytic && self.boxed) {
            return None;
        }
        self.declared.and_then(|stock| super::remaining(region, stock, prior))
    }

    /// [`Self::remaining`] for a Face (#8152): a Face of the stock itself
    /// (`of_stock`, no stock declared beside it) reads the part facets,
    /// which are the stock, so it stages from what the program ahead left.
    /// That read is lazy (#6555): the program ahead is swept only where the
    /// Face has a Top Z (`face_top`) and the raw top stands over it, the one
    /// case where the raw top can refuse the first bite.
    pub fn remaining_faced(&self, region: &Region, of_stock: bool, face_top: Option<f64>, prior: &mut PriorCell) -> Option<f64> {
        if !(self.upright && self.analytic && self.boxed) {
            return None;
        }
        match self.declared {
            Some(stock) => super::remaining(region, stock, prior),
            None if of_stock => {
                let raw = super::regional_top(region, self.part)?;
                if face_top.is_none_or(|top| raw <= top + super::Z_TOL) {
                    return Some(raw);
                }
                prior.lowered_top(raw, region)
            }
            None => None,
        }
    }

    /// ...but only where the plain entry (`path`, generated with nothing
    /// carried) really dives into it: a rapid down under the material
    /// the program ahead left under the tool's disc. A finish whose entry
    /// falls through what an earlier op cleared keeps its path byte for
    /// byte; a carried op is generated a second time, by its arm.
    pub fn carry_need(&self, region: &Region, path: &Toolpath, prior: &mut PriorCell) -> Option<f64> {
        let m = self.carried(region, prior)?;
        super::dives_into(path, m, self.stock(), prior.get(), self.tool_r).then_some(m)
    }

    /// #7346: a Contour whose entry carried nothing (`carried`) still
    /// names a lead-out of `path` that ends under stock standing over its
    /// Top - the declared stock, lowered by the program ahead.
    pub fn exit_note(&self, path: &mut Toolpath, carried: Option<f64>, prior: &mut PriorCell) {
        if self.upright && self.boxed && carried.is_none() {
            super::super::contour_exit::note(path, self.top, self.stock(), prior.get(), self.tool_r);
        }
    }

    /// Whether [`Self::level`] can read anything: a cut is staged ahead,
    /// or the job named why it could not stage one.
    pub fn may_read(&self, prior: &PriorCell) -> bool {
        self.doubt.is_some() || prior.has_ahead()
    }

    /// #6555 (S2): the level read over `region` for an arm that did not
    /// read the program ahead before. `None` while no cutting operation
    /// is ahead (the arm keeps its stock top, byte for byte). Otherwise
    /// the read: a lowered top, or the raw top with its reason.
    pub fn level(&self, region: &Region, prior: &mut PriorCell) -> Option<LevelTop> {
        let doubt = match (&self.doubt, prior.has_ahead()) {
            // The job's reason (a tilted plane, a distrusted carry, a
            // program ahead that cannot be staged): a cut is ahead.
            (Some(why), _) => Some(why.clone()),
            (None, false) => return None,
            (None, true) if !(self.upright && self.boxed && self.analytic && self.declared.is_some()) => {
                Some(Unproven::MeshStockNoCover)
            }
            (None, true) => None,
        };
        let stock = self.stock();
        Some(prior.level_top(self.top, || super::regional_top(region, stock), region, doubt))
    }

    /// [`Self::level`] laid over one ladder: a read top replaces
    /// `stock_top` (levels only - never a motion height), and an
    /// unproven read pushes its note to `notes`. True when `stock_top`
    /// changed.
    pub fn lay(&self, region: &Region, prior: &mut PriorCell, stock_top: &mut Option<f64>, notes: &mut Vec<String>) -> bool {
        if !self.upright {
            // A tilted plane reads no grid; its frame's stock top says if
            // stock stands over the Top, and the job's reason is the note.
            if let (Some(why), Some(top), Some(z)) = (&self.doubt, self.top, *stock_top)
                && z > top + super::Z_TOL
            {
                notes.push(why.note(z));
            }
            return false;
        }
        match self.level(region, prior) {
            // Not a `min`: a box can read higher than the arm's own top, and
            // a higher top only keeps (or adds) the level at Top.
            Some(LevelTop::Read(z)) if *stock_top != Some(z) => {
                *stock_top = Some(z);
                true
            }
            // The note names the top the ladder keeps.
            Some(LevelTop::Raw(z, why)) => {
                notes.push(why.note(stock_top.unwrap_or(z)));
                false
            }
            Some(_) => false,
            None => false,
        }
    }

    fn keep_raw_note(&self, raw: Option<f64>, why: Unproven, notes: &mut Vec<String>) {
        if let (Some(top), Some(z)) = (self.top, raw)
            && z > top + super::Z_TOL
        {
            notes.push(why.note(z));
        }
    }
}

impl LevelStock<'_> {
    /// #6555 (S2): the level read and the replan of one arm. Reads over
    /// the box of `first` (planned with `raw`); when the read lays a new
    /// top, `plan` plans again with it. That plan is kept only when its
    /// box lies inside the box of `first`, or a read over the box of both
    /// gives the same top (an entry can reach further from a lower first
    /// level). Otherwise `None` and a `Stock at start:` note:
    /// the arm keeps `first` and `raw`. `None` too when nothing is laid.
    pub fn reread<T, E>(
        &self,
        prior: &mut PriorCell,
        notes: &mut Vec<String>,
        raw: Option<f64>,
        first: &Toolpath,
        plan: impl FnOnce(Option<f64>, &mut PriorCell) -> Result<T, E>,
        path_of: impl Fn(&T) -> &Toolpath,
    ) -> Result<Option<T>, E> {
        if !self.may_read(prior) {
            return Ok(None);
        }
        let a = match swept_bounds(first, self.tool_r) {
            Ok(bounds) => bounds,
            Err(why) => {
                self.keep_raw_note(raw, why, notes);
                return Ok(None);
            }
        };
        let Some(region) = rect(a) else {
            self.keep_raw_note(raw, Unproven::IncompleteCover, notes);
            return Ok(None);
        };
        let mut laid = raw;
        if !self.lay(&region, prior, &mut laid, notes) {
            return Ok(None);
        }
        let again = plan(laid, prior)?;
        let b = match swept_bounds(path_of(&again), self.tool_r) {
            Ok(bounds) => bounds,
            Err(why) => {
                self.keep_raw_note(raw.or(laid), why, notes);
                return Ok(None);
            }
        };
        let inside = a.0.x <= b.0.x && a.0.y <= b.0.y && b.1.x <= a.1.x && b.1.y <= a.1.y;
        let both = (Point2::new(a.0.x.min(b.0.x), a.0.y.min(b.0.y)), Point2::new(a.1.x.max(b.1.x), a.1.y.max(b.1.y)));
        if inside {
            return Ok(Some(again));
        }
        let why = match rect(both).and_then(|u| self.level(&u, prior)) {
            Some(LevelTop::Read(z)) if Some(z) == laid => return Ok(Some(again)),
            Some(LevelTop::Read(z)) if Some(z) > laid => Unproven::ReplanReachesStock,
            Some(LevelTop::Raw(_, why)) => why,
            _ => Unproven::IncompleteCover,
        };
        self.keep_raw_note(raw.or(laid), why, notes);
        Ok(None)
    }
}

fn rect((lo, hi): (Point2, Point2)) -> Option<Region> {
    let pts = vec![lo, Point2::new(hi.x, lo.y), hi, Point2::new(lo.x, hi.y)];
    Region::new(vec![Loop::new(pts).ok()?]).ok()
}

/// The XY box of every move, grown by the tool radius. An arc contributes
/// its full in-plane circle and both endpoints on the normal axis.
fn swept_bounds(path: &Toolpath, r: f64) -> Result<(Point2, Point2), Unproven> {
    let (mut lo, mut hi) = (Point2::new(f64::INFINITY, f64::INFINITY), Point2::new(f64::NEG_INFINITY, f64::NEG_INFINITY));
    let mut add = |x: f64, y: f64| {
        lo = Point2::new(lo.x.min(x), lo.y.min(y));
        hi = Point2::new(hi.x.max(x), hi.y.max(y));
    };
    for mv in &path.moves {
        if ![mv.from.x, mv.from.y, mv.to.x, mv.to.y].into_iter().all(f64::is_finite) {
            return Err(if mv.arc.is_some() { Unproven::UnboundedArc } else { Unproven::IncompleteCover });
        }
        add(mv.from.x, mv.from.y);
        add(mv.to.x, mv.to.y);
        if let Some(a) = &mv.arc {
            let rad = arc_radii(mv).ok_or(Unproven::UnboundedArc)?.0;
            if rad <= 0.0 || !(a.center.x.abs() + rad).is_finite() || !(a.center.y.abs() + rad).is_finite() {
                return Err(Unproven::UnboundedArc);
            }
            match a.plane {
                ArcPlane::Xy => {
                    add(a.center.x - rad, a.center.y - rad);
                    add(a.center.x + rad, a.center.y + rad);
                }
                ArcPlane::Xz => {
                    add(a.center.x - rad, mv.from.y);
                    add(a.center.x + rad, mv.to.y);
                }
                ArcPlane::Yz => {
                    add(mv.from.x, a.center.x - rad);
                    add(mv.to.x, a.center.x + rad);
                }
            }
        }
    }
    let (lo, hi) = (Point2::new(lo.x - r, lo.y - r), Point2::new(hi.x + r, hi.y + r));
    let ok = lo.x.is_finite() && lo.y.is_finite() && hi.x.is_finite() && hi.y.is_finite() && lo.x < hi.x && lo.y < hi.y;
    ok.then_some((lo, hi)).ok_or(Unproven::IncompleteCover)
}

/// Larger radius and endpoint mismatch, in the arc's word order.
fn arc_radii(mv: &Move) -> Option<(f64, f64)> {
    let a = mv.arc?;
    let radius = |p| {
        let q = a.plane.words(p);
        (q.x - a.center.x).hypot(q.y - a.center.y)
    };
    let (from, to) = (radius(mv.from), radius(mv.to));
    (from.is_finite() && to.is_finite()).then_some((from.max(to), (from - to).abs()))
}
