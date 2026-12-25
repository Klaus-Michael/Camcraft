//! #8369: the leads of a tabbed level stay out of the stock that the whole
//! levels above left. Provenance: our own rule from the axial depth of cut
//! (one stepdown for each level, plane geometry); no vendor material.

use std::collections::HashMap;

use crate::geo2d::Point2;

use super::arcs::Seg;
use super::contour_entry::say;
use super::ring::dist;
use super::tab_bridge::{KeepCut, SLACK, ride_leads};

/// The notes of the leads that a tabbed level drops (#8369).
pub const TAB_LEAD_OUT: &str = "tabs: the tabbed levels have no lead-out - it starts beside a tab, where the levels above left the stock at its full height; the tool lifts off the wall there";
pub const TAB_LEAD_IN: &str = "tabs: the tabbed levels have no lead-in - it stands where the levels above left the stock at its full height; the tool goes down on the ring that they cut";

/// The note of a piece beside a "Do not touch" item when no level of its ring
/// is whole (#8600): nothing above it left stock, so the two reasons above are
/// not the reason.
pub const TAB_LEAD_BESIDE: &str = "tabs: a cut that a 'Do not touch' item trims has no lead-in and no lead-out - the tab fit did not measure a lead there; the tool goes down and lifts on the wall";

/// #8369: the last lead-in that each ring really cut: its level, its start
/// on the ring and its entry point. A lead cuts one stepdown only where the
/// level above cut it too. The whole levels leave the ring at its seam and a
/// tabbed level leaves it beside a tab, so under whole levels its lead-out
/// would run through stock of their full height. So would its lead-in, where
/// the level above started at another point (a ring that shares its levels
/// keeps its seam, `tab_clear::level_start`) or cut no such lead: it was
/// refused or blocked there, or the tool stayed down. Such a lead is dropped
/// with a note: the tool goes down and lifts on the ring, which each level
/// above cut. Only [`CutLeads::cut`] writes a note, where the lead is posted,
/// so each other way through a level leaves none and the lead below drops.
#[derive(Default)]
pub(super) struct CutLeads(HashMap<usize, (f64, Point2, Point2)>);

impl CutLeads {
    /// The lead-in of ring `li` is posted at `z`, from `entry` to `start`.
    pub(super) fn cut(&mut self, li: usize, z: f64, start: Point2, entry: Point2, lead: &[Seg]) {
        if !lead.is_empty() {
            self.0.insert(li, (z, start, entry));
        }
    }

    /// The leads of keep `k` of `n` of ring `li`: a whole level (`!tabbed`)
    /// keeps them; a tabbed level keeps those that its ride and the level
    /// `above` allow (`first_tabbed`: no level of the ring is whole).
    pub(super) fn leads(&self, li: usize, above: Option<f64>, c: KeepCut, (k, n): (usize, usize), (tabbed, first_tabbed): (bool, bool), notes: &mut Vec<String>) -> KeepCut {
        let (poly, walk, mut entry, mut lead, mut lead_off) = ride_leads(c, k, n);
        if tabbed && !first_tabbed {
            let start = poly.first().copied();
            let same = start.zip(above).zip(self.0.get(&li)).is_some_and(|((q, up), &(z, s, e))| z.to_bits() == up.to_bits() && dist(q, s) <= SLACK && dist(entry, e) <= SLACK);
            if !lead.is_empty() && !same {
                lead.clear();
                entry = start.unwrap_or(entry);
                say(notes, TAB_LEAD_IN.into());
            }
            if !lead_off.is_empty() {
                lead_off.clear();
                say(notes, TAB_LEAD_OUT.into());
            }
        }
        (poly, walk, entry, lead, lead_off)
    }
}
