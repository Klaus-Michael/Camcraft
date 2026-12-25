## #3433 - Catalog case 2d/qa-q01-plate (the QA part q01)

**Decided:**

1. **The case is the q01 part as the brief states it, with no workaround.** Machine Tormach 770MX, stock
   part box + 3 mm per side + 1 mm on top (126 x 86 x 13), G54 at the stock top front-left. The contour
   keeps its default lead (#3019) and the 6 mm spot goes into the 5 mm pilot at its default 2 mm depth
   (#3020). *Dropped:* the QA run's workarounds (`lead: none`, a deeper or narrower spot).
2. **The pocket floor and the two edges are picked by geometry in the script**, not by an id typed
   into it: `detect_pockets` (the floor at Z6) and `list_features` chains (the outline at Z0, the top
   edge at Z11.5). Auto picks took the whole stock outline for the pocket and the pocket wall for the
   contour. *Dropped:* auto picks.
3. **The peck drill is `deep` (`G83`).** The brief asks for `G83/G84` and a 12 mm hole of 6.6 mm in aluminium
   is a full-retract case. *Dropped:* `peck` (`G73`, chip break; #2443 asked for the G83 choice, it exists now).
4. **The spot drill is the catalog drill `DR-0600` with kind `spot_drill` and 90 degrees**, as the catalog
   holds no spot drill (#897). *Dropped:* a hand-made tool definition.
5. **The pin is the catalog contract plus structural pins.** The `.nc` is compared byte for byte, like
   every case. The same test file holds a test that names why each operation is there (levels, cycles, tap
   feed, the island distance, rapids). The inputs are exact (mesh at six decimals, whole-millimetre
   positions), but the R6 and island arcs go through the platform math library, as #6919 shows for another
   case. It was built and compared on one Linux x86_64 host only; macOS and Windows were not run.
6. **`example_catalog.rs` did not grow**: four plain case modules moved into `case_2d_plain.rs`, and
   the new case joins by one `include!`.

**Cost to change:** the tool, the stock or the operations change the `.nc`; rebuild with
`cargo xtask catalog --case 2d/qa-q01-plate` and show the diff.
