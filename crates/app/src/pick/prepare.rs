//! Build the immutable viewport indexes and edge runs on the compute pool.
//! Provenance: CamCraft mounted feature graph and source partition laws.

use std::cell::RefCell;
use std::sync::{Arc, Weak, mpsc};

use super::{ARCS, EDGES, MESHES, POINTS, Tree, Triangle, feature_tree, index, mesh_tree};
use crate::pick::{FeatureGraph, SourcePartition, feature_graph_in, graph_cache};

struct Prepared {
    mesh: Tree,
    graph: Arc<FeatureGraph>,
    features: [Option<Tree>; 3],
}

impl Prepared {
    fn build(tris: &[Triangle], part: Option<&SourcePartition>, graph: Option<Arc<FeatureGraph>>) -> Self {
        let graph = graph.unwrap_or_else(|| Arc::new(feature_graph_in(tris, part)));
        let _ = graph.runs();
        let sizes = [graph.points.len(), graph.arcs.len(), graph.edges.len()];
        let features = std::array::from_fn(|i| (sizes[i] > 64).then(|| feature_tree(&graph, sizes[i], i)));
        Self { mesh: mesh_tree(tris), graph, features }
    }

    fn land(self, tris: &Arc<[Triangle]>, part: Option<&SourcePartition>) {
        crate::model::remember_features(tris, &self.graph.features);
        MESHES.with(|cache| index(cache, tris, || self.mesh));
        let current = graph_cache::shared(tris, part);
        if current.is_none() {
            graph_cache::install(tris, part, &self.graph);
        }
        // A click can have populated the cache while the job was in flight.
        // Never attach result offsets to another graph allocation.
        if current.is_some_and(|g| !Arc::ptr_eq(&g, &self.graph)) {
            return;
        }
        for (tree, cache) in self.features.into_iter().zip([&POINTS, &ARCS, &EDGES]) {
            if let Some(tree) = tree {
                cache.with(|entries| index(entries, &self.graph, || tree));
            }
        }
    }
}

struct Pending {
    mesh: Weak<[Triangle]>,
    source: Option<SourcePartition>,
    result: Option<mpsc::Receiver<Prepared>>,
}

/// How many models are prepared at one time.
const RUNNING_JOBS: usize = 32;

thread_local! {
    static JOBS: RefCell<Vec<Pending>> = const { RefCell::new(Vec::new()) };
}

/// Poll once per visible model. True defers hover until the indexes land.
/// Clicks and callers without a window can still pick synchronously.
pub fn prepare_picks(tris: &Arc<[Triangle]>, part: Option<&SourcePartition>) -> bool {
    if cfg!(target_arch = "wasm32") || tris.len() < 4096 {
        return false;
    }
    JOBS.with(|jobs| {
        let mut jobs = jobs.borrow_mut();
        jobs.retain(|job| job.mesh.strong_count() > 0);
        let mesh = Arc::downgrade(tris);
        let same = |source: &Option<SourcePartition>| match (source, part) {
            (Some(a), Some(b)) => a.same(b),
            (None, None) => true,
            _ => false,
        };
        if let Some(job) = jobs.iter_mut().find(|job| job.mesh.ptr_eq(&mesh) && same(&job.source)) {
            let Some(rx) = &job.result else { return false };
            match rx.try_recv() {
                Ok(prepared) => prepared.land(tris, part),
                Err(mpsc::TryRecvError::Empty) => return true,
                Err(mpsc::TryRecvError::Disconnected) => {
                    tracing::warn!("viewport pick preparation stopped, using direct picks");
                }
            }
            job.result = None;
            return false;
        }
        // At most so many jobs run at one time. A model past that waits for its turn: it does
        // not make its index in the frame, and no finished job counts.
        if jobs.iter().filter(|job| job.result.is_some()).count() >= RUNNING_JOBS {
            return true;
        }
        let (tx, rx) = mpsc::channel();
        let source = part.cloned();
        let graph = graph_cache::shared(tris, part);
        jobs.push(Pending { mesh: mesh.clone(), source: source.clone(), result: Some(rx) });
        rayon::spawn(move || {
            if let Some(tris) = mesh.upgrade()
                && let Ok(prepared) = std::panic::catch_unwind(|| Prepared::build(&tris, source.as_ref(), graph))
            {
                let _ = tx.send(prepared);
            }
        });
        true
    })
}

#[cfg(test)]
#[path = "prepare_tests.rs"]
mod tests;
