# The probe of a setup touches the stock that the setup stands on (#8755)

**Decision.** `stock_surface_target` reads `setup_stock::effective_stock_aabb`
and `effective_stock_facets`, as the heights and the stamp of the operation do.
It read the own block of the setup. A setup that takes what the one before it
leaves can hold an old copy of that block. When the setup before it cut
nothing, the program ahead shows no carried stock, and the old copy was the
target. The post then corrected the work offset to the old height, with no
message. Where cuts lie ahead, the target is what they leave, as
before. Where none do, it is read from the facets, which are exact in a leaned
setup; a grid is off by up to a part of its cell there.

**The chain of the rest** (`rest/across.rs`) had the same fault with one more
setup between: it is built from operations, so it started on the old copy of the
first setup that has one. When that setup takes its stock from a setup before it
and its own block is not that stock now, the chain goes on back to the setup
that the stock comes from. A copy that is still right changes no chain. A
setup that leans (not by a quarter turn) has an upright box as its own block,
and that is not the leaned block it takes. So its chain goes back also when no
stock changed, and its operations read Stale one time. For the others, the
stamps and paths do not change. The blocks are compared by
their corners or centres in any order (`stock_sim_old_copy.rs`): a block that is
turned over has the same corners in a different order.

**Not in this change.** The program simulation starts on the same old copy, and
"Its own stock" after a cut in the same hold is still read as uncut. Both change
the simulation of each job with several setups, and are in #8770.

**A cache of an older version** can hold the old height, and its stamp read the
right stock already. So each setup probe on a carried stock reads Stale one
time (`stamp_8755.rs`). Probes of a user and setups with their own stock keep
their stamps.

**A stock that cannot be carried** is refused by the reason of the carry, not
with "no stock".

**Dropped.** To copy the stock of the first setup again when it changes: the
copy can be the user's own statement, and #8078 has its rule for that.

**Cost to change later.** Small: one function and one salt.
