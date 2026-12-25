//! Torch dwell records (#5053): the torch holds still, lit, at the end of
//! one move of a torch span - the optional dwell of the corner path rule
//! (#4583) at a sharp corner. The moves stay the truth: a dwell commands
//! no motion, it only stops the motion for a time.
//!
//! Provenance: our own record, specced from public plasma practice -
//! SheetCam's public plasma manual (the corner path rule may pause at the
//! corner, behaviour only) and the LinuxCNC G-code reference (a dwell is
//! a timed stop in seconds, G4 P). No vendor CAM output was read.

use super::mark::dwell_ok;

/// One dwell: the torch stands still, lit, for `secs` seconds after
/// `moves[at]`, a move inside one torch span.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TorchDwell {
    pub at: usize,
    pub secs: f64,
}

/// The dump's and the stream's word.
pub const DWELL_WORD: &str = "DWELL";

impl TorchDwell {
    /// The `; DWELL <ms>` line after the dwell's move (no newline).
    #[must_use]
    pub fn line(&self) -> String {
        format!("; {}", word(self.secs))
    }
}

/// The record's text without the `; `: `DWELL <ms>`.
#[must_use]
pub fn word(secs: f64) -> String {
    format!("{DWELL_WORD} {}", (secs * 1000.0).round() as i64)
}

/// Read a record (the text after `; `, or a stream line): `Some(secs)`
/// for a dwell, `None` when it is not one. A malformed dwell is an error.
pub fn parse(line: &str) -> Result<Option<f64>, String> {
    let mut it = line.split_whitespace();
    if it.next() != Some(DWELL_WORD) {
        return Ok(None);
    }
    let ms = it.next().ok_or("DWELL needs a time in ms")?;
    let secs = ms.parse::<i64>().map(|n| n as f64 / 1000.0).map_err(|_| format!("DWELL time {ms:?} is not whole ms"))?;
    if it.next().is_some() {
        return Err("DWELL takes one word".into());
    }
    if !dwell_ok(secs) {
        return Err(format!("DWELL {ms} must lie from 1 ms to {} s", super::mark::MAX_MARK_DWELL));
    }
    Ok(Some(secs))
}

/// Take a dump's dwell (#5053) after the last of the `moves` read so far,
/// in the torch span lit at move `on`: it needs a lit move of its own.
pub(super) fn take(secs: f64, moves: usize, on: Option<usize>, plasma: Option<&mut super::PlasmaCut>) -> Result<(), String> {
    let (Some(on), Some(p)) = (on, plasma) else {
        return Err("DWELL outside a lit torch span".into());
    };
    let at = moves.checked_sub(1).filter(|&at| at >= on && p.dwells.last().is_none_or(|d| d.at < at));
    let Some(at) = at else {
        return Err("DWELL needs a lit move of its own before it".into());
    };
    p.dwells.push(TorchDwell { at, secs });
    Ok(())
}

/// Does every dwell state a time from 1 ms to [`super::MAX_MARK_DWELL`],
/// follow a move inside one lit `(on, off)` range, and come in strictly
/// increasing order (one dwell per move)?
#[must_use]
pub fn dwells_sane(dwells: &[TorchDwell], lit: &[(usize, usize)]) -> bool {
    dwells.iter().enumerate().all(|(i, d)| {
        dwell_ok(d.secs)
            && lit.iter().any(|&(on, off)| on <= d.at && d.at <= off)
            && (i == 0 || dwells[i - 1].at < d.at)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cl::text::{from_text, to_text};
    use crate::cl::{ContourRole, Move, MoveKind, PlasmaCut, Signal, SignalSpan, Toolpath, TorchSpan};
    use crate::geometry::Point3;

    fn path(dwells: Vec<TorchDwell>) -> Toolpath {
        let p = |x: f64, z: f64| Point3::new(x, 0.0, z);
        let moves = vec![
            Move::new(MoveKind::Rapid, p(0.0, 5.0), p(0.0, 1.0), None),
            Move::new(MoveKind::Feed, p(0.0, 1.0), p(1.0, 1.0), Some(1000.0)),
            Move::new(MoveKind::Feed, p(1.0, 1.0), p(2.0, 1.0), Some(500.0)),
            Move::new(MoveKind::Feed, p(2.0, 1.0), p(3.0, 1.0), Some(1000.0)),
            Move::new(MoveKind::Rapid, p(3.0, 1.0), p(3.0, 5.0), None),
        ];
        let mut t = Toolpath::new(moves);
        t.plasma = Some(PlasmaCut {
            kerf: 1.5,
            torches: vec![TorchSpan { contour: 0, role: ContourRole::Open, parent: None, on: 1, off: 3, small: None, tabbed: false }],
            signals: vec![SignalSpan { first: 2, last: 2, signal: Signal::ThcLock }],
            dwells,
            ..PlasmaCut::default()
        });
        t
    }

    #[test]
    fn a_dwell_round_trips_the_dump_inside_its_lock() {
        let t = path(vec![TorchDwell { at: 2, secs: 0.25 }]);
        let text = to_text(&t).unwrap();
        assert!(text.contains("Feed 2000 0 1000 F500000\n; DWELL 250\n; THC ON\n"), "{text}");
        assert_eq!(from_text(&text).unwrap().plasma, t.plasma);
        let plain = to_text(&path(Vec::new())).unwrap();
        assert!(!plain.contains("DWELL"), "no dwell, no record: {plain}");
    }

    #[test]
    fn a_dwell_outside_a_lit_span_or_badly_timed_is_refused() {
        let text = to_text(&path(vec![TorchDwell { at: 2, secs: 0.25 }])).unwrap();
        let dark = text.replace("; DWELL 250\n", "").replace("Rapid 3000 0 5000\n", "Rapid 3000 0 5000\n; DWELL 250\n");
        assert!(from_text(&dark).unwrap_err().why.contains("lit torch"), "a dwell after the torch is out");
        for bad in ["; DWELL 0", "; DWELL -5", "; DWELL 60001", "; DWELL 0.5", "; DWELL", "; DWELL 250 X"] {
            let t = text.replace("; DWELL 250", bad);
            assert!(from_text(&t).is_err(), "{bad} must refuse");
        }
        let twice = text.replace("; DWELL 250\n", "; DWELL 250\n; DWELL 100\n");
        assert!(from_text(&twice).is_err(), "two dwells after one move");
        let lit = [(1, 3)];
        assert!(dwells_sane(&[TorchDwell { at: 1, secs: 0.1 }, TorchDwell { at: 3, secs: 60.0 }], &lit));
        assert!(!dwells_sane(&[TorchDwell { at: 4, secs: 0.1 }], &lit), "past the torch off");
        assert!(!dwells_sane(&[TorchDwell { at: 2, secs: f64::NAN }], &lit));
        assert!(!dwells_sane(&[TorchDwell { at: 2, secs: 0.1 }, TorchDwell { at: 1, secs: 0.1 }], &lit), "out of order");
    }
}
