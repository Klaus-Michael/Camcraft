//! How many kinds of each operation family stand in the ribbon row (flow
//! v1 2.2, slice 21): the most used kinds of every family first, then one
//! more for each family in turn while the row has room, so that no gap
//! stays that a kind could fill. The kinds that do not fit wait under the
//! family's "More". Pure arithmetic on the kit's own panel widths; the kit's
//! `ribbon::fit` still handles a window that is too narrow for this.
//! Provenance: our own design notes (flow v1 2.2); no outside source.

use solidcraft_ui_kit::ribbon as kit;

/// One family as the fit sees it: the button widths of its kinds, in row
/// order, and how many of them come before any family gets an extra one.
pub(super) struct FamilyWidths {
    pub kinds: Vec<f32>,
    pub first: usize,
}

impl FamilyWidths {
    /// The width of the family's group with `shown` kinds, and "More"
    /// (`more` wide) when some kinds are left out.
    fn width(&self, shown: usize, more: f32) -> f32 {
        let mut buttons: Vec<f32> = self.kinds.iter().copied().take(shown).collect();
        if shown < self.kinds.len() {
            buttons.push(more);
        }
        kit::panel_width(&buttons) + kit::PANEL_GAP
    }
}

/// The number of kinds that each family shows in `room` points. Each family
/// starts with one kind; the families then grow in turn, first up to their
/// `first`, then to all of their kinds. The result depends only on the
/// widths, so the row never flickers.
pub(super) fn shown(families: &[FamilyWidths], more: f32, room: f32) -> Vec<usize> {
    let mut out: Vec<usize> = families.iter().map(|f| f.kinds.len().min(1)).collect();
    let used = |out: &[usize]| -> f32 { families.iter().zip(out).map(|(f, n)| f.width(*n, more)).sum() };
    for all in [false, true] {
        loop {
            let mut grew = false;
            for (i, f) in families.iter().enumerate() {
                let goal = if all { f.kinds.len() } else { f.first.min(f.kinds.len()) };
                let Some(now) = out.get(i).copied().filter(|n| *n < goal) else { continue };
                // The last kind takes the place of "More", so the step to
                // all kinds can fit where the step to one more does not.
                for next in [now + 1, f.kinds.len()] {
                    let mut trial = out.clone();
                    if let Some(n) = trial.get_mut(i) {
                        *n = next;
                    }
                    if used(&trial) <= room {
                        out = trial;
                        grew = true;
                        break;
                    }
                }
            }
            if !grew {
                break;
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn family(kinds: usize, first: usize) -> FamilyWidths {
        FamilyWidths { kinds: vec![60.0; kinds], first }
    }

    /// Every width: the row never takes more than its room once the smallest
    /// row fits, and it never leaves room that one more kind could fill.
    #[test]
    fn no_gap_stays_that_a_kind_could_fill() {
        let row = [family(13, 6), family(3, 3), family(3, 2), family(14, 4), family(1, 1)];
        let more = 66.0;
        let used = |n: &[usize]| -> f32 { row.iter().zip(n).map(|(f, n)| f.width(*n, more)).sum() };
        let least = used(&[1, 1, 1, 1, 1]);
        for room in 0..2600_u16 {
            let room = f32::from(room);
            let n = shown(&row, more, room);
            if room < least {
                assert_eq!(n, [1, 1, 1, 1, 1], "{room}");
                continue;
            }
            assert!(used(&n) <= room, "{room}: {n:?}");
            for i in 0..row.len() {
                if n[i] < row[i].kinds.len() {
                    let mut next = n.clone();
                    next[i] += 1;
                    assert!(used(&next) > room, "{room}: family {i} could show one more: {n:?}");
                    // The last kind takes the place of "More": that step too.
                    let mut all = n.clone();
                    all[i] = row[i].kinds.len();
                    assert!(used(&all) > room, "{room}: family {i} could show all its kinds: {n:?}");
                }
            }
        }
    }

    #[test]
    fn every_family_gets_its_first_kinds_before_one_gets_more() {
        let row = [family(13, 6), family(3, 3), family(3, 2), family(1, 1)];
        for room in 700..1400_u16 {
            let n = shown(&row, 66.0, f32::from(room));
            if n[0] > 6 {
                assert!(n[1] == 3 && n[2] >= 2, "{room}: {n:?}");
            }
        }
    }

    /// With the same step for each family, none shows more than its first
    /// kinds (and not yet all of its kinds) while another has fewer than
    /// its first.
    #[test]
    fn no_family_passes_its_first_kinds_before_each_has_them() {
        let row = [family(20, 6), family(20, 3), family(20, 4)];
        for room in 0..1800_u16 {
            let n = shown(&row, 66.0, f32::from(room));
            let past = n.iter().zip(&row).any(|(n, f)| *n > f.first && *n < f.kinds.len());
            if past {
                assert!(n.iter().zip(&row).all(|(n, f)| *n >= f.first.min(f.kinds.len())), "{room}: {n:?}");
            }
        }
    }

    #[test]
    fn a_wide_row_shows_every_kind_and_a_narrow_one_keeps_one_of_each() {
        let row = [family(13, 6), family(3, 3)];
        assert_eq!(shown(&row, 66.0, 5000.0), [13, 3]);
        assert_eq!(shown(&row, 66.0, 0.0), [1, 1]);
        assert_eq!(shown(&[], 66.0, 100.0), Vec::<usize>::new());
    }
}
