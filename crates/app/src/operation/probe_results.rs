//! #7729: the probe measurement results an operation carries after its
//! controller log was imported. A control that runs a touch-probe cycle
//! reports each trip point in its own log (an FN 16 F-PRINT printout on
//! a Heidenhain control); this module turns those logged coordinates
//! into the model points and the normal deviations the document stores.
//!
//! Provenance: Heidenhain's published user documentation (the FN 16
//! F-PRINT log, behaviour only) and touch-probe practice from the public
//! machine-tool handbooks; our own design note of #7729. No vendor
//! material consulted beyond the published behaviour.
//!
//! The component lives here, not in `schema.rs`: that file is past the
//! 400-line law, and the `failure` module (operation/failure.rs) is the
//! precedent for a component whose reader sits beside its computation.
//!
//! The mapping (#7729 design note):
//! 1. The log's numbers are read in the stated unit and scaled to mm
//!    (the internal law: every stored number is millimeters).
//! 2. A machine that states an inverted linear axis (#392) writes its
//!    sign-flipped values in the program; the import signs them back.
//! 3. The result is a work-coordinate point: the datum sits at the WCS
//!    entity's placement, so the model point is `pos + R * w`.
//! 4. The nominal trip of the k-th measuring touch is
//!    `moves[touch.index].to` - the stylus tip at expected contact, the
//!    ball centre less its radius along the approach (cl/touch.rs).
//!    The outward normal is the negated travel direction of that touch.
//! 5. The measured ball centre is `model + r_eff * n_out` with
//!    `r_eff = tool.diameter / 2`, and the deviation is
//!    `(centre - nominal) . n_out - r_eff`. Positive means the measured
//!    surface stands outward of the nominal trip: more material than
//!    the model states.

use std::collections::BTreeMap;

use flecs_ecs::core::EntityViewGet; // not re-exported in prelude (0.2.2)
use flecs_ecs::prelude::{Component, Entity, World};

use crate::geometry::{transform_point, Point3};
use crate::post::probe_log::ProbeSample;
use crate::schema::Location;
use crate::units::{Unit, MM_PER_INCH};
use crate::cl::Toolpath;

/// One imported measurement: the logged trip, its model point and its
/// normal deviation.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ProbeEntry {
    /// The measurement number the control printed (`K`).
    pub k: u32,
    /// The cycle number the control printed (`OP`): every sample of a
    /// document's import joins one operation, so this records what the
    /// log said, not a second join key.
    pub op: u32,
    /// The trip exactly as the log states it, in the unit the log was
    /// read in (display only; the model point is the number to read).
    pub raw: [f64; 3],
    /// The mapped point in model coordinates, millimeters.
    pub model: [f64; 3],
    /// The deviation along the outward normal, millimeters. Positive:
    /// the measured surface stands outward of the nominal trip.
    pub deviation: f64,
}

/// The measurements of one probe operation, from one imported log.
/// Stored on the operation entity like the failure record: absent means
/// no import, and the project file writes no key (no version bump).
#[derive(Component, Debug, Clone, PartialEq)]
pub struct ProbeResults {
    /// The unit the log was read in (an inch log says so, and the file
    /// mirror keeps it so a reload reads the raw numbers back as they
    /// were logged).
    pub units: Unit,
    /// The file the entries were parsed from, as given.
    pub file: String,
    /// One entry per measurement, in `k` order.
    pub entries: Vec<ProbeEntry>,
}

/// The results a probe operation carries, when one was imported.
#[must_use]
pub fn probe_results_of(world: &World, entity: &Entity) -> Option<ProbeResults> {
    entity.entity_view(world).try_get::<&ProbeResults>(Clone::clone)
}

/// Map one logged sample to a model point, millimeters: the unit scale,
/// the #392 sign undo, then the datum placement `pos + R * w`.
#[must_use]
pub fn map_sample(s: &ProbeSample, units: Unit, flip: [bool; 3], loc: &Location) -> [f64; 3] {
    let scale = match units {
        Unit::Millimeters => 1.0,
        Unit::Inches => MM_PER_INCH,
    };
    let mut m = [s.x * scale, s.y * scale, s.z * scale];
    for (v, f) in m.iter_mut().zip(flip) {
        if f {
            *v = -*v;
        }
    }
    let p = transform_point(Point3::new(m[0], m[1], m[2]), loc.pos, loc.rot);
    [p.x, p.y, p.z]
}

/// Join parsed samples against the operation's measuring touches and
/// compute every entry, or refuse by name: samples that mix more than
/// one cycle number (`OP`), an unknown `K` (the log names a measurement
/// the operation does not have), a missing `K` (a partial log - the
/// operation's set must be complete), a touch the path does not state
/// sane, or a deviation beyond 100 ball radii (a unit error or another
/// log - a stylus cannot state it). `flip` is the machine's
/// inverted-axis sign undo (#392); `loc` is the datum placement (square
/// or yawed only - the caller refuses a tilted frame before it gets here).
pub fn join_probe_results(
    samples: &[ProbeSample],
    path: &Toolpath,
    r_eff: f64,
    units: Unit,
    flip: [bool; 3],
    loc: &Location,
) -> Result<Vec<ProbeEntry>, String> {
    // One printout states one cycle: every line prints the same OP. A
    // log that mixes OP numbers is not one cycle's printout.
    if let Some(first) = samples.first().map(|s| s.op)
        && let Some(other) = samples.iter().find(|s| s.op != first)
    {
        return Err(format!(
            "the log states more than one cycle number (OP {first} and OP {}); the printout of one probe cycle has one OP - check the file",
            other.op
        ));
    }

    // The sane measuring touches: k -> (nominal trip, outward normal).
    let mut trips: BTreeMap<u32, (Point3, Point3)> = BTreeMap::new();
    let mut unsane: Vec<u32> = Vec::new();
    for t in &path.probes {
        let Some(k) = t.measure else { continue };
        if !t.is_sane(&path.moves) {
            unsane.push(k);
            continue;
        }
        if trips.contains_key(&k) {
            continue; // the first stating touch wins; the generator writes each k once
        }
        if let Some(d) = t.direction(&path.moves) {
            let nominal = path.moves[t.index].to;
            let n_out = Point3::new(-d.x, -d.y, -d.z);
            trips.insert(k, (nominal, n_out));
        }
    }

    // A measuring touch the path does not state sane breaks the join:
    // its nominal trip cannot be trusted, whatever the log says.
    if let Some(k) = unsane.first() {
        return Err(format!(
            "the operation's measuring touch K {k} states a move that is not a sane probe feed; regenerate the operation before importing its log"
        ));
    }

    // Strict set equality: every logged k joins, every measuring touch
    // is measured. A partial log stores nothing half-true.
    let mut unknown: Vec<u32> = Vec::new();
    for s in samples {
        if !trips.contains_key(&s.k) && !unknown.contains(&s.k) {
            unknown.push(s.k);
        }
    }
    if !unknown.is_empty() {
        let mut list: Vec<String> = unknown.iter().map(|k| k.to_string()).collect();
        list.sort();
        return Err(format!(
            "the log measures K {} but the operation has no measuring touch numbered that; check the log against the operation's cycle",
            list.join(", ")
        ));
    }
    let missing: Vec<u32> = trips.keys().filter(|k| !samples.iter().any(|s| s.k == **k)).copied().collect();
    if !missing.is_empty() {
        let list: Vec<String> = missing.iter().map(|k| k.to_string()).collect();
        return Err(format!(
            "the operation measures K {} but the log has no line for that; a partial log stores nothing (import the full cycle's printout)",
            list.join(", ")
        ));
    }

    let mut entries: Vec<ProbeEntry> = Vec::with_capacity(samples.len());
    for s in samples {
        let model = map_sample(s, units, flip, loc);
        let (nominal, n_out) = trips[&s.k];
        // The measured ball centre: the model point plus the radius out
        // along the normal. The deviation cancels the radius back off,
        // so it reads the surface offset alone.
        let centre = Point3::new(
            model[0] + r_eff * n_out.x,
            model[1] + r_eff * n_out.y,
            model[2] + r_eff * n_out.z,
        );
        let delta = centre - nominal;
        let deviation = delta.dot(n_out) - r_eff;
        entries.push(ProbeEntry {
            k: s.k,
            op: s.op,
            raw: [s.x, s.y, s.z],
            model,
            deviation,
        });
    }
    // A deviation beyond 100 ball radii from the nominal trip is not a
    // measurement of this part: a stylus cannot state it. Most often an
    // mm log read as inch. Refuse by name; the suspicious band (beyond
    // 10 ball radii) is a note in the command, not a refusal here.
    let bound = 100.0 * r_eff;
    if let Some(e) = entries.iter().find(|e| e.deviation.abs() > bound) {
        return Err(format!(
            "the log states a deviation of {:.1} mm on K {}, more than 100 ball radii ({:.1} mm) from the nominal trip; a probe cannot state that - check the unit the log was read in (mm or inch)",
            e.deviation, e.k, bound
        ));
    }

    entries.sort_by_key(|e| e.k);
    Ok(entries)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(k: u32, x: f64, y: f64, z: f64) -> ProbeSample {
        ProbeSample { op: 1, k, x, y, z }
    }

    #[test]
    fn map_sample_scales_inches_and_undoes_inverted_axes() {
        let loc = Location::default();
        // An inch log: 1 in is exactly 25.4 mm.
        let m = map_sample(&sample(0, 1.0, -1.0, 0.5), Unit::Inches, [false; 3], &loc);
        assert!((m[0] - 25.4).abs() < 1e-12 && (m[1] + 25.4).abs() < 1e-12 && (m[2] - 12.7).abs() < 1e-12);
        // A machine that states X and Z inverted signs them back.
        let m = map_sample(&sample(0, 3.0, 4.0, 5.0), Unit::Millimeters, [true, false, true], &loc);
        assert_eq!(m, [-3.0, 4.0, -5.0]);
    }

    #[test]
    fn map_sample_places_the_datum() {
        // A yawed datum at (10, 20, 30): a quarter turn about +Z maps
        // (1, 0, 0) to (0, 1, 0), so the logged point (1, 0, 0) lands
        // at pos + (0, 1, 0).
        let loc = Location {
            pos: Point3::new(10.0, 20.0, 30.0),
            rot: [0.0, 0.0, (std::f64::consts::FRAC_1_SQRT_2), (std::f64::consts::FRAC_1_SQRT_2)],
        };
        let m = map_sample(&sample(0, 1.0, 0.0, 0.0), Unit::Millimeters, [false; 3], &loc);
        assert!((m[0] - 10.0).abs() < 1e-12 && (m[1] - 21.0).abs() < 1e-12 && (m[2] - 30.0).abs() < 1e-12, "{m:?}");
    }
}