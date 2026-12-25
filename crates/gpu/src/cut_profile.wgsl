// The (rho, z) half-plane profile distances of the cut kernel (#2628):
// the flat's box, the taper, the drill, the bull nose and the dovetail
// head, each the twin's (`cut_twin_dist`) in f32, branch for branch; and
// the turning item's revolved hull (`cut_twin_lathe`).
// Loaded after `cut.wgsl` into the same module (`cut_gpu::SHADER`).

fn hyp(a: f32, b: f32) -> f32 {
    return sqrt(a * a + b * b);
}

fn flat_pose(rho: f32, zl: f32, r: f32, flank: f32) -> f32 {
    let e = vec3<f32>(rho - r, -zl, zl - flank);
    let m = max(max(e.x, e.y), e.z);
    if (m > 0.0) {
        let p = max(e, vec3<f32>(0.0));
        return sqrt(p.x * p.x + p.y * p.y + p.z * p.z);
    }
    return m;
}

fn seg2(px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
    let dx = bx - ax;
    let dy = by - ay;
    let dd = dx * dx + dy * dy;
    var t = 0.0;
    if (dd > 0.0) {
        t = clamp(((px - ax) * dx + (py - ay) * dy) / dd, 0.0, 1.0);
    }
    return hyp(px - (ax + dx * t), py - (ay + dy * t));
}

fn taper_dist(rho: f32, zl: f32, r: f32, cot: f32) -> f32 {
    let h = r * cot;
    let g1 = (rho * cot - zl) / sqrt(cot * cot + 1.0);
    if (g1 <= 0.0 && zl <= h) {
        return -min(abs(g1), h - zl);
    }
    return min(min(seg2(rho, zl, 0.0, 0.0, r, h), seg2(rho, zl, 0.0, h, r, h)), hyp(rho, zl - clamp(zl, 0.0, h)));
}

fn drill_dist(rho: f32, zl: f32, r: f32, cot: f32, flank: f32) -> f32 {
    let h = r * cot;
    let f = max(flank, h);
    let len = hyp(r, h);
    let d_cone = (rho * h - zl * r) / len;
    if (rho <= r && zl <= f && d_cone <= 0.0) {
        return max(max(d_cone, rho - r), zl - f);
    }
    let l2 = r * r + h * h;
    var tc = 0.0;
    if (l2 > 0.0) {
        tc = clamp((rho * r + zl * h) / l2, 0.0, 1.0);
    }
    let dist_cone = hyp(rho - tc * r, zl - tc * h);
    let dist_cyl = hyp(max(rho - r, 0.0), zl - clamp(zl, h, f));
    return min(dist_cone, dist_cyl);
}

fn bull_dist(rho: f32, zl: f32, r: f32, c: f32, h: f32) -> f32 {
    let k = r - c;
    let in_corner = rho > k && zl < c;
    let arc = hyp(rho - k, zl - c);
    let inside = zl >= 0.0 && zl <= h && rho <= r && !(in_corner && arc > c);
    if (!inside) {
        if (in_corner) {
            return arc - c;
        }
        let p = vec3<f32>(max(rho - r, 0.0), max(-zl, 0.0), max(zl - h, 0.0));
        return sqrt(p.x * p.x + p.y * p.y + p.z * p.z);
    }
    let top = h - zl;
    var flank = r - rho;
    if (zl < c) {
        flank = hyp(r - rho, c - zl);
    }
    var floor = zl;
    if (rho > k) {
        floor = hyp(rho - k, zl);
    }
    var curve = 3.4028235e38; // f32::MAX stands for the CPU's infinity: a min never takes it
    if (rho >= k && zl <= c) {
        curve = c - arc;
    }
    return -min(min(min(top, flank), floor), curve);
}

// The dovetail head (field_dove::dove_dist; the twin's, branch for branch).
fn dove_dist(rho: f32, zl: f32, r: f32, cot: f32, c: f32, flank: f32) -> f32 {
    if (c <= 0.0) {
        let top = r - flank * cot;
        let side = (rho - r + zl * cot) / hyp(1.0, cot);
        if (zl >= 0.0 && zl <= flank && side <= 0.0) {
            return max(max(side, -zl), zl - flank);
        }
        return min(min(seg2(rho, zl, 0.0, 0.0, r, 0.0), seg2(rho, zl, r, 0.0, top, flank)), seg2(rho, zl, 0.0, flank, top, flank));
    }
    let h = hyp(1.0, cot);
    let sin_t = cot / h;
    let cos_t = 1.0 / h;
    let k = r - c;
    let arc_end = c * (1.0 + sin_t);
    let s_tan = min(arc_end, flank);
    var r_tan = k + c * cos_t;
    var top = k + c * (h + cot) - flank * cot;
    var nx = cos_t;
    var ny = sin_t;
    if (flank <= arc_end) {
        let r_end = k + sqrt(max(c * c - (s_tan - c) * (s_tan - c), 0.0));
        r_tan = r_end;
        top = r_end;
        nx = (r_end - k) / c;
        ny = (s_tan - c) / c;
    }
    var inside = false;
    if (zl >= 0.0 && zl <= flank) {
        if (zl <= s_tan) {
            inside = rho <= k || hyp(rho - k, zl - c) <= c;
        } else {
            inside = rho - k - c * (h + cot) + zl * cot <= 0.0;
        }
    }
    var d_bottom = hyp(rho, zl);
    if (k > 0.0) {
        d_bottom = seg2(rho, zl, 0.0, 0.0, k, 0.0);
    }
    let vx = rho - k;
    let vy = zl - c;
    var d_arc = min(hyp(vx, zl), hyp(rho - r_tan, zl - s_tan));
    if (vx >= 0.0 && vx * ny - vy * nx >= 0.0) {
        d_arc = abs(hyp(vx, vy) - c);
    }
    var d_flank = 3.4028235e38; // f32::MAX stands for the CPU's infinity: a min never takes it
    if (flank > s_tan) {
        d_flank = seg2(rho, zl, r_tan, s_tan, top, flank);
    }
    let d = min(min(min(d_bottom, d_arc), d_flank), seg2(rho, zl, 0.0, flank, top, flank));
    if (inside) {
        return -d;
    }
    return d;
}

// Vertex i of a turning item's hull (two a row).
fn hull_at(rows: array<vec4<f32>, 5>, i: u32) -> vec2<f32> {
    var r = rows;
    let row = r[i / 2u];
    if (i % 2u == 0u) {
        return row.xy;
    }
    return row.zw;
}

// field_blade::sd_convex in f32 (the twin's): the nearest edge's distance,
// negated strictly inside a counter-clockwise polygon of 3 or more.
fn sd_convex(rows: array<vec4<f32>, 5>, n: u32, x: f32, y: f32) -> f32 {
    if (n == 0u) {
        return 3.4028235e38;
    }
    if (n == 1u) {
        let v = hull_at(rows, 0u);
        return hyp(x - v.x, y - v.y);
    }
    var d = 3.4028235e38; // f32::MAX stands for the CPU's infinity: a min never takes it
    var inside = n >= 3u;
    for (var i = 0u; i < n; i = i + 1u) {
        let a = hull_at(rows, i);
        let b = hull_at(rows, (i + 1u) % n);
        d = min(d, seg2(x, y, a.x, a.y, b.x, b.y));
        if ((b.x - a.x) * (y - a.y) - (b.y - a.y) * (x - a.x) < 0.0) {
            inside = false;
        }
    }
    if (inside) {
        return -d;
    }
    return d;
}

// A turning item (the twin's lathe_dist): the query's meridian about the
// spindle (point a, direction axis), the hull at both signs of its
// radius, less the footprint's dilation r.
fn lathe_dist(it: Item, q: vec3<f32>) -> f32 {
    let w = q - it.a;
    let u = it.axis;
    let s = w.x * u.x + w.y * u.y + w.z * u.z;
    let p = vec3<f32>(w.x - s * u.x, w.y - s * u.y, w.z - s * u.z);
    let rho = sqrt(p.x * p.x + p.y * p.y + p.z * p.z);
    let n = min(it.hull_n, HULL_MAX);
    return min(sd_convex(it.hull, n, rho, s), sd_convex(it.hull, n, -rho, s)) - it.r;
}
