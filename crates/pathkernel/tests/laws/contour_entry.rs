//! #8183, the entry laws of the contour recipe: an asked helix or ramp is the
//! kernel entry stage onto the start of the lead in of the first lap, and each
//! point and stretch of it lies in the region that the earlier passes swept.
//! A helix that does not fit is refused by name (never a smaller helix or a
//! plunge), an entry that leaves the swept region is refused by name, and no
//! entry asked gives the plan of before. Provenance: our own design record
//! `docs/decisions/8183-v2-contour-entry.md`; helical and ramp entries as in
//! public machining handbooks (Machinery's Handbook, milling entry practice).
//!
//! The setup is the one of `contour_recipe`: tool D8 (R 4), a round wall of
//! R 25, the stock left 0.2 by passes that cut the loops of the clearing
//! region; the level is 4 below the material top.

use super::boundary_field::{TOL, circle, p};
use super::contour_recipe::{Setup, recipe, refused, setup};
use super::finish_lap::{Clearing, loops_of};
use camcraft_pathkernel::entry::{ArcChoice, Entry, EntryChoice, EntryKind, EntryStage, HELIX_NO_ROOM, Heights, MaterialChoice, ROOM_TOL};
use camcraft_pathkernel::finish::{LeadIn, LeadKind};
use camcraft_pathkernel::recipe_contour::{ContourEntry, ContourLeads, ContourPlan, ContourRecipe, RECIPE_CONTOUR_ENTRY_UNCLEARED, contour_recipe};
use camcraft_pathkernel::{Point2, Region, Stage, Verdict};
use std::f64::consts::FRAC_PI_2;

/// The depth of the material top above the level.
const TOP: f64 = 4.0;

fn stage() -> EntryStage {
    EntryStage::new(Heights::new(TOP, 0.0, 10.0).unwrap(), ArcChoice::new(4.0, 90.0).unwrap(), TOL).unwrap()
}

fn choice(kind: EntryKind, angle: f64, radius: Option<f64>) -> EntryChoice {
    EntryChoice::new(kind, 0.0, Vec::new()).unwrap().with_material(MaterialChoice::new(angle, radius).unwrap())
}

/// The Arc lead of R 3: its start is in the swept region, within one tool
/// radius of a clearing cut (where the finish stage names a start).
fn arc() -> ContourLeads {
    ContourLeads { lead_in: LeadIn::new(LeadKind::Arc, 3.0, FRAC_PI_2).unwrap(), out_radius: 3.0, lift: 0.0, overlap: 0.0 }
}

/// A straight lead square to the wall of `length`, its lead out the same.
fn line(length: f64) -> ContourLeads {
    ContourLeads { lead_in: LeadIn::line(length).unwrap(), out_radius: length, lift: 0.0, overlap: 0.0 }
}

fn with<'a>(rc: ContourRecipe<'a>, e: &'a EntryChoice) -> ContourRecipe<'a> {
    ContourRecipe { entry: Some(ContourEntry { stage: stage(), choice: e }), ..rc }
}

/// The plan: done, with no fallback (a note of a refused try is allowed).
fn planned(rc: &ContourRecipe<'_>) -> ContourPlan {
    match contour_recipe(rc) {
        Ok(Verdict::Done { out, fallbacks, .. }) if fallbacks.is_empty() => out,
        Ok(v) => panic!("not done without a fallback: {v:?}"),
        Err(e) => panic!("refused: {}", e.text()),
    }
}

/// Each law of one planned entry: the asked kind, from the material top down
/// to the level, each point and stretch in the swept region, and its end at
/// the start of the lead in of the first lap.
fn check(plan: &ContourPlan, swept: &Region, kind: EntryKind) -> Entry {
    let e = plan.entry.clone().expect("an entry");
    assert_eq!(e.kind(), kind);
    let lead = e.lead().map(|l| l.pts()).unwrap_or_default();
    let path: Vec<_> = e.approach().last().into_iter().chain(e.descent()).chain(lead).collect();
    let room = swept.offset(ROOM_TOL).unwrap();
    let xy: Vec<Point2> = path.iter().map(|q| q.at()).collect();
    assert!(room.holds_path(&xy).unwrap(), "{kind:?}: the entry stays in the swept region");
    let first = path.first().expect("a point");
    assert!(first.depth() >= TOP - 1e-9, "{kind:?}: the descent starts at the material top: {}", first.depth());
    let end = path.last().expect("an end");
    let start = plan.finish.laps[0].lead_in()[0];
    assert!((end.at().x - start.x).hypot(end.at().y - start.y) <= 1e-9 && end.depth().abs() <= 1e-9, "{kind:?}: ends at the lead in start");
    assert!(path.windows(2).all(|w| w[1].depth() <= w[0].depth() + 1e-9), "{kind:?}: never rises");
    e
}

#[test]
fn contour_entry_an_asked_helix_on_a_roughed_round_pocket_ends_at_the_lead_in_in_swept_material() {
    let s = setup(circle(p(0.0, 0.0), 25.0), vec![]);
    let e = choice(EntryKind::Helix, 3.0, None);
    let plan = planned(&with(recipe(&s, &s.clearing, arc()), &e));
    let h = check(&plan, &s.clearing.swept, EntryKind::Helix);
    assert!(!h.arcs().is_empty(), "the helix keeps its exact arcs");
    assert!(h.lead().is_some(), "the helix ends with its flat circle");
}

#[test]
fn contour_entry_an_asked_ramp_walks_the_lead_in_in_swept_material() {
    let s = setup(circle(p(0.0, 0.0), 25.0), vec![]);
    for (leads, what) in [(arc(), "the Arc lead"), (line(3.0), "the straight lead")] {
        let e = choice(EntryKind::Ramp, 3.0, None);
        let plan = planned(&with(recipe(&s, &s.clearing, leads), &e));
        let r = check(&plan, &s.clearing.swept, EntryKind::Ramp);
        // No point of the ramp is steeper than its angle.
        let mut prev = r.approach()[0];
        for q in r.descent() {
            let run = (q.at().x - prev.at().x).hypot(q.at().y - prev.at().y);
            assert!(prev.depth() - q.depth() <= run * 3.0_f64.to_radians().tan() + 1e-9, "{what}: too steep at {:?}", q.at());
            prev = *q;
        }
    }
}

#[test]
fn contour_entry_a_helix_that_does_not_fit_is_refused_by_name_never_a_smaller_helix_or_a_plunge() {
    // The straight lead of 1 starts 1 from the lap: a helix of R 3 tangent
    // to it reaches past the wall, one of R 0.3 fits.
    let s = setup(circle(p(0.0, 0.0), 25.0), vec![]);
    let wide = choice(EntryKind::Helix, 3.0, Some(3.0));
    let e = refused(&with(recipe(&s, &s.clearing, line(1.0)), &wide));
    assert_eq!((e.stage(), e.reason()), (Stage::Entry, HELIX_NO_ROOM), "{}", e.text());
    assert!(e.text().contains("the helix entry of contour lap 1"), "{}", e.text());
    let small = choice(EntryKind::Helix, 3.0, Some(0.3));
    check(&planned(&with(recipe(&s, &s.clearing, line(1.0)), &small)), &s.clearing.swept, EntryKind::Helix);
}

/// The clearing of `s` with a core of R 17 left standing in the middle: the
/// lead in of R 3 starts at R 18, in the swept ring, and a helix of R 2
/// tangent to it reaches in to R 16.1, into the core.
fn cored(s: &Setup) -> Clearing {
    let swept = s.clearing.swept.difference(&Region::sweep(&[vec![p(0.0, 0.0)]], 17.0).unwrap()).unwrap();
    Clearing { cuts: loops_of(&swept), swept, places: vec![] }
}

#[test]
fn contour_entry_a_helix_through_material_that_no_pass_cleared_is_refused_by_name() {
    let s = setup(circle(p(0.0, 0.0), 25.0), vec![]);
    let c = cored(&s);
    let plain = planned(&recipe(&s, &c, arc()));
    let start = plain.finish.laps[0].lead_in()[0];
    assert!(start.x.hypot(start.y) > 17.5, "the lead in starts in the swept ring: {start:?}");
    let e = choice(EntryKind::Helix, 3.0, None);
    // The tool-centre room at the leave holds the helix; the swept region does not.
    let err = refused(&with(recipe(&s, &c, arc()), &e));
    assert_eq!((err.stage(), err.reason()), (Stage::Entry, RECIPE_CONTOUR_ENTRY_UNCLEARED), "{}", err.text());
    // The start is in cleared material: a ramp along the lead in plans there.
    assert!(plain.finish.laps[0].plunge().is_some(), "the finish names the start");
    let ramp = choice(EntryKind::Ramp, 3.0, None);
    check(&planned(&with(recipe(&s, &c, arc()), &ramp)), &c.swept, EntryKind::Ramp);
}

#[test]
fn contour_entry_none_asked_gives_the_plan_of_before() {
    let s = setup(circle(p(0.0, 0.0), 25.0), vec![]);
    let plain = planned(&recipe(&s, &s.clearing, arc()));
    assert!(plain.entry.is_none(), "no entry asked, none planned");
    let e = choice(EntryKind::Helix, 3.0, None);
    let entered = planned(&with(recipe(&s, &s.clearing, arc()), &e));
    assert_eq!((&entered.finish, &entered.arcs), (&plain.finish, &plain.arcs), "the entry changes no lap");
}
