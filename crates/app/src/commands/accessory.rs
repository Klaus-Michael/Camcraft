//! Built-in accessory commands (#789): place a generated workholding
//! accessory into a setup, and resize a placed one - each ONE undo unit.
//! Placing goes through the fixture library's insert path
//! (`InsertFixture`, marked with the accessory's parameters), so an
//! accessory is an ordinary meshed fixture to the collision laws, the
//! project file and every fixture command. Parallels fitted under the
//! stock inside a built-in vise also drop the vise (`MoveFixture`) in the
//! same unit. Resizing regenerates the mesh through `UpdateModel` (the
//! revision moves, so caches see the new steel) and swaps the marker.
//!
//! Provenance: our own composition of the insert, move, update and marker
//! commands over `accessory`'s generated geometry (the #788 vise pattern).

use flecs_ecs::prelude::World;

use crate::accessory::{self, Accessory};
use crate::commands::{Command, CommandError, InsertFixture, MoveFixture, SetVise, UpdateModel};
use crate::fixture;
use crate::fixture_library::FixtureEntry;
use crate::geometry::{IDENTITY_Q, Mesh, Point3};
use crate::model;
use crate::schema::{FixtureDef, Location};
use crate::{held_stock, vise_grip};

/// Where a new accessory goes.
#[derive(Clone, Debug, PartialEq)]
pub enum AccessoryPlacement {
    /// The accessory frame's origin at this pose.
    At(Location),
    /// Parallels only: under the setup's stock inside built-in vise
    /// `vise`, so the stock's top stands `above` mm over the jaws - the
    /// parallels' height is set to fit and the vise drops to suit.
    UnderStockInVise { vise: String, above: f64 },
    /// Lathe chucks only (#1442): closed on the setup's round stock,
    /// standing on its axis - the grip (or collet bore) set to the
    /// stock's diameter, the face at its underside (a collet chuck's
    /// nose face its nose length above, the stock that deep in it).
    OnStock,
}

/// Place accessory `params` into setup context `setup` (`None` - the
/// implicit first setup).
pub struct InsertAccessory {
    inner: InsertFixture,
    /// The vise's part of a parallels fit, applied after the insert.
    lift: Option<Lift>,
}

/// What a parallels fit does to the vise: its jaws close on what they now
/// hold, and it drops to suit.
struct Lift {
    jaws: Option<SetVise>,
    drop: MoveFixture,
}

impl InsertAccessory {
    /// Refused when the accessory breaks its law (named), the setup is
    /// gone, the pose is not a finite rigid frame, or (fitting parallels)
    /// the vise is not a built-in vise, the setup has no stock, the
    /// stock already stands that high, or the pair does not fit the jaws;
    /// (fitting a chuck on the stock) the accessory is not a chuck, the
    /// setup has no stock, the stock is not round about a vertical axis,
    /// or the chuck cannot close on it.
    pub fn new(
        world: &World,
        params: &Accessory,
        setup: Option<&str>,
        placement: AccessoryPlacement,
    ) -> Result<Self, CommandError> {
        let (params, pick, lift) = match placement {
            AccessoryPlacement::At(loc) => (params.clone(), loc, None),
            AccessoryPlacement::UnderStockInVise { vise, above } => fit_under_stock(world, params, setup, &vise, above)?,
            AccessoryPlacement::OnStock => fit_on_stock(world, params, setup)?,
        };
        let facets = params.mesh().map_err(CommandError::Invalid)?;
        let entry = FixtureEntry {
            name: params.label().to_owned(),
            note: None,
            datum: Location { pos: Point3::ZERO, rot: IDENTITY_Q },
            facets,
            step_source: None,
            profile: None,
        };
        let inner = InsertFixture::new(world, &entry, setup, pick)?.with_accessory(params);
        Ok(Self { inner, lift })
    }

    /// The model name the accessory lands as.
    #[must_use]
    pub fn name(&self) -> &str {
        self.inner.name()
    }

    /// The pose of the accessory frame.
    #[must_use]
    pub fn location(&self) -> Location {
        self.inner.location()
    }

    /// The parameters it is built from (a fit's height included).
    #[must_use]
    pub fn params(&self) -> Option<&Accessory> {
        self.inner.def().accessory.as_ref()
    }
}

/// The parallels, their pose and the vise's drop for an under-stock fit.
fn fit_under_stock(
    world: &World,
    params: &Accessory,
    setup: Option<&str>,
    vise: &str,
    above: f64,
) -> Result<(Accessory, Location, Option<Lift>), CommandError> {
    let Accessory::Parallels { thickness, length, .. } = *params else {
        return Err(CommandError::Invalid(format!(
            "only parallels fit under the stock in a vise, not a {}",
            params.label().to_lowercase()
        )));
    };
    let entity = model::find_by_name(world, vise).ok_or_else(|| CommandError::NotFound(vise.to_owned()))?;
    let vp = fixture::def_of(world, &entity)
        .and_then(|d| d.vise)
        .ok_or_else(|| CommandError::Invalid(format!("'{vise}' is not a built-in vise")))?;
    // A grip jaw's frame z = 0 is its ledge, not the floor: a fit from
    // the floor would stand the stock clear of the jaws (#1274 review).
    if vp.seat_height() > 0.0 {
        return Err(CommandError::Invalid(format!(
            "'{vise}' is a grip-jaw vise: it seats the stock on its steps, parallels do not go under it"
        )));
    }
    let pose = model::transform_of(world, &entity).unwrap_or_default();
    let named = |e: String| CommandError::Invalid(format!("parallels in '{vise}': {e}"));
    let was = vp.clone();
    let (stock, vp, pose) = match held_stock::held(world, setup).map_err(named)? {
        // #8305: the jaws close on what they hold once the pair lifts the part.
        Some(h) => vise_grip::on_parallels(&h, &vp, &pose, vise_grip::Rails { thickness, length, along: 0.0 }, above).map_err(named)?,
        None => {
            let own = model::stock_world_aabb_for(world, setup)
                .ok_or_else(|| CommandError::Needs(crate::vise_fit::no_stock_message(setup, "the parallels under")))?;
            (own, vp, pose)
        }
    };
    let fit = accessory::fit_parallels(&pose, vp.jaw_height, vp.opening, &stock, thickness, above).map_err(named)?;
    let fitted = Accessory::Parallels { height: fit.height, thickness, length, spacing: fit.spacing };
    let jaws = if vp == was { None } else { Some(SetVise::new(world, vise, vp)?) };
    let lift = Lift { jaws, drop: MoveFixture::locating(world, vise, fit.vise)? };
    Ok((fitted, fit.parallels, Some(lift)))
}

/// A lathe chuck closed on the setup's round stock, and its pose.
fn fit_on_stock(
    world: &World,
    params: &Accessory,
    setup: Option<&str>,
) -> Result<(Accessory, Location, Option<Lift>), CommandError> {
    if !accessory::chuck::is_chuck(params) {
        return Err(CommandError::Invalid(format!(
            "only a lathe chuck fits on the stock, not a {}",
            params.label().to_lowercase()
        )));
    }
    let named = |e: String| CommandError::Invalid(format!("{} on the stock: {e}", params.label()));
    let stock = match held_stock::held(world, setup).map_err(named)? {
        Some(h) => accessory::chuck::box_in(params, &h).map_err(named)?,
        None => model::stock_world_aabb_for(world, setup)
            .ok_or_else(|| CommandError::Needs(crate::vise_fit::no_stock_message(setup, "the chuck on")))?,
    };
    let (fit, at) = accessory::chuck::fit_to_stock(params, &stock).map_err(named)?;
    Ok((fit, Location { pos: at, rot: IDENTITY_Q }, None))
}

impl Command for InsertAccessory {
    fn apply(&self, world: &World) {
        self.inner.apply(world);
        if let Some(lift) = &self.lift {
            if let Some(jaws) = &lift.jaws {
                jaws.apply(world);
            }
            lift.drop.apply(world);
        }
    }

    fn invert(&self, world: &World) {
        if let Some(lift) = &self.lift {
            lift.drop.invert(world);
            if let Some(jaws) = &lift.jaws {
                jaws.invert(world);
            }
        }
        self.inner.invert(world);
    }
}

/// Resize a placed built-in accessory: the mesh is regenerated and the
/// marker updated together.
pub struct SetAccessory {
    name: String,
    update: UpdateModel,
    prev: FixtureDef,
    next: FixtureDef,
}

impl SetAccessory {
    /// Set accessory `name` to `params`. Refused when `name` is not a
    /// built-in accessory, `params` is another kind, or breaks the law.
    pub fn new(world: &World, name: &str, params: Accessory) -> Result<Self, CommandError> {
        let prev = accessory_def(world, name)?;
        let was = prev.accessory.as_ref().map_or("", Accessory::kind);
        if was != params.kind() {
            return Err(CommandError::Invalid(format!(
                "'{name}' is a {}; it cannot become a {}",
                accessory::label_of(was).to_lowercase(),
                params.label().to_lowercase()
            )));
        }
        let facets = params.mesh().map_err(|e| CommandError::Invalid(format!("'{name}': {e}")))?;
        if let Some(m) = &prev.plate.mount
            && accessory::subplate::figures(&params).is_some()
        {
            crate::commands::fixture_plate::still_seated(world, name, m, &params, &facets)?;
        }
        let update = UpdateModel::new(world, name, Mesh::from_facets(facets))?;
        let next = FixtureDef { accessory: Some(params), ..prev.clone() };
        Ok(Self { name: name.to_owned(), update, prev, next })
    }

    /// The parameters the edit lands.
    #[must_use]
    pub fn params(&self) -> Option<&Accessory> {
        self.next.accessory.as_ref()
    }
}

/// The accessory marker of fixture `name`, or why not.
pub fn accessory_def(world: &World, name: &str) -> Result<FixtureDef, CommandError> {
    let entity = model::find_by_name(world, name).ok_or_else(|| CommandError::NotFound(name.to_owned()))?;
    let def = fixture::def_of(world, &entity)
        .ok_or_else(|| CommandError::Invalid(format!("'{name}' is not a fixture")))?;
    if def.accessory.is_none() {
        return Err(CommandError::Invalid(format!(
            "'{name}' is not a built-in accessory (an imported fixture has a fixed shape)"
        )));
    }
    Ok(def)
}

impl Command for SetAccessory {
    fn apply(&self, world: &World) {
        self.update.apply(world);
        if let Some(e) = model::find_by_name(world, &self.name) {
            e.entity_view(world).set(self.next.clone());
        }
    }

    fn invert(&self, world: &World) {
        self.update.invert(world);
        if let Some(e) = model::find_by_name(world, &self.name) {
            e.entity_view(world).set(self.prev.clone());
        }
    }
}
