//! Serde wire adapters for [`super::Request`] (#6898, #8784): object-only
//! deserialization (`MapOnly`) and strict required-optional field checks.
//! Provenance: our own serde adapters over `camcraft_app` wire types.

use serde::Deserialize;

use crate::part_in_spindle::{ApproachSide, Holding, SpindleDir, TableStation};
use crate::sheet_job::{SheetCorner, SheetJob, SheetZero};

pub(super) fn required_opt<'de, T, D>(deserializer: D) -> Result<Option<T>, D::Error>
where
    T: Deserialize<'de>,
    D: serde::Deserializer<'de>,
{
    Option::<T>::deserialize(deserializer)
}

pub(super) fn required_opt_into<'de, W, T, D>(deserializer: D) -> Result<Option<T>, D::Error>
where
    W: Deserialize<'de> + Into<T>,
    D: serde::Deserializer<'de>,
{
    Option::<MapOnly<W>>::deserialize(deserializer).map(|opt| opt.map(|w| w.0.into()))
}

struct MapOnly<T>(T);

impl<'de, T: Deserialize<'de>> Deserialize<'de> for MapOnly<T> {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct MapVisitor<T>(std::marker::PhantomData<T>);
        impl<'de, T: Deserialize<'de>> serde::de::Visitor<'de> for MapVisitor<T> {
            type Value = MapOnly<T>;
            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("a JSON object with named fields")
            }
            fn visit_map<A: serde::de::MapAccess<'de>>(self, map: A) -> Result<Self::Value, A::Error> {
                T::deserialize(serde::de::value::MapAccessDeserializer::new(map)).map(MapOnly)
            }
        }
        deserializer.deserialize_map(MapVisitor(std::marker::PhantomData))
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct HoldingWire {
    h_register: u32,
    stick_out: f64,
    collet_od: f64,
}

impl From<HoldingWire> for Holding {
    fn from(w: HoldingWire) -> Self {
        Self { h_register: w.h_register, stick_out: w.stick_out, collet_od: w.collet_od }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct TableStationWire {
    tool: String,
    work_offset: usize,
    side: ApproachSide,
    spindle: SpindleDir,
}

impl From<TableStationWire> for TableStation {
    fn from(w: TableStationWire) -> Self {
        Self { tool: w.tool, work_offset: w.work_offset, side: w.side, spindle: w.spindle }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct SheetJobWire {
    length: f64,
    width: f64,
    thickness: f64,
    z_zero: SheetZero,
    xy_zero: SheetCorner,
    allowance: f64,
    clamp_clearance: f64,
}

impl From<SheetJobWire> for SheetJob {
    fn from(w: SheetJobWire) -> Self {
        Self {
            length: w.length,
            width: w.width,
            thickness: w.thickness,
            z_zero: w.z_zero,
            xy_zero: w.xy_zero,
            allowance: w.allowance,
            clamp_clearance: w.clamp_clearance,
        }
    }
}
