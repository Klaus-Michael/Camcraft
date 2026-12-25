//! The source digest of the operation stamp (stock, model or sketch entity,
//! picked selection) and the sketch digest, moved out of `stamp_full` with
//! their byte order unchanged (#3164, 400-line files). Provenance: our own
//! staleness design (`stamp`).

use super::*;

/// Writes the digest of `src` into `h`, in the order that `stamp_full`
/// wrote it before the move: no stamp moves. `None` when a referenced
/// entity is gone (the stamp then reads Stale, as before).
#[allow(clippy::too_many_arguments)] // the inputs stamp_full passed the block
pub(super) fn write(
    world: &World,
    setup: Option<&str>,
    src: &SrcRef,
    params: &OpParams,
    op_name: &str,
    sketch_chamfer: bool,
    h: &mut std::hash::DefaultHasher,
) -> Option<()> {
    let w = |h: &mut std::hash::DefaultHasher, v: f64| h.write(&v.to_bits().to_le_bytes());
    match src {
        SrcRef::Stock => {
            h.write_u8(b'S');
            super::super::stamp_stock::write_stock_or_carried_source(world, setup, h)?;
        }
        SrcRef::Entity(name) => {
            h.write_u8(b'E');
            h.write(name.as_bytes());
            let entity = model::find_by_name(world, name)?;
            if let Some(sketch) = crate::sketch::sketch_of(world, &entity) {
                let pose = crate::sketch::world_pose(world, &entity)?;
                for v in [pose.pos.x, pose.pos.y, pose.pos.z, pose.rot[0], pose.rot[1], pose.rot[2], pose.rot[3]] {
                    w(h, v);
                }
                write_sketch_digest(&sketch, h);
                if sketch_chamfer {
                    h.write_u64(sketch.data.primitive_signature());
                }
            } else {
                // #326: the pose in the setup's frame (as modelled: the
                // document `Location`, the bytes every older stamp read).
                let loc = crate::setup_align::pose_in(world, &entity, setup).unwrap_or_default();
                for v in [loc.pos.x, loc.pos.y, loc.pos.z, loc.rot[0], loc.rot[1], loc.rot[2], loc.rot[3]] {
                    w(h, v);
                }
                // M3.1 A: the revision signature, not count + bounds. Facet
                // count and AABB are coincidences waiting to happen - a solid
                // that keeps both while moving material (the diamond where the
                // cube was) must read Stale, and a re-tessellation of the same
                // faces must not. Face ids are local-frame content hashes, so
                // the transform hashed above carries all the placement.
                h.write_u64(model::geometry_signature(world, &entity)?);
                crate::model_fidelity::write_stamp(world, &entity, h);
            }
        }
        SrcRef::Selection(items) => {
            // b'L', not b'S': the Stock arm already owns that byte, and a
            // digest that collides across source kinds is a staleness bug.
            h.write_u8(b'L');
            h.write_usize(items.len());
            let mut digested: Vec<&str> = Vec::new();
            for g in items {
                h.write_u8(match &g.feature {
                    FeatureSel::Face(_) => 0,
                    FeatureSel::Chain(_) => 1,
                    FeatureSel::Patch(_) => 2,
                    FeatureSel::Vertex(_) => 3,
                    FeatureSel::SketchChain(_) => 4,
                    FeatureSel::SketchLayer(_) => 5,
                });
                h.write_usize(g.entity.len());
                h.write(g.entity.as_bytes());
                match &g.feature {
                    FeatureSel::SketchChain(id) => h.write(&id.0.to_le_bytes()),
                    FeatureSel::SketchLayer(layer) => {
                        h.write_usize(layer.len());
                        h.write(layer.as_bytes());
                    }
                    _ => h.write_u64(g.feature.id()),
                }
                let entity = model::find_by_name(world, &g.entity)?;
                if !digested.contains(&g.entity.as_str()) {
                    digested.push(g.entity.as_str());
                    if let Some(sketch) = crate::sketch::sketch_of(world, &entity) {
                        let pose = crate::sketch::world_pose(world, &entity)?;
                        for v in [
                            pose.pos.x,
                            pose.pos.y,
                            pose.pos.z,
                            pose.rot[0],
                            pose.rot[1],
                            pose.rot[2],
                            pose.rot[3],
                        ] {
                            w(h, v);
                        }
                        if super::super::wire_sketch::selected(src, params) {
                            super::super::wire_sketch::stamp(world, setup, op_name, &sketch, h);
                        } else {
                            write_sketch_digest(&sketch, h);
                        }
                        if sketch_chamfer {
                            // This source traversal already digests each
                            // drawing once, including nonadjacent picks.
                            h.write_u64(sketch.data.primitive_signature());
                        }
                    } else {
                        let loc = crate::setup_align::pose_in(world, &entity, setup).unwrap_or_default();
                        for v in [
                            loc.pos.x,
                            loc.pos.y,
                            loc.pos.z,
                            loc.rot[0],
                            loc.rot[1],
                            loc.rot[2],
                            loc.rot[3],
                        ] {
                            w(h, v);
                        }
                        h.write_u64(model::geometry_signature(world, &entity)?);
                        crate::model_fidelity::write_stamp(world, &entity, h);
                    }
                }
            }
        }
    }
    // #7859: a FromPrevious setup whose carry resolves stands its heights
    // on the carried box, own block or not (`effective_stock_aabb`). A
    // cache made before holds the own-block heights - the same fault as on
    // main, not a new one - so this salt reads those caches Stale once.
    // The stock-sourced term mirrors the reading itself
    // (`stamp_stock::write_stock_or_carried_source`), so the salt stays
    // off that source: its bytes already move for its own population.
    if !matches!(src, SrcRef::Stock) && super::super::stamp_stock::carried_heights_salt(world, setup) {
        h.write(b"carried-heights-7859");
    }
    Some(())
}

pub(crate) fn write_sketch_digest(sketch: &crate::schema::Sketch, h: &mut std::hash::DefaultHasher) {
    h.write(b"sketch-data");
    if let Some(s) = &sketch.setup {
        h.write_u8(1);
        h.write_usize(s.len());
        h.write(s.as_bytes());
    } else {
        h.write_u8(0);
    }
    h.write(&sketch.data.join_tolerance().to_bits().to_le_bytes());
    let layers = sketch.data.layers();
    h.write_usize(layers.len());
    for l in layers {
        h.write_usize(l.len());
        h.write(l.as_bytes());
    }
    let chains = sketch.data.chains();
    h.write_usize(chains.closed.len());
    for c in &chains.closed {
        h.write(&c.id.0.to_le_bytes());
    }
    h.write_usize(chains.open.len());
    for c in &chains.open {
        h.write(&c.id.0.to_le_bytes());
    }
    h.write_usize(chains.rejected.len());
}
