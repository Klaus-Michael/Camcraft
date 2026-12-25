//! Provenance: original tests over public Haas specification facts requested in #1976.
//! Gate map (M4.4): covers app::posting, app::machine, post::machine.

use camcraft_app::commands::{History, LoadMachine};
use camcraft_app::machine::{self, Kind, Machine, library, parse_mch};
use camcraft_app::post::machine::{mirror, script_props};
use flecs_ecs::prelude::*;

struct Spec {
    name: &'static str,
    travel: [f64; 3],
    rpm: f64,
    kw: f64,
    feed: f64,
    rapid: f64,
    slots: usize,
    mount: &'static str,
    holder: &'static str,
}

const SPECS: [Spec; 7] = [
    Spec {
        name: "Haas VF-2",
        travel: [762.0, 406.0, 508.0],
        rpm: 8100.0,
        kw: 22.4,
        feed: 16510.0,
        rapid: 25400.0,
        slots: 20,
        mount: "CAT40",
        holder: "CAT40 ER32",
    },
    Spec {
        name: "Haas VF-2SS",
        travel: [762.0, 406.0, 508.0],
        rpm: 12000.0,
        kw: 22.4,
        feed: 21158.0,
        rapid: 35560.0,
        slots: 30,
        mount: "CAT40",
        holder: "CAT40 ER32",
    },
    Spec {
        name: "Haas VF-2SS YT",
        travel: [762.0, 508.0, 508.0],
        rpm: 12000.0,
        kw: 22.4,
        feed: 21158.0,
        rapid: 35560.0,
        slots: 30,
        mount: "CAT40",
        holder: "CAT40 ER32",
    },
    Spec {
        name: "Haas Mini Mill",
        travel: [406.0, 356.0, 381.0],
        rpm: 8000.0,
        kw: 5.6,
        feed: 10160.0,
        rapid: 10160.0,
        slots: 10,
        mount: "CAT40",
        holder: "CAT40 ER32",
    },
    Spec {
        name: "Haas DT-1",
        travel: [508.0, 406.0, 394.0],
        rpm: 10000.0,
        kw: 11.2,
        feed: 30480.0,
        rapid: 60960.0,
        slots: 20,
        mount: "BT30",
        holder: "BT30 ER32",
    },
    Spec {
        name: "Haas DM-1",
        travel: [508.0, 406.0, 394.0],
        rpm: 10000.0,
        kw: 11.2,
        feed: 30480.0,
        rapid: 60960.0,
        slots: 18,
        mount: "CAT40",
        holder: "CAT40 ER32",
    },
    // #5083: typical values for a VF-7 with the classic control (docs/decisions/5083-haas-classic-control.md).
    Spec {
        name: "Haas VF-7 Classic",
        travel: [2134.0, 813.0, 762.0],
        rpm: 7500.0,
        kw: 14.9,
        feed: 12700.0,
        rapid: 15240.0,
        slots: 20,
        mount: "CAT40",
        holder: "CAT40 ER32",
    },
];

fn shipped(name: &str) -> Machine {
    let (_, text) = camcraft_app::posting::shipped_machines().expect("the shipped machines read")
        .iter()
        .find(|(n, _)| *n == name)
        .unwrap_or_else(|| panic!("{name} must appear in the machine picker"));
    let _: serde_json::Value = serde_json::from_str(text).expect("strict JSON");
    parse_mch(text).unwrap_or_else(|e| panic!("{name}: {e}"))
}

#[test]
fn every_haas_machine_lists_validates_and_mounts() {
    let entries = library::builtins();
    for s in &SPECS {
        let m = shipped(s.name);
        assert!(m.is_sane(), "{}", s.name);
        assert_eq!(machine::kind(Some(&m)), Kind::Mill);
        let e = entries
            .iter()
            .find(|e| e.name == s.name)
            .expect("picker entry");
        assert!(e.is_valid(), "{}: {:?}", s.name, e.refusals);
        assert!(e.posts.contains(&"Haas"), "{} offers the Haas post", s.name);
        let world = camcraft_app::world::new_world();
        let mut h = History::default();
        h.execute(
            &world,
            LoadMachine::builtin(&world, s.name).expect("mount built-in"),
        );
        assert_eq!(machine::document_of(&world).1, Some(m));
    }
}

#[test]
fn every_haas_machine_states_its_requested_configuration() {
    for s in &SPECS {
        let m = shipped(s.name);
        assert_eq!(m.vendor, "Camcraft");
        assert_eq!(m.model, s.name.to_uppercase());
        assert_eq!(m.axes.len(), 3, "{} has only X/Y/Z", s.name);
        assert_eq!(m.spindle_max, Some(s.rpm), "{} rpm", s.name);
        assert_eq!(m.spindle_power, Some(s.kw), "{} kW", s.name);
        assert_eq!(m.tool_count, Some(s.slots), "{} changer", s.name);
        assert_eq!(m.spindle_mount.as_deref(), Some(s.mount));
        assert_eq!(m.default_holder.as_deref(), Some(s.holder));
        assert_eq!(m.safe_retract_z, Some(0.0));
        assert_eq!(m.rigid_tapping, Some(true));
        assert_eq!(
            m.coolants
                .iter()
                .map(|c| (c.name.as_str(), c.m_code.as_str()))
                .collect::<Vec<_>>(),
            [("Flood", "M8")]
        );
        for (k, name) in ["X", "Y", "Z"].iter().enumerate() {
            let a = m.axis(k).expect("linear axis");
            assert_eq!(a.name, *name);
            assert!(!a.rotary);
            assert_eq!(
                a.travel,
                Some((-s.travel[k], s.travel[k])),
                "{} {name}",
                s.name
            );
            assert_eq!(a.feed, Some(s.feed), "{} {name} feed", s.name);
            assert_eq!(a.rapid, Some(s.rapid), "{} {name} rapid", s.name);
        }
        let p = script_props(&mirror(&m));
        assert_eq!(p["units"], "mm");
        assert_eq!(p["spindleMax"], s.rpm);
        assert_eq!(p["feedRateMax"], s.feed);
        assert_eq!(p["rapidRate"], s.rapid);
        assert_eq!(p["safeRetractZ"], 0.0);
        assert_eq!(p["rigidTapping"], true);
        assert_eq!(p["rtcp"], false);
    }
}

/// Synthetic cached straight moves isolate the machine checker from generators.
fn judged(m: &Machine, to: [f64; 3], feed: f64, rpm: f64) -> machine::MachineCheck {
    judged_from(m, [0.0; 3], to, feed, rpm)
}

/// One straight feed move from `from` to `to`, judged on `m`.
fn judged_from(
    m: &Machine,
    from: [f64; 3],
    to: [f64; 3],
    feed: f64,
    rpm: f64,
) -> machine::MachineCheck {
    use camcraft_app::cl::{Move, MoveKind, Toolpath as ClPath};
    use camcraft_app::geometry::Point3;
    use camcraft_app::operation::{Height, OpParams, SrcRef};
    use camcraft_app::schema::{Name, Operation, ToolDef, Toolpath};
    let world = camcraft_app::world::new_world();
    let mut tool = camcraft_app::tools::catalog()
        .into_iter()
        .find(|(n, _)| *n == "EM-0400-2FL")
        .expect("catalog tool")
        .1;
    tool.rpm = rpm;
    world.entity().set(Name("Tool".into())).set(ToolDef {
        tool,
        number: Some(1),
    });
    let op = world
        .entity()
        .set(Name("Limit pin".into()))
        .set(Operation {
            tool: "Tool".into(),
            src: SrcRef::Stock,
            stamp: None,
            setup: None,
            area: Default::default(),
            coolant: Default::default(),
            after: Default::default(),
            suppressed: false, spindle_rpm: None,
            params: OpParams::Face {
                floor_stock: 0.0,
                holes: Default::default(),
                tilt: None,
                blend_turns: false, blend_radius: None,
                stepover: 1.0,
                clearance_z: Height::fixed(10.0),
                cut_z: Height::fixed(0.0),
                top_z: None,
                stepdown: None,
                feed,
                plunge_feed: feed,
                climb: true,
                picks: Default::default(),
            },
        })
        .set(Toolpath::new(
            ClPath::new(vec![Move::new(
                MoveKind::Feed,
                Point3::new(from[0], from[1], from[2]),
                Point3::new(to[0], to[1], to[2]),
                Some(feed),
            )]),
            vec![],
        ));
    machine::check_ops(&world, m, &[("Limit pin".into(), op.id())]).expect("machine check")
}

#[test]
fn haas_travel_feed_and_spindle_limits_are_inclusive_and_enforced() {
    for s in &SPECS {
        let m = shipped(s.name);
        for k in 0..3 {
            for sign in [-1.0, 1.0] {
                let mut to = [0.0; 3];
                to[k] = sign * s.travel[k];
                let at = judged(&m, to, s.feed, s.rpm);
                assert!(
                    at.is_ok(),
                    "{} axis {k} endpoint: {:?}",
                    s.name,
                    at.problems
                );
                to[k] += sign * 0.001;
                let past = judged(&m, to, s.feed, s.rpm);
                assert!(
                    past.problems.iter().any(|p| p.contains("stroke")),
                    "{}: {:?}",
                    s.name,
                    past.problems
                );
            }
            let mut to = [0.0; 3];
            to[k] = 1.0;
            let past = judged(&m, to, s.feed + 1.0, s.rpm);
            assert!(
                past.problems
                    .iter()
                    .any(|p| p.contains("feeds") && p.contains("tops out")),
                "{} axis {k}: {:?}",
                s.name,
                past.problems
            );
        }
        let past = judged(&m, [1.0, 0.0, 0.0], s.feed, s.rpm + 1.0);
        assert!(
            past.problems
                .iter()
                .any(|p| p.contains("rpm") && p.contains("above")),
            "{}: {:?}",
            s.name,
            past.problems
        );
    }
}

/// #7247: the VF-2 family states each slide's stroke (762/406/508 mm, Haas
/// layout drawing 2023 p.4), so a span longer than a slide in one set-up is
/// refused although each end is inside the travel.
#[test]
fn vf2_family_refuses_a_span_longer_than_the_slide() {
    for (name, feed, rpm) in [
        ("Haas VF-2", 16510.0, 8100.0),
        ("Haas VF-2SS", 21158.0, 12000.0),
        ("Haas VF-2 + HRT210", 16510.0, 8100.0),
    ] {
        let m = shipped(name);
        let strokes: Vec<_> = ["X", "Y", "Z"]
            .iter()
            .map(|l| m.axes.iter().find(|a| a.name == *l).and_then(|a| a.stroke))
            .collect();
        assert_eq!(strokes, [Some(762.0), Some(406.0), Some(508.0)], "{name}");
        let long = judged_from(&m, [-500.0, 0.0, 0.0], [500.0, 0.0, 0.0], feed, rpm);
        assert!(
            long.problems.iter().any(|p| {
                p.contains("spans 1000.000 mm in X") && p.contains("slide is 762.000 mm")
            }),
            "{name}: a 1000 mm X span on a 762 mm slide must be refused: {:?}",
            long.problems
        );
        let fits = judged_from(&m, [-300.0, 0.0, 0.0], [300.0, 0.0, 0.0], feed, rpm);
        assert!(fits.is_ok(), "{name}: a 600 mm X span fits: {:?}", fits.problems);
    }
}

/// #8057: the DT-1, Mini Mill and VF-2SS YT state each slide's stroke as its
/// travel, from the Haas documents their descriptions name. An X span one
/// millimetre longer than the slide is refused although each end is inside
/// the travel; a span of the slide's length is not.
#[test]
fn dt1_mini_mill_and_vf2ss_yt_refuse_a_span_longer_than_the_slide() {
    for (name, stroke, feed, rpm) in [
        ("Haas DT-1", [508.0, 406.0, 394.0], 30480.0, 10000.0),
        ("Haas Mini Mill", [406.0, 356.0, 381.0], 10160.0, 8000.0),
        ("Haas VF-2SS YT", [762.0, 508.0, 508.0], 21158.0, 12000.0),
    ] {
        let m = shipped(name);
        let stated: Vec<_> = ["X", "Y", "Z"]
            .iter()
            .map(|l| m.axes.iter().find(|a| a.name == *l).and_then(|a| a.stroke))
            .collect();
        assert_eq!(stated, stroke.map(Some), "{name}");
        let half = stroke[0] / 2.0;
        let long = judged_from(
            &m,
            [-half - 0.5, 0.0, 0.0],
            [half + 0.5, 0.0, 0.0],
            feed,
            rpm,
        );
        let span = format!("spans {:.3} mm in X", stroke[0] + 1.0);
        let slide = format!("slide is {:.3} mm", stroke[0]);
        assert!(
            long.problems
                .iter()
                .any(|p| p.contains(&span) && p.contains(&slide)),
            "{name}: an X span 1 mm longer than the slide must be refused: {:?}",
            long.problems
        );
        let fits = judged_from(&m, [-half, 0.0, 0.0], [half, 0.0, 0.0], feed, rpm);
        assert!(
            fits.is_ok(),
            "{name}: an X span of the slide's length fits: {:?}",
            fits.problems
        );
    }
}

#[test]
fn vf2ss_yt_admits_extended_y_moves_that_vf2ss_refuses() {
    let vf2ss = shipped("Haas VF-2SS");
    let vf2ss_yt = shipped("Haas VF-2SS YT");
    for y in [-508.0, 508.0] {
        let on_yt = judged(&vf2ss_yt, [0.0, y, 0.0], 21158.0, 12000.0);
        assert!(on_yt.is_ok(), "VF-2SS YT at Y={y}: {:?}", on_yt.problems);
        let on_std = judged(&vf2ss, [0.0, y, 0.0], 21158.0, 12000.0);
        assert!(
            on_std.problems.iter().any(|p| p.contains("stroke")),
            "VF-2SS must refuse Y={y}: {:?}",
            on_std.problems
        );
    }
}
