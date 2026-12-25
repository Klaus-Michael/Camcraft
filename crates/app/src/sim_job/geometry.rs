//! The solids of a sim job in the setup frame: the part, the stock and the
//! workholding, read by the same calls that the program sim and the fixture
//! laws make.
//! Provenance: our own export over `setup_align`, `fixture` and the binary STL
//! writer of `stock_export`.

use flecs_ecs::prelude::World;
use serde_json::{json, Value};

use camcraft_sim::fixture_mesh::FixtureMesh;

use crate::geometry::{cube, quat_rotate_point, Point3, Triangle};
use crate::stock::StockShape;
use crate::{fixture, model, model_fidelity, setup, setup_align, stock_export};

/// The provenance word of a fixture model and of the machine table.
pub(super) const MODEL: &str = "job_setup_fixture";
const TABLE: &str = "machine_table";

pub(super) enum Stock {
    Analytic(Value),
    Mesh(Vec<u8>),
}

pub(super) struct Fixture {
    pub stl: Vec<u8>,
    pub provenance: &'static str,
    /// Why the mesh is not a closed solid.
    pub open_reason: Option<String>,
}

/// Binary STL holds `f32`; a value past this is no model in millimeters.
const MAX_COORD: f64 = 1.0e7;

fn check_finite(what: &str, tris: &[Triangle]) -> Result<(), String> {
    let ok = |p: Point3| [p.x, p.y, p.z].iter().all(|v| v.is_finite() && v.abs() <= MAX_COORD);
    if tris.iter().all(|t| ok(t.a) && ok(t.b) && ok(t.c)) {
        Ok(())
    } else {
        Err(format!("{what} has a coordinate that is not a finite length"))
    }
}

/// The parts as the machine must leave them.
pub(super) fn part(world: &World, setup: Option<&str>) -> Result<Vec<u8>, String> {
    for (name, e) in model::model_entities(world) {
        if setup_align::is_part(world, &e) && model_fidelity::chord_of(world, &e).is_some() {
            return Err(format!(
                "model '{name}' has a reduced or unknown mesh fidelity - a check against it cannot be trusted"
            ));
        }
    }
    let tris = setup_align::parts_facets_in(world, setup);
    if tris.is_empty() {
        return Err("no part model - import the part before the sim job".to_owned());
    }
    check_finite("the part", &tris)?;
    Ok(stock_export::stl_bytes(&tris))
}

/// The setup's stock: analytic for an axis-square box or an upright
/// cylinder (a cylinder mesh holds less than its disc), else its mesh.
pub(super) fn stock(world: &World, setup: Option<&str>) -> Result<Stock, String> {
    let name = setup::stock_entity_name(world, setup);
    let no_stock = || format!("no stock: '{name}' is not set - set the stock before the sim job");
    let entity = setup::stock_entity(world, setup).ok_or_else(no_stock)?;
    let shape = model::stock_def_of(world, &entity).ok_or_else(no_stock)?;
    let tris = model::world_facets(world, &entity).filter(|t| !t.is_empty()).ok_or_else(no_stock)?;
    check_finite("the stock", &tris)?;
    let at = model::transform_of(world, &entity).unwrap_or_default();
    let bounds = model::stock_world_aabb_for(world, setup).ok_or_else(no_stock)?;
    let (lo, hi) = (bounds.min, bounds.max);
    let analytic = |shape: &str, size: [f64; 3], lo: [f64; 3], hi: [f64; 3]| {
        Stock::Analytic(json!({
            "shape": shape,
            "units": "mm",
            "size_mm": { "x": size[0], "y": size[1], "z": size[2] },
            "extents_mm": { "min": lo, "max": hi },
            "centroid_mm": { "x": (lo[0] + hi[0]) / 2.0, "y": (lo[1] + hi[1]) / 2.0, "z": (lo[2] + hi[2]) / 2.0 },
            "top_z_mm": hi[2],
            "cyl_axis": (shape == "cylindrical").then_some([0.0, 0.0, 1.0]),
        }))
    };
    match shape {
        StockShape::Box { .. } if setup_align::is_identity_rot(at.rot) => {
            let size = [hi.x - lo.x, hi.y - lo.y, hi.z - lo.z];
            Ok(analytic("rectangular", size, [lo.x, lo.y, lo.z], [hi.x, hi.y, hi.z]))
        }
        StockShape::Cylinder { diameter, height } => {
            let axis = quat_rotate_point(at.rot, Point3::new(0.0, 0.0, 1.0));
            if axis.z.abs() < 1.0 - 1e-12 {
                return Err(format!("'{name}': a tilted cylinder stock - the job cannot state it exactly"));
            }
            let r = diameter / 2.0;
            Ok(analytic(
                "cylindrical",
                [diameter, diameter, height],
                [at.pos.x - r, at.pos.y - r, lo.z],
                [at.pos.x + r, at.pos.y + r, hi.z],
            ))
        }
        _ => {
            let (bytes, _) = stock_export::file_bytes(&tris).map_err(|e| format!("'{name}': {e}"))?;
            Ok(Stock::Mesh(bytes))
        }
    }
}

fn solid(tris: &[Triangle], provenance: &'static str) -> Fixture {
    Fixture {
        stl: stock_export::stl_bytes(tris),
        provenance,
        open_reason: FixtureMesh::build(tris).err().map(|e| e.to_string()),
    }
}

/// The fixture models of the setup, then the machine table where the machine
/// states one: the steel that the fixture laws judge.
pub(super) fn workholding(world: &World, setup: Option<&str>) -> Result<Vec<Fixture>, String> {
    if let Some(name) = fixture::unreadable_for(world, setup).first() {
        return Err(format!("fixture '{name}' has no readable geometry"));
    }
    let mut out = Vec::new();
    for (name, e) in fixture::tagged(world, setup) {
        // The laws grow the box of a chordal fixture; a mesh cannot say so.
        if model_fidelity::chord_of(world, &e).is_some() || fixture::profile_collision_chord_error(world, &e) != 0.0 {
            return Err(format!(
                "fixture '{name}' is a chordal approximation of its solid - the job cannot state its true size"
            ));
        }
        let tris = model::world_facets(world, &e).ok_or_else(|| format!("fixture '{name}' has no geometry"))?;
        check_finite(&format!("fixture '{name}'"), &tris)?;
        out.push(solid(&tris, MODEL));
    }
    if let Some(table) = fixture::table_box(world, setup) {
        let mesh = cube(table.min, table.max);
        check_finite("the machine table", &mesh.facets)?;
        out.push(solid(&mesh.facets, TABLE));
    }
    Ok(out)
}
