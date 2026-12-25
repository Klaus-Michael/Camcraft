//! The scoped salt of #6548: a 2D Contour with the level link `Auto` steps
//! its closed rings down in place where the stay-down law proves it. The
//! link word is in the digest, so the stamp of a stated Clearance, Retract
//! or Keep down link never moves; the salt marks the Auto output, so a cache
//! made before the bounded descent and full stock-ceiling checks reads Stale.
//! Auto with a picked exit is also salted because an older build could keep
//! down on a band that did not contain the exit.
//! Provenance: our own staleness design (`stamp`, the #3704 law); no vendor
//! material.

use std::hash::Hasher;

use super::OpParams;
use crate::links::Link;
use camcraft_motion::machining2d::Lead;

/// Whether any build could generate this Auto op with an in-place descent.
pub(super) fn applies(params: &OpParams) -> bool {
    let OpParams::Contour { links, tab_count, .. } = params else {
        return false;
    };
    links.level == Link::Auto
        && *tab_count == 0
        && links.approach.overlap <= 0.0
        && !links.approach.compensation.in_control()
}

/// Whether an older build could cut the whole height of the stock with the
/// lead-out of the bottom level (#8250): a contour that stays down between
/// its levels, by Auto or by a stated Keep down link, and has a lead-out.
fn deep_lead_out(params: &OpParams) -> bool {
    let OpParams::Contour { links, lead, .. } = params else {
        return false;
    };
    let a = &links.approach;
    (applies(params) || links.level == Link::KeepDown)
        && (a.lead_out.unwrap_or(*lead) != Lead::None || a.ext_out > 0.0)
}

/// Write the #6548 salt into `h` where [`applies`] holds, and the #8250 salt
/// where [`deep_lead_out`] holds.
pub(in crate::operation) fn write(params: &OpParams, h: &mut std::hash::DefaultHasher) {
    if applies(params) {
        h.write(b"contour-stay-down-closed-6548-v2");
    }
    if deep_lead_out(params) {
        h.write(b"contour-lead-out-each-level-8250");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::operation::{OpType, seed_params};

    fn contour() -> OpParams {
        seed_params(OpType::Contour.ordinal())
    }

    #[test]
    fn only_a_default_link_contour_without_the_refusing_choices_moves() {
        assert!(applies(&contour()), "the seeded Contour keeps down by default");
        for (what, edit) in [
            ("stated clearance link", (|l: &mut crate::links::Links, _: &mut u32| l.level = Link::Clearance) as fn(&mut _, &mut _)),
            ("retract link", |l, _| l.level = Link::Retract),
            ("keep-down link", |l, _| l.level = Link::KeepDown),
            ("overlap", |l, _| l.approach.overlap = 1.0),
            ("control comp", |l, _| l.approach.compensation = crate::links::Compensation::Control),
            ("tabs", |_, t| *t = 3),
        ] {
            let mut p = contour();
            if let OpParams::Contour { links, tab_count, .. } = &mut p {
                edit(links, tab_count);
            }
            assert!(!applies(&p), "{what} keeps its stamp");
        }
        assert!(!applies(&seed_params(OpType::Pocket.ordinal())), "another kind keeps its stamp");
    }

    #[test]
    fn the_salt_moves_the_digest_only_where_it_applies() {
        let digest = |p: &OpParams| {
            let mut h = std::hash::DefaultHasher::new();
            write(p, &mut h);
            h.finish()
        };
        let empty = std::hash::DefaultHasher::new().finish();
        let mut old = std::hash::DefaultHasher::new();
        old.write(b"contour-stay-down-closed-6548");
        assert_ne!(digest(&contour()), old.finish(), "old Auto paths read stale");
        assert_ne!(digest(&contour()), empty, "old unsalted Auto paths read stale");
        let mut clearance = contour();
        clearance.links_mut().unwrap().level = Link::Clearance;
        assert_eq!(digest(&clearance), empty, "stated clearance keeps its stamp");
        assert_eq!(digest(&seed_params(OpType::Pocket.ordinal())), empty);

        let mut picked_exit = contour();
        if let OpParams::Contour { picks, .. } = &mut picked_exit {
            use camcraft_motion::{geo2d::Point2, path_picks::PathPick};
            picks.exit.push(PathPick::xy(Point2::new(1.0, 1.0)));
        }
        assert_ne!(digest(&picked_exit), empty, "old paths with a picked exit read stale");
    }

    /// #8250: old paths with the deep lead-out read stale; a contour without
    /// a lead-out, or with a lift between its levels, keeps its stamp.
    #[test]
    fn only_a_contour_that_stays_down_with_a_lead_out_gets_the_lead_out_salt() {
        let with = |level: Link, shape: Lead, ext_out: f64| {
            let mut p = contour();
            if let OpParams::Contour { links, lead, .. } = &mut p {
                (links.level, *lead) = (level, shape);
                (links.approach.lead_out, links.approach.ext_out) = (None, ext_out);
            }
            p
        };
        let line = Lead::Linear { length: 5.0 };
        for level in [Link::Auto, Link::KeepDown] {
            assert!(deep_lead_out(&with(level, line, 0.0)), "{level:?} with a lead-out");
            assert!(deep_lead_out(&with(level, Lead::None, 2.0)), "{level:?} with an extension only");
            assert!(!deep_lead_out(&with(level, Lead::None, 0.0)), "{level:?} without a lead-out");
        }
        for level in [Link::Clearance, Link::Retract] {
            assert!(!deep_lead_out(&with(level, line, 0.0)), "{level:?} lifts between the levels");
        }
        assert!(!deep_lead_out(&seed_params(OpType::Pocket.ordinal())), "another kind keeps its stamp");
    }

    #[test]
    fn the_stamp_writes_the_salt() {
        let src = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/operation/stamp.rs")).expect("stamp.rs");
        assert!(src.contains("stamp_6548::write(params, &mut h)"), "stamp_at must call the scoped salt");
    }
}
