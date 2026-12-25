//! The tools of a sim job as the T map of the checks (#2588), with the bull corner, the
//! drill point and the holder segments that a T map cannot state. A tool that the job does not describe in full
//! gets no holder stack, and the laws that need one name it as not judged.
//! Provenance: our own mapping over the `tools.json` records of
//! `camcraft_sim::sim_bundle` (end, ball, bull mill and twist drill handbook geometry).

use std::collections::BTreeMap;

use camcraft_sim::sim_bundle::{BundleTool, BundleToolKind};
use camcraft_sim::HolderBand;

use super::super::args::ToolSpec;
use super::Shapes;

/// Lengths closer than this (mm) are one length.
const AGREE: f64 = 1e-6;
/// The holder name that the writer gives a holder that nobody modelled.
const ASSUMED: &str = "assumed (machine default)";

/// The T map of the job, with `shapes` and `notes` filled.
pub(super) fn collect(listed: &[BundleTool], shapes: &mut Shapes, notes: &mut Vec<String>) -> Result<BTreeMap<u32, ToolSpec>, String> {
    let mut out = BTreeMap::new();
    for t in listed {
        let name = t.name.as_deref().unwrap_or("without a name");
        let n = t
            .number
            .and_then(|n| u32::try_from(n).ok())
            .ok_or_else(|| format!("tools.json: the tool {name} has no tool number"))?;
        let diameter = t.dia_mm.filter(|d| *d > 0.0).ok_or_else(|| format!("tools.json: T{n} states no diameter"))?;
        let r = 0.5 * diameter;
        let corner = t
            .corner_radius_mm
            .ok_or_else(|| format!("tools.json: T{n} states no corner radius, so its cutter shape is not known"))?;
        if corner > r + AGREE {
            return Err(format!("tools.json: T{n} states a corner radius over half its diameter"));
        }
        let ball = corner >= r - AGREE;
        if !ball && corner > 0.0 {
            shapes.corner.insert(n, corner);
        }
        match (t.kind, t.tip_angle_deg) {
            (None, _) => shapes.untyped.push(n),
            (Some(BundleToolKind::Drill), Some(angle)) => {
                // The loader holds the angle within 0 and 180 degrees.
                let cot = 1.0 / (0.5 * angle).to_radians().tan();
                if !(cot.is_finite() && cot > 0.0) {
                    return Err(format!("tools.json: T{n} states a point angle of {angle} degrees, which draws no cone"));
                }
                shapes.point.insert(n, cot);
                notes.push(format!(
                    "T{n}: a drill with a {angle} degree point, cut with its cone; a rapid that does not go straight up reads its full disc (it can only over-report)"
                ));
            }
            (Some(BundleToolKind::Drill), None) => return Err(format!("tools.json: the drill T{n} states no point angle")),
            _ => {}
        }
        // #7967: a drill cuts at its centre. The job states it of no other kind (a ball or an
        // end mill can have no centre edge), so the entry check names their plunge as not judged.
        let center_cut = matches!(t.kind, Some(BundleToolKind::Drill)).then_some(true);
        let mut spec = ToolSpec { diameter, ball, probe: false, flute: None, shank: None, holder: None, center_cut };
        match stack(t, &mut spec) {
            Ok((bands, tapered)) => {
                if tapered {
                    notes.push(format!("T{n}: a tapered holder segment is judged as a cylinder of its larger diameter (it can only over-report)"));
                }
                if t.holder.as_ref().and_then(|h| h.name.as_deref()) == Some(ASSUMED) {
                    notes.push(format!("T{n}: the holder is {ASSUMED}, not a modelled one"));
                }
                shapes.holder.insert(n, bands);
            }
            Err(why) => {
                shapes.unstated.insert(n, why);
            }
        }
        if out.insert(n, spec).is_some() {
            return Err(format!("tools.json lists T{n} two times"));
        }
    }
    Ok(out)
}

/// Fill the flute, shank and holder of `spec`, and give the holder bands bottom-up and
/// whether a segment is tapered. `spec.holder` is the envelope of the bands.
fn stack(t: &BundleTool, spec: &mut ToolSpec) -> Result<(Vec<HolderBand>, bool), String> {
    let flute = t.flute_length_mm.filter(|l| *l > 0.0).ok_or("the job states no flute length")?;
    spec.flute = Some(flute);
    let stickout = t.stickout_mm.filter(|s| *s >= flute - AGREE).ok_or("the job states no stick-out at or over the flute")?;
    let shank_len = stickout - flute;
    if shank_len > AGREE {
        let d = t.shank_dia_mm.filter(|d| *d > 0.0).ok_or("the job states no shank diameter")?;
        spec.shank = Some((d, shank_len));
    }
    let holder = t.holder.as_ref().filter(|h| !h.segments.is_empty()).ok_or("the job states no holder")?;
    let mut above = flute + spec.shank.map_or(0.0, |s| s.1);
    let (mut bands, mut widest, mut tapered) = (Vec::new(), 0.0_f64, false);
    for s in &holder.segments {
        let (Some(len), Some(lower), Some(upper)) = (s.height_mm, s.dia_lower_mm, s.dia_upper_mm) else {
            return Err("a holder segment of the job states no height or diameter".into());
        };
        if !(len > 0.0 && lower > 0.0 && upper > 0.0) {
            return Err("a holder segment of the job states no height or diameter".into());
        }
        tapered |= (lower - upper).abs() > AGREE;
        let d = lower.max(upper);
        widest = widest.max(d);
        bands.push(HolderBand { above, len, r: 0.5 * d });
        above += len;
    }
    let height: f64 = bands.iter().map(|b| b.len).sum();
    // A holder that states more than its segments hold is not described in full.
    let over = |stated: Option<f64>, held: f64| stated.is_some_and(|s| s > held + AGREE);
    if over(holder.max_dia_mm, widest)
        || over(t.holder_dia_mm, widest)
        || over(holder.overall_height_mm, height)
        || over(t.holder_length_mm, height)
    {
        return Err("the holder segments of the job are smaller than the holder size that it states".into());
    }
    spec.holder = Some((widest, height));
    Ok((bands, tapered))
}
