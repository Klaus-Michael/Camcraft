//! Split from `verify.rs` by M5.0.1; structure only.


use crate::geo2d::Region;
pub use crate::tools::ToolGeom;
/// What the path means, which decides which laws apply.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// Pocket/slot: material is removed from inside the region.
    Area,
    /// Contour/face: the path trims the region's boundary.
    Boundary,
    /// Trace: the cutter center runs on the boundary itself; laws that
    /// assume tangency do not apply.
    Engrave,
    /// V-carve (#1443): a cone's tip rides the medial axis of the
    /// region, and each branch of the axis is ridden two times, one
    /// time from each wall. Engrave's stand-downs apply (the cut is a
    /// mark inside the region, proved by the generator), and the
    /// crossing law (a) stands down too: the second ride of a branch
    /// lies on the first within the chord tolerance, so their chords
    /// cross at a shared depth by design. That is the pattern, not a
    /// path defect.
    Carve,
    /// The cone rides (M2.5 E B): a chamfer mill whose GENERATRIX lies
    /// on the wall - the axis runs exactly on the edge's own XY, and
    /// on a convex crease the virtual tip stands deliberately INSIDE
    /// the corner it is making (the material above the tip plane,
    /// within one break width, is the burr: the cut's promise, not a
    /// collision). Law (b)'s tangency reading convicts both facts, so
    /// it stands down - Engrave's words, written from the cone side.
    /// Unlike Engrave the shank law KEEPS its voice: a leaning-edge
    /// ride straddles a wall with a cylinder wider than the cone ever
    /// opens, and the column beside it is real steel the way an
    /// engraver's air never is. The kernel's reach doors (the cone's
    /// congruence, the flute's depth) are this mode's construction
    /// law, measured at the dispatch.
    Cone,
    /// Ball-rolling 3-D finish (waterline): the centers sit exactly r
    /// off the model at each tangent point and nearer than r to the
    /// section silhouettes elsewhere, so the tangency gouge law would
    /// flag every ring. It stands down in favor of the measured sweep
    /// envelope below, gated by `finish_tol`.
    Envelope,
    /// The turned family (M5.2): the work spins, the tool traverses
    /// the meridian. The XY-plane laws below read a lathe's chords
    /// as degenerate - radial plunges "cross" at the axis, tangency
    /// fills the section - so (a) and (b) stand down in favor of the
    /// turning branch's meridian scan (motion's `turning::revolve`),
    /// which judges the revolved cut volume exactly. The reach laws
    /// stay: they are pose-independent.
    Revolve,
    /// The radial drill (M5.2 F2): a live tool plunges HORIZONTALLY
    /// into the turned solid's wall. The XY laws read that chain
    /// through the mill's vertical-axis eye: a plunge chord crossing
    /// the silhouette head-on is the hole itself (b convicts it), two
    /// holes drilled through one another at shared height are a
    /// cross-drilled intersection, not a collision (a convicts it),
    /// and the leaning-column enclosure of a fully horizontal shank
    /// is a vertical slab as wide as the band is long (c/c3 convict
    /// the part's own walls), and a height field cannot SEE a
    /// horizontal bore - the retract sliding out along its own kerf
    /// stands under solid stock by the column's reading, so (d)'s
    /// column convicts it too. (a)-(c3) stand down in favor of the
    /// kernel's construction law - doors measured on the mesh, exits
    /// along the hole's own axis - exactly the promise Revolve's
    /// meridian scan keeps for the turned family; (d) reads the
    /// rapids as a solid instead (#79, `rapids_radial`): the posed
    /// flute body against the stock prism minus the earlier kerf, so
    /// the traverse promise is proved at the post gate. The fixture laws
    /// stay: they are 3-D boxes, no height field in them, and steel
    /// keeps no tangency courtesies.
    Radial,
    /// The rotary kinds (M13): a ball-nose ladder posed RADIALLY about
    /// a fitted axis - the tool lies down beside a standing bar, or
    /// hangs under a laid one, and every height-field law below reads
    /// that through a vertical column: rest material "cleared" above a
    /// horizontal ball (it clears the RADIAL column, not the vertical
    /// one), a horizontal shank band enclosed as a column standing up
    /// through the part, a lateral rapid round the bar read as travel
    /// under stock it never enters. Laws (a)-(d) and (c3) stand down;
    /// the envelope (f) measures the ball exactly as `Envelope` does
    /// (posed centers, never a +Z lift), and the band and rapid
    /// questions belong to the radial field law of [`super::rotary`],
    /// which reads rest material in the frame the work turns in. The
    /// fixture laws stay: boxes, no height field.
    Rotary,
    /// The undercut cutters (#1444): a head wider than its neck cuts
    /// SIDEWAYS under a roof, so it clears no column - the stock above
    /// the head still stands. The column laws would read every pass as
    /// a cleared kerf (and acquit a lift straight through the roof), so
    /// the rest model takes no cut from this path; the crossing law (a)
    /// and the region tangency (b) stand down (passes retrace by design,
    /// and a 2-D region cannot say an undercut); the solid law (b2)
    /// judges head and neck against the mesh with the cutter's real
    /// profile; and the band law (c) hands over to the undercut law
    /// ([`super::undercut`]): no Z move with the head in or under
    /// material, no neck or holder band through material above the
    /// head. Rapids (d) and the fixture laws stay.
    Undercut,
}

#[derive(Clone, Debug, PartialEq)]
pub struct VerifyContext<'a> {
    pub region: &'a Region,
    /// The stock prism footprint; pass it when part islands must be
    /// checked too - otherwise the region stands in for it.
    pub stock: Option<&'a Region>,
    /// The mesh a model-driven op cuts to (M2.1's 3-D pocket): the cut
    /// target changes with depth, so the static region cannot be the
    /// whole law. Given, the gouge law checks each move against the
    /// model's cross-section strictly above that move's deepest plane
    /// (the level law's own islands), and the reach laws sample those
    /// sections' walls as the islands they are. Every 2.5-D op passes
    /// `None` - its laws are byte-identical to what they always were.
    pub model: Option<&'a [crate::geometry::Triangle]>,
    /// The setup stock solid for milling hidden-rest verification (#5617):
    /// hidden part surfaces under an overhang only count rest up to the
    /// stock thickness standing in their recess. `None` keeps the
    /// stock-free envelope verdict byte-identical.
    pub stock_model: Option<&'a [crate::geometry::Triangle]>,
    /// Target XY region for scoped 3D finishing (picked faces, area controls,
    /// or avoid zones): hidden-rest checks only columns inside this region
    /// while gouge verification still checks the full model. `None` checks the
    /// whole model.
    pub finish_scope: Option<&'a Region>,
    pub tool: &'a ToolGeom,
    /// The real tip of `tool` (M13.7): flat, ball, bull corner or point
    /// cone, read by the solid law (b2). `None` judges with the square
    /// stack of `tool` - never smaller than any real tip, so it can
    /// only over-report. A cutter whose stack disagrees with `tool`
    /// (radius, flute, shank or holder) is not trusted: the square
    /// stack stands in ([`super::probe::Cutter::judged`]).
    pub cutter: Option<super::probe::Cutter>,
    pub mode: Mode,
    /// Top of the stock column in Z (the surface the tool starts from).
    pub stock_top_z: f64,
    /// The op's safe plane. Law (d) no longer stands down at it (issue
    /// #2121: a plane inside the stock is not safe) - it reads every
    /// lateral rapid under the stock top; the plane only says which
    /// convictions the operation layer may re-read against the program
    /// ahead (`acquit_traverses_by_prior`).
    pub clearance_z: f64,
    /// Finish allowance already baked into the path offsets.
    pub stock_to_leave: f64,
    /// #7409: the radial allowance a rotary ball program keeps (Rotary
    /// Parallel, Flow, Guided): law (f) judges its envelope against the
    /// part grown by it - a ball inside the allowance is a gouge of the
    /// op, the skin it leaves is not rest. 0 everywhere else (the bare
    /// part, every verdict as before).
    pub ball_leave: f64,
    /// Radial tolerance for the gouge law.
    pub gouge_tol: f64,
    /// Margin for "below the clearance plane" and "moved in XY".
    pub z_tol: f64,
    /// The deviation budget the measured envelope of `Mode::Envelope`
    /// is judged against. `None` everywhere the envelope law never
    /// runs - which keeps every existing op's verdict byte-identical,
    /// the same discipline as `model`.
    pub finish_tol: Option<f64>,
    /// Workholding hardware, in world space (M3.2 stage B). Fixtures
    /// are NOT cut material and never gouge-relevant; they participate
    /// in exactly two laws: (1) the shank/holder band-reach laws, where
    /// a vise jaw in the band's path is a crash just as uncut material
    /// in it is, and (2) the rapid law, where a rapid whose path dips
    /// into a fixture box is a crash - steel is never kerf. With the
    /// slice empty every law is byte-identical to what it always was,
    /// the same `None` discipline as `model`.
    pub fixtures: &'a [crate::fixture::FixtureBox],
    /// The spindle-housing band the machine file derives (M3.2 stage
    /// B), as `(radius, length)` standing on top of the holder - the
    /// offset comes from the tool stack, so the caller cannot get out
    /// of agreement with it. `None` when the `.mch` states no body
    /// geometry - the unstated-limit law - which keeps every
    /// pre-stage-B verdict byte-identical. It joins the fixture band
    /// law only: against stock the housing still stands down by the
    /// same kerf reasoning as the holder band.
    pub spindle: Option<(f64, f64)>,
    /// How much coarser than the importer's promise the judged model's
    /// mesh is, mm (#864): the chord error the import actually kept less
    /// the cap it promises. A facet of a curved wall stands inside the
    /// true surface by up to its chord error, so on a convex wall a cut
    /// that deep into the real part reads as clean against the mesh; the
    /// gouge laws (b), (b2) and (f) give that much of their tolerance
    /// back ([`VerifyContext::tightened`]), and - #904 - the collision
    /// laws read it too: the reach law (c) and its sweep (c3) grow their
    /// bands by it ([`VerifyContext::band_growth`]) and shrink the kerf
    /// that excuses the flutes' own cut, and the rapid law (d) and its
    /// posed reading shrink the slack of the footprint they march.
    /// `0.0` - every model that met
    /// the promise, and every context that never names a model - reads
    /// each law exactly as it always did. Kept apart from `gouge_tol`,
    /// which is also the budget moves are read into chords at and must
    /// not shrink with the model.
    pub model_excess: f64,
    /// Every reduced source was made coarse only by its file tolerance.
    /// False, including an absent record, keeps the strict law.
    pub file_tolerance: bool,
    /// The declared circles `(centre, radius)` a containment kind's
    /// region draws as rim loops (#1057): our own polygons of a hole the
    /// operation names, not a model's facets, so law (b) reads a loop
    /// that traces one at the untightened `gouge_tol`
    /// ([`VerifyContext::loop_tol`]). Empty everywhere else.
    pub rims: &'a [(crate::geo2d::Point2, f64)],
    /// The cone holes a Drill declares (#7129): one
    /// `(centre, mouth radius, floor Z)` per hole — the mouth is the
    /// opening the cone finishes into, the floor its deepest point. When
    /// a move reads at its own cone radius
    /// ([`super::section::radius`]), law (b) excuses the loops the
    /// region traces inside such a mouth: they stand behind the finished
    /// cone, not at walls it must hold off. Empty everywhere else — the
    /// same inert discipline as `model`.
    pub cone_holes: &'a [(crate::geo2d::Point2, f64, f64)],
    /// Geometric upper bound of the finished hole walls (#3451).
    /// Only the axial cone boundary check reads this cap. `None` keeps
    /// the stock-top cap; the rapid and collision laws always use stock.
    pub rim_top_z: Option<f64>,
    /// The spindle a turning nose path cuts about (#1408): given, the
    /// envelope law (f) reads the hidden half as the turning work sees
    /// it (`stock_sim::envelope_scan_turned`). `None` - every mill
    /// path, and a turning one no axis fits - reads as it always did.
    pub lathe_axis: Option<crate::stock_sim::LatheAxis>,
    /// Declared corner relief zones (#2400) for inside-corner pockets and
    /// slots, bounded strictly to cutter radius, pocket floor Z, and stock.
    pub corner_reliefs: &'a [super::CornerReliefZone],
    /// The stepdown the plunge depth law (d3, #3679) judges a feed
    /// descent against: the deepest engagement below the floor that the
    /// cuts before the plunge left under the full tool disc. `None` -
    /// every kind that cuts no levels (drills, bores, threads, turning,
    /// wire, plasma) and every context that states no limit - keeps the
    /// law silent and every stored verdict byte-identical, the same
    /// discipline as `finish_tol` and `model`.
    pub plunge_stepdown: Option<f64>,
    /// The tool's maximum ramp angle in degrees (#5447), the steepest a
    /// feed may go down into stock: the ramp law (d5) judges every
    /// descending feed against it. `None` - a tool that states no
    /// limit, and every context that reads none - keeps the law silent
    /// and every stored verdict byte-identical, the same discipline as
    /// `plunge_stepdown`.
    pub max_ramp_deg: Option<f64>,
    /// #5811: the op's source is open drawn centre-line chains, so the
    /// path runs the drawing's own centre-lines. Two runs may cross each
    /// other - a plus-shaped slot, a grid of oil grooves, a slot with a
    /// branch - and that crossing is the drawing's substance, not a path
    /// defect, so the crossing law (a) stands down for it: the same
    /// reading the Envelope, Revolve, Radial and Carve stand-downs carry.
    /// The gouge and solid laws still judge the cut, and the stock check
    /// still reads it against the part, so nothing unsafe passes unseen.
    /// `false` - every other op - keeps law (a) in force and every stored
    /// verdict byte-identical, the same discipline as `plunge_stepdown`.
    pub open_centerline: bool,
    /// The stated stepdown of a flat or bull-nose Waterline (#1531): given,
    /// law (f) measures that path's rest (`shaped_rest`) instead of
    /// reporting it unmeasured. `None` - every other path - keeps every
    /// verdict as it was.
    pub level_stepdown: Option<f64>,
    /// The real stock where the prism footprint `stock` misses it (#5681,
    /// law (d4)): a thin flange or skirt between two footprint slices.
    /// `None` - every prism stock and every kind that names none - keeps
    /// the law silent and every stored verdict byte-identical.
    pub thin_stock: Option<super::thin_stock::ThinStock<'a>>,
    /// Every solid the corner-max [`Self::stock_top_z`] was raised over,
    /// in the path's frame (#4816; #5645 review: the stock and the part,
    /// not the stock alone). A stock conviction from that cap is dropped
    /// only when the whole band disc stands above all of them, and each
    /// is a closed shell. A miss of that reading keeps the hit. Empty
    /// keeps the corner cap, the reading every upright call already had.
    pub cap_solids: &'a [&'a [crate::geometry::Triangle]],
}

/// The inert tool of [`VerifyContext::default`].
static NO_TOOL: ToolGeom = ToolGeom {
    radius: 0.0,
    nose_radius: 0.0,
    flute_len: 0.0,
    shank_radius: 0.0,
    shank_len: 0.0,
    holder_radius: 0.0,
    holder_len: 0.0,
};
/// The empty region of [`VerifyContext::default`].
static NO_REGION: std::sync::LazyLock<Region> = std::sync::LazyLock::new(Region::default);

/// The base a context is written over (`..Default::default()`), so a new
/// field with an inert reading (#864's `model_excess`) is not spelled out
/// at every construction site. On its own it judges nothing.
impl Default for VerifyContext<'_> {
    fn default() -> Self {
        VerifyContext {
            region: &NO_REGION,
            stock: None,
            model: None,
            stock_model: None,
            finish_scope: None,
            tool: &NO_TOOL,
            cutter: None,
            mode: Mode::Area,
            stock_top_z: 0.0,
            clearance_z: 0.0,
            stock_to_leave: 0.0,
            ball_leave: 0.0,
            gouge_tol: 0.0,
            z_tol: 0.0,
            finish_tol: None,
            fixtures: &[],
            spindle: None,
            model_excess: 0.0,
            file_tolerance: false,
            rims: &[],
            cone_holes: &[],
            rim_top_z: None,
            lathe_axis: None,
            corner_reliefs: &[],
            plunge_stepdown: None,
            max_ramp_deg: None,
            open_centerline: false,
            level_stepdown: None,
            thin_stock: None,
            cap_solids: &[],
        }
    }
}

/// Which machine element struck a fixture (M3.2 stage B). Serde on it
/// for the same reason as on [`Warning`]: the pair is persisted with the
/// cached path, so the names are a file-format contract.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FixturePart {
    /// The shank band of the tool assembly.
    Shank,
    /// The holder band.
    Holder,
    /// The spindle housing band the machine file's `spindle` geometry
    /// adds above the holder - present only when the `.mch` states both
    /// body diameter and length (the unstated-limit law again).
    Spindle,
    /// The tool body on a rapid move.
    Rapid,
    /// The flute column itself, on a cutting move whose bands cleared:
    /// the edge milling into clamping steel - the worst thing this law
    /// can report, and named as itself, never as a "shank".
    Flute,
}

/// What fell back to the Offset rings in a [`Warning::StrategyFallback`]
/// (#3542): the text names the operation's own choice. Absent in a cache
/// saved before #3542: read as the Adaptive plan, the only cause then.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FallbackCause {
    /// The Adaptive plan could not cut an area (#3035).
    #[default]
    Adaptive,
    /// The selected "Pass starts at" side would leave material uncut, so
    /// the area is cut in the Auto order (the completeness guard, #3316).
    PassStart,
}

pub use super::warning::Warning;
