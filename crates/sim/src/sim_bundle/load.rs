//! Filesystem, safe-path, and STL loading helpers for `camcraft.sim-bundle.v1`:
//! reads part, stock, workholding meshes (with `FixtureMesh::build` fallback),
//! unlisted workholding files, and toolpath refs.
//! Provenance: public STL and JSON bundle schema; collision laws reuse
//! `crate::fixture` and `crate::fixture_mesh` (Botsch et al., 2010).

use std::collections::BTreeSet;
use std::fs;
use std::io::Read;
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;

use camcraft_geometry::mesh_read::stl;

use crate::fixture::FixtureBox;
use crate::fixture_mesh::{FixtureMesh, MAX_MESH_TRIS};
use crate::geometry::{Point3, Triangle};

use super::convert::convert_analytic_stock;
use super::schema::{
    box6_to_aabb, finite_vec3, AabbMm, LengthUnit, RawAnalyticStock, RawBundleManifest, RawFileRef,
    RawWorkholdingEntry, StockSource,
};
use super::{
    FixtureGeometry, LoadedFileRef, LoadedFixture, LoadedMesh, LoadedStock, LoadedToolpath,
    SimBundleError,
};

pub(super) fn read_json<T: serde::de::DeserializeOwned>(
    dir: &Path,
    rel: &str,
) -> Result<T, SimBundleError> {
    let path = dir.join(rel);
    if fs::symlink_metadata(&path).is_ok_and(|m| m.file_type().is_symlink()) {
        return Err(SimBundleError::UnsafePath { label: rel.to_owned(), path: rel.to_owned() });
    }
    if !path.is_file() {
        return Err(SimBundleError::MissingFile(rel.to_owned()));
    }
    let text = fs::read_to_string(&path)
        .map_err(|source| SimBundleError::Io { file: rel.to_owned(), source })?;
    serde_json::from_str(&text)
        .map_err(|source| SimBundleError::Json { file: rel.to_owned(), source })
}

pub(super) fn require_mm(file: &str, raw: Option<&str>) -> Result<(), SimBundleError> {
    match raw {
        Some("mm") => Ok(()),
        other => Err(SimBundleError::UnsupportedUnits {
            file: file.to_owned(),
            got: other.unwrap_or("<missing>").to_owned(),
        }),
    }
}

pub(super) fn parse_source_unit(label: &str, raw: &str) -> Result<LengthUnit, SimBundleError> {
    LengthUnit::parse(raw).ok_or_else(|| SimBundleError::InvalidField {
        label: label.to_owned(),
        reason: format!("unsupported unit {raw:?}"),
    })
}

pub(super) fn safe_bundle_path(dir: &Path, label: &str, rel: &str) -> Result<PathBuf, SimBundleError> {
    let bad = || SimBundleError::UnsafePath { label: label.to_owned(), path: rel.to_owned() };
    if rel.is_empty() || rel.contains("://") || rel.starts_with('/') || rel.starts_with('\\') {
        return Err(bad());
    }
    if let Some((prefix, _)) = rel.split_once(':') {
        let drive = prefix.len() == 1 && prefix.chars().all(|c| c.is_ascii_alphabetic());
        let scheme = prefix.len() > 1
            && prefix.chars().next().is_some_and(|c| c.is_ascii_alphabetic())
            && prefix.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'));
        if drive || scheme {
            return Err(bad());
        }
    }
    let mut joined = dir.to_path_buf();
    for part in rel.split(['/', '\\']) {
        if part.is_empty() || part == "." {
            continue;
        }
        if part == ".." {
            return Err(bad());
        }
        joined.push(part);
        if fs::symlink_metadata(&joined).is_ok_and(|m| m.file_type().is_symlink()) {
            return Err(bad());
        }
    }
    if Path::new(rel)
        .components()
        .any(|c| matches!(c, Component::ParentDir | Component::RootDir | Component::Prefix(_)))
    {
        return Err(bad());
    }
    Ok(joined)
}

pub(super) fn check_file_ref(
    dir: &Path,
    label: &str,
    rel: &str,
    expected_bytes: Option<u64>,
) -> Result<(PathBuf, u64), SimBundleError> {
    let path = safe_bundle_path(dir, label, rel)?;
    if !path.is_file() {
        return Err(SimBundleError::MissingFile(rel.to_owned()));
    }
    let actual = fs::metadata(&path)
        .map_err(|source| SimBundleError::Io { file: rel.to_owned(), source })?
        .len();
    if let Some(expected) = expected_bytes
        && actual != expected
    {
        return Err(SimBundleError::ByteCountMismatch {
            label: label.to_owned(),
            file: rel.to_owned(),
            expected,
            actual,
        });
    }
    Ok((path, actual))
}

fn binary_stl_count(path: &Path) -> Option<u64> {
    let mut head = [0u8; 84];
    let mut file = fs::File::open(path).ok()?;
    file.read_exact(&mut head).ok()?;
    let count = u64::from(u32::from_le_bytes([head[80], head[81], head[82], head[83]]));
    let size = file.metadata().ok()?.len();
    let ascii = head.get(..5).is_some_and(|h| h.eq_ignore_ascii_case(b"solid"));
    (!ascii || size == 84 + 50 * count).then_some(count)
}

fn triangles_aabb(tris: &[Triangle]) -> Option<FixtureBox> {
    let mut lo = [f64::INFINITY; 3];
    let mut hi = [f64::NEG_INFINITY; 3];
    for t in tris {
        for p in [t.a, t.b, t.c] {
            for (k, v) in [p.x, p.y, p.z].into_iter().enumerate() {
                if !v.is_finite() {
                    return None;
                }
                lo[k] = lo[k].min(v);
                hi[k] = hi[k].max(v);
            }
        }
    }
    (!tris.is_empty()).then_some(FixtureBox {
        min: Point3::new(lo[0], lo[1], lo[2]),
        max: Point3::new(hi[0], hi[1], hi[2]),
    })
}

fn union_box(a: FixtureBox, b: AabbMm) -> FixtureBox {
    if !finite_vec3(b.min) || !finite_vec3(b.max) {
        return a;
    }
    let lo = [0, 1, 2].map(|k| b.min[k].min(b.max[k]));
    let hi = [0, 1, 2].map(|k| b.min[k].max(b.max[k]));
    FixtureBox {
        min: Point3::new(a.min.x.min(lo[0]), a.min.y.min(lo[1]), a.min.z.min(lo[2])),
        max: Point3::new(a.max.x.max(hi[0]), a.max.y.max(hi[1]), a.max.z.max(hi[2])),
    }
}

fn read_stl_checked(
    dir: &Path,
    label: &str,
    rel: &str,
    expected_bytes: Option<u64>,
) -> Result<(u64, Arc<[Triangle]>, FixtureBox), SimBundleError> {
    let (path, bytes) = check_file_ref(dir, label, rel, expected_bytes)?;
    if let Some(n) = binary_stl_count(&path).filter(|&n| n > MAX_MESH_TRIS as u64) {
        return Err(SimBundleError::InvalidMesh {
            label: label.to_owned(),
            file: rel.to_owned(),
            reason: format!("facet count {n} exceeds {MAX_MESH_TRIS}"),
        });
    }
    let mesh = stl::parse_file(&path).map_err(|e| SimBundleError::InvalidMesh {
        label: label.to_owned(),
        file: rel.to_owned(),
        reason: e.to_string(),
    })?;
    if mesh.facets.len() > MAX_MESH_TRIS {
        return Err(SimBundleError::InvalidMesh {
            label: label.to_owned(),
            file: rel.to_owned(),
            reason: format!("facet count {} exceeds {MAX_MESH_TRIS}", mesh.facets.len()),
        });
    }
    let aabb = triangles_aabb(&mesh.facets).ok_or_else(|| SimBundleError::InvalidMesh {
        label: label.to_owned(),
        file: rel.to_owned(),
        reason: "empty or non-finite triangles".to_owned(),
    })?;
    Ok((bytes, mesh.facets, aabb))
}

pub(super) fn load_mesh(
    dir: &Path,
    label: &str,
    rel: &str,
    expected_bytes: Option<u64>,
    sha256: Option<String>,
    entity_ids: Vec<i64>,
) -> Result<LoadedMesh, SimBundleError> {
    let (bytes, triangles, aabb) = read_stl_checked(dir, label, rel, expected_bytes)?;
    let (closed, mesh_error) = match FixtureMesh::build(&triangles) {
        Ok(_) => (true, None),
        Err(e) => (false, Some(e)),
    };
    Ok(LoadedMesh {
        file: rel.to_owned(),
        bytes,
        sha256,
        entity_ids,
        triangles,
        aabb,
        closed,
        mesh_error,
    })
}

pub(super) fn load_stock(
    dir: &Path,
    manifest: &RawBundleManifest,
    setup_analytic: Option<&RawAnalyticStock>,
    warnings: &mut Vec<String>,
) -> Result<(StockSource, LoadedStock), SimBundleError> {
    match manifest.stock_source {
        Some(StockSource::Mesh) => {
            let entry = manifest.stock.as_ref().ok_or(SimBundleError::MissingStock)?;
            let rel = entry.file.as_deref().ok_or(SimBundleError::MissingStock)?;
            let mesh = load_mesh(
                dir,
                "stock",
                rel,
                entry.bytes,
                entry.sha256.clone(),
                entry.entity_ids.clone(),
            )?;
            if !mesh.closed {
                warnings.push(format!("stock ({}) is not a closed 2-manifold mesh", mesh.file));
            }
            Ok((StockSource::Mesh, LoadedStock::Mesh(mesh)))
        }
        Some(StockSource::Analytic) => {
            let raw = manifest
                .analytic_stock
                .as_ref()
                .or(setup_analytic)
                .ok_or(SimBundleError::MissingStock)?;
            Ok((StockSource::Analytic, LoadedStock::Analytic(convert_analytic_stock(raw)?)))
        }
        Some(StockSource::Missing) | None => Err(SimBundleError::MissingStock),
    }
}

pub(super) fn load_workholding(
    dir: &Path,
    entries: &[RawWorkholdingEntry],
    warnings: &mut Vec<String>,
) -> Result<(Vec<LoadedFixture>, BTreeSet<String>), SimBundleError> {
    let mut loaded = Vec::with_capacity(entries.len());
    let mut listed = BTreeSet::new();
    for (idx, entry) in entries.iter().enumerate() {
        let label = format!("workholding[{idx}]");
        let rel = entry.file.as_deref().ok_or_else(|| SimBundleError::InvalidField {
            label: label.clone(),
            reason: "missing file path".to_owned(),
        })?;
        listed.insert(rel.replace('\\', "/"));
        let (bytes, tris, mut aabb) = read_stl_checked(dir, &label, rel, entry.bytes)?;
        if let Some(fb) = entry.aabb_fallback_mm {
            aabb = union_box(aabb, fb);
        }
        if let Some(bw) = entry.box_world_mm.and_then(box6_to_aabb) {
            aabb = union_box(aabb, bw);
        }
        let geometry = match FixtureMesh::build(&tris) {
            Ok(mesh) => {
                if entry.closed == Some(false) {
                    warnings.push(format!(
                        "{label} ({rel}): manifest reports closed=false, but FixtureMesh::build accepted it"
                    ));
                }
                FixtureGeometry::ClosedMesh(mesh)
            }
            Err(error) => {
                warnings.push(format!("{label} ({rel}): falling back to AABB ({error})"));
                FixtureGeometry::AabbFallback { error, manifest_reason: entry.fallback_reason.clone() }
            }
        };
        let provenance = entry.provenance.clone().unwrap_or_else(|| "job_setup_fixture".to_owned());
        let provenances = if entry.provenances.is_empty() {
            vec![provenance.clone()]
        } else {
            entry.provenances.clone()
        };
        loaded.push(LoadedFixture {
            file: rel.to_owned(),
            bytes,
            sha256: entry.sha256.clone(),
            entity_id: entry.entity_id,
            level: entry.level.clone(),
            provenance,
            provenances,
            triangle_count: tris.len(),
            triangles: tris,
            aabb,
            geometry,
        });
    }
    Ok((loaded, listed))
}

pub(super) fn scan_unlisted_workholding(
    dir: &Path,
    listed: &BTreeSet<String>,
    warnings: &mut Vec<String>,
) -> Result<Vec<String>, SimBundleError> {
    let wh_dir = dir.join("workholding");
    if !wh_dir.is_dir() {
        return Ok(Vec::new());
    }
    let mut unlisted = Vec::new();
    let entries = fs::read_dir(&wh_dir)
        .map_err(|source| SimBundleError::Io { file: "workholding".to_owned(), source })?;
    for entry in entries {
        let entry = entry
            .map_err(|source| SimBundleError::Io { file: "workholding".to_owned(), source })?;
        let path = entry.path();
        let is_stl = path.is_file()
            && path.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("stl"));
        if !is_stl {
            continue;
        }
        let rel = format!("workholding/{}", entry.file_name().to_string_lossy());
        if !listed.contains(&rel) {
            warnings.push(format!("unlisted workholding mesh present on disk: {rel}"));
            unlisted.push(rel);
        }
    }
    unlisted.sort();
    Ok(unlisted)
}

pub(super) fn load_toolpath(
    dir: &Path,
    manifest: &RawBundleManifest,
) -> Result<LoadedToolpath, SimBundleError> {
    let load_one = |label: &str, rf: &RawFileRef| -> Result<Option<LoadedFileRef>, SimBundleError> {
        let Some(rel) = rf.file.as_deref() else { return Ok(None) };
        let (path, bytes) = check_file_ref(dir, label, rel, rf.bytes)?;
        Ok(Some(LoadedFileRef { file: rel.to_owned(), path, bytes, sha256: rf.sha256.clone() }))
    };
    let nc = manifest.toolpath.nc.as_ref().map(|r| load_one("toolpath.nc", r)).transpose()?.flatten();
    let motion =
        manifest.toolpath.motion.as_ref().map(|r| load_one("toolpath.motion", r)).transpose()?.flatten();
    // A planned toolpath is a toolpath of its own: no program is needed beside it.
    if nc.is_none() && motion.is_none() && manifest.plan.is_none() {
        return Err(SimBundleError::MissingToolpath);
    }
    Ok(LoadedToolpath { nc, motion })
}
