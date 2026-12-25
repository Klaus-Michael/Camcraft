## #8264 - multiaxis/wrap-right-inch: a cheaper mesh, not a longer budget

**Decided (unattended):**
- The bar mesh of `examples/catalog/multiaxis/wrap-right-inch/` keeps its 0.25 mm axial steps only where the groove sinks (|x| up to the rim, 3.571 mm from the groove centre) and gains a station on each rim circle. The plain skin between the rims and the ends gets no fine steps: it is a cylinder, and more stations there add facets and no shape. 7632 facets become 5040; the 72 sectors stay.
- The case is rebuilt from `build.camscript` (`wrap-right-inch.camproj`, `wrap-right-inch.nc`). The program keeps its first and last A, its A span, X1.0 as its highest X and its run time within 2 % (11.7 to 11.9 minutes, cut length 6660 to 6694 mm); its lowest groove Z moves 0.0001" (0.3157 to 0.3156). The floor vertices and the sector count are the same in both meshes, so the move comes from the sampling of the new mesh, not from the chord of a 5 degree sector. The README of the case says the new numbers; the kit page's "about 12 minutes" and A words stay true.
- A new debug test, `catalog_multiaxis_wrap_right_inch::keeps_its_fine_mesh_inside_the_groove`, pins at most six axial stations on the plain skin (the two ends, two coarse steps and two rims) and the groove's fineness (at least 29 groove stations, steps of at most 0.25 mm). It fails on the old mesh (24 plain stations) and on a coarser groove (FINE 1.0).
- The 60 s budget of `run_case` stays as it is.

**Why:** a profile of `regenerates` in release on `main` 2cb19bd721 has about half its samples in Rotary Parallel's two laid waterline ladders. Each level fuses one hull per facet (`finishing3d::scan::level_region`, a Clipper union), so the cost follows the facet count. The post and its checks follow the move count. Measured on one Linux host, release, `camcraft-cli script build.camscript` of the case: 36.0 s with the old mesh, 24.7 s with this one. The program at the commit that last restamped the case (2b7d09b667) took the same time as `main`, so this is the cost of the case, not a slower generator.

**Dropped or left for later:**
- FINE 0.5 mm in the groove (3024 facets, 17 s): the cut length fell by 10 % (6660 to 6003 mm), so the program changes more than a test fixture should.
- Fewer sectors: the sector chord at the groove floor would move the lowest Z past the pinned 0.001".
- A larger tolerance: it changes the tester's program for a test's time.
- A per-case or load-scaled budget, or a CPU-time budget: a wall budget that grows with load also hides a real slow regression, and a CPU clock needs per-platform code in the test support and cannot see the `camcraft-cli` child of `rebuilds`.
- A faster `level_region` (skip facets far from the level, union in batches): a product change in every 3D finish, outside an effort:medium test issue.

**Cost to change later:** the mesh is a constant in `model/gen_wrap_right_inch_obj.py` and a rebuild (`cargo xtask catalog --case multiaxis/wrap-right-inch`). A finer groove mesh is free to come back; only fine steps on the plain skin are refused by the pin.
