//! #8305: jobs that posted in silence with a cut into the real steel, through
//! the public fit and post only, so that they build on older code too.
//! Provenance: our own fixtures over plain vise and clamping practice.

use super::*;
use camcraft_app::commands::MoveFixture;

fn blocked(world: &World) -> bool {
    posting::post_setup_unwritten(world).is_err()
}

#[test]
fn pin_a_parallels_lifted_alone() {
    let (world, mut h) = job(false, Some(AlignPreset::FlipX));
    let vise = vise_on_raw(&world, &mut h, 25.0);
    h.execute(&world, MoveFixture::new(&world, &vise, at(0.0, 26.86, -7.0)).expect("drop"));
    let pair = Accessory::Parallels { height: 5.0, thickness: 3.0, length: 100.0, spacing: 47.72 };
    let cmd = InsertAccessory::new(&world, &pair, Some("Setup2"), AccessoryPlacement::At(at(0.0, 0.0, -5.0))).expect("pair");
    h.execute(&world, cmd);
    op(&world, &mut h, "Outline", part(), contour(27.0, 19.0));
    assert!(blocked(&world), "real jaw top 20, cut 19: posted");
}

#[test]
fn pin_b_loose_frame() {
    let (world, mut h) = bare(None, Some(AlignPreset::FlipX), StockShape::Box { dx: 100.0, dy: 100.0, dz: 29.0 });
    activate(&world, &mut h, "Setup1");
    op(&world, &mut h, "Top", SrcRef::Stock, face(27.0));
    op(&world, &mut h, "Free", part(), contour(27.0, 0.0));
    activate(&world, &mut h, "Setup2");
    let open = seat(&fit(&world, 0.0).expect("fits")).1;
    assert!(near(open, 48.0), "jaws at {open}");
}

#[test]
fn pin_b_jaws_on_the_loose_frame_post() {
    let (world, mut h) = bare(None, Some(AlignPreset::FlipX), StockShape::Box { dx: 100.0, dy: 100.0, dz: 29.0 });
    activate(&world, &mut h, "Setup1");
    op(&world, &mut h, "Top", SrcRef::Stock, face(27.0));
    op(&world, &mut h, "Free", part(), contour(27.0, 0.0));
    let wide = low_vise(12.0).with_opening(100.0);
    let cmd = InsertVise::new(&world, &wide, Some("Setup2"), VisePlacement::At(at(0.0, 50.0, 0.0))).expect("vise");
    h.execute(&world, cmd);
    activate(&world, &mut h, "Setup2");
    op(&world, &mut h, "Side", part(), contour(27.0, 5.0));
    assert!(blocked(&world), "jaws 26 mm off the part: posted");
}

#[test]
fn pin_c_deeper_after_the_fit() {
    let (world, mut h) = bare(None, Some(AlignPreset::FlipX), RAW);
    activate(&world, &mut h, "Setup1");
    op(&world, &mut h, "Top", SrcRef::Stock, face(28.0));
    activate(&world, &mut h, "Setup2");
    let cmd = fit(&world, 0.0).expect("fits");
    h.execute(&world, cmd);
    op(&world, &mut h, "Outline", part(), contour(27.0, 11.2));
    h.execute(&world, EditOperationParams::new(&world, "Top", face(27.0)).expect("deeper"));
    for name in ["Top", "Outline"] {
        h.execute(&world, GenerateOperation::new(&world, name).expect(name));
    }
    assert!(blocked(&world), "real jaw top 12, cut 11.2: posted");
}

#[test]
fn pin_d_carriers_at_the_raw_floor_without_a_vise() {
    // The real top of each is Z 0; the cut goes to Z -1.
    let slab = Accessory::Block { length: 90.0, width: 80.0, height: 10.0 };
    let bars = Accessory::Parallels { height: 10.0, thickness: 3.0, length: 100.0, spacing: 60.0 };
    let beside = Accessory::default_of("block").expect("block");
    for (plated, steel, to) in [(true, beside, at(200.0, 100.0, -2.0)), (false, slab, at(0.0, 0.0, -12.0)), (false, bars, at(0.0, 0.0, -12.0))] {
        let (world, mut h) = job(false, Some(AlignPreset::FlipX));
        if plated {
            let params = plate::preset("12 x 12 in").expect("preset").params();
            let cmd = InsertPlate::new(&world, &params, Some("Setup2"), PlatePlacement::At(at(-150.0, -150.0, -2.0))).expect("plate");
            h.execute(&world, cmd);
        }
        let cmd = InsertAccessory::new(&world, &steel, Some("Setup2"), AccessoryPlacement::At(to)).expect("steel");
        h.execute(&world, cmd);
        op(&world, &mut h, "Outline", part(), contour(27.0, -1.0));
        assert!(blocked(&world), "{steel:?}: posted");
    }
}
