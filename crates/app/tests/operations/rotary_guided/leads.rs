//! #6762 part 2: Rotary Guided's tangential lead through the operation
//! layer, on the hand-change bar. With the lead on, the passes enter and
//! leave along proven half circles - the kernel's notes count them - and
//! the program still verifies with nothing that holds the post (the
//! simulation and verify read the lead moves). The lead edits the
//! generation stamp; off leaves the stamp, the program and the golden
//! NC (`golden`) as they were.

use camcraft_app::cl::MoveKind;
use camcraft_app::model;
use camcraft_app::multiaxis::RotaryLead;
use camcraft_app::operation::OpParams;

use super::{MICROARC, generate};
use crate::common::twisted_bar::{self, guided, hand_change};

fn with_lead(lead: RotaryLead) -> OpParams {
    let mut p = guided(0.0, None);
    if let OpParams::RotaryGuided { pass_lead, .. } = &mut p {
        *pass_lead = lead;
    }
    p
}

fn stamp(world: &flecs_ecs::prelude::World) -> Option<camcraft_app::operation::GenStamp> {
    let e = model::find_by_name(world, "OP").expect("op");
    let op = model::operation_of(world, &e).expect("operation");
    camcraft_app::operation::current_stamp(world, &op.tool, &op.src, &op.params, "OP", op.setup.as_deref())
}

#[test]
fn the_lead_on_writes_tangent_leads_that_verify_clean_and_edits_the_stamp() {
    let off = twisted_bar::world_on(0, hand_change, with_lead(RotaryLead::None), MICROARC);
    let on = twisted_bar::world_on(0, hand_change, with_lead(RotaryLead::Tangential { radius: 0.5 }), MICROARC);
    let (p_off, _) = generate(&off).unwrap_or_else(|e| panic!("the lead-off passes generate: {e}"));
    let (p_on, warns) = generate(&on).unwrap_or_else(|e| panic!("the lead-on passes generate: {e}"));
    let held: Vec<_> = warns.iter().filter(|w| w.blocks_post()).collect();
    assert!(held.is_empty(), "verify holds the post on the leads: {held:?}");
    let notes = p_on.notes.join("\n");
    let written = notes
        .split("tangential leads of 0.500 mm radius - ")
        .nth(1)
        .and_then(|t| t.split(' ').next())
        .and_then(|n| n.parse::<usize>().ok())
        .unwrap_or_else(|| panic!("the lead count is said: {notes}"));
    assert!(written > 0, "the bar takes lead-ins: {notes}");
    let plunges = |p: &camcraft_app::cl::Toolpath| p.moves.iter().filter(|m| m.kind == MoveKind::Plunge).count();
    assert_eq!(plunges(&p_on), plunges(&p_off), "a lead-in replaces a plunge onto the part with one onto its circle");
    assert!(p_on.moves.len() > p_off.moves.len(), "the leads add their chords");
    assert!(!p_off.notes.iter().any(|n| n.contains("tangential lead")), "the lead off says nothing");
    let (s_off, s_on) = (stamp(&off), stamp(&on));
    assert!(s_off.is_some() && s_on.is_some(), "both ops stamp");
    assert_ne!(s_off, s_on, "a lead edit regenerates");
    let other = twisted_bar::world_on(0, hand_change, with_lead(RotaryLead::Tangential { radius: 0.75 }), MICROARC);
    assert_ne!(stamp(&other), s_on, "the radius is in the stamp");
}
