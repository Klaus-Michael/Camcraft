//! The ribbon's operation families (flow v1 2.2, slice 21): one labelled
//! row, no tabs. The machine of the active setup decides the families; the
//! row never follows the selection inside a setup. Each family lists every
//! kind that the machine runs, the most used first; the first of them stand
//! in the row and the rest wait under the family's "More".
//! Provenance: our own design notes (flow v1 2.2, flow v2 3.1); no HSMWorks
//! material involved.

use camcraft_app::machine::Kind;
use camcraft_app::operation::{KindInfo, OpType, Section};

/// One operation family of the row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Family {
    /// The catalog section that names the family (its menu's key).
    pub section: Section,
    /// Every kind of the family that the machine runs, as registry indices:
    /// the user's pins first, then the most used first.
    pub kinds: Vec<usize>,
    /// How many of them a 1366-point window shows before any other family
    /// gets one more (flow v1 2.2).
    pub first: usize,
}

/// The families left to right, each with its kinds in order of use and the
/// number that a 1366-point window shows. A kind that is missing here still
/// gets its place, after the listed ones (`kinds_of`).
const ROW: [(Section, usize, &[OpType]); 11] = [
    (
        Section::Mill2D,
        6,
        &[
            OpType::Face,
            OpType::Contour,
            OpType::Pocket,
            OpType::Adaptive2D,
            OpType::Slot,
            OpType::Chamfer2D,
            OpType::Trace,
            OpType::Offset2D,
            OpType::Engrave,
            OpType::Circular,
            OpType::TrochoidalSlot,
            OpType::VCarve,
            OpType::SlotUndercut,
        ],
    ),
    (Section::Turning, 7, &[
        OpType::Facing,
        OpType::ProfileRough,
        OpType::ProfileFinish,
        OpType::GrooveRough,
        OpType::GrooveFinish,
        OpType::Threading,
        OpType::Part,
    ]),
    (Section::Drilling, 3, &[OpType::Drill, OpType::Bore, OpType::Thread]),
    (Section::Mill3D, 2, &[OpType::Pocket3D, OpType::Finish3D]),
    (Section::MultiAxis, 4, &[]),
    (Section::Probing, 1, &[]),
    (Section::Plasma, 2, &[]),
    (Section::WireEdm, 1, &[]),
    (Section::Sinker, 2, &[]),
    (Section::Waterjet, 1, &[]),
    (Section::Laser, 1, &[]),
];

/// The family that shows a kind: its catalog section, but the Thread mill
/// stands with the hole work, where a machinist looks for it (flow v1 2.2).
#[must_use]
pub fn family_of(kind: OpType) -> Section {
    if kind == OpType::Thread { Section::Drilling } else { kind.info().section }
}

/// The short word of a family (2D, 3D, Drill ...). The section's full name
/// stays in the tips and in the Operations menu.
#[must_use]
pub fn section_word(s: Section) -> &'static str {
    match s {
        Section::Mill2D => "2D",
        Section::Mill3D => "3D",
        Section::Drilling => "Drill",
        Section::Probing => "Probe",
        other => other.label(),
    }
}

/// The kinds of the family `s` that a `machine` runs, the user's `pinned`
/// kinds first (in pin order), then in order of use.
#[must_use]
pub fn kinds_of(s: Section, machine: Kind, pinned: &[usize]) -> Vec<usize> {
    let order = ROW.iter().find(|(at, ..)| *at == s).map_or(&[][..], |(_, _, order)| *order);
    let mut kinds: Vec<(usize, usize)> = KindInfo::ALL
        .iter()
        .enumerate()
        .filter(|(_, k)| family_of(k.ty) == s && k.admits(machine))
        .map(|(i, k)| (order.iter().position(|t| *t == k.ty).unwrap_or(order.len()), i))
        .collect();
    kinds.sort_unstable();
    let kinds: Vec<usize> = kinds.into_iter().map(|(_, i)| i).collect();
    let pins = pinned.iter().copied().filter(|i| kinds.contains(i));
    pins.chain(kinds.iter().copied().filter(|i| !pinned.contains(i))).collect()
}

/// The families of a setup on a machine of kind `machine`, left to right.
/// `turns`: the machine states a rotary axis (`setup_mount::has_rotary`).
/// Without one, and in a document with no machine, the row has no Multi-axis
/// family; the Operations menu and the command search still list its kinds.
#[must_use]
pub fn families(machine: Kind, turns: bool, pinned: &[usize]) -> Vec<Family> {
    ROW.iter()
        .filter(|(s, ..)| turns || *s != Section::MultiAxis)
        .map(|(s, first, _)| Family { section: *s, kinds: kinds_of(*s, machine, pinned), first: *first })
        .filter(|f| !f.kinds.is_empty())
        .collect()
}

/// The ribbon's view state.
#[derive(Clone, Debug, Default)]
pub struct RibbonView {
    /// The machine-type list under the machine type button is open.
    pub mode_open: bool,
    /// #5499: the ribbon is folded to the names of its groups. View state:
    /// kept in the user's view preferences, not undoable, not saved in the
    /// document.
    pub folded: bool,
    /// #5499: the command search field's text.
    pub search: String,
    /// #5499: the command search field is open (it has, or is about to
    /// get, the keyboard focus).
    pub search_open: bool,
    /// #5499: the search field takes the keyboard focus on its next draw.
    pub search_focus: bool,
    /// #5499: the highlighted result row of the search.
    pub search_sel: usize,
}

impl RibbonView {
    /// #5499: open the command search with the keyboard focus in it.
    pub fn open_search(&mut self) {
        self.search_open = true;
        self.search_focus = true;
    }

    /// #5499: close the command search and clear its text (Esc, or a
    /// command ran).
    pub fn close_search(&mut self) {
        self.search_open = false;
        self.search_focus = false;
        self.search.clear();
        self.search_sel = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::machine_modes::MACHINE_MODES;

    fn words(machine: Kind, turns: bool) -> Vec<&'static str> {
        families(machine, turns, &[]).iter().map(|f| section_word(f.section)).collect()
    }

    #[test]
    fn the_machine_decides_the_families() {
        assert_eq!(words(Kind::Mill, false), ["2D", "Drill", "3D", "Probe"]);
        assert_eq!(words(Kind::Mill, true), ["2D", "Drill", "3D", "Multi-axis", "Probe"]);
        assert_eq!(words(Kind::Lathe, true), ["Turning", "Drill"]);
        assert_eq!(words(Kind::WireEdm, false), ["Wire EDM"]);
        assert_eq!(words(Kind::MillTurn, true), ["2D", "Turning", "Drill", "3D", "Multi-axis", "Probe"]);
    }

    /// Every kind that a machine runs has exactly one place, and a kind that
    /// it cannot run has none (D30).
    #[test]
    fn every_kind_of_a_machine_has_one_family() {
        for (machine, caption, _) in MACHINE_MODES {
            let all: Vec<usize> = families(machine, true, &[]).into_iter().flat_map(|f| f.kinds).collect();
            for (i, k) in KindInfo::ALL.iter().enumerate() {
                let homes = all.iter().filter(|n| **n == i).count();
                assert_eq!(homes, usize::from(k.admits(machine)), "{caption}: {}", k.label);
            }
        }
    }

    #[test]
    fn the_most_used_kinds_come_first_and_a_pin_goes_before_them() {
        let names = |pins: &[usize]| -> Vec<&'static str> {
            kinds_of(Section::Mill2D, Kind::Mill, pins).into_iter().take(6).map(|i| KindInfo::ALL[i].caption).collect()
        };
        assert_eq!(names(&[]), ["Face", "Contour", "Pocket", "Adaptive", "Slot", "Chamfer"]);
        let engrave = OpType::Engrave as usize;
        assert_eq!(names(&[engrave]), ["Engrave", "Face", "Contour", "Pocket", "Adaptive", "Slot"]);
        let drill: Vec<OpType> = kinds_of(Section::Drilling, Kind::Mill, &[]).into_iter().map(|i| KindInfo::ALL[i].ty).collect();
        assert_eq!(drill, [OpType::Drill, OpType::Bore, OpType::Thread]);
    }
}
