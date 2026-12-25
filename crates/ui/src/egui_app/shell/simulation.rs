//! Simulation playback readouts, timeline cache and display markers.
//! Provenance: our own playback display code, moved from shell.rs.

use crate::state::State;

/// The playback place: `{op} · {verb}[ · A/B/C]`, the verb the current
/// segment reports (RAPID, the live feed through the units lens, DWELL n
/// s, END at the finish, STANDBY before the first move), and - since M5.1
/// stage G - the commanded letters whenever the head is off home. The
/// playback card (#5506) shows it over its timeline.
pub(crate) fn sim_place(
    sc: &camcraft_app::sim::Script,
    t: f64,
    unit: camcraft_app::units::Unit,
) -> String {
    let f = sc.at(t);
    let verb = match f.readout {
        camcraft_app::sim::Readout::Rapid => "RAPID".to_owned(),
        camcraft_app::sim::Readout::Feed(v) => {
            format!("F {} {}", camcraft_app::units::feed(v, unit), unit.feed_suffix())
        }
        camcraft_app::sim::Readout::Dwell(x) => format!("DWELL {x:.1} s"),
        camcraft_app::sim::Readout::Idle if f.done => "END".to_owned(),
        camcraft_app::sim::Readout::Idle => "STANDBY".to_owned(),
    };
    let op = f
        .op
        .and_then(|i| sc.ops.get(i))
        .map_or("(none)", |s| s.as_str());
    // The head's words, stated only while it is off home: a prismatic
    // program's readout is the exact string it always was. On a tilt
    // chain (#4500) the words are the machine's JOINT angles - the
    // solve the post's `chainAngles` runs, carried by the frame's
    // `rot` - and on every other machine the pose's own letters, the
    // mid-turn law's reading, exactly as the stage-G bar stated them.
    let pose = if camcraft_app::cl::is_vertical(&f.axis) {
        String::new()
    } else {
        match f.rot {
            Some(w) => format!(" · A{:.0} B{:.0} C{:.0}", w[0], w[1], w[2]),
            None => {
                let [a, b, c] = camcraft_app::cl::axis_to_angles(f.axis);
                format!(" · A{a:.0} B{b:.0} C{c:.0}")
            }
        }
    };
    // #6327: a pose a work-turning rotary cannot reach (a part along
    // its line) is named, never passed off as the machine's motion.
    let reach = match camcraft_app::sim_machine_view::play_turn(sc, t) {
        Some(camcraft_app::sim_machine_view::PlayTurn::Unreachable) => " · POSE NOT REACHABLE by turning the work",
        _ => "",
    };
    format!("{op} · {verb}{pose}{reach}")
}

/// The timeline for this document version: `sim_script` once per
/// `doc_version` bump, shared by the transport and the traced
/// playback, so no frame re-walks (or re-clones) every op's path.
pub(crate) fn cached_script(state: &mut State) -> std::sync::Arc<camcraft_app::sim::Script> {
    if let Some((v, sc)) = &state.sim_script_cache
        && *v == state.doc_version
    {
        return std::sync::Arc::clone(sc);
    }
    let sc = std::sync::Arc::new(sim_script(state));
    state.sim_script_cache = Some((state.doc_version, std::sync::Arc::clone(&sc)));
    sc
}

/// The playback marker's pose: the frame's program point and axis,
/// carried by the frame's work turn when it has one (#4266) - the same
/// pose the tool body draws from, one display frame. `None` past the
/// timeline (the caller draws no marker).
pub(crate) fn sim_marker_pose(sc: &camcraft_app::sim::Script, t: f64) -> Option<([f64; 3], [f64; 3])> {
    use camcraft_app::sim_machine_view::{PlayTurn, play_turn, turned_tool};
    let f = sc.at(t);
    let tip = [f.pos.x, f.pos.y, f.pos.z];
    match play_turn(sc, t) {
        Some(PlayTurn::Turned { work, angle }) => Some(turned_tool(tip, &work, angle)),
        _ => Some((tip, f.axis)),
    }
}

/// Rebuild the timeline from the live world (`cached_script` is the
/// per-frame door): the same
/// tree-order walk the post takes (hidden paths included - hidden is
/// display, not suppression; the law stands on `State::has_toolpaths`),
/// so the transport clock and the posted program count the same moves.
pub(crate) fn sim_script(state: &State) -> camcraft_app::sim::Script {
    use camcraft_app::{model, posting, setup, sim};
    let tr = sim::Traverse::from_machine(&posting::machine_value(&state.world));
    let paths: Vec<(String, camcraft_app::cl::Toolpath)> = setup::operation_order(&state.world)
        .into_iter()
        .filter_map(|(n, e)| model::toolpath_of(&state.world, &e).map(|tp| (n, tp.path)))
        .collect();
    let mut sc = sim::script(paths.iter().map(|(n, t)| (n.as_str(), t)), &tr);
    // #4266, display only: each op's work-turn line, when its machine
    // turns the work about one the gate would judge. `None` elsewhere.
    let turns: Vec<Option<sim::WorkTurn>> = sc.ops.iter().map(|name| work_turn_of(state, name)).collect();
    for seg in &mut sc.segs {
        seg.work = turns[seg.op];
    }
    sc
}

/// #4266, display only: the rotary axis line the operation's work
/// turns about - the very line the gate's posed-steel laws judge
/// (`fixture::rotary_axis_of`: the stated op/machine line through the
/// WCS origin, else the free fit), and only on a mounted machine that
/// states a work-turning rotary (`turns_part`, the machine editor's
/// flag). No machine, no work-turning rotary, a non-rotary kind, or a
/// degenerate line: `None` - the playback keeps today's tip-relative
/// draw, nothing guessed. #6865: an indexed (3+2) op has no rotary
/// kind, so it reads [`indexed_line`] instead.
fn work_turn_of(state: &State, op_name: &str) -> Option<camcraft_app::sim::WorkTurn> {
    use camcraft_app::{fixture, machine, model};
    let e = model::find_by_name(&state.world, op_name)?;
    let op = model::operation_of(&state.world, &e)?;
    let (_, m) = machine::of_setup(&state.world, op.setup.as_deref());
    let turns_work = m.is_some_and(|m| m.axes.iter().any(|a| a.rotary && a.turns_part == Some(true)));
    if !turns_work {
        return None;
    }
    let (origin, dir) = match fixture::rotary_axis_of(&state.world, &op) {
        Some(ax) => ([ax.origin.x, ax.origin.y, ax.origin.z], ax.dir),
        None => indexed_line(state, &op)?,
    };
    if !dir.iter().all(|d| d.is_finite()) || dir.iter().map(|d| d.abs()).sum::<f64>() < 1e-12 {
        return None;
    }
    Some(camcraft_app::sim::WorkTurn { origin, dir })
}

/// #6865, display only: the line an indexed (3+2) op's work turns
/// about - the machine's stated work-turning line through the WCS
/// origin (`rotary_stated::axis_lines_of`, the index-swing clause's
/// own reading) under which the op's tilted tool axis stands upright.
/// No tilt, or no stated line that stands it upright (a second rotary
/// needed): `None`, today's draw. An upright tilt turns by zero. The
/// collision laws read `fixture::rotary_axis_of`, which this does not
/// touch.
fn indexed_line(state: &State, op: &camcraft_app::schema::Operation) -> Option<([f64; 3], [f64; 3])> {
    let axis = op.params.tilt()?.frame()?.axis;
    let lines = camcraft_app::rotary_stated::axis_lines_of(&state.world, op.setup.as_deref(), None)?.ok()?;
    lines.into_iter().map(|(_, l)| ([l.origin.x, l.origin.y, l.origin.z], [l.dir.x, l.dir.y, l.dir.z])).find(
        |(_, dir)| camcraft_app::sim_machine_view::upright_turn(*dir, axis).is_some(),
    )
}

/// The move the G-code viewer's cursor points at, as the segment that
/// arrives at it: the last recorded position at or before the scroll
/// line, drawn from the one before that (so the highlight is the path's
/// own polyline, not a floating point - the first move's segment
/// collapses to its endpoint ring). None with no viewer up, the window
/// closed, or a map that holds no position yet. Pure, like the readout
/// - the viewport pass draws what this resolves, nothing more.
pub(crate) fn gcode_segment(state: &State) -> Option<([f64; 3], [f64; 3])> {
    let view = state.post_view.as_ref()?;
    if !view.open {
        return None;
    }
    let cursor = view.line.min(view.line_pos.len().saturating_sub(1));
    let mut to = None;
    let mut from = None;
    for (i, p) in view.line_pos.iter().enumerate() {
        if i > cursor {
            break;
        }
        if let Some(p) = p {
            from = to;
            to = Some(*p);
        }
    }
    let to = to?;
    Some((from.unwrap_or(to), to))
}
