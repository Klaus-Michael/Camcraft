//! Issue #2824, the Rotary Flow kernel: flow lines between picked
//! helical guide chains on a rotor, unwrapped about a STATED axis
//! (the #2772 seam - the axis is a parameter, never fitted), aligned
//! by the nearest whole turn, pushed out radially until the
//! closest-point oracle clears, and linked on the retract cylinders.
//!
//! A directory suite: the rotor laws (`rotor`), the swept-ball and
//! approach proofs (`sweep`), the guide laws - closed laps, the
//! band width at every knot, extreme coordinates (`guides`) - and
//! the #2829 multi-band and single-chain laws (`bands`) and the #6037
//! lateral shift laws (`shift`) and the #6600 buried-station laws on a
//! twisted part (`twisted`) and the #6762 tangential lead (`lead`)
//! share one binary and one fixture module.
//! The #6461 Rotary Guided kernel's suite (`rotary_guided`, a
//! sub-directory of this suite) joins this binary and reads the same
//! fixture.
//!
//! Gate map (M4.4): covers camcraft_motion::multiaxis (rotary_flow,
//! the #2824 kernel, and rotary_guided, the #6461 kernel) on this
//! crate's own fixtures.
//! Lane shape (M4.4): the default tests run in seconds; the rotor
//! envelope scan rides the heavy lane.

mod bands;
mod cut_sense;
mod fixture;
mod flat_chord;
mod flat_shapes;
mod flat_stepdown;
mod guides;
mod lead;
mod lean;
mod lobes;
mod rotary_guided;
mod lead_pose; // #6762 part 1b: the lead under a lean or a shift (apart from #7385's line).
mod rotor;
mod seams;
mod shift;
mod spiral_band;
mod spiral_edges;
mod spiral_rotors;
mod stock_exit;
mod sweep;
mod twisted;

// The radial stock to leave (#7409).
mod leave;

// The radial stepdown (#7470).
mod stepdown;
mod stepdown_groove;
// The stepdown of the spiral link styles (#8033).
mod stepdown_spiral;
// What a spiral level meets, on an independent stock model (#8033).
mod stepdown_engage;

// The stepdown plans its pattern once (#7573).
mod stepdown_once;

// A lean on the stepdown levels (#7342 on #7470).
mod stepdown_lean;
// The stepdown's air read by station, and under a lean (#7574).
mod stepdown_station;

// A flat end mill and a bull nose (#7523 slice 2).
mod flat_tool;
mod flat_tool_oracle;
// The stepdown after earlier operations of its setup (#7511).
mod stepdown_prior;
