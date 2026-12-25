//! #8249 part 1: one "Keep the cut off the tool's tip" choice on the
//! rotary ball kinds. At its tip a ball nose cuts at almost no surface
//! speed, so a turning part is often cut off the tool's centre line,
//! by one of two methods that do the same job: TILT the tool (the lead
//! and side tilt angles, stored as `lead_deg` / `lag_deg`, #8075) or
//! SHIFT it beside the part's axis (`lateral_shift`, #6037). Only one
//! can be used (#7342: generate refuses both,
//! `camcraft_app::operation::rotary_flow_lean`), so the page draws one
//! drop-down - Off / Tilt the tool / Shift the tool - and below it only
//! the chosen method's rows and one line on what it does on the machine.
//!
//! The stored fields are unchanged; the choice is read from them
//! ([`read`]). The drop-down writes nothing but Off: picking the other
//! method only opens its rows, and the old method stays in the program
//! until the user sets a value of the new one ([`settle`]), so a
//! misclick never changes the NC. What a pick or a value takes out is
//! kept aside ([`Aside`], UI memory, never saved) while the page stays
//! on the operation; picking a method again after Off brings it back.
//! A project that states both reads [`Method::Both`]: both rows stay
//! open so either can be cleared, and generate keeps refusing it.
//! `docs/decisions/8249-off-tip-choice.md` has the choices.
//!
//! Provenance: our own UI over the operation parameter model (the
//! reporter's words on #8249); no vendor material or text.

use super::fields::*;
use super::kind_editors::pose_rows::{LEAD, MAX_TILT, SIDE_TILT, SIDE_TILT_SIGN};

/// The row's label, and the drop-down's accessible name.
pub(crate) const ROW: &str = "Keep the cut off the tool's tip";
/// The temp-data key the page stores the open operation's name under,
/// so the memory of one operation never restores into another.
pub(crate) const OP_KEY: &str = "off_tip_op";

/// One line per method: what it does on the machine.
pub(crate) const OFF_LINE: &str = "Off: the tool cuts on its centre line, over the part's axis - a ball nose's tip, which barely moves";
pub(crate) const TILT_LINE: &str = "Tilt: the tool leans by the angles below. 5-axis: both rotaries move. 4-axis table: the lead turns about the rotary, a side tilt is refused. Mill-turn spindle C: refused";
pub(crate) const SHIFT_LINE: &str = "Shift: the tool stays upright and moves the value below off the part's axis, so the ball's side cuts. Needs a stated rotation axis";
pub(crate) const BOTH_LINE: &str = "a tilt and a shift are both set (a project from before they excluded each other): generate refuses this - set one of them to 0, or pick above the method to keep";
/// Rotary Guided's both-set line: only Shift can be picked there.
pub(crate) const GUIDED_BOTH_LINE: &str = "a tilt and a shift are both set: generate refuses this - set the lead and side tilt to 0, or pick Shift above to keep the shift";
/// Under Tilt while a shift is still stored (and the other way round).
pub(crate) const SHIFT_STAYS: &str = "the lateral shift stays in the program until you set a tool lead or side tilt angle here; then it is set aside";
pub(crate) const TILT_STAYS: &str = "the tool lead and side tilt stay in the program until you set a lateral shift here; then they are set aside";
/// Under Off while a turned-off value is kept aside.
pub(crate) const KEPT: &str = "the values you turned off are kept while this page is open: pick their method again to get them back";
/// Rotary Guided: why Tilt cannot be picked.
pub(crate) const GUIDED_NO_TILT: &str = "no Tilt on Rotary Guided yet: a stated lead or side tilt is refused at generate";

/// The method the page shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Method {
    Off,
    Tilt,
    Shift,
    /// Both stated (an old project, MCP): needs a fix, never offered.
    Both,
}

impl Method {
    /// The drop-down's words.
    pub(crate) const fn words(self) -> &'static str {
        match self {
            Method::Off => "Off",
            Method::Tilt => "Tilt the tool",
            Method::Shift => "Shift the tool",
            Method::Both => "Both set - fix",
        }
    }
}

/// The three stored values the choice reads: degrees, degrees, mm.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Values {
    pub lead: f64,
    pub lag: f64,
    pub shift: f64,
}

impl Values {
    fn tilted(&self) -> bool {
        self.lead != 0.0 || self.lag != 0.0
    }
    fn shifted(&self) -> bool {
        self.shift != 0.0
    }
}

/// The method the stored values state.
#[must_use]
pub(crate) fn read(v: Values) -> Method {
    match (v.tilted(), v.shifted()) {
        (true, true) => Method::Both,
        (true, false) => Method::Tilt,
        (false, true) => Method::Shift,
        (false, false) => Method::Off,
    }
}

/// The page's memory for one operation (UI only, never saved).
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Aside {
    /// The method picked whose rows are open, while its values are 0.
    pub pick: Option<Method>,
    /// A lead and side tilt taken out by Off or by a shift.
    pub tilt: Option<(f64, f64)>,
    /// A shift taken out by Off or by a tilt.
    pub shift: Option<f64>,
}

/// The method the drop-down shows: Both wins (it needs a fix), then an
/// open pick, then what the values state.
#[must_use]
pub(crate) fn shown(v: Values, a: &Aside) -> Method {
    match (read(v), a.pick) {
        (Method::Both, _) => Method::Both,
        (_, Some(p @ (Method::Tilt | Method::Shift))) => p,
        (m, _) => m,
    }
}

/// A pick in the drop-down. Off clears both methods and keeps them
/// aside. Tilt or Shift opens that method's rows and writes nothing,
/// except: from Both it clears the other method (generate refused the
/// program, so no NC changes), and from Off it brings back what Off
/// took out.
pub(crate) fn pick(to: Method, v: &mut Values, a: &mut Aside) {
    let was = read(*v);
    match to {
        Method::Off => {
            if v.tilted() {
                a.tilt = Some((v.lead, v.lag));
            }
            if v.shifted() {
                a.shift = Some(v.shift);
            }
            *v = Values { lead: 0.0, lag: 0.0, shift: 0.0 };
            a.pick = None;
        }
        Method::Tilt => {
            if was == Method::Both {
                a.shift = Some(v.shift);
                v.shift = 0.0;
            } else if let (Method::Off, Some((lead, lag))) = (was, a.tilt) {
                (v.lead, v.lag) = (lead, lag);
            }
            a.pick = Some(Method::Tilt);
        }
        Method::Shift => {
            if was == Method::Both {
                a.tilt = Some((v.lead, v.lag));
                (v.lead, v.lag) = (0.0, 0.0);
            } else if let (Method::Off, Some(s)) = (was, a.shift) {
                v.shift = s;
            }
            a.pick = Some(Method::Shift);
        }
        Method::Both => {}
    }
}

/// After the rows: a value the user set in the shown method takes the
/// other method out of the program (kept aside), so the two are never
/// stored together by the page. Shown Tilt with a shift stored is only
/// an open pick (a stored tilt with it reads Both), so a tilt here is
/// one the user just set; the same for Shift.
pub(crate) fn settle(shown: Method, v: &mut Values, a: &mut Aside) {
    match shown {
        Method::Tilt if v.tilted() && v.shifted() => {
            a.shift = Some(v.shift);
            v.shift = 0.0;
        }
        Method::Shift if v.shifted() && v.tilted() => {
            a.tilt = Some((v.lead, v.lag));
            (v.lead, v.lag) = (0.0, 0.0);
        }
        _ => {}
    }
}

/// The memory slot: the operation it belongs to and the values the page
/// left, so a change from outside the page (an undo, an MCP edit, the
/// next operation) starts it fresh.
#[derive(Clone, Debug, Default)]
struct Slot {
    op: String,
    left: Option<(f64, f64, f64)>,
    aside: Aside,
}

fn slot_id() -> egui::Id {
    egui::Id::unique("off_tip_slot")
}

/// The memory for the values `v` on the open operation.
fn recall(ui: &Ui, v: Values) -> Aside {
    let op: Option<String> = ui.data(|d| d.get_temp(egui::Id::unique(OP_KEY)));
    let s: Slot = ui.data(|d| d.get_temp(slot_id())).unwrap_or_default();
    let fresh = Some(s.op.as_str()) != op.as_deref() || s.left != Some((v.lead, v.lag, v.shift));
    if fresh { Aside::default() } else { s.aside }
}

fn keep(ui: &Ui, v: Values, aside: Aside) {
    let op: String = ui.data(|d| d.get_temp(egui::Id::unique(OP_KEY))).unwrap_or_default();
    ui.data_mut(|d| d.insert_temp(slot_id(), Slot { op, left: Some((v.lead, v.lag, v.shift)), aside }));
}

/// The drop-down row. `tilt_reason` disables Tilt with its reason
/// (Rotary Guided). Returns the method picked, if one was (picking the
/// shown one again changes nothing: [`pick`] writes only from Off or Both).
fn choice_row(ui: &mut Ui, id: &str, now: Method, tilt_reason: Option<&str>) -> Option<Method> {
    let mut picked = None;
    // The caption stands over the drop-down: in the label column it
    // would be cut, and it is the row that says what the methods are for.
    captioned(ui, ROW, |ui| {
        let r = super::layout::kit_menu(ui, id, now.words(), CTRL_W, |ui| {
            for m in [Method::Off, Method::Tilt, Method::Shift] {
                let open = !(m == Method::Tilt && tilt_reason.is_some());
                let row = ui.add_enabled(open, egui::Button::selectable(now == m, m.words()));
                let row = match tilt_reason {
                    Some(why) if !open => row.on_disabled_hover_text(why),
                    _ => row,
                };
                if row.clicked() {
                    picked = Some(m);
                }
            }
        });
        super::layout::name_by_row(ui, r)
    });
    picked
}

/// The lead and side tilt rows (and Rotary Flow's max tilt).
fn tilt_rows(ui: &mut Ui, lead: &mut f64, lag: &mut f64, max_tilt: Option<&mut f64>) {
    prop_row(ui, LEAD, |ui| num_unit(ui, lead, "°"));
    hint(ui, "a tool angle, not the lead-in/out arc: lean with the feed, off the radial from the axis - tips the shank away from the wall ahead of the cut. On a one-rotary (4-axis) table the lead turns the tool about the rotary only, to the side the pass turns; a pass that runs along the axis, or turns both ways, is refused. A negative lead leans the tool back, trailing the cut");
    prop_row(ui, SIDE_TILT, |ui| num_unit(ui, lag, "°"));
    hint(ui, &format!("a tool angle: lean across the feed, off the radial - clears the wall the tool has just cut. {SIDE_TILT_SIGN} It tilts toward the rotary axis, so a one-rotary machine (a 4-axis table, or a mill-turn's C) cannot reach it: generate refuses it by name there"));
    if let Some(max_tilt) = max_tilt {
        prop_row(ui, MAX_TILT, |ui| num_unit(ui, max_tilt, "°"));
        hint(ui, "the cone the spindle may open from the radial: a lead or side tilt past it folds onto the cone's edge. It limits the tilt only");
    }
}

fn shift_row(ui: &mut Ui, u: Unit, shift: &mut f64) {
    prop_row(ui, "Lateral shift", |ui| num(ui, u, shift));
    hint(ui, "+ is the front (machine -Y, on an A axis about +X), - the back; the heights stay the radial component");
}

/// The values of one page, borrowed from its params.
pub(super) struct Rows<'a> {
    pub lead: &'a mut f64,
    pub lag: &'a mut f64,
    /// Rotary Flow's max tilt; None on a kind with no tilt (Guided).
    pub max_tilt: Option<&'a mut f64>,
    pub shift: &'a mut f64,
}

/// The choice, its line, and the chosen method's rows. `tilt_reason`
/// holds Tilt off on a kind that has none (Rotary Guided).
pub(super) fn rows(ui: &mut Ui, u: Unit, id: &str, r: Rows<'_>, tilt_reason: Option<&str>) {
    let Rows { lead, lag, max_tilt, shift } = r;
    let mut v = Values { lead: *lead, lag: *lag, shift: *shift };
    let mut aside = recall(ui, v);
    if let Some(to) = choice_row(ui, id, shown(v, &aside), tilt_reason) {
        pick(to, &mut v, &mut aside);
    }
    let now = shown(v, &aside);
    let (tilt_on, shift_on) = match now {
        Method::Off => (false, false),
        Method::Tilt => (true, false),
        Method::Shift => (false, true),
        Method::Both => (true, true),
    };
    let line = match now {
        Method::Off => OFF_LINE,
        Method::Tilt => tilt_reason.unwrap_or(TILT_LINE),
        Method::Shift => SHIFT_LINE,
        Method::Both if tilt_reason.is_some() => GUIDED_BOTH_LINE,
        Method::Both => BOTH_LINE,
    };
    consequence(ui, line);
    if let (Some(why), false) = (tilt_reason, now == Method::Tilt) {
        consequence(ui, why); // the held-off Tilt's reason, without a hover
    }
    match now {
        Method::Tilt if v.shifted() => consequence(ui, SHIFT_STAYS),
        Method::Shift if v.tilted() => consequence(ui, TILT_STAYS),
        Method::Off if aside.tilt.is_some() || aside.shift.is_some() => consequence(ui, KEPT),
        _ => {}
    }
    if tilt_on {
        tilt_rows(ui, &mut v.lead, &mut v.lag, max_tilt);
    }
    if shift_on {
        shift_row(ui, u, &mut v.shift);
    }
    settle(now, &mut v, &mut aside);
    (*lead, *lag, *shift) = (v.lead, v.lag, v.shift);
    keep(ui, v, aside);
}
