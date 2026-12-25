# Drawing Test Corpus

Clean-room DXF and SVG fixtures authored from public Autodesk ASCII DXF group
code specifications and W3C SVG 1.1 / Inkscape XML conventions (#5149). No
vendor or HSMWorks/Fusion material is included.

| File | Format | Coverage |
|---|---|---|
| `acad_r12.dxf` | AutoCAD R12 (`AC1009`) | Header + `LINE`, `ARC`, `CIRCLE` |
| `r2000_minimal.dxf` | minimal `AC1015` header | `$ACADVER`, `$INSUNITS`, one `LWPOLYLINE`. No TABLES, handles, or subclass markers |
| `r2013_minimal.dxf` | minimal `AC1027` header | `$ACADVER`, `$INSUNITS`, `LWPOLYLINE`, `CIRCLE`. No TABLES, handles, or subclass markers |
| `block_insert.dxf` | `BLOCK` + `INSERT` | One block body and one `INSERT`. Not a vendor file |
| `group8_plate.dxf` | group-8 layer names | `$INSUNITS`, `LINE`, `ARC`, `CIRCLE`, `LWPOLYLINE`. Layers are group 8 only: no `LAYER` table and no `$ACADVER` |
| `inkscape_plate.svg` | Inkscape SVG | `inkscape:label`, `viewBox`, `mm`, `transform`, `path` (arc + cubic bezier), `<use>` |
