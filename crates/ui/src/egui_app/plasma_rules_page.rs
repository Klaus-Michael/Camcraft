//! The plasma path rules and action points (#4583) on the operation page
//! (#5055): the small-hole THC lock, the corner rule (and its dwell,
//! #5053) and the cut end rule on Passes, the lead-in rule on Lead in /
//! Lead out, and the list of action points on Passes. Every value edits
//! the page draft; Apply rides the command history (EditOperationParams,
//! undoable). A feed factor shows as a percent of the cut feed.
//!
//! Provenance: our own UI over our own path-rule parameters (LinuxCNC
//! Plasma Primer THC guidance; SheetCam TNG manual for the rule names);
//! no vendor text.

use super::fields::*;
use camcraft_app::geo2d::Point2;
use camcraft_app::plasma::{ActionPoint, CornerRule, EndRule, LeadInRule, PathRules};

/// The most action points the page adds.
const MAX_POINTS: usize = 256;

/// A feed factor (0..1] as a percent row. Written back only on an edit,
/// so a percent round trip never dirties the draft by a rounding ulp.
fn factor_row(ui: &mut Ui, label: &str, f: &mut f64) {
    let shown = *f * 100.0;
    let mut pct = shown;
    prop_row(ui, label, |ui| num_unit(ui, &mut pct, "%"));
    if pct != shown {
        *f = pct / 100.0;
    }
}

fn on_off<T>(ui: &mut Ui, label: &str, slot: &mut Option<T>, make: impl FnOnce() -> T) -> bool {
    let mut on = slot.is_some();
    check_row(ui, label, &mut on);
    match (on, slot.is_some()) {
        (false, _) => *slot = None,
        (true, false) => *slot = Some(make()),
        _ => {}
    }
    on
}

/// The corner rule, the cut end rule, the small-hole lock and the action
/// points: the Passes tab.
pub(super) fn pass_rows(ui: &mut Ui, u: Unit, rules: &mut PathRules) {
    check_row(ui, "Lock THC on small holes", &mut rules.small_hole_thc_lock);
    on_off(ui, "Corner rule", &mut rules.corner, || CornerRule { angle: 90.0, feed: 0.5, before: 2.0, after: 2.0, thc_lock: true, dwell: None });
    if let Some(c) = &mut rules.corner {
        prop_row(ui, "Corner under angle", |ui| num_unit(ui, &mut c.angle, "deg"));
        factor_row(ui, "Corner feed", &mut c.feed);
        prop_row(ui, "Corner before", |ui| num(ui, u, &mut c.before));
        prop_row(ui, "Corner after", |ui| num(ui, u, &mut c.after));
        check_row(ui, "Corner THC lock", &mut c.thc_lock);
        // #5053: the optional dwell at each ruled corner, seconds.
        on_off(ui, "Corner dwell", &mut c.dwell, || 0.25);
        if let Some(w) = &mut c.dwell {
            prop_row(ui, "Corner dwell time", |ui| num_unit(ui, w, "s"));
        }
    }
    on_off(ui, "Cut end rule", &mut rules.cut_end, || EndRule { distance: 10.0, feed: 0.5, thc_lock: true });
    if let Some(e) = &mut rules.cut_end {
        prop_row(ui, "Cut end distance", |ui| num(ui, u, &mut e.distance));
        factor_row(ui, "Cut end feed", &mut e.feed);
        check_row(ui, "Cut end THC lock", &mut e.thc_lock);
    }
    hint(ui, "a corner under the angle, the last stretch of a cut and the small holes run at a share of the feed; the THC lock holds the torch height there; the corner dwell stops the lit torch at the corner; the rules need the computer's kerf offset (not G41/G42)");
    action_rows(ui, u, &mut rules.actions);
}

/// One row set for each action point, then the add button.
fn action_rows(ui: &mut Ui, u: Unit, points: &mut Vec<ActionPoint>) {
    let mut remove = None;
    for (i, a) in points.iter_mut().enumerate() {
        let n = i + 1;
        prop_row(ui, &format!("Action point {n} X"), |ui| num(ui, u, &mut a.at.x));
        prop_row(ui, &format!("Action point {n} Y"), |ui| num(ui, u, &mut a.at.y));
        prop_row(ui, &format!("Action point {n} length"), |ui| num(ui, u, &mut a.length));
        factor_row(ui, &format!("Action point {n} feed"), &mut a.feed);
        check_row(ui, &format!("Action point {n} THC lock"), &mut a.thc_lock);
        let mut name = a.signal.clone().unwrap_or_default();
        text_row(ui, &format!("Action point {n} signal"), &mut name, &format!("plasma.action.{n}.signal"), 120.0);
        if name != a.signal.clone().unwrap_or_default() {
            a.signal = if name.is_empty() { None } else { Some(name) };
        }
        prop_row(ui, &format!("Action point {n}"), |ui| {
            if button(ui, format!("Remove action point {n}")).clicked() {
                remove = Some(i);
            }
        });
    }
    if let Some(i) = remove {
        points.remove(i);
    }
    prop_row(ui, "Action points", |ui| {
        if button_enabled(ui, points.len() < MAX_POINTS, "Add action point").clicked() {
            points.push(ActionPoint { at: Point2::new(0.0, 0.0), length: 10.0, feed: 1.0, thc_lock: true, signal: None });
        }
    });
    hint(ui, "an action point acts on the stretch of the cut nearest its position, for this length: a feed factor, the THC lock and a named signal (A-Z, 0-9, _)");
}

/// The lead-in rule: the Lead in / Lead out tab.
pub(super) fn lead_rows(ui: &mut Ui, rules: &mut PathRules) {
    on_off(ui, "Lead-in rule", &mut rules.lead_in, || LeadInRule { feed: 0.5, thc_lock: true });
    if let Some(l) = &mut rules.lead_in {
        factor_row(ui, "Lead-in feed", &mut l.feed);
        check_row(ui, "Lead-in THC lock", &mut l.thc_lock);
    }
}
