## #8678 - a wire tab narrower than the cutting wire is refused at generation

**What was decided.** A tabbed wire cut whose stated tab width is less than
the diameter of the operation's cutting wire is refused when the path is
generated, by name: "the tab width 0.200 mm is narrower than the cutting
wire's diameter 0.250 mm - a tab must leave at least one wire diameter of
steel to hold the slug". A tab as wide as the wire, or wider, generates as
before.

**Why.** Before, only a positive width was checked, so a 0.20 mm tab on a
0.25 mm wire generated. A tab of less steel than one wire diameter is not a
tab that holds the slug.

**Dropped.** The measured check of the steel left at the plate edge, at a
pocket mouth and between neighbouring cuts is not part of this change: it
would reverse existing accepted cases (a 0.70 mm bridge between cuts) and
is a separate decision. The change reads only the stated width.

**Already generated paths.** A path that was generated before, with such a
tab, is made out of date. A scoped salt in the operation stamp
(`operation/stamp_wire_tab.rs`) is written only for a wire cut with tabs on
and a stated width under the wire's diameter; the generator and the stamp
use one comparison (`wire_edm::tab_narrower_than_wire`). Such a path reads
Stale and does not post until the next Generate, where it is refused. Every
other wire operation keeps its digest (a tab as wide as the wire or wider, no
tabs, an open run). Measured before the salt, on main: a path generated with a
0.20 mm tab on a 0.25 mm wire passed the post gate and posted. When the wire's
diameter is not known at the stamp (no wire EDM mounted, no condition), the
salt writes nothing; the condition's own share of the stamp already reads "not
stated", which no generated path carries, so such a path is out of date as
before.

**Cost to change later.** Low: one comparison in `motion/src/wire_edm/tabs.rs` and the salt module.
