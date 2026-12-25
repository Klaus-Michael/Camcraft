## #8524 - The facets at a plane can give a section, but never refuse one

**Decided.** The depth walk of a 2D Contour slices only the facets that reach
the plane. When that read gives a section, the section stands. When it gives
an error, the walk reads the plane again from the whole part, and only that
answer can refuse. The plane is then charged for all the facets of the part,
in the tip read, the flank read and the later upgrade of a flank read.

**Why.** A plane that meets the mesh in 3 or more ways is read as the union of
the closed solids of the mesh (#1407, #917, #8062). That reader needs complete
solids. The facets at the plane have no top and no bottom, so a correct part
with two touching solids in one mesh was refused as non-manifold.

**Considered and dropped.**

- A second read only for the non-manifold error. The slicer tries three
  heights and reports the error of the last one. So a non-manifold error at
  the first height can come out under a different name.
- To find the touching solids first and leave them out of the filter. It is
  more code, and it puts the law of the slicer in a second place.

**Cost.** A part that meets itself on each plane costs what it cost before the
filter, plus the facets at the plane. If the budget ends there, the contour is
refused by name, as before.

**Not changed.** The search for the floor has no cancel check. The review of
the first head names it, and a separate issue has it.
