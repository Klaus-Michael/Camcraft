## #8504 - A library jobber drill states what stands out of its holder

**What was decided:** each `DRJ-` row of the built-in library takes a clamped length off its shank: 20 mm for 2 to 4.2 mm drills, 25 mm for 5 to 6.8 mm and 30 mm for 8 to 12 mm. The flute lengths do not change. DRJ-0800 stands out 87 mm, not 117 mm.

**Why:** the rows gave flutes plus free shank equal to the full length of a DIN 338 drill. Nothing was left to clamp, so the holder was checked 20 to 30 mm too far from the part. The issue asks for a normal clamping depth and names 20 to 30 mm. A thin drill gets the short end, because it has only 25 mm of free shank and its flutes must stay out of the holder.

**Considered and dropped:**
- One clamped length for all rows. 30 mm puts the holder on the flutes of the 2 to 3.3 mm drills. 20 mm keeps the holder of the thick drills farther away than most chucks hold them, which is the unsafe side.
- A new field for the full length of a tool. It changes the library format and the tool dialog, and the issue does not need it.
- The `DR-` drills and the taps in the same change. Their rows name no standard, so each one needs its own full length first. The smallest ones also leave little to clamp (DR-0200 stands out 46 mm). That is a separate issue.

**Not changed:** a project keeps its own copy of a tool. A project that already has a `DRJ-` drill keeps the old length until the user edits the tool or adds it again from the library.

**Cost to change later:** the 15 `shank_len` values, the table in `assets/tools/SOURCES.md` and one test.
