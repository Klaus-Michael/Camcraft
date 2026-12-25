## #8699 - the manual threading stop names a start point outside the stock

**What was decided.** A closed wire cut whose section starts outside the
stock is streamed with `PARAM WireThreadOutside` before that section. The
generic ISO, Sodick (Mark 21 and LN2W) and Brother HS wire posts then write
"THREAD THE WIRE OUTSIDE THE STOCK AT X.. Y.." at the manual stop (M00), in
place of "THREAD THE WIRE AT THE START HOLE". A start inside the stock keeps
the start-hole words and an open run its run-in words. The G-EDM post
already names the point, and the Agie job carries the start position.

**Why.** A punch that starts from outside the stock has no start hole. The
operator was told to thread the wire at one.

**The clearance.** A start is outside only when the whole wire is: its
distance from the stock's box is at least the wire radius plus 0.020 mm
(0.145 mm for a 0.25 mm wire). A start between that and the edge says
neither: it keeps the start-hole words, as before. A start at X-30.01 is
outside by the wire's centre only, and the wire still overlaps the stock. With
no stock stated or no wire known the words stay as before.

**Each section is judged by its own start.** A tabbed punch posts the main
cut and the tab cut-off as two sections, and the wire is threaded again for
each. Each section carries its own flag, read from its first move, which is
the point the post positions to.

**Only the operator text changes.** The flag is a parameter that only the
four posts read. No move, coordinate or code of a program changes. This is
pinned by a test that posts the same stream with and without the flag
through each of the four posts: the programs have the same number of lines
and exactly one line differs, the threading note. The recorded programs of
the wire posts are unchanged.

**Dropped.** The check of the start against drilled holes and the review
rows for a start in steel are not part of this change.

**Cost to change later.** Low: one function in `posting_wire.rs` and one
line in each post.
