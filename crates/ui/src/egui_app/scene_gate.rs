//! The upload gate of the viewport's scene (#5933): it says whether the
//! scene of this frame differs from the one the GPU holds.
//!
//! The scene is collected on every frame, an orbit frame too, but its big
//! lists (the toolpath lines, the model vertices, the shade data) are the
//! caches' own allocations. The gate first compares the scene's identity:
//! each such allocation and its range, plus the floats of the small lists
//! a producer made this frame. The gate holds the allocations it saw, so
//! none of them can be freed and its address used again, and a shared
//! allocation is never written while the gate holds it. Equal identity is
//! therefore equal content, and the frame costs no walk of the vertices.
//! A different identity falls back to the content digest of the old gate,
//! so a fresh allocation with the old content still uploads nothing.
//!
//! #7688: the scene has two identities, because its two halves move with
//! different inputs. The document (the parts and their shade) is
//! camera-independent: orbit, pan and zoom leave it bit-identical. The
//! overlay (the lines, the arrows, the marks) is not - the Z=0 ground grid
//! is centred on the camera target and stepped by the camera distance
//! (`interact::ground_grid_lines`), so a pan or a zoom frame redraws it.
//! One identity for the whole scene made every pan frame and every zoom
//! frame re-upload the document as well, and `View3D::set_document` runs
//! `feature_edges` over every triangle of every part: the reported 102% of
//! one core while panning. Each half is now gated, and uploaded, on its own
//! identity - a camera move costs the overlay's floats and never the
//! document's edges. The overlay must still refresh: it is the drawn grid.
//! Provenance: our own code over our own scene buffers.

use std::sync::Arc;

use super::world::Scene;
use crate::ground_shadow::ShadowVertex;

/// One allocation the identity holds.
pub(crate) enum Held {
    Verts(Arc<Vec<[f32; 3]>>),
    Lines(Arc<Vec<[f32; 6]>>, usize, usize),
    Slice(Arc<[[f32; 6]]>, usize, usize),
    Shadow(Arc<Vec<ShadowVertex>>),
    Occlusion(Arc<Vec<f32>>),
    /// A model part's source faces (#6582): held like the vertices.
    Source(camcraft_app::pick::SourcePartition),
}

impl Held {
    fn same(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Verts(a), Self::Verts(b)) => Arc::ptr_eq(a, b),
            (Self::Lines(a, s, n), Self::Lines(b, t, m)) => Arc::ptr_eq(a, b) && s == t && n == m,
            (Self::Slice(a, s, n), Self::Slice(b, t, m)) => Arc::ptr_eq(a, b) && s == t && n == m,
            (Self::Shadow(a), Self::Shadow(b)) => Arc::ptr_eq(a, b),
            (Self::Occlusion(a), Self::Occlusion(b)) => Arc::ptr_eq(a, b),
            (Self::Source(a), Self::Source(b)) => a.same(b),
            _ => false,
        }
    }
}

/// A scene's identity: the allocations it shares, in scene order, and a
/// hash of everything else.
pub(crate) struct Identity {
    held: Vec<Held>,
    rest: u64,
}

impl Default for Identity {
    fn default() -> Self {
        Self { held: Vec::new(), rest: FNV_OFFSET }
    }
}

const FNV_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;

impl Identity {
    pub(crate) fn eat(&mut self, v: u64) {
        self.rest ^= v;
        self.rest = self.rest.wrapping_mul(FNV_PRIME);
    }

    /// Hold `h`; its place in the scene order goes into the hash.
    pub(crate) fn hold(&mut self, h: Held) {
        self.eat(0x5933 ^ self.held.len() as u64);
        self.held.push(h);
    }

    /// Where two identities differ, for a test's message.
    #[cfg(test)]
    pub(crate) fn diff(&self, other: &Self) -> String {
        let mut out = Vec::new();
        if self.rest != other.rest {
            out.push("the hash of the unshared lists".to_owned());
        }
        if self.held.len() != other.held.len() {
            out.push(format!("{} vs {} held lists", self.held.len(), other.held.len()));
        }
        for (i, (a, b)) in self.held.iter().zip(&other.held).enumerate() {
            if !a.same(b) {
                let kind = match a {
                    Held::Verts(_) => "model or stock vertices",
                    Held::Lines(..) => "shared lines",
                    Held::Slice(..) => "shared slice",
                    Held::Shadow(_) => "shadow",
                    Held::Occlusion(_) => "occlusion",
                    Held::Source(_) => "source faces",
                };
                out.push(format!("held list {i} ({kind})"));
            }
        }
        out.join(", ")
    }

    fn same(&self, other: &Self) -> bool {
        self.rest == other.rest
            && self.held.len() == other.held.len()
            && self.held.iter().zip(&other.held).all(|(a, b)| a.same(b))
    }

    /// Feed the document's half (#7688): the parts, their deviation classes,
    /// their source faces, and the shade data (#2834). No camera input
    /// reaches any of them, so an orbit, a pan and a zoom leave this half
    /// bit-identical. Costs the small lists' floats and one entry for each
    /// shared allocation, never a walk of a shared list.
    fn document(&mut self, scene: &Scene) {
        self.eat(scene.parts.len() as u64);
        let mut sources = scene.sources.iter().peekable();
        for (at, p) in scene.parts.iter().enumerate() {
            self.eat(u64::from(p.selected) | (u64::from(p.stock) << 1) | (u64::from(p.fill) << 2));
            self.eat(p.verts.len() as u64);
            let mut src = None;
            while let Some((i, s)) = sources.next_if(|(i, _)| *i <= at) {
                if *i == at {
                    src = Some(s);
                }
            }
            // A part is held only when it is still a copy of its source; a
            // list that does not match is fed by its floats. `collect_parts`
            // pushes a plain clone of the source: code that ever changes a
            // part's vertices after the clone must drop its `sources` entry;
            // `each_held_part_equals_its_source_in_full` pins the invariant.
            match src {
                Some(s) if s.len() == p.verts.len() && s.first() == p.verts.first() && s.last() == p.verts.last() => {
                    self.hold(Held::Verts(Arc::clone(s)));
                }
                _ => p.verts.iter().flatten().for_each(|f| self.eat(u64::from(f.to_bits()))),
            }
            self.eat(p.classes.len() as u64);
            p.classes.iter().for_each(|f| self.eat(u64::from(f.to_bits())));
            // #6582: the source faces change the wire: held, never walked.
            if let Some(s) = &p.source {
                self.hold(Held::Source(s.clone()));
            }
        }
        // An empty list is fed by its length: a frame without shade data
        // makes two fresh empty ones.
        self.eat(scene.shade.shadow.len() as u64);
        if !scene.shade.shadow.is_empty() {
            self.hold(Held::Shadow(Arc::clone(&scene.shade.shadow)));
        }
        self.eat(scene.shade.occlusion.len() as u64);
        if !scene.shade.occlusion.is_empty() {
            self.hold(Held::Occlusion(Arc::clone(&scene.shade.occlusion)));
        }
    }

    /// Feed the overlay's half (#7688): the lines, the arrows and the marks.
    /// #2261: the arrows and the marks upload with the overlay. Only a
    /// cache's list is held; a producer's own list (the ground grid among
    /// them) is fed by its floats, so a still frame walks it and a pan
    /// frame lands here - and only here.
    fn overlay(&mut self, scene: &Scene) {
        for list in [&scene.overlay, &scene.arrows, &scene.marks] {
            self.eat(!0);
            list.identify(self);
        }
    }
}

/// The identity of `scene`'s document: the parts and their shade data.
pub(crate) fn document_identity(scene: &Scene) -> Identity {
    let mut id = Identity::default();
    id.document(scene);
    id
}

/// The identity of `scene`'s overlay: the lines, the arrows and the marks.
pub(crate) fn overlay_identity(scene: &Scene) -> Identity {
    let mut id = Identity::default();
    id.overlay(scene);
    id
}

/// The identity of the whole scene, the document first: what one gate read
/// before #7688 split it in two.
#[cfg(test)]
pub(crate) fn identity(scene: &Scene) -> Identity {
    let mut id = Identity::default();
    id.document(scene);
    id.overlay(scene);
    id
}

/// What one half of the scene changed, as the gate answers it (#7688).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Changed {
    /// The parts and their shade: camera-independent.
    pub document: bool,
    /// The lines, the arrows and the marks: the ground grid moves with the
    /// camera, so a pan or a zoom frame lands here.
    pub overlay: bool,
}

impl Changed {
    /// True when the frame uploads anything.
    #[cfg(test)]
    pub(crate) fn any(self) -> bool {
        self.document || self.overlay
    }
}

/// What the GPU holds of one half: the identity and the digest of the last
/// frame that changed it.
#[derive(Default)]
struct Half {
    seen: Option<Identity>,
    digest: Option<u64>,
    #[cfg(test)]
    walks: u64,
}

impl Half {
    /// True when `id` differs from the half's last frame, which it now
    /// becomes. `digest` is read only then.
    fn changed(&mut self, id: Identity, digest: impl FnOnce() -> u64) -> bool {
        if self.seen.as_ref().is_some_and(|seen| seen.same(&id)) {
            return false;
        }
        #[cfg(test)]
        {
            self.walks += 1;
        }
        let d = digest();
        let changed = self.digest != Some(d);
        self.digest = Some(d);
        self.seen = Some(id);
        changed
    }
}

/// The two gates of the scene, one for each half (#7688).
#[derive(Default)]
pub(crate) struct SceneGate {
    document: Half,
    overlay: Half,
}

impl SceneGate {
    /// Which halves of `scene` differ from the scene last seen, which it now
    /// becomes. Each half is compared with its own identity, so a camera
    /// move costs the overlay and never the document.
    #[must_use]
    pub(crate) fn changed(&mut self, scene: &Scene) -> Changed {
        let id = crate::frame_cost::time("scene/gate.identity.document", || document_identity(scene));
        let document = self.document.changed(id, || {
            crate::frame_cost::time("scene/gate.digest.document", || scene.digest_document())
        });
        let id = crate::frame_cost::time("scene/gate.identity.overlay", || overlay_identity(scene));
        let overlay = self.overlay.changed(id, || {
            crate::frame_cost::time("scene/gate.digest.overlay", || scene.digest_overlay())
        });
        Changed { document, overlay }
    }

    /// Document content walks so far: one for each changed document identity.
    #[cfg(test)]
    pub(crate) fn document_walks(&self) -> u64 {
        self.document.walks
    }

    /// Overlay content walks so far: one for each changed overlay identity.
    #[cfg(test)]
    pub(crate) fn overlay_walks(&self) -> u64 {
        self.overlay.walks
    }

    /// Full content walks of both halves.
    #[cfg(test)]
    pub(crate) fn walks(&self) -> u64 {
        self.document.walks + self.overlay.walks
    }
}

/// One FNV-1a chain over the scene's floats: document first, then overlay,
/// so one chain can read either half or the whole.
struct Feed(u64);

impl Default for Feed {
    fn default() -> Self {
        Self(FNV_OFFSET)
    }
}

impl Feed {
    fn eat(&mut self, v: u64) {
        self.0 ^= v;
        self.0 = self.0.wrapping_mul(FNV_PRIME);
    }
}

impl Scene {
    /// The document's share of the digest: the parts (with their deviation
    /// classes and source faces, #6582) and the shade buffers (#2834).
    fn document_digest(&self, feed: &mut Feed) {
        for p in &self.parts {
            feed.eat(u64::from(p.selected) | (u64::from(p.stock) << 1) | (u64::from(p.fill) << 2));
            feed.eat(p.verts.len() as u64);
            for v in &p.verts {
                for f in v {
                    feed.eat(u64::from(f.to_bits()));
                }
            }
            // The deviation classes are part of what the buffer holds -
            // a re-color must re-upload exactly like a re-mesh.
            feed.eat(p.classes.len() as u64);
            for f in &p.classes {
                feed.eat(u64::from(f.to_bits()));
            }
            // #6582: the source faces draw edges of their own (a part with
            // none digests as before).
            if let Some(s) = &p.source {
                feed.eat(s.digest() | 1);
            }
        }
        self.shade.digest(&mut |v| feed.eat(v));
    }

    /// The overlay's share of the digest: the lines, then the arrows and the
    /// marks that upload with them (#2261).
    fn overlay_digest(&self, feed: &mut Feed) {
        feed.eat(!0);
        feed.eat(self.overlay.len() as u64);
        for e in self.overlay.slices().flatten() {
            for f in e {
                feed.eat(u64::from(f.to_bits()));
            }
        }
        for list in [&self.arrows, &self.marks] {
            feed.eat(list.len() as u64);
            for f in list.slices().flatten().flatten() {
                feed.eat(u64::from(f.to_bits()));
            }
        }
    }

    /// The document's content digest: what the document gate reads when its
    /// identity changed (#7688).
    #[must_use]
    pub(crate) fn digest_document(&self) -> u64 {
        let mut feed = Feed::default();
        self.document_digest(&mut feed);
        feed.0
    }

    /// The overlay's content digest: what the overlay gate reads when its
    /// identity changed (#7688).
    #[must_use]
    pub(crate) fn digest_overlay(&self) -> u64 {
        let mut feed = Feed::default();
        self.overlay_digest(&mut feed);
        feed.0
    }

    /// The whole-scene content digest: the two halves' walks chained in the
    /// order the pre-#7688 gate fed them - the document, then the overlay -
    /// so its value is the #2653 flat-digest pin, unchanged. The scene is
    /// rebuilt every frame (it must track camera-independent world truth),
    /// but re-uploading unchanged vertex buffers is traffic for nothing;
    /// `GpuPart` derives nothing, so the walk eats the floats' bits.
    ///
    /// `sync_scene` no longer reads it: the document gate reads
    /// [`Scene::digest_document`] and the overlay gate
    /// [`Scene::digest_overlay`] (#7688). It survives test-only: it is the
    /// chain the split is pinned against,
    /// `the_parts_digest_is_the_flat_digest` (`overlay_parts_tests.rs`) and
    /// `a_part_s_source_faces_are_held_and_counted` (`scene_gate_tests.rs`).
    #[cfg(test)]
    #[must_use]
    pub fn digest(&self) -> u64 {
        let mut feed = Feed::default();
        self.document_digest(&mut feed);
        self.overlay_digest(&mut feed);
        feed.0
    }
}

#[cfg(test)]
#[path = "scene_gate_tests.rs"]
mod tests;
