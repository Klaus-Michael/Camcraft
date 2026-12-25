//! The turned bar that the radius-height tests draw on (#8007): a d12 shank
//! necked to d10, 32 mm long, about any axis through any point, in a d12.4
//! bar of stock that is longer than the part at both ends. The five rotary
//! kinds, each opened the way a tree click opens it.
//!
//! Provenance: our own fixture; a revolved profile is elementary geometry.
//! No vendor material consulted.

use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, ImportModel, SetStock};
use camcraft_app::geometry::{Mesh, Point3, Triangle, feature, quat_from_axis_angle};
use camcraft_app::model;
use camcraft_app::operation::{FeatureSel, GeoSel, Height, OpParams, OpType, RadialHeight, RadialSource, SrcRef};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;

use crate::state::{CommandKind, State};

/// The stock's radius and the two stations of its ends about the bar's middle.
pub(crate) const STOCK_R: f64 = 6.2;
pub(crate) const STOCK_ENDS: (f64, f64) = (-20.0, 24.0);
/// The model's own ends, and the ball's radius.
pub(crate) const MODEL_ENDS: (f64, f64) = (-16.0, 16.0);
pub(crate) const BALL_R: f64 = 3.0;

pub(crate) const KINDS: [OpType; 5] =
    [OpType::RotaryContour, OpType::RotaryParallel, OpType::RotaryOffset, OpType::RotaryFlow, OpType::RotaryGuided];

/// Where the bar stands: world axis 0, 1 or 2, through the point `at`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Bar {
    pub axis: usize,
    pub at: [f64; 3],
}

impl Bar {
    /// (station, radius) of a world point about the bar's own true axis.
    pub(crate) fn read(&self, p: [f64; 3]) -> (f64, f64) {
        let d = [p[0] - self.at[0], p[1] - self.at[1], p[2] - self.at[2]];
        (d[self.axis], d[(self.axis + 1) % 3].hypot(d[(self.axis + 2) % 3]))
    }

    fn point(&self, station: f64, a: f64, b: f64) -> Point3 {
        let mut p = self.at;
        p[self.axis] += station;
        p[(self.axis + 1) % 3] += a;
        p[(self.axis + 2) % 3] += b;
        Point3::new(p[0], p[1], p[2])
    }

    /// The bar's mesh; `squash` scales one direction (1 is round).
    fn mesh(&self, squash: f64) -> Vec<Triangle> {
        const N: usize = 72;
        let meridian = [(0.0, -16.0), (6.0, -16.0), (6.0, -2.0), (5.0, 2.0), (5.0, 16.0), (0.0, 16.0)];
        let pt = |rho: f64, z: f64, j: usize| {
            let th = std::f64::consts::TAU * j as f64 / N as f64;
            self.point(z, rho * th.cos(), rho * th.sin() * squash)
        };
        let mut out = Vec::new();
        for w in meridian.windows(2) {
            let ((ra, za), (rb, zb)) = (w[0], w[1]);
            for j in 0..N {
                let k = (j + 1) % N;
                let (a1, a2, b1, b2) = (pt(ra, za, j), pt(ra, za, k), pt(rb, zb, j), pt(rb, zb, k));
                if ra > 0.0 {
                    out.push(Triangle::new(a1, a2, b2));
                }
                if rb > 0.0 {
                    out.push(Triangle::new(a1, b2, b1));
                }
            }
        }
        out
    }

    fn stock(&self) -> (StockShape, Location) {
        let quarter = std::f64::consts::FRAC_PI_2;
        let rot = match self.axis {
            0 => quat_from_axis_angle(1, quarter),
            1 => quat_from_axis_angle(0, -quarter),
            _ => Location::default().rot,
        };
        let height = STOCK_ENDS.1 - STOCK_ENDS.0;
        (StockShape::Cylinder { diameter: 2.0 * STOCK_R, height }, Location { pos: self.point(STOCK_ENDS.0, 0.0, 0.0), rot })
    }
}

/// The kind's seeded parameters with the heights the tests read: the tip
/// kinds state Clearance and Retract off the stock's OD (16.2 and 11.2), the
/// ball-center kinds 25 and 20.
pub(crate) fn params(kind: OpType) -> OpParams {
    let mut p = crate::operations::quick_params(kind as usize);
    let od = |offset| Some(RadialHeight::of(RadialSource::StockOd, offset));
    match &mut p {
        OpParams::RotaryContour { clearance_r, retract_r, top_z, bottom_z, .. }
        | OpParams::RotaryParallel { clearance_r, retract_r, top_z, bottom_z, .. } => {
            (*clearance_r, *retract_r) = (od(10.0), od(5.0));
            (*top_z, *bottom_z) = (Height::fixed(6.0), Height::fixed(1.0));
        }
        OpParams::RotaryOffset { clearance_r, top_z, bottom_z, .. } => {
            *clearance_r = od(10.0);
            (*top_z, *bottom_z) = (Height::fixed(6.0), Height::fixed(1.0));
        }
        OpParams::RotaryFlow { clearance_z, retract_z, .. } | OpParams::RotaryGuided { clearance_z, retract_z, .. } => {
            (*clearance_z, *retract_z) = (Height::fixed(25.0), Some(Height::fixed(20.0)));
        }
        other => panic!("{:?} is no rotary kind", other.kind()),
    }
    p
}

/// The document with the bar (its stock when `stocked`) and `params` open.
pub(crate) fn open(bar: Bar, stocked: bool, squash: f64, params: OpParams) -> State {
    let mut state = State::new();
    if stocked {
        let (shape, at) = bar.stock();
        state.history.execute(&state.world, SetStock::new(&state.world, shape, at).expect("stock"));
    }
    let ball = catalog().into_iter().find(|(n, _)| *n == "BN-0600").map(|(_, t)| t).expect("catalog ball");
    state.history.execute(&state.world, AddTool::new(&state.world, "BN-0600", ball).expect("tool"));
    state.history.execute(&state.world, ImportModel::from_mesh("bar", Mesh::from_facets(bar.mesh(squash))));
    let src = source(&state, bar, params.kind());
    let op = CreateOperation::new(&state.world, "R1", "BN-0600", src, params).expect("rotary operation");
    state.history.execute(&state.world, op);
    state.pending.push_back(CommandKind::Select(Some("R1".into())));
    state.drain_actions();
    state.sync_ops_ui();
    state
}

/// The whole bar; for Rotary Flow the neck's two edge rings, for Rotary
/// Guided a seam along the bar.
fn source(state: &State, bar: Bar, kind: OpType) -> SrcRef {
    if !matches!(kind, OpType::RotaryFlow | OpType::RotaryGuided) {
        return SrcRef::Entity("bar".into());
    }
    let e = model::find_by_name(&state.world, "bar").expect("bar");
    let f = model::features_of(&state.world, &e).expect("features");
    let mut found: Vec<(f64, GeoSel)> = Vec::new();
    for c in feature::chains(&f) {
        let at: Vec<(f64, f64)> = feature::chain_points(&f, &c).into_iter().map(|p| bar.read(p)).collect();
        let lo = at.iter().map(|p| p.0).fold(f64::INFINITY, f64::min);
        let hi = at.iter().map(|p| p.0).fold(f64::NEG_INFINITY, f64::max);
        let ring = hi - lo < 1e-4 && ((lo - 2.0).abs() < 1e-4 || (lo - 16.0).abs() < 1e-4);
        let seam = hi - lo > 10.0 && at.iter().all(|p| p.1 > 1.0);
        if if kind == OpType::RotaryFlow { ring } else { seam } {
            found.push((lo, GeoSel { entity: "bar".into(), feature: FeatureSel::Chain(c.id) }));
        }
    }
    found.sort_by(|a, b| a.0.total_cmp(&b.0));
    found.truncate(if kind == OpType::RotaryFlow { 2 } else { 1 });
    if found.is_empty() { SrcRef::Entity("bar".into()) } else { SrcRef::Selection(found.into_iter().map(|(_, g)| g).collect()) }
}

/// Generate the open operation through its command.
pub(crate) fn generate(state: &mut State) {
    let g = GenerateOperation::new(&state.world, "R1").unwrap_or_else(|e| panic!("{:?}: generation refused: {e}", state.op_ui.params.kind()));
    state.history.execute(&state.world, g);
    state.doc_version += 1;
}
