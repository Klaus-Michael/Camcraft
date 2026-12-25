//! Shared synthetic fixtures and the heavy-lane 11-shape pinning benchmark
//! (6 provoking thin-wall/open-bay shapes + 5 rib-and-channel stiffness specimens).
//! Synthetic geometry only; no customer data.

use crate::entry::Entry3D;
use crate::geo2d::{Loop, Point2, Region};
use crate::links::Links;
use crate::load::DEFAULT_OPTIMAL_LOAD;
use crate::machining2d::pocket::{PocketParams, PocketStrategy};
use crate::machining2d::pocket_hsm::{HOP_BUDGET, PLAN_TOL, over_budget};

use super::super::front::densify;
use super::super::raster::Raster;
use super::super::{AdaptiveSpec, first_crossing};
use super::{ThinOutcome, ThinWallPolicy, audit_passes, detect_thin_features, plan_thin_aware};

pub(super) fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Region {
    let Ok(l) = Loop::new(vec![Point2::new(x0, y0), Point2::new(x1, y0), Point2::new(x1, y1), Point2::new(x0, y1)]) else {
        panic!("rect loop")
    };
    let Ok(r) = Region::new(vec![l]) else { panic!("rect region") };
    r
}

pub(super) fn rotated_rect(cx: f64, cy: f64, w: f64, h: f64, deg: f64) -> Region {
    let a = deg.to_radians();
    let (ca, sa) = (a.cos(), a.sin());
    let corners = [(-0.5 * w, -0.5 * h), (0.5 * w, -0.5 * h), (0.5 * w, 0.5 * h), (-0.5 * w, 0.5 * h)];
    let pts = corners.iter().map(|&(x, y)| Point2::new(cx + x * ca - y * sa, cy + x * sa + y * ca)).collect();
    let Ok(l) = Loop::new(pts) else { panic!("rotated_rect loop") };
    let Ok(r) = Region::new(vec![l]) else { panic!("rotated_rect region") };
    r
}

pub(super) fn disc(cx: f64, cy: f64, radius: f64, n: usize) -> Region {
    let pts: Vec<Point2> = (0..n)
        .map(|k| {
            let a = std::f64::consts::TAU * k as f64 / n as f64;
            Point2::new(cx + radius * a.cos(), cy + radius * a.sin())
        })
        .collect();
    let Ok(l) = Loop::new(pts) else { panic!("disc loop") };
    let Ok(r) = Region::new(vec![l]) else { panic!("disc region") };
    r
}

/// Verify that no cutter sweep point along any pass intrudes into `protected`
/// beyond `tol_mm` (shape-mask gouge check).
pub(super) fn assert_zero_part_gouge(name: &str, protected: &Region, passes: &[Vec<Point2>], r: f64, tol_mm: f64) {
    let forbidden = protected.offset((r - tol_mm).max(0.0)).unwrap_or_else(|e| panic!("{name}: forbidden offset: {e}"));
    for (pi, pass) in passes.iter().enumerate() {
        let dense = densify(pass, (0.15 * r).clamp(0.15, 0.5), false);
        for &p in &dense {
            assert!(
                !forbidden.contains(p),
                "{name}: pass[{pi}] gouged protected part at ({:.3}, {:.3}) (r={r}, tol={tol_mm})",
                p.x,
                p.y
            );
        }
    }
}

/// One synthetic thin-wall / open-bay test fixture.
pub(super) struct SynthFixture {
    pub name: &'static str,
    pub part: Region,
    pub stock: Region,
    pub tool_diameter: f64,
    pub stock_to_leave: f64,
    pub height_mm: f64,
    pub load: f64,
    pub policy: ThinWallPolicy,
}

impl SynthFixture {
    pub(super) fn protected(&self) -> Region {
        if self.stock_to_leave > 0.0 {
            self.part.offset(self.stock_to_leave).unwrap_or_else(|e| panic!("protected offset: {e}"))
        } else {
            self.part.clone()
        }
    }

    pub(super) fn target_region(&self) -> Region {
        let r = 0.5 * self.tool_diameter;
        let prot = self.protected();
        let band = crate::machining3d::stock_band(r, true);
        let foot = self.stock.offset(band).unwrap_or_else(|e| panic!("foot offset: {e}"));
        foot.difference(&prot).unwrap_or_else(|e| panic!("target diff: {e}"))
    }

    pub(super) fn center(&self) -> Region {
        let r = 0.5 * self.tool_diameter;
        self.target_region().offset(-r).unwrap_or_else(|e| panic!("center erode: {e}"))
    }

    pub(super) fn audit_raster(&self) -> Raster {
        let r = 0.5 * self.tool_diameter;
        let center = self.center();
        let reach = center.offset(r).unwrap_or_else(|e| panic!("reach: {e}"));
        let prot_guard = self.protected().offset(0.01).unwrap_or_else(|e| panic!("prot guard: {e}"));
        let mat = reach
            .intersect(&self.stock)
            .unwrap_or_else(|e| panic!("mat: {e}"))
            .difference(&prot_guard)
            .unwrap_or_else(|e| panic!("mat diff: {e}"));
        let mut ras = Raster::from_region(&mat, 0.2, 2.0 * r).unwrap_or_else(|e| panic!("audit ras: {e}"));
        let air = self
            .stock
            .offset(3.0 * r)
            .unwrap_or_else(|e| panic!("air offset: {e}"))
            .difference(&self.stock)
            .unwrap_or_else(|e| panic!("air diff: {e}"));
        ras.open_air(&air);
        ras
    }

    pub(super) fn params(&self) -> PocketParams {
        PocketParams {
            tool_diameter: self.tool_diameter,
            stepover: self.tool_diameter * self.load,
            stock_to_leave: 0.0,
            clearance_z: self.height_mm + 10.0,
            retract_z: Some(self.height_mm + 5.0),
            top_z: self.height_mm,
            bottom_z: 0.0,
            stepdown: self.height_mm.min(18.0),
            feed: 450.0,
            plunge_feed: 150.0,
            climb: true,
            strategy: PocketStrategy::Adaptive,
            entry: Entry3D::Helix,
            helix_radius: (0.25 * self.tool_diameter).min(1.5),
            optimal_load: self.load,
            blend_turns: false,
            blend_radius: None,
            links: Links::ROUGH3D,
        }
    }
}

/// Six provoking thin-wall / open-bay synthetic shapes plus five rib-and-channel
/// stiffness specimens.
pub(super) fn all_11_fixtures() -> Vec<SynthFixture> {
    let mut out = Vec::new();
    let d6 = 6.0;
    let load_d6 = DEFAULT_OPTIMAL_LOAD;

    out.push(SynthFixture {
        name: "thin-rib",
        part: rect(14.5, 1.0, 15.5, 23.0),
        stock: rect(-4.0, -4.0, 34.0, 28.0),
        tool_diameter: d6,
        stock_to_leave: 0.2,
        height_mm: 17.0,
        load: load_d6,
        policy: ThinWallPolicy::default(),
    });
    out.push(SynthFixture {
        name: "narrow-island",
        part: rect(14.0, 8.0, 16.0, 16.0),
        stock: rect(-4.0, -4.0, 34.0, 28.0),
        tool_diameter: d6,
        stock_to_leave: 0.2,
        height_mm: 17.0,
        load: load_d6,
        policy: ThinWallPolicy::default(),
    });
    let tall_web = rect(17.25, 2.0, 18.75, 28.0).union(&disc(18.0, 15.0, 5.0, 64)).expect("tall_web");
    out.push(SynthFixture {
        name: "tall-web",
        part: tall_web,
        stock: rect(-4.0, -4.0, 40.0, 34.0),
        tool_diameter: d6,
        stock_to_leave: 0.2,
        height_mm: 18.0,
        load: load_d6,
        policy: ThinWallPolicy::default(),
    });
    let u_part = rect(33.0, 0.0, 36.0, 28.0)
        .union(&rect(0.0, 0.0, 33.0, 3.0))
        .expect("u1")
        .union(&rect(0.0, 25.0, 33.0, 28.0))
        .expect("u2");
    out.push(SynthFixture {
        name: "open-pocket",
        part: u_part,
        stock: rect(-4.0, -4.0, 40.0, 32.0),
        tool_diameter: d6,
        stock_to_leave: 0.2,
        height_mm: 17.0,
        load: load_d6,
        policy: ThinWallPolicy::default(),
    });
    let slot_part = rect(0.0, 0.0, 40.0, 3.0).union(&rect(0.0, 29.0, 40.0, 32.0)).expect("slot");
    out.push(SynthFixture {
        name: "wide-slot",
        part: slot_part,
        stock: rect(-4.0, -4.0, 44.0, 36.0),
        tool_diameter: d6,
        stock_to_leave: 0.2,
        height_mm: 17.0,
        load: load_d6,
        policy: ThinWallPolicy::default(),
    });
    let ring = disc(18.0, 18.0, 16.0, 96).difference(&disc(18.0, 18.0, 12.0, 96)).expect("ring");
    let c_part = ring.difference(&rect(0.0, 12.0, 20.0, 24.0)).expect("c_part");
    out.push(SynthFixture {
        name: "c-pocket",
        part: c_part,
        stock: rect(-4.0, -4.0, 40.0, 40.0),
        tool_diameter: d6,
        stock_to_leave: 0.2,
        height_mm: 17.0,
        load: load_d6,
        policy: ThinWallPolicy::default(),
    });

    let specs: [(&'static str, f64, f64, f64); 5] = [
        ("order-rib-1x8x30", 1.0, 8.0, 30.0),
        ("order-rib-1.5x10x45", 1.5, 10.0, 45.0),
        ("order-rib-2x7x35", 2.0, 7.0, 35.0),
        ("order-rib-3x9x50", 3.0, 9.0, 50.0),
        ("order-rib-5x8x25", 5.0, 8.0, 25.0),
    ];
    let w_chan = 6.5;
    for (name, t, h, l) in specs {
        let y_rib0 = w_chan;
        let y_rib1 = w_chan + t;
        let y_stiff0 = 2.0 * w_chan + t;
        let y_stiff1 = y_stiff0 + 6.0;
        let y_outer0 = y_stiff1 + w_chan;
        let y_outer1 = y_outer0 + 6.0;
        let part = rect(0.0, y_rib0, l, y_rib1)
            .union(&rect(0.0, y_stiff0, l, y_stiff1))
            .expect("rib1")
            .union(&rect(0.0, y_outer0, l, y_outer1))
            .expect("rib2");
        out.push(SynthFixture {
            name,
            part,
            stock: rect(0.0, 0.0, l, y_outer1),
            tool_diameter: 4.0,
            stock_to_leave: 0.25,
            height_mm: h,
            load: DEFAULT_OPTIMAL_LOAD,
            policy: ThinWallPolicy::default().with_stiffness(194.0, 100.0, 0.015),
        });
    }
    out
}

/// Full 11-shape pinning benchmark (6 provoking thin-wall/open-bay shapes + 5
/// rib-and-channel stiffness specimens): pins 0 peel events, 0 part gouges,
/// <= 2% rest, <= HOP_BUDGET hops, 0 crossings, and Air/Cut <= plain adaptive.
#[test]
#[ignore = "heavy lane: release --ignored (thin-wall 11-shape adaptive benchmark)"]
fn thin_plan_11_shapes_probe() {
    let plain_air_cap: [(&str, f64); 11] = [
        ("thin-rib", 0.75),
        ("narrow-island", 1.37),
        ("tall-web", 0.62),
        ("open-pocket", 0.35),
        ("wide-slot", 0.26),
        ("c-pocket", 0.68),
        ("order-rib-1x8x30", 0.62),
        ("order-rib-1.5x10x45", 0.56),
        ("order-rib-2x7x35", 0.59),
        ("order-rib-3x9x50", 0.54),
        ("order-rib-5x8x25", 0.65),
    ];
    let fixtures = all_11_fixtures();
    eprintln!("| Shape | Status | Plan_s | Passes | Rest% | Worst% | Cut_mm | Air_mm | Air/Cut | Hops | Cross | Peel(Sl/Sg/U) | MaxWrap | MaxImbal | Feats/Bal/HM |");
    eprintln!("|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|");
    for fx in &fixtures {
        let center = fx.center();
        let ras0 = fx.audit_raster();
        let feats = detect_thin_features(&fx.part, fx.height_mm, fx.tool_diameter, 0.2, &fx.policy).expect("detect");
        let r = 0.5 * fx.tool_diameter;
        let at = Point2::new(0.0, 0.0);
        let spec = AdaptiveSpec { r, load: fx.load, tol: PLAN_TOL, climb: true, seed: at, start: at, bore: 0.0, helix_r: 0.0, smooth: 0.5 * r };
        let t0 = std::time::Instant::now();
        let tp = match plan_thin_aware(&center, &fx.stock, &spec, fx.height_mm, fx.policy).expect("plan") {
            ThinOutcome::Planned(tp) => tp,
            other => panic!("{}: expected Planned, got {other:?}", fx.name),
        };
        let dt = t0.elapsed().as_secs_f64();
        let reach = center.offset(r).expect("reach");
        let area = reach.intersect(&fx.stock).expect("mat").area().max(1e-9);
        let rest_pct = 100.0 * tp.plan.rest / area;
        let cross = first_crossing(&tp.plan.passes);
        let budget = over_budget(&tp.plan.travel, 1);
        let audit = audit_passes(&ras0, &tp.plan.passes, r, fx.height_mm, fx.policy, &feats);
        let air_ratio = (tp.plan.travel.air + tp.plan.travel.lift) / tp.plan.travel.cut.max(1e-6);
        let max_air = plain_air_cap.iter().find(|&&(n, _)| n == fx.name).map_or(1.0, |&(_, v)| v);
        assert_zero_part_gouge(fx.name, &fx.protected(), &tp.plan.passes, r, 0.02);
        let ok = tp.plan.refused.is_none()
            && cross.is_none()
            && budget.is_none()
            && tp.plan.travel.hops <= HOP_BUDGET
            && rest_pct <= 2.0
            && audit.peel_events == 0
            && air_ratio <= max_air + 1e-6;
        eprintln!(
            "| {} | {} | {:.2} | {} | {:.2}% | {:.1}% | {:.1} | {:.1} | {:.2} | {} | {} | {}({}/{}/{}) | {:.1} | {:.2} | {}/{}/{} |",
            fx.name,
            if ok { "OK" } else { "REJECT" },
            dt,
            tp.plan.passes.len(),
            rest_pct,
            tp.worst.0 * 100.0,
            tp.plan.travel.cut,
            tp.plan.travel.air + tp.plan.travel.lift,
            air_ratio,
            tp.plan.travel.hops,
            cross.is_some(),
            audit.peel_events,
            audit.sliver_events,
            audit.singularity_events,
            audit.unresolved_unsafe_pieces,
            audit.max_wrap_deg,
            audit.max_side_imbalance_mm,
            tp.thin_features,
            tp.balanced_rounds,
            tp.half_moons,
        );
        assert!(ok, "{}: failed pinning criteria (air={air_ratio:.2} vs cap {max_air:.2}, peels={audit:?}, rest={rest_pct:.2}%, hops={}, budget={budget:?})", fx.name, tp.plan.travel.hops);
    }
}
