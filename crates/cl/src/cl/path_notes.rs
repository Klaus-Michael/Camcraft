//! The builder's notes (moved from `path.rs` by #7479, the 400-line
//! law), and the notes named after the fact (#7479): a law that states
//! its verdict once per path (`note_once`) can be read per level when
//! the caller prefixes what one level said. Also the kind of a path note
//! (#7072), split from `path.rs` (400-line law):
//! the generator says, when it writes a note, whether the note only
//! informs or whether the path leaves material uncut that it was asked to
//! cut. The kind is data from the generator; no reader reads the text.
//!
//! Provenance: the Prime Directive's "mark it incomplete" law; our own
//! builder design and path container; no outside source.

use super::{PathBuilder, Toolpath};

/// What a path note says about the cut.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoteKind {
    /// Only information: the path still cuts all that it was asked to
    /// cut (for example an entry that ramps in place of a plunge).
    Info,
    /// Lost coverage: the path leaves material uncut that it was asked
    /// to cut (a refused entry, an uncut flank, a region not marched).
    /// Such a path is incomplete and never reads `ok`.
    LostCoverage,
}

impl PathBuilder {
    /// State something about the path being built (M8.1): a
    /// substitution the moves alone cannot show - an entry motion that
    /// could not be honored and the motion taken in its place. Notes
    /// ride the finished path to the status line; they are never
    /// geometry and never posted. Log, never silence.
    pub fn note(&mut self, msg: impl Into<String>) {
        self.notes.push(msg.into());
    }

    /// [`note`](Self::note) unless the very same statement was already
    /// made on this path: a law that fires per level or per pass is
    /// said once, not once per occurrence.
    pub fn note_once(&mut self, msg: &str) {
        if !self.notes.iter().any(|n| n == msg) {
            self.notes.push(msg.to_owned());
        }
    }

    /// The notes stated so far.
    pub fn notes(&self) -> &[String] {
        &self.notes
    }

    /// Prefix every note stated since `mark` (an earlier
    /// `notes().len()`) with `prefix`. A prefixed note no longer equals
    /// its bare text, so the next occurrence of the same law, at a later
    /// level, is stated again under its own prefix. A `mark` past the end
    /// touches nothing. A lost-coverage note keeps its mark: its entry in
    /// `lost` takes the same prefix.
    pub fn tag_notes_since(&mut self, mark: usize, prefix: &str) {
        for n in self.notes.iter_mut().skip(mark) {
            if let Some(l) = self.lost.iter_mut().rev().find(|l| **l == *n) {
                l.insert_str(0, prefix);
            }
            n.insert_str(0, prefix);
        }
    }
}

impl PathBuilder {
    /// [`note`](Self::note) with its kind: a [`NoteKind::LostCoverage`]
    /// note also goes into the finished path's `lost` list.
    pub fn note_as(&mut self, kind: NoteKind, msg: impl Into<String>) {
        let msg = msg.into();
        if kind == NoteKind::LostCoverage {
            self.lost.push(msg.clone());
        }
        self.notes.push(msg);
    }

    /// A [`NoteKind::LostCoverage`] note.
    pub fn note_lost(&mut self, msg: impl Into<String>) {
        self.note_as(NoteKind::LostCoverage, msg);
    }

    /// The lost-coverage notes stated so far.
    pub fn lost(&self) -> &[String] {
        &self.lost
    }
}

impl Toolpath {
    /// The kind of `note`, a note of this path: lost coverage when the
    /// generator wrote it so, else information.
    #[must_use]
    pub fn note_kind(&self, note: &str) -> NoteKind {
        if self.lost.iter().any(|n| n == note) { NoteKind::LostCoverage } else { NoteKind::Info }
    }

    /// True when a generator marked a note of this path as lost coverage.
    #[must_use]
    pub fn lost_coverage(&self) -> bool {
        !self.lost.is_empty()
    }

    /// Carry the lost-coverage notes of a joined or copied path into this
    /// one (each text once), so a merge never drops the mark.
    pub fn take_lost(&mut self, from: Vec<String>) {
        for n in from {
            if !self.lost.contains(&n) {
                self.lost.push(n);
            }
        }
    }

    /// Give `to` the notes of this path, with their kinds: a path that is
    /// rebuilt from this one (a multi-axis stamp, a rotary lay) keeps the
    /// lost mark. Returns `to`'s notes, for the rebuilder's own notes.
    pub fn copy_notes_to<'a>(&self, to: &'a mut Toolpath) -> &'a mut Vec<String> {
        to.notes = self.notes.clone();
        to.take_lost(self.lost.clone());
        &mut to.notes
    }

    /// Add the notes of this path, with their kinds, to `to`'s notes.
    pub fn extend_notes_to(&self, to: &mut Toolpath) {
        to.notes.extend(self.notes.iter().cloned());
        to.take_lost(self.lost.clone());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::Point3;

    #[test]
    fn each_note_keeps_the_kind_its_generator_gave_it() {
        let mut b = PathBuilder::new(Point3::new(0.0, 0.0, 10.0));
        b.note("entry: ramp along the pass instead");
        b.note_lost("rings: 2 ring entries refused");
        b.note_as(NoteKind::Info, "said once");
        assert_eq!(b.lost(), ["rings: 2 ring entries refused".to_owned()]);
        let mut path = b.finish();
        assert_eq!(path.notes.len(), 3, "a lost note is also a note");
        assert_eq!(path.lost, vec!["rings: 2 ring entries refused".to_owned()]);
        assert_eq!(path.note_kind("rings: 2 ring entries refused"), NoteKind::LostCoverage);
        assert_eq!(path.note_kind("entry: ramp along the pass instead"), NoteKind::Info);
        assert!(path.lost_coverage());

        // A join carries each lost note once.
        path.take_lost(vec!["rings: 2 ring entries refused".to_owned(), "raster: 1 sample refused".to_owned()]);
        assert_eq!(path.lost.len(), 2, "{:?}", path.lost);

        let quiet = PathBuilder::new(Point3::new(0.0, 0.0, 10.0)).finish();
        assert!(!quiet.lost_coverage() && Toolpath::default().lost.is_empty());
    }

    /// A WCS copy, a move and a rotation of a path keep its lost notes; the
    /// copies of one path say each lost note once.
    #[test]
    fn a_lost_note_survives_each_copy_and_transform() {
        use crate::cl::{Move, MoveKind};
        use crate::cl::transform;
        let lost = "rings: 3 ring entries refused".to_owned();
        let mut path = Toolpath::new(vec![
            Move::new(MoveKind::Rapid, Point3::new(0.0, 0.0, 10.0), Point3::new(0.0, 0.0, 1.0), None),
            Move::new(MoveKind::Feed, Point3::new(0.0, 0.0, 1.0), Point3::new(5.0, 0.0, 1.0), Some(100.0)),
            Move::new(MoveKind::Rapid, Point3::new(5.0, 0.0, 1.0), Point3::new(5.0, 0.0, 10.0), None),
        ]);
        path.notes.push(lost.clone());
        path.lost.push(lost.clone());
        let moved = transform::translate(&path, [10.0, 0.0, 0.0]).expect("translate");
        assert_eq!(moved.lost, vec![lost.clone()]);
        let turned = transform::transform_xy(&path, 1.0, 2.0, 90.0, crate::geo2d::Point2::new(0.0, 0.0)).expect("rotate");
        assert_eq!(turned.lost, vec![lost.clone()]);
        let copied = transform::copies(&path, &[[0.0, 0.0, 0.0], [20.0, 0.0, 0.0], [40.0, 0.0, 0.0]], 10.0).expect("copies");
        assert_eq!(copied.lost, vec![lost]);
    }

    #[test]
    fn a_tagged_note_is_said_again_at_the_next_level() {
        let mut b = PathBuilder::new(Point3::new(0.0, 0.0, 0.0));
        b.note_once("before");
        let mark = b.notes().len();
        b.note_once("entry: blocked");
        b.tag_notes_since(mark, "level R 3.000: ");
        let mark = b.notes().len();
        b.note_once("entry: blocked");
        b.tag_notes_since(mark, "level R 2.000: ");
        b.tag_notes_since(99, "never: ");
        assert_eq!(b.notes(), ["before", "level R 3.000: entry: blocked", "level R 2.000: entry: blocked"]);

        // A lost note tagged per level keeps its lost mark under its prefix.
        let mark = b.notes().len();
        b.note_lost("rings: 1 ring entry refused");
        b.tag_notes_since(mark, "level R 1.000: ");
        let path = b.finish();
        assert_eq!(path.lost, ["level R 1.000: rings: 1 ring entry refused".to_owned()]);
        assert_eq!(path.note_kind("level R 1.000: rings: 1 ring entry refused"), NoteKind::LostCoverage);
    }
}
