//! The wire, sinker and plasma arms of `OpParams::stamp_with` (#1849
//! split): the wire EDM, sinker EDM and plasma kinds. Provenance: moved
//! verbatim from `params.rs`; our own digest law.

use super::*;
use super::digest::{self, w};

impl OpParams {
    /// The digest bytes of the wire EDM, sinker EDM and plasma kinds;
    /// `stamp_with` dispatches here exhaustively, so any other kind never
    /// reaches this match.
    pub(super) fn stamp_cutting(
        &self,
        world: &World,
        setup: Option<&str>,
        src: Option<&SrcRef>,
        h: &mut std::hash::DefaultHasher,
    ) {
        let wh = |h: &mut std::hash::DefaultHasher, v: Height| digest::wh(world, setup, src, h, v);
        match self {
            // The wire contour (#532): every stored word. The wire
            // and the gap are the machine condition's - `current_stamp`
            // digests them (`wire_op::stamp_condition`).
            OpParams::WireContour(p) => {
                wh(h, p.top_z);
                wh(h, p.bottom_z);
                h.write(p.condition.as_bytes());
                h.write_u8(0xff);
                // #1370: the side as its own discriminant - die and punch
                // keep the bytes they always wrote (0 / 1), so no closed
                // cut's stamp moves; an open run's left / right (#1109)
                // and its run-out clearance, read only by an open run,
                // stand apart.
                match p.side {
                    super::WireSide::Die => h.write_u8(0),
                    super::WireSide::Punch => h.write_u8(1),
                    super::WireSide::Left => {
                        h.write_u8(2);
                        w(h, p.clearance);
                    }
                    super::WireSide::Right => {
                        h.write_u8(3);
                        w(h, p.clearance);
                    }
                    // #3216: the centre slit's run-out clearance places
                    // its threading point in the air, so it moves the
                    // stamp as any open run's does.
                    super::WireSide::Centre => {
                        h.write_u8(4);
                        w(h, p.clearance);
                    }
                }
                // #540: written only when set, so no contour's stamp moves.
                if let Some(c) = p.burnout {
                    h.write(b"burnout");
                    w(h, c);
                }
                // #4134: only a control or wear offset is digested, so no
                // computer-compensated cut's stamp moves.
                if p.compensation.in_control() {
                    h.write(p.compensation.label().as_bytes());
                }
                match p.picks.first(crate::path_picks::PickRole::Start).map(|k| [k.xy.x, k.xy.y]) {
                    Some([x, y]) => {
                        h.write_u8(1);
                        w(h, x);
                        w(h, y);
                    }
                    None => h.write_u8(0),
                }
                // #539: the tabs, only when stated, so no stamp of an
                // untabbed cut moves. `capture` shapes no move and is
                // read live at the post.
                if let Some(t) = &p.tabs {
                    h.write(b"tabs");
                    h.write_u32(t.count.unwrap_or(u32::MAX));
                    w(h, t.width.unwrap_or(f64::NAN));
                    h.write_usize(t.at.len());
                    for [x, y] in &t.at {
                        w(h, *x);
                        w(h, *y);
                    }
                    h.write(t.cutoff_condition.as_bytes());
                    h.write_u8(0xff);
                }
                // #536: only a stated taper is digested, so every
                // vertical cut's stamp stays what it was.
                if p.taper_deg != 0.0 {
                    h.write(b"taper");
                    w(h, p.taper_deg);
                }
                // #537: likewise only a stated 4-axis cut.
                if let Some(f) = &p.four_axis {
                    super::wire_ruled::digest(f, h);
                }
                // #3216: only a stated closing overlap is digested, so
                // every plain lap's stamp stays what it was.
                if p.overlap != 0.0 {
                    h.write(b"overlap");
                    w(h, p.overlap);
                }
            }
            // The sinker burn (#541): every stored number, the datum
            // and the condition id.
            // #545: the side burn writes the burn's bytes under its own tag.
            OpParams::SinkerBurn(p) | OpParams::SinkerSideBurn(super::SinkerSideBurnOp { burn: p, .. }) => {
                wh(h, p.clearance_z);
                wh(h, p.top_z);
                wh(h, p.floor_z);
                h.write_u8(match p.datum {
                    super::SinkerDatum::WorkTop => 0,
                    super::SinkerDatum::CavityFloor => 1,
                    super::SinkerDatum::ElectrodeTip => 2,
                });
                for v in [p.depth, p.x, p.y, p.feed] {
                    w(h, v);
                }
                h.write(p.condition.as_bytes());
                h.write_u8(0xff);
                // #543: the pass and the finished cavity it is judged
                // against - a byte and the sizes only for a rough or
                // finish, so a single burn's digest never moves.
                if p.pass != super::SinkerPass::Single {
                    h.write_u8(match p.pass {
                        super::SinkerPass::Single => 0,
                        super::SinkerPass::Rough => 1,
                        super::SinkerPass::Finish => 2,
                    });
                    w(h, p.cavity_x);
                    w(h, p.cavity_y);
                }
                if !p.cavity_outline.is_empty() {
                    h.write(b"cavity_outline");
                    h.write_usize(p.cavity_outline.len());
                    for point in &p.cavity_outline {
                        w(h, point[0]);
                        w(h, point[1]);
                    }
                }
                // #544: the orbit - bytes only when one is stated, so a
                // plain plunge's digest does not move.
                if let Some(o) = &p.orbit {
                    h.write(o.kind.word().as_bytes());
                    w(h, o.radius);
                    h.write_u32(o.vectors);
                    h.write_u32(o.turns);
                }
                // #546: the layer step and a measured wear, a tagged
                // byte only when stated - an older burn's digest holds.
                for (tag, v) in [(1u8, p.layer), (2, p.wear_lost), (3, p.wear_over)] {
                    if let Some(v) = v {
                        h.write_u8(tag);
                        w(h, v);
                    }
                }
                // #545: then the side's direction, amount and undersize.
                if let OpParams::SinkerSideBurn(s) = self {
                    h.write(s.direction.word().as_bytes());
                    w(h, s.amount);
                    w(h, s.undersize);
                }
            }
            // The slot undercut (#1444): every stored number.
            OpParams::SlotUndercut(p) => {
                wh(h, p.clearance_z);
                digest::wh_opt(world, setup, src, h, p.retract_z);
                wh(h, p.top_z);
                wh(h, p.bottom_z);
                for v in [p.a.x, p.a.y, p.b.x, p.b.y, p.bulge, p.width, p.run_in, p.neck_slot, p.stepover, p.feed, p.plunge_feed] {
                    w(h, v);
                }
                h.write_u8(u8::from(p.climb));
            }
            // The plasma profile (#670): every stored number, the
            // optional ones with a presence byte.
            OpParams::PlasmaProfile(p) => {
                wh(h, p.clearance_z);
                wh(h, p.top_z);
                wh(h, p.bottom_z);
                h.write_u8(u8::from(p.comp == super::PlasmaComp::Control));
                h.write_u8(u8::from(p.reversed));
                for v in [p.lead_in, p.lead_out, p.small_hole_dia, p.small_hole_feed, p.overburn] {
                    w(h, v);
                }
                for v in [p.kerf, p.feed, p.pierce_height, p.cut_height, p.pierce_delay] {
                    match v {
                        Some(x) => {
                            h.write_u8(1);
                            w(h, x);
                        }
                        None => h.write_u8(0),
                    }
                }
                // #4583: the path rules, only when any is set - a cut
                // without rules keeps the stamp it always had.
                if !p.rules.is_empty() {
                    h.write(format!("{:?}", p.rules).as_bytes());
                    h.write_u8(0xfe);
                }
                // #4585: the tabs, only when stated - an untabbed cut
                // keeps the stamp it always had.
                if let Some(t) = &p.tabs {
                    h.write(b"tabs");
                    sheet_tabs(h, t);
                }
                // #4586: the lead plan, only when it is not the default -
                // a cut with the default plan keeps the stamp it had.
                if !p.leads.is_default() {
                    h.write(format!("{:?}", p.leads).as_bytes());
                    h.write_u8(0xfd);
                }
                super::write_chain_overrides(h, &p.chain_overrides);
                stamp_finish(h, &p.finish);
            }
            // The waterjet profile (#1883): every stored number, the
            // optional ones and the tabs with a presence byte.
            OpParams::WaterjetProfile(p) => {
                wh(h, p.clearance_z);
                wh(h, p.top_z);
                wh(h, p.bottom_z);
                h.write_u8(u8::from(p.control_comp));
                h.write_u8(u8::from(p.reversed));
                h.write_u8(p.lead as u8);
                h.write_u8(p.open_side as u8);
                for v in [p.lead_in, p.lead_out, p.feed, p.pierce_time, p.abrasive_delay] {
                    w(h, v);
                }
                for v in [p.kerf, p.linearize] {
                    match v {
                        Some(x) => {
                            h.write_u8(1);
                            w(h, x);
                        }
                        None => h.write_u8(0),
                    }
                }
                match &p.tabs {
                    Some(t) => {
                        h.write_u8(1);
                        sheet_tabs(h, t);
                    }
                    None => h.write_u8(0),
                }
                stamp_finish(h, &p.finish);
                stamp_leads(h, &p.leads);
                // #3047: the material that picks the recipe, only when on.
                super::super::waterjet_recipe::stamp_material(world, setup, self, h);
                // #5052: the path rules, only when any is set - a cut
                // without rules keeps the stamp it always had.
                if !p.rules.is_empty() {
                    h.write(format!("{:?}", p.rules).as_bytes());
                    h.write_u8(0xfe);
                }
            }
            // The laser profile (#4081): the waterjet's numbers with the
            // power in place of the abrasive delay.
            OpParams::LaserProfile(p) => {
                wh(h, p.clearance_z);
                wh(h, p.top_z);
                wh(h, p.bottom_z);
                h.write_u8(u8::from(p.control_comp));
                h.write_u8(u8::from(p.reversed));
                h.write_u8(p.lead as u8);
                h.write_u8(p.open_side as u8);
                for v in [p.lead_in, p.lead_out, p.feed, p.pierce_time, p.power] {
                    w(h, v);
                }
                for v in [p.kerf, p.linearize] {
                    match v {
                        Some(x) => {
                            h.write_u8(1);
                            w(h, x);
                        }
                        None => h.write_u8(0),
                    }
                }
                match &p.tabs {
                    Some(t) => {
                        h.write_u8(1);
                        sheet_tabs(h, t);
                    }
                    None => h.write_u8(0),
                }
                stamp_finish(h, &p.finish);
                stamp_leads(h, &p.leads);
                // #5052: the path rules, only when any is set - a cut
                // without rules keeps the stamp it always had.
                if !p.rules.is_empty() {
                    h.write(format!("{:?}", p.rules).as_bytes());
                    h.write_u8(0xfe);
                }
            }
            // The center punch (#4587): the two planes, the band, the
            // dwell and the head.
            OpParams::CenterPunch(p) => {
                wh(h, p.clearance_z);
                wh(h, p.top_z);
                for v in [p.min_diameter, p.max_diameter, p.dwell] {
                    w(h, v);
                }
                h.write_u8(p.head as u8);
            }
            _ => {}
        }
    }
}

/// The lead plan of a waterjet or laser cut (#5107), only when it is not
/// the default - a cut with the default plan keeps the stamp it had.
fn stamp_leads(h: &mut std::hash::DefaultHasher, l: &crate::waterjet::LeadPlan) {
    if !l.is_default() {
        h.write(format!("{l:?}").as_bytes());
        h.write_u8(0xfd);
    }
}

/// The corner loops and the overcut of a sheet cut (#4584). A plain
/// finish writes nothing, so no older operation's stamp moves.
fn stamp_finish(h: &mut std::hash::DefaultHasher, f: &crate::sheet::ContourFinish) {
    if f.is_plain() {
        return;
    }
    h.write(b"finish");
    w(h, f.overcut);
    match f.corner_loops {
        Some(l) => {
            h.write_u8(1 + l.shape as u8);
            w(h, l.min_angle);
            w(h, l.size);
        }
        None => h.write_u8(0),
    }
}

/// The sheet tabs of a plasma, laser or waterjet profile (#1883, #4585):
/// the count, the width and the positions as they were always written,
/// then the automatic tabs and the overrides only when one is stated -
/// so the stamp of an older tabbed cut does not move.
fn sheet_tabs(h: &mut std::hash::DefaultHasher, t: &crate::operation::JetTabsOp) {
    use crate::waterjet::AutoTabs;
    h.write_u32(t.count);
    w(h, t.width);
    for q in &t.at {
        w(h, q[0]);
        w(h, q[1]);
    }
    let auto = |h: &mut std::hash::DefaultHasher, a: Option<AutoTabs>| match a {
        None => h.write_u8(0),
        Some(AutoTabs::Count(n)) => {
            h.write_u8(1);
            h.write_u32(n);
        }
        Some(AutoTabs::Spacing(s)) => {
            h.write_u8(2);
            w(h, s);
        }
    };
    if t.auto.is_some() || !t.overrides.is_empty() {
        h.write(b"auto");
        auto(h, t.auto);
        h.write_usize(t.overrides.len());
        for o in &t.overrides {
            w(h, o.near[0]);
            w(h, o.near[1]);
            auto(h, o.auto);
        }
    }
    // #5169: the suppressed automatic tabs, only when one is stated.
    if !t.suppress.is_empty() {
        h.write(b"suppress");
        h.write_usize(t.suppress.len());
        for q in &t.suppress {
            w(h, q[0]);
            w(h, q[1]);
        }
    }
    // #5318: the start offset of the automatic tabs, only when not 0.
    if t.start_offset != 0.0 {
        h.write(b"start_offset");
        w(h, t.start_offset);
    }
}
