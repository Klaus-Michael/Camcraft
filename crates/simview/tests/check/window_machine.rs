//! #2587: the machine in the 3D pane of the window, in a plain egui
//! context: drawn over the picture at the playhead, turned off and on, and
//! named when it cannot be drawn. Run with
//! `cargo test -p camcraft-simview --features window`.
//!
//! Gate map: covers camcraft-simview src/window/scene.rs.
//!
//! Provenance: our own tests over our own fixtures.

use camcraft_simview::check::args::{parse, Parsed};
use camcraft_simview::viewer::load;
use camcraft_simview::window::{Window, MACHINE_HEAD, MACHINE_WORK};
use egui::{Pos2, RawInput, Rect, Shape};

use super::playback::loaded;
use super::window_playback::{button, drawn, frame, open, words};
use super::{at, program, tmp, tree_mch, STOCK, TOOLS};

/// The machine's edges that one frame paints, each with its side.
fn edges(ctx: &egui::Context, window: &mut Window) -> Vec<([Pos2; 2], bool)> {
    fn walk(shape: &Shape, out: &mut Vec<([Pos2; 2], bool)>) {
        match shape {
            Shape::LineSegment { points, stroke } if stroke.color == MACHINE_HEAD => out.push((*points, true)),
            Shape::LineSegment { points, stroke } if stroke.color == MACHINE_WORK => out.push((*points, false)),
            Shape::Vec(v) => v.iter().for_each(|s| walk(s, out)),
            _ => {}
        }
    }
    let input = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(1100.0, 750.0))), ..Default::default() };
    let full = ctx.run_ui(input, |ui| window.draw(ui));
    let mut out = Vec::new();
    full.shapes.iter().for_each(|s| walk(&s.shape, &mut out));
    out
}

#[test]
fn the_machine_is_drawn_over_the_picture_and_moves_with_the_playhead() {
    let (ctx, mut window) = open(loaded("machine-pane.nc", ""));
    drawn(&ctx, &mut window, 0);
    let painted = words(&ctx, &mut window);
    assert!(painted.contains("Machine vmc-tree.mch: its generated model at the playhead, as edges."), "{painted}");
    assert!(painted.contains("The machine model check judges it, not the picture."), "{painted}");
    let first = edges(&ctx, &mut window);
    assert!(first.iter().any(|e| e.1) && first.iter().any(|e| !e.1), "both sides are drawn: {first:?}");
    // The fourth move is the slot along X: past it, the spindle stands 60 mm over.
    for _ in 0..4 {
        button(&ctx, &mut window, "Step forward");
    }
    drawn(&ctx, &mut window, 4);
    let later = edges(&ctx, &mut window);
    let head = |all: &[([Pos2; 2], bool)]| all.iter().filter(|e| e.1).map(|e| e.0).collect::<Vec<_>>();
    assert_ne!(head(&first), head(&later), "the spindle moved with the playhead");
}

#[test]
fn the_machine_can_be_turned_off_and_on() {
    let (ctx, mut window) = open(loaded("machine-off.nc", ""));
    drawn(&ctx, &mut window, 0);
    assert!(!edges(&ctx, &mut window).is_empty());
    button(&ctx, &mut window, "Machine");
    assert!(edges(&ctx, &mut window).is_empty(), "turned off");
    button(&ctx, &mut window, "Machine");
    assert!(!edges(&ctx, &mut window).is_empty(), "on again");
}

#[test]
fn a_machine_with_no_work_position_is_named_and_not_drawn() {
    let (nc, post, mch) = (tmp("machine-no-wcs.nc", &program("")), at("assets/posts/fanuc.cps"), tree_mch());
    let raw: Vec<String> = [nc.as_str(), "--post", &post, "--machine", &mch, "--stock", STOCK, "--tools", TOOLS].iter().map(|s| (*s).to_owned()).collect();
    let Ok(Parsed::Run(a)) = parse(&raw) else { panic!("the arguments parse") };
    let (ctx, mut window) = open(load(&a).expect("the inputs are good"));
    drawn(&ctx, &mut window, 0);
    let painted = words(&ctx, &mut window);
    assert!(painted.contains("The machine is not drawn: the machine position of the stock's work offset is not given (--wcs)"), "{painted}");
    assert!(!frame(&ctx, &mut window, Vec::new()).iter().any(|(t, _)| t == "Machine"), "no switch for a machine that is not drawn");
    assert!(edges(&ctx, &mut window).is_empty());
}
