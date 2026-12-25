//! Modal state interpreter that executes decoded RS-274/ISO 6983 blocks into `cl::Toolpath` sections.
//! Provenance: block execution order and modal group semantics from RS-274/NGC (NISTIR 6556 §3.8) and ISO 6983.

use std::collections::HashSet;

use camcraft_geometry::geometry::Point3;
use camcraft_geometry::geometry::units::{from_display, Unit, MM_PER_INCH};

use crate::block::{decode_block, DecodedBlock, PathControlG, StopOrEnd};
use crate::comp::CompState;
use crate::cycle::ActiveCycle;
use crate::domain::{check_feed, check_len, check_options};
use crate::lexer::{ParsedLine, tokenize, tokenize_line};
use crate::section::SectionBuilder;
use crate::types::{
    DwellEvent, GcodeError, LineMap, ModalState, MotionMode, MoveLine,
    ParseOptions, ParsedProgram, ParsedSection, PathControlMode, ProgramEnd, StopEvent,
};

pub(crate) struct Interpreter<'a> {
    pub(crate) options: &'a ParseOptions,
    pub(crate) max_moves: Option<usize>,
    /// Cycle expansion work that did not produce a stored move.
    pub(crate) cycle_move_overhead: usize,
    /// Machine origins of `G54`..`G59`: the caller's values, then each program `G10 L2`.
    pub(crate) wcs_table: crate::offset_data::WcsTable,
    pub(crate) modal: ModalState,
    pub(crate) pos: Point3,
    /// The A index of an indexed 4th axis (#5091), degrees.
    pub(crate) index_a: f64,
    pub(crate) index_turns: Vec<crate::types::IndexTurn>,
    pub(crate) active_cycle: Option<ActiveCycle>,
    /// The motion mode before the active canned cycle; `G80` in the cycle group returns to it.
    pub(crate) motion_before_cycle: MotionMode,
    program_number: Option<u32>,
    pub(crate) sections: Vec<ParsedSection>,
    pub(crate) closed_section_moves: usize,
    pub(crate) current: SectionBuilder,
    pub(crate) dwells: Vec<DwellEvent>,
    stops: Vec<StopEvent>,
    pub(crate) passive_m: Vec<crate::types::PassiveMEvent>,
    ended: Option<ProgramEnd>,
    pub(crate) tools: Vec<u32>,
    pub(crate) seen_tools: HashSet<u32>,
    path_tolerances: Vec<crate::types::PathToleranceEvent>,
    pub(crate) comp: CompState,
}

impl<'a> Interpreter<'a> {
    fn new(options: &'a ParseOptions, max_moves: Option<usize>) -> Self {
        let modal = ModalState::from_dialect(&options.dialect);
        let pos = options.dialect.initial_position;
        let wcs_table = crate::offset_data::wcs_table(&options.references);
        let mut current = SectionBuilder::new(0, pos, &modal);
        current.work_origin = wcs_table.known(modal.work_offset);
        Self {
            options,
            max_moves,
            cycle_move_overhead: 0,
            wcs_table,
            modal,
            pos,
            index_a: 0.0,
            index_turns: Vec::new(),
            active_cycle: None,
            motion_before_cycle: MotionMode::None,
            program_number: None,
            sections: Vec::new(),
            closed_section_moves: 0,
            current,
            dwells: Vec::new(),
            stops: Vec::new(),
            passive_m: Vec::new(),
            ended: None,
            tools: Vec::new(),
            seen_tools: HashSet::new(),
            path_tolerances: Vec::new(),
            comp: CompState::default(),
        }
    }

    fn step_line(&mut self, parsed: &ParsedLine) -> Result<(), GcodeError> {
        let block = decode_block(parsed, self.options)?;
        self.step_block(&block)
    }

    pub(crate) fn move_work(&self) -> usize {
        self.closed_section_moves
            .saturating_add(self.current.move_lines.len())
            .saturating_add(self.held_move_count())
            .saturating_add(self.cycle_move_overhead)
    }

    pub(crate) fn step_block(&mut self, b: &DecodedBlock) -> Result<(), GcodeError> {
        let line = b.line;
        if self.ended.is_some() {
            if b.is_percent || !b.has_executable_words() {
                return Ok(());
            }
            return Err(GcodeError::Syntax {
                line,
                message: "executable words after program end (M2/M30)".to_string(),
            });
        }
        if b.is_percent {
            return Ok(());
        }
        if let Some(n) = b.program_number {
            if self.program_number.is_none() {
                self.program_number = Some(n);
            }
            return Ok(());
        }
        if !b.has_executable_words() {
            return Ok(());
        }

        self.apply_modal_setup(b)?;
        self.apply_tool_and_aux(b)?;
        self.comp_block(b)?;
        if !self.comp_holds_moves() {
            self.sync_section();
        }
        self.execute_motion(b)?;
        self.refuse_frame_change_while_held(line)?;
        self.refuse_comp_at_a_index(line)?;

        if let Some(se) = b.stop_or_end {
            let after_move = self.current.builder.moves_len().checked_sub(1);
            match se {
                StopOrEnd::Stop(kind) => {
                    self.refuse_while_held(line, "a program stop (M0/M1)")?;
                    self.stops.push(StopEvent { line, kind, section: self.current.index, after_move });
                }
                StopOrEnd::EndM2 => {
                    self.active_cycle = None;
                    self.modal.motion = MotionMode::None;
                    self.ended = Some(ProgramEnd::M2);
                }
                StopOrEnd::EndM30 => {
                    self.active_cycle = None;
                    self.modal.motion = MotionMode::None;
                    self.ended = Some(ProgramEnd::M30);
                }
            }
        }
        self.record_passive_m(b)?;
        Ok(())
    }

    fn apply_modal_setup(&mut self, b: &DecodedBlock) -> Result<(), GcodeError> {
        let line = b.line;
        if let Some(u) = b.units {
            self.modal.units = Some(u);
        }
        if let Some(fm) = b.feed_mode {
            self.modal.feed_mode = fm;
        }
        if let Some(pl) = b.plane {
            self.guard_cycle_plane(b, pl)?;
            self.modal.plane = pl;
        }
        if let Some(d) = b.distance {
            self.modal.distance = d;
        }
        if let Some(ac) = b.arc_center {
            self.modal.arc_center = ac;
        }
        if let Some(cr) = b.cycle_return {
            self.modal.cycle_return = cr;
        }
        if let Some(w) = b.work_offset {
            self.change_work_offset(line, w)?;
        }
        if let Some(pc) = b.path_control {
            self.modal.path_control = match pc {
                PathControlG::ExactStop => PathControlMode::ExactStop,
                PathControlG::Continuous => {
                    let tol = match b.p {
                        Some(p) => {
                            if !p.is_finite() || p < 0.0 {
                                return Err(GcodeError::InvalidModal {
                                    line,
                                    message: format!("G64 P tolerance ({p}) must be non-negative"),
                                });
                            }
                            let u = self.require_unit(line)?;
                            Some(check_len(line, "G64 P tolerance", from_display(p, u))?)
                        }
                        None => None,
                    };
                    if let Some(q) = b.q {
                        if !q.is_finite() || q < 0.0 {
                            return Err(GcodeError::InvalidModal {
                                line,
                                message: format!("G64 Q tolerance ({q}) must be non-negative"),
                            });
                        }
                        let _ = self.require_unit(line)?;
                    }
                    PathControlMode::Continuous { tolerance_mm: tol }
                }
            };
            self.path_tolerances.push(crate::types::PathToleranceEvent { line, mode: self.modal.path_control });
        }
        if let Some(f) = b.f {
            if !f.is_finite() || f <= 0.0 {
                return Err(GcodeError::InvalidModal {
                    line,
                    message: format!("feed rate F ({f}) must be positive"),
                });
            }
            let u = self.require_unit(line)?;
            self.modal.feed_rate_mm_min = Some(check_feed(line, scale_rate(f, u))?);
        }
        if let Some(s) = b.s {
            if !s.is_finite() || s < 0.0 {
                return Err(GcodeError::InvalidModal {
                    line,
                    message: format!("spindle speed S ({s}) must be non-negative"),
                });
            }
            self.modal.spindle_rpm = Some(s);
        }
        Ok(())
    }

    pub(crate) fn require_unit(&self, line: usize) -> Result<Unit, GcodeError> {
        self.modal.units.ok_or(GcodeError::MissingUnitMode { line })
    }

    pub(crate) fn require_feed(&self, line: usize, what: &str) -> Result<f64, GcodeError> {
        self.modal
            .feed_rate_mm_min
            .filter(|f| f.is_finite() && *f > 0.0)
            .ok_or_else(|| GcodeError::InvalidModal {
                line,
                message: format!("{what} requires a positive active feed rate F"),
            })
    }

    /// True once any move was emitted in the program.
    pub(crate) fn has_moved(&self) -> bool {
        !self.sections.is_empty() || self.current.has_moves()
    }

    fn finish(mut self) -> ParsedProgram {
        // An empty last section is kept only when a dwell, stop or passive M code names it.
        let idx = self.current.index;
        let named = self.dwells.iter().any(|d| d.section == idx)
            || self.stops.iter().any(|s| s.section == idx)
            || self.passive_m.iter().any(|m| m.section == idx);
        if self.current.has_moves() || named {
            self.sections.push(self.current.finish());
        }
        let mut entries = Vec::new();
        for (sec_idx, sec) in self.sections.iter().enumerate() {
            for (move_idx, &line) in sec.move_lines.iter().enumerate() {
                entries.push(MoveLine {
                    section: sec_idx,
                    move_index: move_idx,
                    line,
                });
            }
        }
        ParsedProgram {
            program_number: self.program_number,
            sections: self.sections,
            line_map: LineMap { entries },
            dwells: self.dwells,
            stops: self.stops,
            passive_m: self.passive_m,
            ended: self.ended,
            tools: self.tools,
            final_modal: self.modal,
            index_turns: self.index_turns,
            path_tolerances: self.path_tolerances,
        }
    }
}

fn scale_rate(v: f64, unit: Unit) -> f64 {
    match unit {
        Unit::Millimeters => v,
        Unit::Inches => v * MM_PER_INCH,
    }
}

pub fn interpret(program: &str, options: &ParseOptions) -> Result<ParsedProgram, GcodeError> {
    run(program, options, None)
}

pub(crate) fn interpret_bounded(
    program: &str,
    options: &ParseOptions,
    max_moves: usize,
) -> Result<ParsedProgram, GcodeError> {
    run(program, options, Some(max_moves))
}

fn run(
    program: &str,
    options: &ParseOptions,
    max_moves: Option<usize>,
) -> Result<ParsedProgram, GcodeError> {
    check_options(options)?;
    let mut interp = Interpreter::new(options, max_moves);
    let mut line = 0;
    if crate::subprogram::needed(program, options) {
        line = crate::subprogram::execute(&mut interp, program)?;
    } else if let Some(limit) = max_moves {
        for (index, raw) in program.lines().enumerate() {
            line = index + 1;
            interp.step_line(&tokenize_line(line, raw)?)?;
            check_move_budget(line, interp.move_work(), limit)?;
        }
    } else {
        for parsed in tokenize(program)? {
            line = parsed.line;
            interp.step_line(&parsed)?;
        }
    }
    interp.comp_end(line)?;
    if let Some(limit) = interp.max_moves {
        check_move_budget(line, interp.move_work(), limit)?;
    }
    Ok(interp.finish())
}

pub(crate) fn check_move_budget(line: usize, used: usize, max_moves: usize) -> Result<(), GcodeError> {
    if used > max_moves {
        return Err(GcodeError::OutOfRange {
            line,
            message: format!("program exceeds the {max_moves}-move budget"),
        });
    }
    Ok(())
}
