#!/usr/bin/env python3
"""Provenance: original clean-room mesh of the QA part q01 (#3433, #2582).

A 120 x 80 x 12 mm plate (corners R6) with a closed 60 x 40 mm pocket (inner
corners R4) 6 mm deep around a round island of diameter 16 mm that stands at
full height, four through holes on a 100 x 60 pattern, one blind hole in the
island centre, and a 0.5 x 45 degree chamfer on the outside top edge.

The mesh is the machined envelope: a drilled hole is modelled 0.2 mm larger
in radius than its drill (verify compares the program's cut volume with the
model solid), like the other catalog plates. The through holes are drilled by
a 6.6 mm drill (model radius 3.5); the island hole is the 5.0 mm tap drill
(model radius 2.7), 10 mm deep from the island top, so its floor is Z2.

Method: the faces are flat or ruled bands between vertex rings that share
their vertices exactly. The three flat faces that have holes (bottom, top
rim, pocket floor) are cut into triangles by ear clipping after bridging
each hole into its outer ring. The script checks the mesh before it writes:
every directed edge is used once and its reverse once.

Run from model/: python3 gen_qa_q01_plate_obj.py
"""
from math import atan2, cos, pi, sin
from pathlib import Path

W, D, H = 120.0, 80.0, 12.0
CORNER_R = 6.0          # plate corners
POCKET_W, POCKET_D, POCKET_R, POCKET_FLOOR = 60.0, 40.0, 4.0, 6.0
ISLAND_R = 8.0
CHAMFER = 0.5
HOLES = [(50.0, 30.0), (-50.0, 30.0), (-50.0, -30.0), (50.0, -30.0)]
HOLE_R = 3.5            # 6.6 mm drill + 0.2 mm envelope
TAP_R, TAP_FLOOR = 2.7, 2.0   # 5.0 mm tap drill + 0.2 mm envelope, 10 mm deep
ARC = 12                # segments of one quarter arc
RING = 96               # segments of the island
HOLE_N = 48


def r6(v):
    return round(v, 6) + 0.0


def rounded_rect(w, d, r, z):
    """Counter-clockwise ring of a rounded rectangle (ARC segments a corner)."""
    pts = []
    for cx, cy, a0 in [(w / 2 - r, d / 2 - r, 0.0), (-w / 2 + r, d / 2 - r, 90.0),
                       (-w / 2 + r, -d / 2 + r, 180.0), (w / 2 - r, -d / 2 + r, 270.0)]:
        for k in range(ARC + 1):
            a = (a0 + 90.0 * k / ARC) * pi / 180
            pts.append((r6(cx + r * cos(a)), r6(cy + r * sin(a)), z))
    return pts


def circle(cx, cy, r, n, z):
    """Counter-clockwise circle ring of n vertices."""
    return [(r6(cx + r * cos(2 * pi * k / n)), r6(cy + r * sin(2 * pi * k / n)), z)
            for k in range(n)]


def area2(a, b, c):
    return (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])


def in_tri(p, a, b, c):
    return area2(a, b, p) >= -1e-9 and area2(b, c, p) >= -1e-9 and area2(c, a, p) >= -1e-9


def bridge(outer, hole):
    """Merge a clockwise hole into a counter-clockwise outer ring with a cut
    from the hole's rightmost vertex to the closest visible outer vertex."""
    hi = max(range(len(hole)), key=lambda i: (hole[i][0], -abs(hole[i][1])))
    h = hole[hi]
    order = sorted(range(len(outer)), key=lambda i: (outer[i][0] - h[0]) ** 2 + (outer[i][1] - h[1]) ** 2)
    for oi in order:
        o = outer[oi]
        ok = True
        n = len(outer)
        for i in range(n):
            a, b = outer[i], outer[(i + 1) % n]
            if o in (a, b):
                continue
            if crosses(h, o, a, b):
                ok = False
                break
        if ok:
            m = len(hole)
            for j in range(m):
                a, b = hole[j], hole[(j + 1) % m]
                if h in (a, b):
                    continue
                if crosses(h, o, a, b):
                    ok = False
                    break
        if ok:
            ring = hole[hi:] + hole[:hi]
            return outer[:oi + 1] + ring + [ring[0]] + outer[oi:]
    raise SystemExit("no bridge")


def crosses(p, q, a, b):
    d1, d2 = area2(p, q, a), area2(p, q, b)
    d3, d4 = area2(a, b, p), area2(a, b, q)
    return d1 * d2 < -1e-12 and d3 * d4 < -1e-12


def ear_clip(ring):
    """Triangles (as vertex triples, counter-clockwise) of a simple ring that
    may repeat the bridge vertices."""
    idx = list(range(len(ring)))
    tris = []
    guard = 0
    while len(idx) > 3:
        guard += 1
        if guard > 100000:
            raise SystemExit("ear clipping stalled")
        n = len(idx)
        for k in range(n):
            i0, i1, i2 = idx[k - 1], idx[k], idx[(k + 1) % n]
            a, b, c = ring[i0], ring[i1], ring[i2]
            if area2(a, b, c) <= 1e-12:
                continue
            if any(ring[j] not in (a, b, c) and in_tri(ring[j], a, b, c) for j in idx if j not in (i0, i1, i2)):
                continue
            tris.append((a, b, c))
            del idx[k]
            break
        else:
            # only degenerate ears are left: drop the flattest one
            k = min(range(n), key=lambda q: abs(area2(ring[idx[q - 1]], ring[idx[q]], ring[idx[(q + 1) % n]])))
            del idx[k]
    a, b, c = (ring[i] for i in idx)
    if area2(a, b, c) > 1e-12:
        tris.append((a, b, c))
    return tris


def flat(outer, holes, up):
    """Triangles of a flat face: outer ring counter-clockwise seen from +Z;
    `up` False reverses them so the face looks down."""
    ring = list(outer)
    for hole in sorted(holes, key=lambda hh: -max(p[0] for p in hh)):
        ring = bridge(ring, hole[::-1])
    tris = ear_clip(ring)
    return tris if up else [(a, c, b) for a, b, c in tris]


def band(lower, upper, outward=True):
    """Quads between two rings with the same count, normals outward from the
    ring (or inward when outward is False). The rings run counter-clockwise."""
    n = len(lower)
    quads = []
    for k in range(n):
        a, b, c, d = lower[k], lower[(k + 1) % n], upper[(k + 1) % n], upper[k]
        quads.append((a, b, c, d) if outward else (a, d, c, b))
    return quads


def build():
    tris, quads = [], []
    plate0 = rounded_rect(W, D, CORNER_R, 0.0)
    plate1 = rounded_rect(W, D, CORNER_R, H - CHAMFER)
    plate2 = rounded_rect(W - 2 * CHAMFER, D - 2 * CHAMFER, CORNER_R - CHAMFER, H)
    pocket_top = rounded_rect(POCKET_W, POCKET_D, POCKET_R, H)
    pocket_bot = rounded_rect(POCKET_W, POCKET_D, POCKET_R, POCKET_FLOOR)
    island_top = circle(0.0, 0.0, ISLAND_R, RING, H)
    island_bot = circle(0.0, 0.0, ISLAND_R, RING, POCKET_FLOOR)
    tap_top = circle(0.0, 0.0, TAP_R, RING, H)
    tap_bot = circle(0.0, 0.0, TAP_R, RING, TAP_FLOOR)
    h_top = [circle(x, y, HOLE_R, HOLE_N, H) for x, y in HOLES]
    h_bot = [circle(x, y, HOLE_R, HOLE_N, 0.0) for x, y in HOLES]

    tris += flat(plate0, h_bot, up=False)                       # underside
    quads += band(plate0, plate1)                               # outside wall
    quads += band(plate1, plate2)                               # 45 degree chamfer
    tris += flat(plate2, h_top + [pocket_top], up=True)         # top rim
    for t, b in zip(h_top, h_bot):                              # through holes
        quads += band(b, t, outward=False)
    quads += band(pocket_bot, pocket_top, outward=False)        # pocket wall
    tris += flat(pocket_bot, [island_bot], up=True)             # pocket floor
    quads += band(island_bot, island_top)                       # island wall
    for k in range(RING):                                       # island top ring
        quads.append((island_top[k], island_top[(k + 1) % RING], tap_top[(k + 1) % RING], tap_top[k]))
    quads += band(tap_bot, tap_top, outward=False)              # tap hole wall
    tris += flat(tap_bot, [], up=True)                         # tap hole floor
    return tris, quads


def check(faces):
    edges = {}
    for f in faces:
        for p, q in zip(f, f[1:] + f[:1]):
            if p == q:
                raise SystemExit(f"degenerate edge at {p}")
            if (p, q) in edges:
                raise SystemExit(f"directed edge used twice: {p} -> {q}")
            edges[(p, q)] = True
    for p, q in edges:
        if (q, p) not in edges:
            raise SystemExit(f"open edge: {p} -> {q}")


def volume(faces):
    v = 0.0
    for f in faces:
        for i in range(1, len(f) - 1):
            a, b, c = f[0], f[i], f[i + 1]
            v += (a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0])
                  + a[2] * (b[0] * c[1] - b[1] * c[0])) / 6
    return v


def main():
    tris, quads = build()
    faces = [list(t) for t in tris] + [list(q) for q in quads]
    check(faces)
    vol = volume(faces)
    assert vol > 0, f"inward normals: volume {vol}"
    vid = {}
    for f in faces:
        for p in f:
            vid.setdefault(p, len(vid) + 1)
    lines = ["# Original CamCraft QA part q01 (#3433): a 120 x 80 x 12 mm plate with a pocket, a",
             "# round island, five holes and a chamfer. Generated by gen_qa_q01_plate_obj.py."]
    lines += ["v %.6f %.6f %.6f" % p for p in vid]
    lines += ["f " + " ".join(str(vid[p]) for p in f) for f in faces]
    out = Path(__file__).with_name("qa-q01-plate.obj")
    out.write_text("\n".join(lines) + "\n")
    print(f"wrote {out.name}: {len(vid)} vertices, {len(faces)} faces, volume {vol:.1f} mm3")


if __name__ == "__main__":
    main()
