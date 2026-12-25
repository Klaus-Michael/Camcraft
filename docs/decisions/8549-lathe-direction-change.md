## #8549 - A lathe post refuses a spindle direction change inside an open section

**Decided:** the five lathe posts (`fanuc-lathe.cps`, `haas-lathe.cps`,
`tormach-lathe.cps`, `centroid-lathe.cps`, `doosan-puma-lathe.cps`) refuse by
name a `SpindleDirection` record that changes the direction while a section is
open. The post keeps the direction that it wrote, so a later check of the
thread hand judges the direction that the spindle really has. A record that
states the same direction again is no change. The Puma post can start its
spindle inside a section, so it refuses only when that spindle runs.

**Why:** each post writes M03 or M04 one time, when the section opens. A later
change moved only the stored direction. A left-hand G76 then posted under M03
with no warning, and that cuts the other hand. The issue names the Puma and the
Fanuc post. The other three had the same line and the same result.

**Dropped:**
- Write the change (M05, then M04, inside the section). The tool can be in the
  cut, and no app path needs it: `crates/post/src/post/mod.rs` writes the record
  before `SECTION`.
- One refusal in the engine. A user's own script can voice the change, and the
  engine does not know if the script did.

**Cost / Change later:** one function in each post. To write the change later,
replace the refusal in that function with the stop and the new start.
