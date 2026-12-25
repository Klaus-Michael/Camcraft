//! The torch dwell law (#5053), split from `cnc_torch.rs` to keep that
//! file under the 400-line rule: a dwell is legal only while a torch is
//! lit, and a post script with no `onTorchDwell` refuses it by name.

use super::{who, TorchLaw};
use crate::post::js::Script;
use serde_json::Value;
use std::collections::BTreeMap;

impl TorchLaw {
    /// A torch dwell (#5053): legal only while a torch is lit. True when
    /// `onTorchDwell` may fire; a script without it is refused by name -
    /// a dwell is never dropped.
    pub fn dwell(&self, secs: f64, s: &Script, base: &BTreeMap<String, Value>, warnings: &mut Vec<String>) -> bool {
        let w = who(base);
        let Some(c) = self.lit else {
            warnings.push(format!("{w}plasma: {} with no torch lit - refused", crate::cl::torch_dwell_word(secs)));
            return false;
        };
        if !s.hook_exists("onTorchDwell") {
            warnings.push(format!(
                "{w}plasma: this post script does not define onTorchDwell, so it cannot hold the torch still at a corner of C{c} where the corner rule asks for a dwell - use a post that can, or clear the dwell"
            ));
            return false;
        }
        true
    }
}

/// The trace label of one torch dwell (#7880). The seconds keep three
/// decimal places, the same text `cnc.rs` wrote before the split.
#[must_use]
pub fn label(secs: f64) -> String {
    format!("torch dwell {secs:.3} s")
}

/// The `.cnc` line of one torch dwell, with its newline (#7880).
#[must_use]
pub fn write_line(secs: f64) -> String {
    let mut s = crate::cl::torch_dwell_word(secs);
    s.push('\n');
    s
}

/// Seconds of a dwell record, or `None` when the line is not one (#7880).
/// A malformed dwell is an error. The caller passes the record text, not
/// a leading `; `.
pub fn parse_secs(line: &str) -> Result<Option<f64>, String> {
    crate::cl::parse_torch_dwell(line)
}

#[cfg(test)]
mod tests {
    use super::{label, parse_secs, write_line};

    #[test]
    fn a_torch_dwell_label_and_line_round_trip() {
        assert_eq!(label(1.5), "torch dwell 1.500 s");
        let line = write_line(1.5);
        assert_eq!(line, "DWELL 1500\n");
        assert_eq!(parse_secs(line.trim_end()).unwrap(), Some(1.5));
        assert_eq!(parse_secs("MARK").unwrap(), None);
    }
}
