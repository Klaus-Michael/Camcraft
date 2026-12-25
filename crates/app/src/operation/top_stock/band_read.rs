//! #7205 and #6555: the picked-ring band read, checked against the
//! actual tool sweep in both plans. Provenance: our own design notes.

use super::{LevelStock, PriorCell, Region, Toolpath, arc_radii};
use crate::machining2d::capsule_region;

impl LevelStock<'_> {
    pub(in crate::operation) fn reread_rings<E>(
        &self,
        prior: &mut PriorCell,
        notes: &mut Vec<String>,
        raw: Option<f64>,
        first: &Toolpath,
        band: Option<&Region>,
        mut plan: impl FnMut(Option<f64>, &mut PriorCell) -> Result<Toolpath, E>,
    ) -> Result<Option<Toolpath>, E> {
        if let (Some(band), Some(top), Some(raw)) = (band, self.top, raw)
            && raw > top + super::super::Z_TOL
            && self.doubt.is_none()
            && prior.has_ahead()
            && let Some(z) = self.remaining(band, prior).filter(|z| *z <= top)
            // Both plans must also prove the sweep outside the band.
            && self.band_covers_sweep(first, band, prior, top)
            && let Ok(again) = plan(Some(z), prior)
            && self.band_covers_sweep(&again, band, prior, top)
        {
            return Ok(Some(again));
        }
        self.reread(prior, notes, raw, first, plan, |p| p)
    }

    fn band_covers_sweep(&self, path: &Toolpath, band: &Region, prior: &mut PriorCell, top: f64) -> bool {
        !path.moves.is_empty() && path.moves.iter().all(|mv| {
            let chords = mv.chords(0.01);
            let extra = match mv.arc {
                None => 0.000_001, // Include sub-micron segments collapsed by capsule_region.
                Some(arc) if arc.plane.is_xy() => {
                    let Some((radius, mismatch)) = arc_radii(mv) else {
                        return false;
                    };
                    // Each chord spans at most a full turn / chord count.
                    // Bound its actual sagitta even if tessellation was capped.
                    let half_angle = std::f64::consts::PI / chords.len() as f64;
                    radius * (2.0 * (half_angle * 0.5).sin().powi(2)) + 2.0 * mismatch + 0.000_001
                }
                Some(_) => return false,
            };
            !chords.is_empty() && chords.into_iter().all(|(a, b)| {
                let Ok(sweep) = capsule_region(a, b, self.tool_r + extra) else {
                    return false;
                };
                match sweep.difference(band) {
                    Ok(outside) if outside.is_empty() => true,
                    Ok(_) => prior.lowered_top(f64::MAX, &sweep).is_some_and(|z| z <= top),
                    Err(_) => false,
                }
            })
        })
    }
}
