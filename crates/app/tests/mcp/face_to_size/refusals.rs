//! Refusal pins for face-to-size (#3196, review #4504).
//!
//! Provenance: our own malformed-input fixtures; no vendor material.
//! Gate map: in the `mcp` suite, through `face_to_size`.

use super::{job, Client, CUTTER};
use camcraft_app::commands::{AddTool, Command, FaceToSize, FaceToSizeSpec};
use camcraft_app::{model, tools, world::new_world};
use serde_json::{json, Value};

fn spec() -> FaceToSizeSpec {
    FaceToSizeSpec::new(
        None,
        CUTTER.into(),
        Some([80.0, 60.0, 20.0]),
        0.0,
        -1.5,
        0.5,
        6.0,
        true,
        900.0,
        250.0,
    )
}

#[test]
fn face_to_size_command_refuses_nonfinite_numbers_by_name_without_changing_the_world() {
    let world = new_world();
    let tool = tools::catalog().into_iter().find(|(name, _)| *name == CUTTER).expect("catalog cutter").1;
    AddTool::new(&world, CUTTER, tool).expect("tool").apply(&world);
    assert!(FaceToSize::new(&world, &spec()).is_ok(), "the finite fixture is valid");
    let names = || model::named_entities(&world).into_iter().map(|(name, _)| name).collect::<Vec<_>>();
    let before = names();
    for field in ["top Z", "final Z", "depth per pass", "stepover", "feed", "plunge feed"] {
        for value in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            let mut s = spec();
            match field {
                "top Z" => s.set_top_z(value),
                "final Z" => s.set_final_z(value),
                "depth per pass" => s.set_stepdown(value),
                "stepover" => s.set_stepover(value),
                "feed" => s.set_feed(value),
                "plunge feed" => s.set_plunge_feed(value),
                _ => unreachable!("listed scalar"),
            }
            let why = FaceToSize::new(&world, &s).expect_err("non-finite input must be refused").to_string();
            assert!(why.contains(&format!("the {field} {value} is not a number")), "{field}={value}: {why}");
            assert_eq!(names(), before, "{field}={value}: no entity changes");
            assert!(model::stock_world_aabb(&world).is_none(), "no stock enters");
        }
    }
    for axis in 0..3 {
        for value in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            let mut s = spec();
            let mut size = s.stock().expect("stock size");
            size[axis] = value;
            s.set_stock(Some(size));
            let why = FaceToSize::new(&world, &s).expect_err("non-finite stock must be refused").to_string();
            assert!(why.contains("stock size") && why.contains("must be three numbers more than 0"), "axis {axis}={value}: {why}");
            assert_eq!(names(), before, "axis {axis}={value}: no entity changes");
            assert!(model::stock_world_aabb(&world).is_none(), "no stock enters");
        }
    }
}

fn assert_refused_unchanged(c: &mut Client, args: Value, words: &str) {
    let before = c.ok("get_job", json!({}));
    let why = c.refused("face_to_size", args.clone());
    assert!(why.contains(words), "{args}: '{why}' should name '{words}'");
    assert_eq!(c.ok("get_job", json!({})), before, "{args}: refusal changes nothing");
}

#[test]
fn face_to_size_refuses_nonpositive_feeds_without_changing_the_document() {
    let mut c = Client::new();
    c.ok("add_tool", json!({ "catalog": CUTTER }));
    for field in ["feed", "plunge_feed"] {
        for value in [0.0, -1.0] {
            let mut args = job();
            args[field] = json!(value);
            assert_refused_unchanged(&mut c, args, "and the plunge feed");
        }
    }
}

#[test]
fn face_to_size_refuses_malformed_mcp_fields_without_changing_the_document() {
    let mut c = Client::new();
    c.ok("add_tool", json!({ "catalog": CUTTER }));
    for field in ["top_z", "final_z", "stepdown", "stepover", "feed", "plunge_feed"] {
        for value in [json!("1"), json!(true), json!([]), json!({})] {
            let mut args = job();
            args[field] = value;
            assert_refused_unchanged(&mut c, args, &format!("\"{field}\" must be a number"));
        }
    }
    for field in ["top_z", "final_z", "stepdown", "stepover"] {
        for missing in [false, true] {
            let mut args = job();
            if missing {
                args.as_object_mut().expect("arguments object").remove(field);
            } else {
                args[field] = Value::Null;
            }
            assert_refused_unchanged(&mut c, args, &format!("\"{field}\" is required"));
        }
    }
    for value in [json!("80,60,20"), json!(true), json!([80, 60, 20]), json!(20)] {
        let mut args = job();
        args["stock"] = value;
        assert_refused_unchanged(&mut c, args, "\"stock\" must be");
    }
    for axis in ["dx", "dy", "dz"] {
        let mut args = job();
        args["stock"][axis] = json!("20");
        assert_refused_unchanged(&mut c, args, &format!("\"{axis}\" must be a number"));
        let mut args = job();
        args["stock"].as_object_mut().expect("stock object").remove(axis);
        assert_refused_unchanged(&mut c, args, &format!("\"{axis}\" is required"));
    }
    for field in ["name", "tool"] {
        let mut args = job();
        args[field] = json!(123);
        assert_refused_unchanged(&mut c, args, &format!("\"{field}\" must be a string"));
    }
    let mut args = job();
    args["climb"] = json!("true");
    assert_refused_unchanged(&mut c, args, "\"climb\" must be true or false");
}
