//! #7710: the kernel stage catalogue lists every `Stage` value with typed
//! input, output and parameter ports. A stage with no catalogue row fails
//! the check.

use std::collections::HashSet;

use camcraft_pathkernel::Stage;
use camcraft_pathkernel::catalogue::{
    CATALOGUE, CatalogueGap, PortType, StageSpec, by_name, can_wire, catalogue_gaps, for_stage,
};

#[test]
fn catalogue_lists_every_stage_once_in_flow_order() {
    assert_eq!(catalogue_gaps(CATALOGUE), Vec::<CatalogueGap>::new());
    let stages: Vec<Stage> = CATALOGUE.iter().map(StageSpec::stage).collect();
    assert_eq!(stages.as_slice(), Stage::ALL);

    for &stage in Stage::ALL {
        let spec = for_stage(stage);
        assert_eq!(spec.stage(), stage);
        assert_eq!(by_name(spec.name()), Some(spec));
    }
}

#[test]
fn a_stage_with_no_catalogue_row_fails_the_check() {
    for &omitted in Stage::ALL {
        let partial: Vec<StageSpec> = CATALOGUE
            .iter()
            .copied()
            .filter(|s| s.stage() != omitted)
            .collect();
        assert_eq!(
            catalogue_gaps(&partial),
            vec![CatalogueGap::Missing(omitted)]
        );
    }
}

#[test]
fn a_duplicate_stage_row_fails_the_check() {
    let mut doubled = CATALOGUE.to_vec();
    doubled.push(*for_stage(Stage::Guide));
    assert_eq!(
        catalogue_gaps(&doubled),
        vec![CatalogueGap::Duplicate(Stage::Guide)]
    );
}

#[test]
fn every_stage_has_unique_non_empty_names_and_typed_ports() {
    let mut stage_names = HashSet::new();
    for spec in CATALOGUE {
        assert!(
            !spec.name().trim().is_empty(),
            "{:?} has an empty name",
            spec.stage()
        );
        assert!(
            stage_names.insert(spec.name()),
            "duplicate stage name: {}",
            spec.name()
        );
        assert!(
            !spec.outputs().is_empty(),
            "{:?} must expose at least one output port",
            spec.stage()
        );

        for (group, ports) in [
            ("inputs", spec.inputs()),
            ("outputs", spec.outputs()),
            ("parameters", spec.parameters()),
        ] {
            let mut names = HashSet::new();
            for port in ports {
                assert!(
                    !port.name().trim().is_empty(),
                    "{:?}.{group} has an empty port name",
                    spec.stage()
                );
                assert!(
                    names.insert(port.name()),
                    "{:?}.{group} has duplicate port {}",
                    spec.stage(),
                    port.name()
                );
                assert!(!port.port_type().name().trim().is_empty());
            }
        }
    }
}

#[test]
fn typed_ports_connect_along_the_kernel_chain() {
    let region_out = for_stage(Stage::Region)
        .output("region")
        .expect("Region.region")
        .port_type();
    let entry_seed = for_stage(Stage::Entry)
        .output("seed")
        .expect("Entry.seed")
        .port_type();
    let boundary_in_region = for_stage(Stage::Boundary)
        .input("region")
        .expect("Boundary.region")
        .port_type();
    let boundary_in_seed = for_stage(Stage::Boundary)
        .input("seed")
        .expect("Boundary.seed")
        .port_type();
    let boundary_out = for_stage(Stage::Boundary)
        .output("boundary_field")
        .expect("Boundary.boundary_field")
        .port_type();
    let distance = for_stage(Stage::Distance);
    let distance_in_region = distance.input("region").expect("Distance.region");
    let distance_in_seed = distance.input("seed").expect("Distance.seed");
    let distance_out = distance.output("distance_field").expect("Distance.distance_field");
    let guide_in_region = for_stage(Stage::Guide)
        .input("region")
        .expect("Guide.region")
        .port_type();
    let guide_in_field = for_stage(Stage::Guide)
        .input("boundary_field")
        .expect("Guide.boundary_field");
    let guide_out = for_stage(Stage::Guide)
        .output("guides")
        .expect("Guide.guides")
        .port_type();
    let order_in_guides = for_stage(Stage::Order)
        .input("guides")
        .expect("Order.guides")
        .port_type();
    let order_in_distance = for_stage(Stage::Order)
        .input("distance_field")
        .expect("Order.distance_field");
    let order_out = for_stage(Stage::Order)
        .output("ordered")
        .expect("Order.ordered")
        .port_type();
    let order_out_branches = for_stage(Stage::Order)
        .output("branch_order")
        .expect("Order.branch_order");
    let load_in_ordered = for_stage(Stage::Load)
        .input("ordered")
        .expect("Load.ordered")
        .port_type();
    let hairpin = for_stage(Stage::Hairpin);
    let hairpin_in_region = hairpin.input("region").expect("Hairpin.region");
    let hairpin_in_distance = hairpin.input("distance_field").expect("Hairpin.distance_field");
    let hairpin_in_order = hairpin.input("branch_order").expect("Hairpin.branch_order");
    let hairpin_out = hairpin.output("strokes").expect("Hairpin.strokes");
    let finish = for_stage(Stage::Finish);
    let finish_in_lap = finish.input("lap").expect("Finish.lap");
    let finish_in_swept = finish.input("swept").expect("Finish.swept");
    let finish_in_cuts = finish.input("cuts").expect("Finish.cuts");
    let finish_in_places = finish.input("places").expect("Finish.places");
    let finish_out = finish.output("finish").expect("Finish.finish");
    let fit = for_stage(Stage::Fit);
    let fit_in_pts = fit.input("pts").expect("Fit.pts");
    let fit_out = fit.output("arcs").expect("Fit.arcs");

    assert!(can_wire(region_out, boundary_in_region));
    assert!(can_wire(entry_seed, boundary_in_seed));
    assert!(can_wire(region_out, distance_in_region.port_type()));
    assert!(distance_in_region.is_required());
    assert!(can_wire(entry_seed, distance_in_seed.port_type()));
    assert!(distance_in_seed.is_required());
    assert_eq!(distance_out.port_type(), PortType::DistanceField);
    assert!(distance_out.is_required());
    assert!(for_stage(Stage::Entry).input("region").expect("Entry.region").is_required());
    assert!(!for_stage(Stage::Entry).input("first_cut").expect("Entry.first_cut").is_required());
    assert!(!for_stage(Stage::Entry).input("cleared").expect("Entry.cleared").is_required());
    assert!(can_wire(region_out, guide_in_region));
    assert!(can_wire(boundary_out, guide_in_field.port_type()));
    assert!(!guide_in_field.is_required());
    assert!(can_wire(guide_out, order_in_guides));
    assert!(can_wire(distance_out.port_type(), order_in_distance.port_type()));
    assert!(!order_in_distance.is_required());
    assert!(can_wire(order_out, load_in_ordered));
    assert!(can_wire(region_out, hairpin_in_region.port_type()));
    assert!(hairpin_in_region.is_required());
    assert!(can_wire(distance_out.port_type(), hairpin_in_distance.port_type()));
    assert!(hairpin_in_distance.is_required());
    assert!(can_wire(order_out_branches.port_type(), hairpin_in_order.port_type()));
    assert!(hairpin_in_order.is_required());
    assert_eq!(hairpin_out.port_type(), PortType::HairpinPlan);
    assert!(hairpin_out.is_required());
    assert!(can_wire(region_out, finish_in_lap.port_type()));
    assert!(finish_in_lap.is_required());
    assert_eq!(finish_in_swept.port_type(), PortType::Region);
    assert!(finish_in_swept.is_required());
    assert_eq!(finish_in_cuts.port_type(), PortType::Polylines);
    assert!(finish_in_cuts.is_required());
    assert_eq!(finish_in_places.port_type(), PortType::CornerPlaces);
    assert!(!finish_in_places.is_required());
    assert_eq!(finish_out.port_type(), PortType::Finish);
    assert!(finish_out.is_required());
    assert_eq!(fit_in_pts.port_type(), PortType::DepthPoints);
    assert!(fit_in_pts.is_required());
    assert_eq!(fit_out.port_type(), PortType::FitArcs);
    assert!(fit_out.is_required());

    // Mismatched port types cannot wire together.
    assert!(!can_wire(region_out, order_in_guides));
    assert!(!can_wire(guide_out, load_in_ordered));
    assert!(!can_wire(PortType::Hop, PortType::Entry));
    assert!(!can_wire(distance_out.port_type(), boundary_in_region));
    assert!(!can_wire(PortType::Region, finish_in_lap.port_type()));
    assert!(!can_wire(PortType::Cut, finish_in_cuts.port_type()));
    assert!(!can_wire(finish_out.port_type(), PortType::Exit));
    assert!(!can_wire(fit_out.port_type(), PortType::DepthPoints));
    assert!(!can_wire(order_out, hairpin_in_order.port_type()));
    assert!(!can_wire(hairpin_out.port_type(), load_in_ordered));
}

#[test]
fn stage_parameters_match_recipe_choices() {
    let recipe = for_stage(Stage::Recipe);
    assert_eq!(
        recipe.parameter("guide").expect("Recipe.guide").port_type(),
        PortType::GuideChoice
    );
    assert_eq!(
        recipe.parameter("order").expect("Recipe.order").port_type(),
        PortType::OrderChoice
    );
    assert_eq!(
        recipe.parameter("load").expect("Recipe.load").port_type(),
        PortType::LoadControl
    );
    assert_eq!(
        recipe.parameter("link").expect("Recipe.link").port_type(),
        PortType::LinkPolicy
    );
    assert_eq!(
        recipe.parameter("entry").expect("Recipe.entry").port_type(),
        PortType::EntryChoice
    );

    assert_eq!(
        for_stage(Stage::Guide)
            .parameter("choice")
            .expect("Guide.choice")
            .port_type(),
        PortType::GuideChoice
    );
    assert_eq!(
        for_stage(Stage::Order)
            .parameter("choice")
            .expect("Order.choice")
            .port_type(),
        PortType::OrderChoice
    );
    assert_eq!(
        for_stage(Stage::Load)
            .parameter("control")
            .expect("Load.control")
            .port_type(),
        PortType::LoadControl
    );
    assert_eq!(
        for_stage(Stage::Link)
            .parameter("policy")
            .expect("Link.policy")
            .port_type(),
        PortType::LinkPolicy
    );
    assert_eq!(
        for_stage(Stage::Entry)
            .parameter("choice")
            .expect("Entry.choice")
            .port_type(),
        PortType::EntryChoice
    );
    assert!(for_stage(Stage::Exit).parameters().is_empty());
    let finish_input = for_stage(Stage::Finish)
        .parameter("finish_input")
        .expect("Finish.finish_input");
    assert_eq!(finish_input.port_type(), PortType::FinishInput);
    assert!(finish_input.is_required());
    assert_eq!(for_stage(Stage::Finish).parameters().len(), 1);
    let dist_input = for_stage(Stage::Distance)
        .parameter("dist_input")
        .expect("Distance.dist_input");
    assert_eq!(dist_input.port_type(), PortType::DistInput);
    assert!(dist_input.is_required());
    assert_eq!(for_stage(Stage::Distance).parameters().len(), 1);
    let hairpin_input = for_stage(Stage::Hairpin)
        .parameter("hairpin_input")
        .expect("Hairpin.hairpin_input");
    assert_eq!(hairpin_input.port_type(), PortType::HairpinInput);
    assert!(hairpin_input.is_required());
    assert_eq!(for_stage(Stage::Hairpin).parameters().len(), 1);
    assert!(for_stage(Stage::Fit).parameters().is_empty());
}
