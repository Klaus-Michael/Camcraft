## #4987 - Models: move and rotate every member of a persistent group

**Decision:** A group Move and Rotate use one app-layer transform plan in the
active setup frame. The plan validates every member and snapshots its ordered
key, geometry allocation, document pose and shown pose. Its pivot is the
finite centre of all member bounds in that setup frame. Hidden members join
the bounds and command plan. The plan is ephemeral and the group entity keeps
an identity transform.

The viewport keeps the plan only while a handle or ring is held. A release
rebuilds the plan. A membership, setup, member pose or geometry change refuses
the complete release. Typed controls and MCP use the same `MoveModelGroup` and
`RotateModelGroup` commands.

Every member first builds the existing `MoveModel`. The group command refuses
if any member is invalid or if two inner commands claim the same following
stock. Then one `BatchCommand` writes every member. This preserves each
member pose, stock law, operation staleness, fixture warning and exact undo.

While a simulation shows another setup than the active one (#8304), a group is
no transform target, as one part is none: no handle, and a typed value is
refused. Its shown frame is not the frame that the command writes in.

**Why:** One shared setup-frame transform keeps the members in one rigid
group pose. A strict combined bounds centre does not change when an eye
changes. Validation and stock ownership must finish before the first world
write. The press-time plan prevents a preview from committing around a
different group after an external edit.

**Dropped:** A pivot stored on the group, a user pivot, scaling, mirroring,
copy counts, nested groups, Z alignment and persistent group transforms were
not added. A per-member preview entity and direct ECS writes were not added.
Counting only visible members for the pivot was rejected.

**Change cost:** A later custom pivot needs a new command input and a new
preview snapshot. A different stock ownership rule needs a change in
`MoveModel` plus the group preflight, because the group command must keep the
single-model stock contract.
