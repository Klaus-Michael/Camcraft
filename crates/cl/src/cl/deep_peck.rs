//! The deep-hole pecking numbers of one hole (#4095), standing beside the
//! expanded chain: the Drill operation's optional "Deep-hole pecking" group.
//!
//! Provenance: the behaviour of a deep-hole peck with a shrinking peck, a
//! minimum peck, chip breaking, an advance stop and a deepened start, from
//! the published HEIDENHAIN iTNC 530 user manual 533 190-22 (cycle 205,
//! pp. 346-348) and the TNC 640 cycles manual 1303406-22 (pp. 95-101), read
//! for behaviour only. No vendor text and no vendor code is copied.

use crate::geometry::units::{self, Unit};

/// The optional group, in millimetres, as the operation states it. Every
/// value is a length except `preposition_feed` (mm/min). A hole's chain is
/// made from these by `camcraft_motion::drilling`; the record travels with
/// the cycle so that a cached path keeps what made it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DeepPeck {
    /// Decrement per peck: each peck after the first is this much shorter.
    pub decrement: f64,
    /// Minimum peck: the decrement never makes a peck shorter than this.
    pub min_peck: f64,
    /// Chip-break depth: feed this far, hop up, feed on. 0 = no chip breaking.
    pub chip_break_depth: f64,
    /// How far the hop up at each chip break goes.
    pub chip_break_retract: f64,
    /// Advance stop: the rapid back down into the hole stops this far above
    /// the depth already cut.
    pub advance_stop: f64,
    /// Deepened start: the first plunging depth counts from this far below
    /// the R plane. 0 = off.
    pub start_depth: f64,
    /// Feed of the move to the deepened start. `None` = the plunge feed.
    pub preposition_feed: Option<f64>,
}

/// The smallest length the group may state (mm): the resolution of the CL
/// text and of the posted coordinates. A smaller length is written as zero,
/// so the move it makes lands on the cut face (an advance stop) or is lost.
pub const MIN_LENGTH: f64 = super::text::TEXT_SCALE;

impl DeepPeck {
    /// Every number is finite (a cached or typed value that is not is not used).
    #[must_use]
    pub fn is_finite(&self) -> bool {
        [
            self.decrement,
            self.min_peck,
            self.chip_break_depth,
            self.chip_break_retract,
            self.advance_stop,
            self.start_depth,
        ]
        .iter()
        .all(|v| v.is_finite())
            && self.preposition_feed.is_none_or(f64::is_finite)
    }
}

impl DeepPeck {
    /// The by-name refusal of values that no chain can be made from, or
    /// `None` when the group is usable with a peck of `peck` mm. One law for
    /// the command door (validate early) and the generator's own door.
    /// Millimetres; [`Self::refusal_in`] speaks the document's unit.
    #[must_use]
    pub fn refusal(&self, peck: f64) -> Option<String> {
        self.refusal_in(peck, Unit::Millimeters)
    }

    /// [`Self::refusal`] with each value spelled in the document's `unit`
    /// at the display rounding (#740: stored values stay millimetres, the
    /// sentence is the edge).
    #[must_use]
    pub fn refusal_in(&self, peck: f64, unit: Unit) -> Option<String> {
        let l = |v: f64| format!("{} {}", units::len(v, unit, 3), unit.suffix());
        if !self.is_finite() || !peck.is_finite() {
            return Some("deep-hole pecking: every value must be a finite number".into());
        }
        if peck <= 0.0 {
            return Some("deep-hole pecking needs a Peck depth above zero".into());
        }
        let lengths = [
            ("decrement per peck", self.decrement),
            ("minimum peck", self.min_peck),
            ("chip-break depth", self.chip_break_depth),
            ("chip-break retract", self.chip_break_retract),
            ("deepened start", self.start_depth),
        ];
        if let Some((name, v)) = lengths.iter().find(|(_, v)| *v < 0.0) {
            return Some(format!("deep-hole pecking: the {name} {} must be zero or more", l(*v)));
        }
        // The posted resolution: a length above zero and under it is refused (zero = off).
        let all = [("peck depth", peck), ("advance stop", self.advance_stop)];
        if let Some((name, v)) = lengths.iter().chain(all.iter()).find(|(_, v)| *v > 0.0 && *v < MIN_LENGTH) {
            let (shown, floor) = (format!("{} {}", units::len(*v, unit, 6), unit.suffix()), l(MIN_LENGTH));
            return Some(format!(
                "deep-hole pecking: the {name} {shown} is under the posted resolution {floor}: state zero (off) or at least {floor}"
            ));
        }
        if self.preposition_feed.is_some_and(|f| f <= 0.0) {
            return Some("deep-hole pecking: the pre-positioning feed must be above zero (leave it empty for the plunge feed)".into());
        }
        if self.decrement > 0.0 && self.min_peck <= 0.0 {
            return Some("deep-hole pecking: a decrement per peck needs a minimum peck above zero".into());
        }
        if self.min_peck > peck {
            return Some(format!(
                "deep-hole pecking: the minimum peck {} is more than the peck depth {}",
                l(self.min_peck),
                l(peck)
            ));
        }
        if self.chip_break_depth > 0.0 {
            if !(self.chip_break_retract > 0.0 && self.chip_break_retract < self.chip_break_depth) {
                return Some(
                    "deep-hole pecking: the chip-break retract must be above zero and less than the chip-break depth".into(),
                );
            }
            if self.chip_break_depth >= peck {
                return Some(format!(
                    "deep-hole pecking: the chip-break depth {} must be less than the peck depth {}",
                    l(self.chip_break_depth),
                    l(peck)
                ));
            }
        }
        let smallest = if self.min_peck > 0.0 { peck.min(self.min_peck) } else { peck };
        if !(self.advance_stop > 0.0 && self.advance_stop < smallest) {
            return Some(format!(
                "deep-hole pecking: the advance stop {} must be above zero (zero would rapid onto the cut face) and less than the smallest peck {}",
                l(self.advance_stop),
                l(smallest)
            ));
        }
        None
    }
}

/// The CL text words of the group: ` DECR<um> MINP<um> CBD<um> CBR<um> ADV<um> SD<um>`
/// and ` PF<mm/min x1000>` when a feed is stated (the dump's own units).
pub(super) fn text_words(d: &DeepPeck) -> String {
    let q = |mm: f64| (mm / super::text::TEXT_SCALE).round() as i64;
    let mut s = format!(
        " DECR{} MINP{} CBD{} CBR{} ADV{} SD{}",
        q(d.decrement),
        q(d.min_peck),
        q(d.chip_break_depth),
        q(d.chip_break_retract),
        q(d.advance_stop),
        q(d.start_depth)
    );
    if let Some(f) = d.preposition_feed {
        s.push_str(&format!(" PF{}", (f * 1000.0).round() as i64));
    }
    s
}

/// Read one CL text word of the group into `slot` (`v` in millimetres, or
/// mm/min for `PF`). `false` when `key` is not a word of the group.
pub(super) fn read_text_word(slot: &mut Option<DeepPeck>, key: &str, v: f64) -> bool {
    if !matches!(key, "DECR" | "MINP" | "CBD" | "CBR" | "ADV" | "SD" | "PF") {
        return false;
    }
    let d = slot.get_or_insert(DeepPeck {
        decrement: 0.0,
        min_peck: 0.0,
        chip_break_depth: 0.0,
        chip_break_retract: 0.0,
        advance_stop: 0.0,
        start_depth: 0.0,
        preposition_feed: None,
    });
    match key {
        "DECR" => d.decrement = v,
        "MINP" => d.min_peck = v,
        "CBD" => d.chip_break_depth = v,
        "CBR" => d.chip_break_retract = v,
        "ADV" => d.advance_stop = v,
        "SD" => d.start_depth = v,
        _ => d.preposition_feed = Some(v),
    }
    true
}
