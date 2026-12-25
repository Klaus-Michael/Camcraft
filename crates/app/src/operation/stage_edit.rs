//! The editable rows of the 2D Pocket's operation graph (#7534, the
//! maintainer's order "we need to make the inputs editable now so it
//! affects the operation generation correctly"). A [`Param`] names one
//! value that the Properties panel already edits for a 2D Pocket; [`read`]
//! gives its stored value and [`write`] gives a copy of the parameters
//! with that one value changed.
//!
//! Nothing here touches the world. The pane sends the copy through the
//! same `EditOperationParams` command that the panel's Apply queues, so
//! the validation, the refusal text, the undo step and the stale mark are
//! the panel's own.
//! Provenance: our own mapping of our own operation parameters; no vendor
//! material.

use super::{Height, OpParams};
use crate::machining2d::PassStart;
use crate::machining3d::Entry3D;

/// One editable value of a 2D Pocket.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Param {
    Stepover,
    StockToLeave,
    FloorStock,
    PassStart,
    Climb,
    OptimalLoad,
    Stepdown,
    Feed,
    PlungeFeed,
    ClearanceZ,
    RetractZ,
    TopZ,
    BottomZ,
    Entry,
    HelixRadius,
    ArcRadius,
    ArcSweep,
}

impl Param {
    /// Every editable value, in the order of the rows.
    pub const ALL: [Param; 17] = [
        Param::Stepover,
        Param::StockToLeave,
        Param::FloorStock,
        Param::PassStart,
        Param::Climb,
        Param::OptimalLoad,
        Param::Stepdown,
        Param::Feed,
        Param::PlungeFeed,
        Param::ClearanceZ,
        Param::RetractZ,
        Param::TopZ,
        Param::BottomZ,
        Param::Entry,
        Param::HelixRadius,
        Param::ArcRadius,
        Param::ArcSweep,
    ];
}

/// The stored value of a [`Param`], in the stored unit (lengths in mm,
/// feeds in mm/min, the load as the ratio ae/D, angles in degrees).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Value {
    Length(f64),
    Feed(f64),
    Ratio(f64),
    Angle(f64),
    Flag(bool),
    Height(Height),
    Start(PassStart),
    Entry(Entry3D),
}

/// The stored value of `p`, or `None` when `params` is no 2D Pocket or
/// the value is off (no retract height).
#[must_use]
pub fn read(params: &OpParams, p: Param) -> Option<Value> {
    let OpParams::Pocket {
        stepover,
        stock_to_leave,
        floor_stock,
        pass_start,
        climb,
        optimal_load,
        stepdown,
        feed,
        plunge_feed,
        clearance_z,
        retract_z,
        top_z,
        bottom_z,
        entry,
        helix_radius,
        links,
        ..
    } = params
    else {
        return None;
    };
    Some(match p {
        Param::Stepover => Value::Length(*stepover),
        Param::StockToLeave => Value::Length(*stock_to_leave),
        Param::FloorStock => Value::Length(*floor_stock),
        Param::PassStart => Value::Start(*pass_start),
        Param::Climb => Value::Flag(*climb),
        Param::OptimalLoad => Value::Ratio(*optimal_load),
        Param::Stepdown => Value::Length(*stepdown),
        Param::Feed => Value::Feed(*feed),
        Param::PlungeFeed => Value::Feed(*plunge_feed),
        Param::ClearanceZ => Value::Height(*clearance_z),
        Param::RetractZ => Value::Height((*retract_z)?),
        Param::TopZ => Value::Height(*top_z),
        Param::BottomZ => Value::Height(*bottom_z),
        Param::Entry => Value::Entry(*entry),
        Param::HelixRadius => Value::Length(*helix_radius),
        Param::ArcRadius => Value::Length(links.approach.arc_radius),
        Param::ArcSweep => Value::Angle(links.approach.arc_sweep),
    })
}

/// A copy of `params` with `p` set to `v`, or `None` when `params` is no
/// 2D Pocket, the value kind does not fit `p`, or `p` is off (no retract
/// height). The copy is not checked here: the edit command checks it.
#[must_use]
pub fn write(params: &OpParams, p: Param, v: Value) -> Option<OpParams> {
    let mut next = params.clone();
    let OpParams::Pocket {
        stepover,
        stock_to_leave,
        floor_stock,
        pass_start,
        climb,
        optimal_load,
        stepdown,
        feed,
        plunge_feed,
        clearance_z,
        retract_z,
        top_z,
        bottom_z,
        entry,
        helix_radius,
        links,
        ..
    } = &mut next
    else {
        return None;
    };
    match (p, v) {
        (Param::Stepover, Value::Length(x)) => *stepover = x,
        (Param::StockToLeave, Value::Length(x)) => *stock_to_leave = x,
        (Param::FloorStock, Value::Length(x)) => *floor_stock = x,
        (Param::PassStart, Value::Start(s)) => *pass_start = s,
        (Param::Climb, Value::Flag(b)) => *climb = b,
        (Param::OptimalLoad, Value::Ratio(x)) => *optimal_load = x,
        (Param::Stepdown, Value::Length(x)) => *stepdown = x,
        (Param::Feed, Value::Feed(x)) => *feed = x,
        (Param::PlungeFeed, Value::Feed(x)) => *plunge_feed = x,
        (Param::ClearanceZ, Value::Height(h)) => *clearance_z = h,
        (Param::RetractZ, Value::Height(h)) => *retract_z.as_mut()? = h,
        (Param::TopZ, Value::Height(h)) => *top_z = h,
        (Param::BottomZ, Value::Height(h)) => *bottom_z = h,
        (Param::Entry, Value::Entry(e)) => *entry = e,
        (Param::HelixRadius, Value::Length(x)) => *helix_radius = x,
        (Param::ArcRadius, Value::Length(x)) => links.approach.arc_radius = x,
        (Param::ArcSweep, Value::Angle(x)) => links.approach.arc_sweep = x,
        _ => return None,
    }
    Some(next)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wrong_kind_or_an_off_value_writes_nothing() {
        let face = OpParams::Face {
            floor_stock: 0.0,
            holes: Default::default(),
            blend_turns: false,
            blend_radius: None,
            tilt: None,
            stepover: 3.0,
            clearance_z: Height::fixed(25.0),
            cut_z: Height::fixed(19.5),
            top_z: None,
            stepdown: None,
            feed: 1200.0,
            plunge_feed: 300.0,
            climb: true,
            picks: Default::default(),
        };
        assert!(read(&face, Param::Stepover).is_none());
        assert!(write(&face, Param::Stepover, Value::Length(1.0)).is_none());
    }
}
