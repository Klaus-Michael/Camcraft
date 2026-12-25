//! The tool's share of an operation's generation stamp: the library
//! tool's name, kind and every number its kind reads, and its modelled
//! body's envelope. Split out of `stamp` along the tool seam (#532),
//! unchanged - the bytes written are the ones `current_stamp` always
//! wrote, so no stored stamp moves.
//!
//! Provenance: our own staleness design (see `stamp`).

use std::hash::Hasher;

use flecs_ecs::prelude::World;

use crate::model;

use super::OpParams;

/// Write the tool named `tool_name` into `h`. `None` when the tool is
/// gone - an unresolvable digest is never equal to a stored one.
pub(super) fn write(world: &World, tool_name: &str, setup: Option<&str>, params: &OpParams, h: &mut std::hash::DefaultHasher) -> Option<()> {
    let w = |h: &mut std::hash::DefaultHasher, v: f64| h.write(&v.to_bits().to_le_bytes());
    h.write(tool_name.as_bytes());
    h.write_u8(0xff);
    let tool_entity = model::find_by_name(world, tool_name)?;
    let tool = model::tool_of(world, &tool_entity)?;
    // #8143: the spindle speed that posts is the setup's row's. Every spinning op on a tool
    // that has rows digests it, always (not only where it differs from the tool's own speed), so
    // a moved material, row or document reads out of date. A tool with no rows posts its own
    // speed, which no stamp read before: those stamps stand, and the chip check judges the pair.
    if crate::posting::spins_spindle(tool.kind) && !tool.cutting.is_empty() {
        h.write_u8(0xa8);
        w(h, crate::cutting_rows::rpm_in(world, setup, &tool));
    }
    h.write_u8(match tool.kind {
        crate::tools::ToolKind::EndMill => 0,
        crate::tools::ToolKind::BallNose => 1,
        crate::tools::ToolKind::BullNose => 2,
        crate::tools::ToolKind::Drill => 3,
        crate::tools::ToolKind::Tap => 4,
        crate::tools::ToolKind::Bore => 5,
        crate::tools::ToolKind::Turning => 6,
        crate::tools::ToolKind::Groove => 7,
        crate::tools::ToolKind::Thread => 8,
        crate::tools::ToolKind::Form => 9,
        crate::tools::ToolKind::Taper => 10,
        crate::tools::ToolKind::Probe => 11,
        crate::tools::ToolKind::Torch => 12,
        crate::tools::ToolKind::Electrode => 13,
        crate::tools::ToolKind::ThreadMill => 14,
        crate::tools::ToolKind::ThreadMillSingle => 15,
        crate::tools::ToolKind::Waterjet => 16,
        crate::tools::ToolKind::Wire => 17,
        // #1444: the undercut cutters append.
        crate::tools::ToolKind::TSlot => 18,
        crate::tools::ToolKind::Keyseat => 19,
        crate::tools::ToolKind::Dovetail => 20,
        crate::tools::ToolKind::Lollipop => 21,
        // #3369: the form mill appends.
        crate::tools::ToolKind::FormMill => 22,
        // #4081: the laser head appends.
        crate::tools::ToolKind::Laser => 23,
        // #3573: the reamer and the counterbore append.
        crate::tools::ToolKind::Reamer => 24,
        crate::tools::ToolKind::Counterbore => 25,
        // #897: the spot drill and the center drill append.
        crate::tools::ToolKind::SpotDrill => 26,
        crate::tools::ToolKind::CenterDrill => 27,
    });
    for v in [
        tool.diameter,
        tool.corner_r,
        // The nose circle rides the digest from its first build
        // (M5.2 A): it is the envelope ball, so an edit re-marks the
        // verdict Stale through here, exactly like the diameter does.
        tool.nose_radius,
        tool.flute_len,
        tool.shank_d,
        tool.shank_len,
        tool.holder_d,
        tool.holder_len,
    ] {
        w(h, v);
    }
    // Kind-scoped numbers: a tool digests only what its kind reads. A
    // tip_angle parked on a ball nose is inert data, and inert data must
    // never make an operation look stale - the same law the profile and
    // the cycles draw by. It also keeps every pre-M1.6 stamp value
    // unchanged: no one-time churn for the milling kinds.
    // The blade's width rides the digest from its first build
    // (M5.2 C): the kerf's width IS the tool, so a re-ground blade
    // is a different cut - marked Stale through here, never through
    // the params stamp, which never reads it.
    match tool.kind {
        crate::tools::ToolKind::Drill | crate::tools::ToolKind::SpotDrill => w(h, tool.tip_angle),
        // #7569: a tap's generated path reads the speed - its feed is the
        // speed times the pitch - so a speed edit marks the tap's stored
        // path stale here. The milling kinds read no speed in their path:
        // the law above keeps their stamps without a one-time churn.
        crate::tools::ToolKind::Tap => {
            w(h, tool.pitch);
            w(h, crate::cutting_rows::rpm_in(world, setup, &tool)); // #8143: the setup's row speed
        }
        crate::tools::ToolKind::Groove => w(h, tool.width),
        // The electrode's Y size is its face (#541); a body electrode's
        // outline is its section (#1152) - bytes only when it states
        // one, so no rectangular electrode's digest moves.
        crate::tools::ToolKind::Electrode => {
            w(h, tool.width);
            for p in &tool.outline {
                w(h, p[0]);
                w(h, p[1]);
            }
        }
        // The threading insert digests BOTH its profile numbers
        // (M5.2 D): the crest width and the flanks' angle are the
        // wave's footprint - a recut V is a different thread even
        // when the operation's pitch and depth never moved.
        crate::tools::ToolKind::Thread => {
            w(h, tool.width);
            w(h, tool.tip_angle);
        }
        // The gauge digests its band width - the kerf's span, the
        // blade's law - and its crown needs no line here: the arc
        // radius rides the global nose_radius row above, read at
        // the gate that makes it mean anything (M5.2 E2).
        crate::tools::ToolKind::Form => w(h, tool.width),
        // The chamfer mill digests its cone angle from its first
        // build (M2.4 B): the congruence door reads it against the
        // face's angle, so a re-cut cone is a different chamfer even
        // when width, depth and the wall itself never moved.
        // #3368: a flat or ball tip is another cutter - bytes only then,
        // so no sharp taper's digest moves.
        crate::tools::ToolKind::Taper => {
            w(h, tool.tip_angle);
            match tool.tip_form {
                crate::tools::TaperTip::Sharp => {}
                crate::tools::TaperTip::Flat => {
                    h.write_u8(1);
                    w(h, tool.tip_diameter);
                }
                crate::tools::TaperTip::Ball => {
                    h.write_u8(2);
                    w(h, tool.tip_diameter);
                }
            }
        }
        // The thread mills digest their form (#894): the flank angle
        // and the pitch range decide which threads the tool may cut
        // and how many rows ride a revolution (the pitch itself rides
        // the Thread clause below).
        crate::tools::ToolKind::ThreadMill | crate::tools::ToolKind::ThreadMillSingle => {
            w(h, tool.tip_angle);
            w(h, tool.pitch_min);
            // #987: the form decides the thread depth - bytes only for a
            // form that is not the ISO one, so no ISO mill's digest moves.
            if !tool.thread_form.is_iso60() {
                h.write_u8(tool.thread_form.stamp());
            }
        }
        // #3573: a reamer's lead chamfer and a counterbore's pilot are
        // the tool's own shape - a pilot decides if a cycle may run.
        crate::tools::ToolKind::Reamer => {
            w(h, tool.tip_angle);
            w(h, tool.tip_diameter);
        }
        crate::tools::ToolKind::Counterbore => {
            w(h, tool.tip_diameter);
            w(h, tool.width);
        }
        // #897: a center drill's pilot and cone are its shape.
        crate::tools::ToolKind::CenterDrill => {
            w(h, tool.tip_angle);
            w(h, tool.tip_diameter);
            w(h, tool.width);
        }
        // #3369: a form mill IS its outline - every point, arc and the
        // pilot's length, so a redrawn form is a different cutter.
        crate::tools::ToolKind::FormMill => {
            if let Some(form) = &tool.form {
                w(h, form.pilot_len);
                for p in &form.points {
                    p.iter().for_each(|v| w(h, *v));
                }
            }
        }
        _ => {}
    }
    // A Thread OP times its helix against the TOOL's pitch (M2.4 C, the
    // tap cycle's reading), whatever kind carries it - so the clause
    // belongs to the operation, not the tool kind: the turning thread
    // insert's pitch stays inert there (that ride reads pitch from
    // params), and no pre-M2.4-C digest changes, because only the new
    // operation kinds reach past this line.
    if matches!(params, OpParams::Thread { .. }) {
        w(h, tool.pitch);
    }
    // M11.3: a tool that may not plunge into solid changes the entries;
    // a byte only then, so no centre-cutting op's digest moves.
    if !tool.center_cutting {
        h.write_u8(0xCC);
    }
    // #4031: a left-hand cutter changes the spindle word the post writes
    // (M4, or the refusal); a byte only then, so no right-hand digest
    // moves - a tool edited to left-hand marks its ops stale through here.
    if tool.cutter_hand == crate::tools::CutterHand::Left {
        h.write_u8(0xCB);
    }
    // #6120: indexable cutter facts (APMX, lead angle, max ramp angle)
    // gate operations; bytes only when present so no solid tool digest moves.
    if let Some(idx) = &tool.indexable {
        h.write_u8(0xCA);
        w(h, idx.nominal_diameter);
        w(h, idx.max_diameter);
        w(h, idx.apmx);
        match idx.lead_angle_deg {
            Some(k) => {
                h.write_u8(1);
                w(h, k);
            }
            None => h.write_u8(0),
        }
        match idx.max_ramp_angle_deg {
            Some(r) => {
                h.write_u8(1);
                w(h, r);
            }
            None => h.write_u8(0),
        }
    }
    // #5447: the ramp law's verdict is cached with the path and reads the
    // tool's maximum ramp angle, so stating, changing or clearing it marks
    // the tool's ops stale; bytes only when stated, so no digest moves.
    if let Some(a) = tool.catalog.max_ramp_deg {
        h.write_u8(0xCD);
        w(h, a);
    }
    // #368: a modelled body's envelope - bytes only when there is one,
    // so no digest without a body moves.
    crate::tool_body::digest(world, &tool_entity, h);
    // #852: a drawn neck the stack laws read - bytes only with one.
    crate::tool_cutter::digest(world, &tool_entity, &tool, h);
    // #3047: the recipe rows a Waterjet Profile reads - bytes only when on.
    super::waterjet_recipe::stamp_rows(&tool, params, h);
    Some(())
}
