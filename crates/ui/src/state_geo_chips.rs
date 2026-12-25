//! The Geometry section's chip rows and their ring helpers (#6203 split).
//! Provenance: our own app state, moved out of state.rs along its domain seams (#6203).

use super::*;

/// One Geometry-section row: the pane-facing view of a pick-list entry.
/// `label` is the whole display text - a readable descriptor of the
/// geometry the pick names, falling back to entity and short id when the
/// id no longer resolves; `missing` is the amber flag for exactly that.
#[derive(Clone, Debug, PartialEq)]
pub struct GeoChip {
    pub sel: GeoSel,
    pub label: String,
    pub missing: bool,
}

/// XY vertex set of a ring, quantized and sorted: the identity a patch
/// chip dedupes coincident rims by (top and bottom rims of a vertical
/// wall share it; a cone's differ, as they must). Display-only helper -
/// the generator's dedupe is exact and lives in `operation::push_loop`.
fn xy_set_key(pts: &[[f64; 3]]) -> Vec<(i64, i64)> {
    let mut k: Vec<(i64, i64)> = pts
        .iter()
        .map(|p| {
            (
                (p[0] * 1e6).round().clamp(i64::MIN as f64, i64::MAX as f64) as i64,
                (p[1] * 1e6).round().clamp(i64::MIN as f64, i64::MAX as f64) as i64,
            )
        })
        .collect();
    k.sort_unstable();
    k.dedup();
    k
}

/// XY footprint span (w × h) of a point run; 0.0 if it has no extent.
fn span(pts: &[[f64; 3]]) -> f64 {
    let (mut lo, mut hi) = ([f64::MAX; 2], [f64::MIN; 2]);
    for p in pts {
        for k in 0..2 {
            lo[k] = lo[k].min(p[k]);
            hi[k] = hi[k].max(p[k]);
        }
    }
    (hi[0] - lo[0]).max(0.0) * (hi[1] - lo[1]).max(0.0)
}

/// |Area| of a closed XY ring by the shoelace sum.
fn shoelace(pts: &[[f64; 3]]) -> f64 {
    if pts.len() < 3 {
        return 0.0;
    }
    let mut a = 0.0;
    for i in 0..pts.len() {
        let (p, q) = (&pts[i], &pts[(i + 1) % pts.len()]);
        a += p[0] * q[1] - q[0] * p[1];
    }
    (a * 0.5).abs()
}

/// Kåsa circle fit (mean-radius refinement): Some((center, r)) when the
/// points are too many and too non-collinear to leave the fit undefined.
/// Display only, for the chip's "bore Ø" descriptor.
fn fit_circle(pts: &[[f64; 3]]) -> Option<([f64; 2], f64)> {
    let n = pts.len();
    if n < 3 {
        return None;
    }
    let (mut sx, mut sy) = (0.0, 0.0);
    for p in pts {
        sx += p[0];
        sy += p[1];
    }
    let (mx, my) = (sx / n as f64, sy / n as f64);
    let (mut sxx, mut sxy, mut syy, mut bxx, mut byy) = (0.0, 0.0, 0.0, 0.0, 0.0);
    for p in pts {
        let (x, y) = (p[0] - mx, p[1] - my);
        let z = x * x + y * y;
        sxx += x * x;
        sxy += x * y;
        syy += y * y;
        bxx += x * z;
        byy += y * z;
    }
    let det = sxx * syy - sxy * sxy;
    if !det.is_finite() || det.abs() <= f64::EPSILON {
        return None;
    }
    let u = (0.5 * bxx * syy - 0.5 * sxy * byy) / det;
    let v = (0.5 * byy * sxx - 0.5 * sxy * bxx) / det;
    let c = [mx + u, my + v];
    let r = pts
        .iter()
        .map(|p| ((p[0] - c[0]).powi(2) + (p[1] - c[1]).powi(2)).sqrt())
        .sum::<f64>()
        / n as f64;
    (r.is_finite() && r > 0.0).then_some((c, r))
}

impl State {
    /// The Geometry section's list: one row per pick-list entry, in order,
    /// resolved against the model as it stands now. Each row *describes*
    /// its pick in machining terms - a face says where it is and how big
    /// ("Face part · z=5.00 · 100.0 mm²"), a chain says whether it closes
    /// and how long ("Chain part · open · 10.0 mm · 2 of 3") - so the
    /// list answers "what did I select?" without a hash decoder. A row
    /// whose id no longer resolves (the model was deleted, or re-imported
    /// with new geometry) reads amber and falls back to its short id with
    /// "missing" - removing it is always safe, because the reduced list
    /// only gets shorter.
    ///
    /// Frame cost (#7693, crates/ui/AGENTS.md): the rows are built when
    /// their input changes and read from the cache on every other frame.
    /// The input is the pick list, the kind whose group walk names a chip's
    /// side, the display unit and the two geometry revisions; describing a
    /// six-hundred-pick list walks the world once per pick, which a still
    /// frame must not pay.
    pub fn geo_chips(&self) -> Vec<GeoChip> {
        let key = crate::geo_chip_cache::ChipKey {
            geo: &self.op_ui.geo,
            kind: std::mem::discriminant(&self.op_ui.params),
            unit: self.units(),
            geometry: model::geometry_revision(),
            model: model::model_revision(),
            doc: self.doc_version,
        };
        self.frame_cache.geo_chips.read(key, || self.geo_chips_fresh())
    }

    /// The chip rows read from the world as it stands: the cache's build
    /// half, never called for a frame that changed nothing.
    fn geo_chips_fresh(&self) -> Vec<GeoChip> {
        // Open runs are pieces of one loop the user watches get
        // completed: the "2 of 3" in a run's label counts chain picks
        // of the same entity, in pick order.
        let mut run_totals: HashMap<String, usize> = HashMap::new();
        for g in &self.op_ui.geo {
            if matches!(g.feature, FeatureSel::Chain(_)) {
                *run_totals.entry(g.entity.clone()).or_default() += 1;
            }
        }
        let mut run_seq: HashMap<String, usize> = HashMap::new();
        // Which stitched ring each pick took part in, from the stitcher's
        // own walk - the same one the region geometry is built through,
        // so a row's `· → ring k` cannot disagree with the preview.
        let stitched = operation::stitched_rings(&self.world, &self.op_ui.geo);
        // #6076: the Rotary Flow's guides read as the grouped sides -
        // the same walk generation joins the picks through, so a
        // chip's side name is the side the program cuts with.
        // #6463: the Rotary Guided's picks read as the guides they join.
        let sides = match self.op_ui.params {
            OpParams::RotaryFlow { .. } => Some(operation::rotary_flow_sides(&self.world, &self.op_ui.geo)),
            OpParams::RotaryGuided { .. } => Some(operation::rotary_guided_guides(&self.world, &self.op_ui.geo)),
            _ => None,
        };
        // One lens for the whole row set: chip numbers follow the
        // document's unit (M1.1); the mm law underneath is untouched.
        let unit = units::of(&self.world);
        self.op_ui
            .geo
            .iter()
            .enumerate()
            .map(|(gi, g)| {
                let pick_name = camcraft_app::pick::geo_label(&self.world, g);
                let (mut label, missing) = match &g.feature {
                    FeatureSel::Face(id) => {
                        let face = model::find_by_name(&self.world, &g.entity)
                            .and_then(|e| model::features_of(&self.world, &e))
                            .and_then(|f| f.faces.iter().find(|fa| fa.id == *id).cloned());
                        match face {
                            Some(f) => {
                                // Which axis the face sits at, on the
                                // sign-canonical normal's own axis: the
                                // offset is signed, so top and bottom
                                // both read as plain z.
                                let (axis, v) = if f.normal[2].abs()
                                    >= f.normal[0].abs().max(f.normal[1].abs())
                                {
                                    ('z', f.offset)
                                } else if f.normal[0].abs() >= f.normal[1].abs() {
                                    ('x', f.offset)
                                } else {
                                    ('y', f.offset)
                                };
                                let mut label = format!(
                                    "{pick_name} · {axis}={} · {} {}",
                                    units::len(v, unit, 2),
                                    units::area(f.area, unit),
                                    unit.area_suffix()
                                );
                                if f.loops.len() > 1 {
                                    label.push_str(&format!(" · {} loops", f.loops.len()));
                                }
                                (label, false)
                            }
                            None => (format!("{pick_name} · missing"), true),
                        }
                    }
                    FeatureSel::Chain(id) => {
                        let found = model::find_by_name(&self.world, &g.entity)
                            .and_then(|e| Some((model::features_of(&self.world, &e)?, e)))
                            .map(|(f, e)| {
                                let c = camcraft_app::pick::resolve_chain_of(&self.world, &e, &f, *id)?;
                                let pts = feature::chain_points(&f, &c);
                                Some((c, pts))
                            })
                            .unwrap_or(None);
                        match found {
                            Some((c, pts)) => {
                                // Length along the polyline; a closed
                                // chain's points do not repeat the start
                                // vertex, so the ring closure counts too.
                                let mut len = 0.0;
                                for w in pts.windows(2) {
                                    let (dx, dy, dz) =
                                        (w[1][0] - w[0][0], w[1][1] - w[0][1], w[1][2] - w[0][2]);
                                    len += (dx * dx + dy * dy + dz * dz).sqrt();
                                }
                                if c.closed && pts.len() > 1 {
                                    let (a, b) = (&pts[0], &pts[pts.len() - 1]);
                                    let (dx, dy, dz) = (b[0] - a[0], b[1] - a[1], b[2] - a[2]);
                                    len += (dx * dx + dy * dy + dz * dz).sqrt();
                                }
                                let label = if c.closed {
                                    let (mut lo, mut hi) = ([f64::MAX; 2], [f64::MIN; 2]);
                                    for p in &pts {
                                        for k in 0..2 {
                                            lo[k] = lo[k].min(p[k]);
                                            hi[k] = hi[k].max(p[k]);
                                        }
                                    }
                                    format!(
                                        "{pick_name} · closed · {} {} · {} × {}",
                                        units::len(len, unit, 1),
                                        unit.suffix(),
                                        units::len(hi[0] - lo[0], unit, 1),
                                        units::len(hi[1] - lo[1], unit, 1)
                                    )
                                } else {
                                    let i = run_seq.entry(g.entity.clone()).or_default();
                                    *i += 1;
                                    format!(
                                        "{pick_name} · open · {} {} · {} of {}",
                                        units::len(len, unit, 1),
                                        unit.suffix(),
                                        i,
                                        run_totals.get(&g.entity).copied().unwrap_or(1)
                                    )
                                };
                                (label, false)
                            }
                            None => (format!("{pick_name} · missing"), true),
                        }
                    }
                    FeatureSel::Patch(id) => {
                        // Resolve everything while the features live:
                        // the rings come back as plain point runs,
                        // XY-deduped by vertex set so a closed wall's
                        // coincident rims read as the one outline they
                        // are. Display only - the generator applies the
                        // same dedupe exactly, through `push_loop`.
                        let found = model::find_by_name(&self.world, &g.entity)
                            .and_then(|e| model::features_of(&self.world, &e))
                            .and_then(|f| {
                                // #2247: both memoized per feature set.
                                let strips = model::patches(&f).iter().find(|p| p.id == *id)?.faces.len();
                                let mut seen: Vec<Vec<(i64, i64)>> = Vec::new();
                                let mut closed: Vec<Vec<[f64; 3]>> = Vec::new();
                                let mut open = false;
                                for r in model::patch_rings(&f, *id)?.iter() {
                                    let pts: Vec<[f64; 3]> = r
                                        .verts
                                        .iter()
                                        .filter_map(|&v| f.verts.get(v as usize).copied())
                                        .collect();
                                    open |= !r.closed;
                                    if !r.closed || pts.len() < 3 {
                                        continue;
                                    }
                                    let key = xy_set_key(&pts);
                                    if seen.contains(&key) {
                                        continue;
                                    }
                                    seen.push(key);
                                    closed.push(pts);
                                }
                                Some((strips, closed, open))
                            });
                        match found {
                            Some((strips, closed, _open)) => {
                                let label = match closed
                                    .iter()
                                    .max_by(|a, b| span(a).total_cmp(&span(b)))
                                {
                                    Some(rim) => {
                                        let (mut lo, mut hi) = ([f64::MAX; 2], [f64::MIN; 2]);
                                        for p in rim {
                                            for k in 0..2 {
                                                lo[k] = lo[k].min(p[k]);
                                                hi[k] = hi[k].max(p[k]);
                                            }
                                        }
                                        let shape = match fit_circle(rim) {
                                            Some((c, r))
                                                if rim.iter().all(|p| {
                                                    let d = ((p[0] - c[0]).powi(2)
                                                        + (p[1] - c[1]).powi(2))
                                                    .sqrt();
                                                    (d - r).abs() <= r.max(1e-3) * 0.02
                                                }) =>
                                            {
                                                format!("bore Ø{}", units::len(2.0 * r, unit, 1))
                                            }
                                            _ => format!(
                                                "{} × {}",
                                                units::len(hi[0] - lo[0], unit, 1),
                                                units::len(hi[1] - lo[1], unit, 1)
                                            ),
                                        };
                                        format!(
                                            "{pick_name} · {shape} · {} {} · {strips} strips",
                                            units::area(shoelace(rim), unit),
                                            unit.area_suffix()
                                        )
                                    }
                                    None => format!("{pick_name} · open band"),
                                };
                                (label, false)
                            }
                            None => (format!("{pick_name} · missing"), true),
                        }
                    }
                    FeatureSel::Vertex(id) => {
                        match crate::vertex_pick::vertex_world(self, &g.entity, *id) {
                            Some(p) => (
                                format!(
                                    "{pick_name} · ({}, {}, {}) {}",
                                    units::len(p[0], unit, 2),
                                    units::len(p[1], unit, 2),
                                    units::len(p[2], unit, 2),
                                    unit.suffix()
                                ),
                                false,
                            ),
                            None => (format!("{pick_name} · missing"), true),
                        }
                    }
                    // #2238 frame cost: the sketch chip text is cached by
                    // drawing, entity, pick and display unit.
                    FeatureSel::SketchChain(_) | FeatureSel::SketchLayer(_) => {
                        match crate::sketch_chip_memo::sketch_chip(&self.world, &g.entity, &g.feature, unit) {
                            Some((tail, missing)) => (format!("{pick_name} · {tail}"), missing),
                            None => (format!("{pick_name} · missing"), true),
                        }
                    }
                };
                if !missing && let Some(k) = stitched.get(gi).copied().flatten() {
                    label.push_str(&format!(" · -> ring {}", k + 1));
                }
                // #6076: the side the grouping gave the pick, in front
                // of the pick's own description - the two guide slots
                // read Side A / Side B in the grouping order.
                if !missing && let Some(side) = sides.as_ref().and_then(|s| s.get(gi)).and_then(|s| s.as_ref()) {
                    label = format!("{side} · {label}");
                }
                GeoChip {
                    sel: g.clone(),
                    label,
                    missing,
                }
            })
            .collect()
    }
}
