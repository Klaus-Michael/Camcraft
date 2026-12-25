//! Issue #6461, the Rotary Guided kernel (slice 1 of #6460): passes
//! end to end, steered by picked guide chains through one twist
//! function of the axial station, spaced on the pushed-out ball
//! centres, guarded and proved. Joined to the Rotary Flow suite (one
//! binary, one fixture module): the guide and twist laws (`guides`),
//! the spacing laws (`spacing`), the cusp on a steep screw (`screw`),
//! the flute and end laws (`flutes`),
//! every refusal by its words (`refusals`) and the two checks only one
//! law reads - the final proof and the walked jump law (`guards`) -
//! share the part builders of `parts`. The #6466 containment (the
//! angular and radial bands, their refusals) is `containment`; the
//! bands under the #6464 link options are `containment_links`. The
//! #7176 end stops are `ends`; the jump law over the travel along the
//! cylinder under twisting guides (#7340) is `leads`.
//!
//! Provenance: our own test layout (AGENTS.md "New tests join a
//! directory suite"); the parts are elementary radial height fields
//! and helicoids, built here.

mod avoid;
mod avoid_leave;
mod containment;
mod containment_links;
mod ends;
mod flutes;
mod guards;
mod guides;
mod leads;
mod links;
mod one_way;
// #6762 part 2: the tangential lead-in and lead-out.
mod tangent_lead;
// #7985: the tool column over the lead, end to end.
mod lead_column;
mod parts;
mod refusals;
mod screw;
mod spacing;

// The radial stock to leave (#7409).
mod leave;

// The radial stepdown (#7471).
mod stepdown;
mod stepdown_avoid;
mod stepdown_refusals;
mod stepdown_shank;
