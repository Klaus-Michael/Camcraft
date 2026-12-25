//! Threading (M5.2 D): the V a synchronized spindle walks along a
//! helix, judged as the wave it leaves in the meridian.
//!
//! A threading insert is a blade cut to a V. Its footprint is no
//! longer a boxcar - at `distance` along the axis from where its tip
//! last stood, its flank stands `distance * cot(A/2)` deeper out -
//! and [`revolve`]'s scan reads exactly that bend: the same lattice,
//! the same interval law, floors now evaluated by [`revolve`]'s
//! wave clause. The centers are the LATTICE THE HELIX IMPOSED:
//! every `pitch` of axis travel the tool returns to its own
//! meridian, so the cut at station `s` is the V centered at the
//! lattice point nearest it - and a pass is one full turn per
//! pitch of synchronized spindle, spelled in CL as the helix the
//! M2.1 law already owns: XY half-turn arcs about the axis line,
//! falling `pitch / 2` of station as they cross
//! (toward the chuck, issue #629). The deepest pass
//! is the finishing one: a full-form insert (whose reach,
//! `width / 2 * cot(A/2)`, stands at or above the blank's crest -
//! the door's first question) tiles the window's whole cut with
//! that one wave, and the shallower passes before it only widen
//! the V it already owns.
//!
//! The phase is the model's, not a number's: the lattice must sit
//! so its V's land IN the model's grooves, and the model's own
//! first valley within the window states where. That makes the cut
//! require a MODELED thread - a revolved V section. A real
//! helical thread's silhouette is a flat crest (its flanks twist
//! through every phase on their way around), so it refuses by
//! name, and the verdict then judges the thread as its drawing
//! states it - profile-representation practice, the same law the
//! turned profile rides.
//!
//! Beside the passes the path carries one [`crate::cl::ThreadCycle`] record
//! (issue #34): the same thread as a lathe control's threading cycle
//! states it, for a post that writes the cycle instead of the passes.
//!
//! Hand and direction (issue #629): every pass runs TOWARD the chuck
//! (the free end is +Z; a pass enters at the top lattice point, in free
//! air, and falls); a right-hand thread turns clockwise seen from +Z
//! (M03's sense), a left-hand one counter-clockwise; the record says so.
//!
//! Provenance: single-point and V-form thread whirling as a
//! synchronized helix, full-form and multi-pass infeed ladders,
//! and the included-angle relation `width = 2 * depth * tan(A/2)`,
//! all machine-tool handbook threading, chapter material wherever
//! it is spelled. The wave floor as a boxcar's bent child and the
//! valley-run phase law are our own, on the same silhouette the
//! blade kinds ride. No vendor strategy consulted.

use crate::cl::{MoveKind, PathBuilder, Toolpath};
use crate::geo2d::Point2;
use crate::geometry::Triangle;
use crate::machining2d::GenError;

use super::blade;
use super::infeed::{InfeedMethod, ThreadInfeed};
use super::revolve;
use super::stock::StockEnv;
use super::thread_cycle;
use super::thread_dips;
use super::thread_taper;

/// The lean an XY-circle helix can live with: the circles must stand
/// in planes square to the axis, or the pass stops being one turn
/// per pitch. [`profile`]'s own door (LEAN_MIN) admits about a
/// degree for the facing kinds; a helix spends its phase on the
/// axis, so it asks for plumb steel - and says what owns the
/// tilted case.
const LEAN_MAX: f64 = 1e-6;

pub use super::thread_form::{
    helical_refusal, insert_fits_pitch, insert_pitch_refusal, ThreadParams, ThreadToolForm,
};

/// Threading: ladder the V from a hair under the blank's crest
/// down to the root, one helical pass per rung, each pass a full
/// turn per pitch across the window's lattice of turns.
pub fn thread(facets: &[Triangle], p: &ThreadParams) -> Result<Toolpath, GenError> {
    thread_in(facets, p, None)
}

/// [`thread`] inside a setup stock (#130): every rapid clears the
/// bar's OD, not only the part's.
pub fn thread_in(facets: &[Triangle], p: &ThreadParams, stock: Option<StockEnv>) -> Result<Toolpath, GenError> {
    thread_planned_in(facets, p, &ThreadInfeed::default(), stock)
}

/// [`thread_in`] with an infeed plan (issue #416): the passes enter
/// radially, along one flank or alternating flanks, ladder by constant
/// depth or constant area, leave a finish allowance and repeat at full
/// depth as the plan says. The default plan is [`thread_in`]'s ladder.
pub fn thread_planned_in(
    facets: &[Triangle],
    p: &ThreadParams,
    plan: &ThreadInfeed,
    stock: Option<StockEnv>,
) -> Result<Toolpath, GenError> {
    thread_planned_with_form_in(
        facets,
        p,
        ThreadToolForm::VInsert { form_angle: p.form_angle },
        plan,
        stock,
    )
}

/// [`thread_planned_in`] with an explicit cutter form (#5566): a V-form
/// threading insert or a grooving blade (for helical oil grooves).
pub fn thread_planned_with_form_in(
    facets: &[Triangle],
    p: &ThreadParams,
    form: ThreadToolForm,
    plan: &ThreadInfeed,
    stock: Option<StockEnv>,
) -> Result<Toolpath, GenError> {
    if !(p.pitch.is_finite() && p.pitch > 0.0) {
        return Err(GenError::Invalid("threading needs a positive pitch".into()));
    }
    if !(p.depth.is_finite() && p.depth > 0.0) {
        return Err(GenError::Invalid("threading needs a positive thread depth".into()));
    }
    if !(p.infeed.is_finite() && p.infeed > 0.0) {
        return Err(GenError::Invalid("threading needs a positive infeed".into()));
    }
    if !(p.feed.is_finite() && p.plunge_feed.is_finite()) {
        return Err(GenError::Invalid("threading needs finite feeds".into()));
    }
    if p.depth <= p.tolerance {
        return Err(GenError::Invalid(format!(
            "a thread {:.3} deep within its own tolerance {:.3} has no valley that can \
             be told from its crest - deepen the thread or tighten the tolerance",
            p.depth, p.tolerance
        )));
    }
    let (v_cot, plan_angle, tool_label) = match form {
        ThreadToolForm::VInsert { form_angle } => {
            if !(0.0 < form_angle && form_angle < 180.0) {
                return Err(GenError::Invalid(format!(
                    "a thread form of {:.1} degrees is not a V an insert can carry - threading \
                     wants the flanks' included angle, between 0 and 180",
                    form_angle
                )));
            }
            (Some(1.0 / (form_angle * 0.5).to_radians().tan()), form_angle, "threading insert")
        }
        ThreadToolForm::GrooveBlade { corner_r } => {
            if !(corner_r.is_finite() && corner_r >= 0.0 && corner_r <= p.insert_width * 0.5 + revolve::HAIR) {
                return Err(GenError::Invalid(format!(
                    "grooving blade corner radius {:.3} does not fit a {:.3} wide blade",
                    corner_r, p.insert_width
                )));
            }
            (None, 0.0, "grooving blade")
        }
    };
    if let Some(why) = plan.refusal(p.depth, p.infeed, plan_angle) {
        return Err(GenError::Invalid(why));
    }
    if let Some(e) = helical_refusal(facets) {
        return Err(e);
    }
    let (f, pts, sg, win, _dom, rho_clear) = blade::setup(
        facets,
        p.clearance_z,
        p.top_z,
        p.bottom_z,
        p.insert_width,
        p.tolerance,
        "thread",
        tool_label,
        stock,
    )?;
    if f.lean() > LEAN_MAX {
        // #677: names no spot - the bar's axis tilt, true along its whole length.
        return Err(GenError::Invalid(format!(
            "the bar's axis stands {:.1} degrees off the spindle (that is {:.0} mm over \
             100 mm of length) - threading rides XY circles square to the axis; a tilted \
             spindle is mill-turn work (M5.2 G)",
            f.lean().min(1.0).asin().to_degrees(),
            f.lean() * 100.0
        )));
    }
    let (s_lo, s_hi) = win;
    let half = p.insert_width * 0.5;
    let ref_top = revolve::span_max(&sg, s_lo, s_hi);
    let root = ref_top - p.depth;
    if root <= 0.0 {
        return Err(GenError::Invalid(format!(
            "a thread {:.3} deep on a bar of {:.3} crest radius runs past the axis - no \
             core is left to stand between the flanks; that is a hole, and holes are \
             boring work",
            p.depth, ref_top
        )));
    }
    // The cutter must FIT the pitch it cuts (see `insert_fits_pitch`).
    if !insert_fits_pitch(p.insert_width, p.pitch, p.tolerance) {
        let msg = match form {
            ThreadToolForm::VInsert { .. } => insert_pitch_refusal(p.insert_width, p.pitch),
            ThreadToolForm::GrooveBlade { .. } => format!(
                "a {:.3} wide {tool_label} does not fit a {:.3} pitch - it is wider than the \
                 groove it was asked to cut; it would stand in the neighbouring \
                 turn. Grind narrower steel for a single-point thread",
                p.insert_width, p.pitch
            ),
        };
        return Err(GenError::Invalid(msg));
    }
    // The full-form door (V-form inserts only; a grooving blade has
    // vertical flanks and is not limited by a V-angle reach).
    if let Some(cot) = v_cot
        && half * cot + p.tolerance < p.depth
    {
        return Err(GenError::Invalid(format!(
            "a {:.3} wide insert at {:.0} degrees reaches {:.3} of the {:.3} this thread \
             is deep - a full-form insert must stand at or above the crest, or the crests \
             never get cut; single-flank passes are not this kernel's to speak",
            p.insert_width, plan_angle, half * cot, p.depth
        )));
    }
    // The phase the MODEL states - never the requested depth's.
    // The scan is the first CONTIGUOUS run of silhouette samples
    // standing at or inside the MODEL'S OWN FLOOR within the
    // window: a ground root reads as its flat's center, a sharp V
    // as its one point; either is the groove the lattice must land
    // in. A cut too deep or too shallow for the model is the
    // verdict's to convict, not a reason the phase cannot be read;
    // a bar with no dip at all has no phase to state, and that
    // refusal is this door's namesake.
    // #5565: a tapered model's grooves are read below its taper line, so
    // the cone's own fall is no groove (straight: `r` itself, bit for bit).
    let line = thread_taper::Line::new(plan.taper, &sg, s_lo, s_hi, ref_top);
    let level = |s: f64, r: f64| r - (line.at(ref_top, s) - ref_top);
    let model_lo = pts
        .iter()
        .filter(|(s, _)| *s >= s_lo && *s <= s_hi)
        .map(|&(s, r)| level(s, r))
        .fold(ref_top, f64::min);
    let mut valley: Option<(f64, f64)> = None;
    if model_lo <= ref_top - p.tolerance {
        for &(s, r) in &pts {
            if s < s_lo || s > s_hi {
                continue;
            }
            if level(s, r) <= model_lo + p.tolerance {
                match valley {
                    None => valley = Some((s, s)),
                    Some(v) => valley = Some((v.0, s)),
                }
            } else if valley.is_some() {
                break;
            }
        }
    }
    let (v_lo, v_hi) = match valley {
        Some(v) => v,
        None => {
            return Err(GenError::Invalid(format!(
                "nothing to thread - no valley {:.3} down from the bar's surface stands in \
                 the window: threading cuts a MODELED thread (a revolved V section); a \
                 smooth bar has none to find",
                p.depth
            )));
        }
    };
    let c0 = (v_lo + v_hi) * 0.5;
    // The lattice whose footprints reach the window: every center
    // whose band (center +- half) overlaps it. When `top_z` extends
    // past the bar's free end, the pass may start in free air in front
    // of the end face (issue #2878). The valley itself is in the
    // window, so the run never comes up empty.
    let s_hi_pass = f.station_of(p.top_z).max(s_hi);
    let k_lo = ((s_lo - half - c0) / p.pitch).ceil();
    let k_hi = ((s_hi_pass + half - c0) / p.pitch).floor();
    if k_hi - k_lo > blade::MAX_RUNGS {
        return Err(GenError::Invalid(format!(
            "the thread would run more than {:.0} turns - the pitch is far too fine for \
             the window, or the window is far too long for one operation",
            blade::MAX_RUNGS
        )));
    }
    // #4740: the lead is `starts x pitch`. Start `j` enters `j` pitches
    // further along the axis and returns to its meridian once a lead, so
    // the starts together visit every lattice centre once. Each start
    // must have a full turn in the window.
    let starts = f64::from(plan.starts.max(1));
    let lead = p.pitch * starts;
    let span = k_hi - k_lo;
    if starts > 1.0 && span + 1.0 < 2.0 * starts {
        return Err(GenError::Invalid(format!(
            "{starts:.0} starts at a {lead:.3} lead need {:.0} grooves in the window - it holds {:.0}, \
             so a start would have no full turn; lengthen the window or state fewer starts",
            2.0 * starts,
            span + 1.0
        )));
    }
    let n = (span * 2.0) as usize;
    let passes = plan.passes(ref_top, root, p.infeed)?;
    // The radius at each half-turn end (issue #419): the tip, lifted
    // where a chip-break dip stands. Dips off - the tip, bit for bit.
    let radii = thread_dips::radii(&plan.dips, &passes, ref_top, root, p.pitch, n)?;
    let s_out = f.station_of(p.clearance_z);
    let ax = f.axis_point(c0 + k_lo * p.pitch);
    let center = Point2::new(ax.x, ax.y);
    // Toward the chuck (#629): each pass enters at the top lattice
    // point and falls half a pitch per half-turn to the bottom one;
    // the hand alone picks the turn's sense.
    let ccw = p.hand.ccw_for(true);
    // #5565: a tapered thread rides the taper line (straight: the tip,
    // bit for bit). Every tip stays off the axis and under the rapids.
    let tip_at = |t: f64, s: f64| -> Result<f64, GenError> {
        let r = line.at(t, s);
        if plan.taper == 0.0 || (r > 0.0 && r < rho_clear) {
            return Ok(r);
        }
        Err(GenError::Invalid(format!(
            "a thread taper of {} puts a pass at radius {r:.3} at station {s:.3} - past the axis or \
             above the clearance radius {rho_clear:.3}; shorten the window or state a smaller taper",
            plan.taper
        )))
    };
    let mut b = PathBuilder::new(f.point(rho_clear, s_out));
    let mut spans: Vec<(usize, usize)> = Vec::new();
    for j in 0..plan.starts.max(1) {
        let j = f64::from(j);
        // Whole turns of this start, and the lattice centres it enters
        // and leaves on. One start: the top and bottom centres exactly.
        let turns = ((span - j) / starts).floor();
        let c_last = c0 + (k_hi - j) * p.pitch;
        let c_first = c0 + (k_hi - j - turns * starts) * p.pitch;
        let halves = (turns * 2.0) as usize;
        let first = b.moves_len();
        // A pass's `shift` runs along its travel (#416), and every pass
        // travels -Z here (#629): a shift `behind` the pass stands toward
        // the free end, so the station offset is its negation.
        // A flank plan's cycle starts where a pass at the crest would: the
        // station the flank line meets the crest on (issue #416/#417).
        if plan.method == InfeedMethod::Flank {
            let back = (ref_top - root) * plan.flank_angle.to_radians().tan();
            b.push(MoveKind::Rapid, f.point(rho_clear, c_last + back), None);
        }
        for (k, pass) in passes.iter().enumerate() {
            let (t, off) = (pass.tip, -pass.shift);
            let s0 = c_last + off;
            b.push(MoveKind::Rapid, f.point(rho_clear, s0), None);
            b.push(MoveKind::Feed, f.point(tip_at(t, s0)?, s0), Some(p.plunge_feed));
            let row = radii.get(k);
            for i in 1..=halves {
                let s = s0 - (i as f64) * (lead * 0.5);
                // Half-turn `i` counts along the travel (-Z, #629), so a
                // dip's place in the row is measured from the entry end.
                let t = tip_at(row.and_then(|r| r.get(i)).copied().unwrap_or(t), s)?;
                let to = if i % 2 == 0 {
                    f.point(t, s)
                } else {
                    f.antipode(t, s)
                };
                b.push_arc(MoveKind::Feed, to, Some(p.feed), center, ccw);
            }
            b.push(MoveKind::Rapid, f.point(rho_clear, c_first + off), None);
        }
        spans.push((first, b.moves_len().saturating_sub(1)));
    }
    b.push(MoveKind::Rapid, f.point(rho_clear, s_out), None);
    let mut path = b.finish();
    for (first, last) in spans {
        thread_cycle::attach_cycle(&mut path, first, last, ref_top, root, p, plan, &passes, &f, &sg, stock);
    }
    thread_dips::require_record(&plan.dips, &path)?;
    if plan.taper != 0.0 && path.threads.is_empty() {
        return Err(GenError::Invalid(
            "a tapered thread needs the thread cycle record that states its taper, and the passes \
             did not lay as planned - cut it straight, or check the window"
                .into(),
        ));
    }
    Ok(path)
}
