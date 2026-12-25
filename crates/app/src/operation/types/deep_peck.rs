//! The deep-hole pecking group's door at command creation (#4095): the group
//! belongs to the Deep cycle, its numbers must make a chain, and its
//! deepened start must be above each hole's bottom. Anything else is
//! refused by name when a command is made, not deep in a post.
//!
//! Provenance: our own validate-early law (AGENTS.md Prime Directive); the
//! behaviour is the deep-hole peck of the published HEIDENHAIN manuals
//! 533 190-22 (pp. 346-348) and 1303406-22 (pp. 95-101), read for
//! behaviour only.

use crate::drilling::CycleChoice;
use crate::machine::Kind;
use crate::units::{self, Unit};
use crate::operation::types::params::OpParams;

impl OpParams {
    /// The by-name refusal of a Drill operation whose deep-hole pecking
    /// group is on and cannot be used, or `None`. The commands ask it. A
    /// hole's own bottom may be unknown here (holes may be empty, or the
    /// depth may come from a stated plane): the generator refuses that
    /// hole by name.
    ///
    /// The numbers in the sentence are spelled in the document's `unit`
    /// (#740: stored values stay millimetres, the sentence is the edge).
    #[must_use]
    pub fn deep_peck_refusal(&self, unit: Unit) -> Option<String> {
        let OpParams::Drill { cycle, peck, dwell, holes, cross, bottom_z, deep_peck: Some(dp), .. } = self else {
            return None;
        };
        if *cycle != CycleChoice::Deep {
            return Some("deep-hole pecking needs cycle Deep: turn deep-hole pecking off before changing the cycle".into());
        }
        if !cross.is_empty() {
            return Some("deep-hole pecking is for the mill's Z holes, not for radial (cross) holes".into());
        }
        if *dwell > 0.0 {
            return Some(
                "deep-hole pecking cannot dwell at the bottom yet: the hole is posted as plain moves, which carry no dwell - set the dwell to 0"
                    .into(),
            );
        }
        if let Some(why) = dp.refusal_in(*peck, unit) {
            return Some(why);
        }
        if bottom_z.is_none()
            && dp.start_depth > 0.0
            && let Some((i, h)) = holes.iter().enumerate().find(|(_, h)| dp.start_depth >= h.entry_z - h.floor_z)
        {
            return Some(format!(
                "deep-hole pecking: hole {} at ({}, {}): the deepened start {} {u} is not above the hole bottom ({} {u} deep)",
                i + 1,
                units::len(h.xy.x, unit, 3),
                units::len(h.xy.y, unit, 3),
                units::len(dp.start_depth, unit, 3),
                units::len(h.entry_z - h.floor_z, unit, 3),
                u = unit.suffix()
            ));
        }
        None
    }

    /// The by-name refusal of the group on a machine that has no Z-hole
    /// chain for it: a lathe's axial drill is the turret's, and no lathe
    /// post is audited to write the chain (#4095). `None` for a mill or
    /// when the group is off. A lathe's cross holes are refused by
    /// [`Self::deep_peck_refusal`].
    #[must_use]
    pub fn deep_peck_machine_refusal(&self, kind: Kind) -> Option<String> {
        let OpParams::Drill { deep_peck: Some(_), cross, .. } = self else {
            return None;
        };
        (kind == Kind::Lathe && cross.is_empty()).then(|| {
            "deep-hole pecking is for the mill's Z holes: the setup's machine is a lathe, whose axial drill is not posted as a pecking chain - turn deep-hole pecking off"
                .into()
        })
    }
}
