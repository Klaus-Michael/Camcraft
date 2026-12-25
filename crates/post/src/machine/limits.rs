//! Machine limit sanity checks, axis lookup, feed ceiling, and summary.
//!
//! Provenance: split out of `def` along the behavior seam so `def` stays
//! pure data; general machine-tool practice.

use super::def::{AxisLimits, Kind, Machine, kind};

impl Machine {
    /// Is every stated limit statable: finite rates, and strokes that
    /// run somewhere. The project reader gates on this BEFORE writing
    /// the world - a hand-edited machine that means nothing is a
    /// corrupt file, refused, never a checker that fails backwards.
    #[must_use]
    pub fn is_sane(&self) -> bool {
        self.tooling_refusal(None).is_none() && self.limits_sane()
    }

    /// #828: why the stored `tooling` keys cannot be meant, as
    /// `"key: rule"` (a default holder that no longer resolves in
    /// `lookup`, the caller's holder library; one off the stated mount),
    /// so a refusal names the key, not "a limit". With no lookup only
    /// the words are judged ([`Self::is_sane`]); every app door that
    /// stores a machine passes its library.
    #[must_use]
    pub fn tooling_refusal(&self, lookup: Option<super::HolderLookup>) -> Option<String> {
        super::mount_check(
            self.spindle_mount.as_deref(),
            self.default_holder.as_deref(),
            lookup,
        )
        .err()
        .or_else(|| super::reservations::validate(&self.reserved_tools).err())
        .or_else(|| super::marking_head::refusal(self))
        .or_else(|| self.default_coolant_refusal())
    }

    /// #3124: a stored `default_coolant` that the machine's own coded list
    /// cannot post (a project file or an `edit_machine` patch, which never
    /// pass the `.mch` reader), as `"key: rule"`.
    #[must_use]
    pub fn default_coolant_refusal(&self) -> Option<String> {
        let rule = self.default_coolant?.uncoded_rule(&self.coolants)?;
        Some(format!("tool_station.default_coolant: {rule}"))
    }

    fn limits_sane(&self) -> bool {
        let rate_ok = |r: Option<f64>| r.is_none_or(|x| x.is_finite() && x > 0.0);
        rate_ok(self.spindle_min)
            && rate_ok(self.spindle_max)
            && rate_ok(self.spindle_power)
            && rate_ok(self.max_tool_length)
            && rate_ok(self.max_tool_diameter)
            && rate_ok(self.spindle_d)
            && rate_ok(self.spindle_len)
            && rate_ok(self.arc_tolerance)
            && rate_ok(self.path_tolerance)
            && self
                .kind
                .as_deref()
                .is_none_or(|w| Kind::from_word(w).is_some())
            && self
                .controller_identity
                .as_ref()
                .is_none_or(|c| c.validate().is_ok())
            && self.coolants.iter().all(|c| !c.name.is_empty())
            && self.waterjet_sane()
            && self.laser_sane()
            && self.plasma_sane()
            && self.edm_sane()
            && self.axes.iter().all(|a| {
                rate_ok(a.feed)
                    && rate_ok(a.rapid)
                    && rate_ok(a.resolution)
                    && a.travel
                        .is_none_or(|(lo, hi)| lo.is_finite() && hi.is_finite() && hi > lo)
                    && a.axis.is_none_or(|d| d.iter().all(|x| x.is_finite()))
                    && rate_ok(a.nose_to_axis)
                    && rate_ok(a.axis_to_table)
            })
            && match (self.spindle_min, self.spindle_max) {
                (Some(lo), Some(hi)) => hi >= lo,
                _ => true,
            }
            && self.edm.as_ref().is_none_or(super::edm::Edm::is_sane)
            && super::edm_codes::codes_sane(&self.edm_codes)
            && self.trunnion_sane()
    }

    /// The one-line identity for the Setup pane and the stage E sheet.
    /// The declared kind leads when the file states one (M3.3 C) -
    /// the word the ribbon's families follow, so a name that promises
    /// "turning" cannot be a surprise three lines down.
    #[must_use]
    pub fn summary(&self) -> String {
        let n = self.axes.iter().filter(|a| a.travel.is_some()).count();
        let lead = self
            .kind
            .as_deref()
            .and_then(Kind::from_word)
            .map_or(String::new(), |k| format!("{} machine - ", k.label()));
        // #669: a plasma table has a torch, not a spindle - "spindle ?-?"
        // would read as an unstated range rather than an absent spindle.
        let head = if kind(Some(self)) == Kind::Plasma {
            "torch, no spindle".to_owned()
        } else if kind(Some(self)) == Kind::Waterjet {
            "waterjet nozzle, no spindle".to_owned()
        } else if kind(Some(self)) == Kind::Laser {
            "laser head, no spindle".to_owned()
        } else {
            format!(
                "spindle {}-{} rpm",
                self.spindle_min
                    .map_or_else(|| "?".into(), |x| format!("{x:.0}")),
                self.spindle_max
                    .map_or_else(|| "?".into(), |x| format!("{x:.0}")),
            )
        };
        let mut s = format!(
            "{lead}{} - {head}, {} axes ({} with a known stroke)",
            self.display_name(),
            self.axes.len(),
            n,
        );
        if let Some(p) = self.spindle_power {
            s.push_str(&format!(", {p:.1} kW"));
        }
        if let Some(n) = self.tool_count {
            s.push_str(&format!(", {n}-slot changer"));
        }
        if !self.coolants.is_empty() {
            let list: Vec<&str> = self.coolants.iter().map(|c| c.name.as_str()).collect();
            s.push_str(&format!(", coolant {}", list.join("/")));
        }
        s
    }

    /// The limits of the coordinate `k` (0=X, 1=Y, 2=Z), found BY NAME.
    /// Positional indexing would silently check the wrong stroke when a
    /// file names a subset of axes or leads with a U - the table is
    /// ordered for display, names are what make a limit mean something.
    pub fn axis(&self, k: usize) -> Option<&AxisLimits> {
        let n = ["X", "Y", "Z"].get(k)?.to_ascii_uppercase();
        self.axes.iter().find(|a| a.name.to_ascii_uppercase() == n)
    }

    /// The slowest stated feed among the axes `d` names: the feed that
    /// is inside every one of them whatever the direction of travel
    /// among them (the cutting-data suggestion asks it of X and Y).
    /// `None` when no named axis states one - nothing to violate. A
    /// given move is judged by [`Self::move_feed_ceiling`], each axis
    /// against its own share of the feed (#6981).
    pub fn feed_ceiling(&self, d: [f64; 3]) -> Option<f64> {
        let mut best: Option<f64> = None;
        for (k, moved) in d.map(|x| x.abs() > 0.0).iter().enumerate() {
            if !*moved {
                continue;
            }
            if let Some(f) = self.axis(k).and_then(|a| a.feed) {
                best = Some(best.map_or(f, |b: f64| b.min(f)));
            }
        }
        best
    }
}
