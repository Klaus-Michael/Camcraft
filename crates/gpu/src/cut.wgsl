// The stock removal kernel (#2627, GPU stock sim S2): one workgroup for
// each work item (one chord against one 8^3 brick), one invocation for
// each (x, y) column of the brick, the eight z cells in a loop. A claim
// folds into the lattice with atomicMax on the order-preserving key, so
// the result does not depend on the order of the items. Four entry
// points: cs_fill writes the -4 cap floor key, cs_encode turns an
// earlier layer into keys (#2629), cs_cut claims, cs_decode turns each
// key into the bits of its f32 (the pack_cut layout).
// The math is the CPU law of cut.rs, operation for operation.
// Provenance: the swept-solid distance laws of camcraft-sim's f32 twin
// (#2626, #2628): capsule closed form, shanked parallelogram, upright
// revolved profiles in (rho, z), golden section (Kiefer 1953); radix key.

struct Params {
    dims: vec3<u32>,
    n_tex: u32,
    first: u32,
    count: u32,
    row: u32,
    floor_key: u32,
    cell: f32,
    cap: f32,
    pad0: u32,
    pad1: u32,
}

struct Item {
    a: vec3<f32>,
    r: f32,
    b: vec3<f32>,
    flank: f32,
    base: vec3<i32>,
    kind: u32,
    lo: vec3<u32>,
    margin: f32,
    hi: vec3<u32>,
    pad: u32,
    // #2628: the sizes of the other tools
    cot: f32,
    corner: f32,
    shank: f32,
    pad2: u32,
    // #2628 S4: the unit tool axis, exactly +Z upright
    axis: vec3<f32>,
    // #2628: a turning item's hull count and its vertices, two a row
    hull_n: u32,
    hull: array<vec4<f32>, 5>,
}

fn upright(it: Item) -> bool {
    return all(it.axis == vec3<f32>(0.0, 0.0, 1.0));
}

// The tool codes of `Item.kind` (the twin's KIND_*).
const KIND_FLAT: u32 = 0u;
const KIND_BALL: u32 = 1u;
const KIND_TAPER: u32 = 2u;
const KIND_DRILL: u32 = 3u;
const KIND_BULL: u32 = 4u;
const KIND_SHANKED: u32 = 5u;
const KIND_DOVE: u32 = 6u;
const KIND_LATHE: u32 = 7u;
const HULL_MAX: u32 = 10u;

@group(0) @binding(0) var<uniform> params: Params;
@group(0) @binding(1) var<storage, read> items: array<Item>;
@group(0) @binding(2) var<storage, read_write> keys: array<atomic<u32>>;

const GS_ITERS: u32 = 32u;
const PHI: f32 = 0.618034;
// The smallest denominator that the closed forms divide by; the CPU law
// gets a non-finite quotient (and takes t = 0) only below it.
const TINY: f32 = 1e-30;
const SIGN: u32 = 0x80000000u;

fn texel(wg: vec3<u32>, li: u32) -> u32 {
    return (wg.y * params.row + wg.x) * 64u + li;
}

@compute @workgroup_size(64)
fn cs_fill(@builtin(workgroup_id) wg: vec3<u32>, @builtin(local_invocation_index) li: u32) {
    let i = texel(wg, li);
    if (i < params.n_tex) {
        atomicStore(&keys[i], params.floor_key);
    }
}

// #2629 (S3a): the incremental start. The buffer holds a layer (f32
// bits, the cs_decode output); turn each into its ordered key, so the
// cut folds onto the earlier layer instead of the floor.
@compute @workgroup_size(64)
fn cs_encode(@builtin(workgroup_id) wg: vec3<u32>, @builtin(local_invocation_index) li: u32) {
    let i = texel(wg, li);
    if (i >= params.n_tex) {
        return;
    }
    let b = atomicLoad(&keys[i]);
    var key = b | SIGN;
    if ((b & SIGN) != 0u) {
        key = ~b;
    }
    atomicStore(&keys[i], key);
}

@compute @workgroup_size(64)
fn cs_decode(@builtin(workgroup_id) wg: vec3<u32>, @builtin(local_invocation_index) li: u32) {
    let i = texel(wg, li);
    if (i >= params.n_tex) {
        return;
    }
    let u = atomicLoad(&keys[i]);
    var bits = ~u;
    if ((u & SIGN) != 0u) {
        bits = u & ~SIGN;
    }
    atomicStore(&keys[i], bits);
}

fn ordered(v: f32) -> u32 {
    let b = bitcast<u32>(v);
    if ((b & SIGN) != 0u) {
        return ~b;
    }
    return b | SIGN;
}

fn ball_dist(it: Item, q: vec3<f32>) -> f32 {
    let d = it.b - it.a;
    let v = q - it.a;
    let dd = dot(d, d);
    var t = 0.0;
    if (dd > 0.0) {
        t = clamp(dot(v, d) / dd, 0.0, 1.0);
    }
    let w = v - t * d;
    return sqrt(dot(w, w)) - it.r;
}

// One pose with its tip at fraction t of the chord, flank h; a tilted
// pose (#2628 S4) reads the same profile about the item's axis, its
// radial part formed as a vector (the twin's law).
// The profile distances are in cut_profile.wgsl.
fn pose(it: Item, t: f32, q: vec3<f32>, h: f32) -> f32 {
    let tip = it.a + t * (it.b - it.a);
    var rho: f32;
    var zl: f32;
    if (upright(it)) {
        let x = q.x - tip.x;
        let y = q.y - tip.y;
        zl = q.z - tip.z;
        rho = sqrt(x * x + y * y);
    } else {
        let v = q - tip;
        zl = dot(v, it.axis);
        let p = v - it.axis * zl;
        rho = sqrt(dot(p, p));
    }
    if (it.kind == KIND_TAPER) {
        return taper_dist(rho, zl, it.r, it.cot);
    }
    if (it.kind == KIND_DRILL) {
        return drill_dist(rho, zl, it.r, it.cot, h);
    }
    if (it.kind == KIND_BULL) {
        return bull_dist(rho, zl, it.r, it.corner, h);
    }
    if (it.kind == KIND_DOVE) {
        return dove_dist(rho, zl, it.r, it.cot, it.corner, h);
    }
    return flat_pose(rho, zl, it.r, h);
}

fn swept_dist(it: Item, q: vec3<f32>) -> f32 {
    let d = it.b - it.a;
    if (all(d == vec3<f32>(0.0))) {
        return pose(it, 0.0, q, it.flank);
    }
    // the level-move and plunge shortcuts read Z as the tool axis
    if (upright(it) && it.kind == KIND_FLAT) {
        if (d.z == 0.0) {
            let dd = d.x * d.x + d.y * d.y;
            var t = 0.0;
            if (dd > TINY) {
                t = clamp(((q.x - it.a.x) * d.x + (q.y - it.a.y) * d.y) / dd, 0.0, 1.0);
            }
            return pose(it, t, q, it.flank);
        }
        if (d.x == 0.0 && d.y == 0.0) {
            var t = 0.0;
            if (abs(d.z) > TINY) {
                t = clamp((q.z - it.a.z - 0.5 * it.flank) / d.z, 0.0, 1.0);
            }
            return pose(it, t, q, it.flank);
        }
    }
    if (upright(it) && it.kind == KIND_BULL) {
        if (d.z == 0.0) {
            let dd = d.x * d.x + d.y * d.y;
            if (dd > TINY) {
                let t = clamp(((q.x - it.a.x) * d.x + (q.y - it.a.y) * d.y) / dd, 0.0, 1.0);
                return pose(it, t, q, it.flank);
            }
        } else if (d.x == 0.0 && d.y == 0.0) {
            var t = 0.0;
            if (d.z < 0.0) {
                t = 1.0;
            }
            return pose(it, t, q, it.flank + abs(d.z));
        }
    }
    var lo = 0.0;
    var hi = 1.0;
    var c = hi - PHI * (hi - lo);
    var e = lo + PHI * (hi - lo);
    var fc = pose(it, c, q, it.flank);
    var fe = pose(it, e, q, it.flank);
    for (var k = 0u; k < GS_ITERS; k = k + 1u) {
        if (fc < fe) {
            hi = e;
            e = c;
            fe = fc;
            c = hi - PHI * (hi - lo);
            fc = pose(it, c, q, it.flank);
        } else {
            lo = c;
            c = e;
            fc = fe;
            e = lo + PHI * (hi - lo);
            fe = pose(it, e, q, it.flank);
        }
    }
    return min(fc, fe);
}

fn seg3(q: vec3<f32>, a: vec3<f32>, d: vec3<f32>) -> f32 {
    let dd = dot(d, d);
    let v = q - a;
    var t = 0.0;
    if (dd > 0.0) {
        t = clamp(dot(v, d) / dd, 0.0, 1.0);
    }
    let w = v - t * d;
    return sqrt(dot(w, w));
}

// The shanked ball: the center's chord swept up the shank is a
// parallelogram, dilated by r (field_solid::dist_pt_para). Because e2
// is +Z only, projecting onto the XY chord direction avoids small-XY
// cancellation on near-vertical plunges.
fn shanked_dist(it: Item, q: vec3<f32>) -> f32 {
    if (!upright(it)) {
        return para_dist(it.a, it.b - it.a, it.axis * it.shank, q) - it.r;
    }
    let e1 = it.b - it.a;
    let e2 = vec3<f32>(0.0, 0.0, it.shank);
    let w = q - it.a;
    let e1_xy2 = e1.x * e1.x + e1.y * e1.y;
    if (it.shank > 0.0 && e1_xy2 > 1e-6 * dot(e1, e1)) {
        let len_xy = sqrt(e1_xy2);
        let hx = e1.x / len_xy;
        let hy = e1.y / len_xy;
        let s = (w.x * hx + w.y * hy) / len_xy;
        let t = (w.z - s * e1.z) / it.shank;
        if (s >= 0.0 && s <= 1.0 && t >= 0.0 && t <= 1.0) {
            return abs(w.x * hy - w.y * hx) - it.r;
        }
    }
    let m = min(min(seg3(q, it.a, e1), seg3(q, it.a, e2)), min(seg3(q, it.a + e1, e2), seg3(q, it.a + e2, e1)));
    return m - it.r;
}

// Distance from q to the parallelogram o + s e1 + t e2, s, t in [0, 1]
// (#2628 S4, a shank along a tilted axis; the twin's para_dist).
fn para_dist(o: vec3<f32>, e1: vec3<f32>, e2: vec3<f32>, q: vec3<f32>) -> f32 {
    let n = cross(e1, e2);
    let nn = dot(n, n);
    let w = q - o;
    if (nn > 1e-12 * (dot(e1, e1) * dot(e2, e2)) && nn > 0.0) {
        let s = dot(cross(w, e2), n) / nn;
        let t = dot(cross(e1, w), n) / nn;
        if (s >= 0.0 && s <= 1.0 && t >= 0.0 && t <= 1.0) {
            return abs(dot(w, n)) / sqrt(nn);
        }
    }
    return min(min(seg3(q, o, e1), seg3(q, o, e2)), min(seg3(q, o + e1, e2), seg3(q, o + e2, e1)));
}

@compute @workgroup_size(8, 8, 1)
fn cs_cut(@builtin(workgroup_id) wg: vec3<u32>, @builtin(local_invocation_id) lid: vec3<u32>) {
    if (wg.x >= params.count) {
        return;
    }
    let it = items[params.first + wg.x];
    for (var z = 0u; z < 8u; z = z + 1u) {
        let l = vec3<u32>(lid.x, lid.y, z);
        if (any(l < it.lo) || any(l > it.hi)) {
            continue;
        }
        let q = (vec3<f32>(l) + vec3<f32>(0.5)) * params.cell;
        var dist: f32;
        if (it.kind == KIND_BALL) {
            dist = ball_dist(it, q);
        } else if (it.kind == KIND_SHANKED) {
            dist = shanked_dist(it, q);
        } else if (it.kind == KIND_LATHE) {
            dist = lathe_dist(it, q);
        } else {
            dist = swept_dist(it, q);
        }
        let phi = dist + it.margin;
        // written so that a NaN claims nothing, as on the CPU
        if (!(phi < params.cap)) {
            continue;
        }
        let at = vec3<i32>(l) + it.base;
        if (any(at < vec3<i32>(0)) || any(vec3<u32>(at) >= params.dims)) {
            continue; // unreachable: the host checked every item
        }
        let s = (u32(at.z) * params.dims.y + u32(at.y)) * params.dims.x + u32(at.x);
        atomicMax(&keys[s], ordered(min(-phi, params.cap)));
    }
}
