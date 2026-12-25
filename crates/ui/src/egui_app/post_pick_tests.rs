//! Unit tests for `post_pick` (#6077): control family, kind, axis count,
//! natural sort, machine-named-post priority, non-matching saved post,
//! missing match data, and "Show all posts".
//!
//! Provenance: our own tests over our own picker rules; no HSMWorks material.

use super::*;
use camcraft_app::machine::{parse_mch, AxisLimits, ControllerIdentity, HaasControl};

fn full_scan() -> FolderScan {
    FolderScan {
        present: posting::BUILTINS.iter().map(|(n, _)| *n).collect(),
        ..Default::default()
    }
}

fn builtin_machine(name: &str) -> Machine {
    let text = posting::builtin_machine_text(name).expect("shipped machine");
    parse_mch(text).expect("shipped machine parses")
}

fn entry_names(choice: &PostChoice<'_>) -> Vec<&'static str> {
    choice.entries.iter().map(|e| e.name).collect()
}

#[test]
fn every_builtin_post_has_a_spec_and_no_machine_shows_all_naturally_sorted() {
    for (name, _) in posting::BUILTINS {
        assert!(spec(name).is_some(), "built-in post {name:?} needs a PostSpec in post_pick_match");
    }
    let scan = full_scan();
    let choice = choose(&PostRef::Builtin, &scan, None, false);
    let names = entry_names(&choice);
    assert_eq!(names.len(), posting::BUILTINS.len());
    let mut sorted = names.clone();
    sorted.sort_by(|a, b| natural_order(a, b));
    assert_eq!(names, sorted, "natural case-insensitive order");
    let siemens_810 = names.iter().position(|n| *n == "Siemens 810M").unwrap();
    let siemens_840 = names.iter().position(|n| *n == "Siemens 840D").unwrap();
    assert!(siemens_810 < siemens_840, "810M sorts before 840D");
    let grbl = names.iter().position(|n| *n == "Grbl 1.1").unwrap();
    let grblhal = names.iter().position(|n| *n == "grblHAL").unwrap();
    assert!(grbl < grblhal, "case-insensitive natural order places Grbl 1.1 before grblHAL");
    assert_eq!(choice.text, "Fanuc");
}

#[test]
fn blank_machine_without_match_data_shows_all_posts() {
    let scan = full_scan();
    let blank = Machine { model: "Blank".to_owned(), ..Default::default() };
    let choice = choose(&PostRef::Builtin, &scan, Some(&blank), false);
    assert_eq!(choice.entries.len(), posting::BUILTINS.len());
    assert!(choice.entries.iter().all(|e| e.matches));
}

#[test]
fn filters_by_control_family() {
    let scan = full_scan();

    let tormach = builtin_machine("Tormach 770MX");
    let choice = choose(&PostRef::Named("Tormach PathPilot".into()), &scan, Some(&tormach), false);
    assert_eq!(entry_names(&choice), vec!["Tormach PathPilot"]);
    assert_eq!(choice.text, "Tormach PathPilot");

    let fehlmann = builtin_machine("Fehlmann Picomax 55 (iTNC 530)");
    let choice = choose(&PostRef::Named("Heidenhain Klartext".into()), &scan, Some(&fehlmann), false);
    assert_eq!(entry_names(&choice), vec!["Heidenhain Klartext", "Heidenhain"]);

    let custom_haas = Machine {
        model: "Custom Haas".to_owned(),
        kind: Some("mill".to_owned()),
        haas_control: Some(HaasControl::Ngc),
        axes: vec![
            AxisLimits { name: "X".into(), ..Default::default() },
            AxisLimits { name: "Y".into(), ..Default::default() },
            AxisLimits { name: "Z".into(), ..Default::default() },
        ],
        ..Default::default()
    };
    let choice = choose(&PostRef::Named("Haas".into()), &scan, Some(&custom_haas), false);
    assert_eq!(entry_names(&choice), vec!["Haas"]);

    let custom_heidenhain = Machine {
        model: "Custom TNC".to_owned(),
        kind: Some("mill".to_owned()),
        controller_identity: Some(ControllerIdentity {
            model: "TNC 640".to_owned(),
            nc_software: "340590".to_owned(),
            installed_options: None,
        }),
        ..Default::default()
    };
    let choice = choose(&PostRef::Named("Heidenhain".into()), &scan, Some(&custom_heidenhain), false);
    assert_eq!(entry_names(&choice), vec!["Heidenhain", "Heidenhain Klartext"]);
}

#[test]
fn filters_by_machine_kind() {
    let scan = full_scan();

    let lathe = builtin_machine("Lathe");
    let lathe_posts = entry_names(&choose(&PostRef::Named("Fanuc Lathe".into()), &scan, Some(&lathe), false));
    assert_eq!(
        lathe_posts,
        vec![
            "Centroid CNC12 Lathe",
            "Doosan Puma Lathe",
            "Fanuc Lathe",
            "Haas Lathe",
            "Siemens Sinumerik Lathe",
            "Tormach PathPilot Lathe",
        ]
    );

    let plasma = builtin_machine("Tormach 1300PL");
    assert_eq!(entry_names(&choose(&PostRef::Named("Tormach PathPilot Plasma".into()), &scan, Some(&plasma), false)), vec!["Tormach PathPilot Plasma"]);

    let laser = builtin_machine("Grbl laser cutter (template)");
    assert_eq!(entry_names(&choose(&PostRef::Named("Grbl 1.1 Laser".into()), &scan, Some(&laser), false)), vec!["Grbl 1.1 Laser"]);

    let router = builtin_machine("Tormach 24R");
    assert_eq!(entry_names(&choose(&PostRef::Named("Tormach PathPilot".into()), &scan, Some(&router), false)), vec!["Tormach PathPilot"]);

    let wire = builtin_machine("Sodick AQ600L");
    assert_eq!(
        entry_names(&choose(&PostRef::Named("Sodick Wire EDM (LN2W)".into()), &scan, Some(&wire), false)),
        vec!["Sodick Wire EDM (LN2W)", "Generic ISO Wire EDM"]
    );

    let brother = builtin_machine("Brother HS-70A");
    assert_eq!(
        entry_names(&choose(&PostRef::Named("Brother HS Wire EDM".into()), &scan, Some(&brother), false)),
        vec!["Brother HS Wire EDM", "Generic ISO Wire EDM"]
    );

    let mill_turn = builtin_machine("Mill-turn");
    let mt = entry_names(&choose(&PostRef::Builtin, &scan, Some(&mill_turn), false));
    assert!(mt.contains(&"Fanuc") && mt.contains(&"Fanuc Lathe"));
    assert!(!mt.contains(&"Tormach PathPilot Plasma") && !mt.contains(&"Grbl 1.1 Laser"));
}

#[test]
fn filters_by_axis_count_both_directions() {
    let scan = full_scan();

    // 5-axis machine excludes 3-axis-only posts and keeps 5-axis-capable posts.
    let tilthead = builtin_machine("Tilt-head 5-axis");
    let five_ax = entry_names(&choose(&PostRef::Builtin, &scan, Some(&tilthead), false));
    assert_eq!(five_ax, vec!["Doosan DNM", "Fanuc", "Haas", "Mach4"]);

    // 4-axis machine keeps 4-axis-capable GRBL post and excludes 3-axis-only Grbl 1.1 / FluidNC.
    let grbl4 = builtin_machine("grblHAL 4-axis");
    assert_eq!(entry_names(&choose(&PostRef::Named("grblHAL".into()), &scan, Some(&grbl4), false)), vec!["grblHAL"]);

    // LinuxCNC posts an A rotary about X (#6743), so a 4-axis machine keeps it.
    let linuxcnc = |axes| MachineFilter { axis_count: Some(axes), control_family: Some(matching::ControlFamily::LinuxCnc), ..Default::default() };
    assert!(matching::fits_builtin("LinuxCNC", &linuxcnc(4)));
    assert!(!matching::fits_builtin("LinuxCNC", &linuxcnc(5)));

    // 4-axis wire EDM excludes 2-axis-only Mark 21 while keeping 4-axis LN2W and Generic ISO.
    let alc = builtin_machine("Sodick ALC400G");
    let alc_posts = entry_names(&choose(&PostRef::Named("Sodick Wire EDM (LN2W)".into()), &scan, Some(&alc), false));
    assert!(!alc_posts.contains(&"Sodick Wire EDM (Mark 21)"));
    assert!(alc_posts.contains(&"Sodick Wire EDM (LN2W)") && alc_posts.contains(&"Generic ISO Wire EDM"));

    // 3-axis machine excludes any 5-axis-only post.
    let vmc_filter = MachineFilter::from_machine(Some(&builtin_machine("VMC 3-axis")));
    let five_only = PostSpec { control_family: None, min_axes: Some(5), max_axes: Some(5) };
    assert!(!fits_spec(&vmc_filter, true, Some(five_only)));
    assert!(fits_spec(&vmc_filter, true, Some(PostSpec { control_family: None, min_axes: Some(3), max_axes: Some(5) })));
}

#[test]
fn machine_named_post_is_on_top_and_non_matching_saved_post_stays_selected_and_marked() {
    let scan = full_scan();
    let tormach = builtin_machine("Tormach 770MX");

    // Saved project uses Haas on a Tormach 770MX: Haas stays selected and marked; Tormach PathPilot is on top.
    let choice = choose(&PostRef::Named("Haas".into()), &scan, Some(&tormach), false);
    assert_eq!(choice.text, format!("Haas {NOT_MATCHING}"));
    assert_eq!(choice.entries.len(), 2);
    assert_eq!(choice.entries[0].name, "Tormach PathPilot");
    assert!(choice.entries[0].matches && !choice.entries[0].selected);
    assert_eq!(choice.entries[1].name, "Haas");
    assert_eq!(choice.entries[1].label, format!("Haas {NOT_MATCHING}"));
    assert!(!choice.entries[1].matches && choice.entries[1].selected);

    // "Show all posts" exposes every post while keeping Tormach PathPilot on top and Haas selected/marked.
    let all = choose(&PostRef::Named("Haas".into()), &scan, Some(&tormach), true);
    assert_eq!(all.entries.len(), posting::BUILTINS.len());
    assert_eq!(all.entries[0].name, "Tormach PathPilot");
    let haas = all.entries.iter().find(|e| e.name == "Haas").unwrap();
    assert!(haas.selected && !haas.matches && haas.label == format!("Haas {NOT_MATCHING}"));
}

#[test]
fn extra_cps_files_are_naturally_sorted_and_preserved() {
    let mut scan = full_scan();
    scan.extra = vec![
        ("shop-10.cps".into(), PathBuf::from("shop-10.cps")),
        ("shop-2.cps".into(), PathBuf::from("shop-2.cps")),
    ];
    let tormach = builtin_machine("Tormach 770MX");
    let choice = choose(&PostRef::File("shop-2.cps".into()), &scan, Some(&tormach), false);
    let extra_names: Vec<&str> = choice.extra.iter().map(|e| e.label.as_str()).collect();
    assert_eq!(extra_names, vec!["shop-2.cps", "shop-10.cps"]);
    assert_eq!(choice.text, "shop-2.cps");

    // A custom 5-axis .cps file is filtered out on a 3-axis machine, and shown with Show all posts.
    let dir = std::env::temp_dir().join(format!("camcraft_6077_extra_{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    let five_ax = dir.join("five-ax.cps");
    std::fs::write(&five_ax, "description = \"Shop 5-axis mill\";\ncapabilities = 1;\n").expect("write cps");
    let waterjet = dir.join("wj.cps");
    std::fs::write(&waterjet, "description = \"Shop waterjet\";\nserves = [\"waterjet\"];\n").expect("write cps");
    let extra_scan = FolderScan {
        present: scan.present,
        extra: vec![
            ("five-ax".into(), five_ax.clone()),
            ("wj".into(), waterjet.clone()),
        ],
        ..Default::default()
    };
    assert!(choose(&PostRef::Builtin, &extra_scan, Some(&tormach), false).extra.is_empty());
    assert_eq!(choose(&PostRef::Builtin, &extra_scan, Some(&tormach), true).extra.len(), 2);
    // Saved non-matching file post stays selected and marked.
    let kept = choose(&PostRef::File(five_ax.display().to_string()), &extra_scan, Some(&tormach), false);
    assert_eq!(kept.text, format!("five-ax {NOT_MATCHING}"));
    let _ = std::fs::remove_dir_all(&dir);
}
