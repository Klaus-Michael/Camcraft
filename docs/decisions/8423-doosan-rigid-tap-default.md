## #8423 - Doosan DNM: rigid tap M29 on by default

**Decided:** in `assets/posts/doosan-dnm.cps` the option `rigidTapM29`
("Rigid tap M29 before G84") is on by default. With the default settings the
post writes `M29 S<rpm>` on the block right before each `G84` that opens a
cycle group, and again after each `G80`, which ends rigid mode. The two
`optBool("rigidTapM29", ...)` reads of the post use the same default, so a
project that never set the option gets the same output as the declared
default. The option description says "On by default".

This supersedes the "off by default" in the #4350 entry of
`docs/decisions/RECOMMENDED.md`, for the Doosan DNM post only.

**Why:** on a Fanuc 0i-MF / 31i-B control where the rigid-tap parameter is
not set, a bare `G84` is a floating tap. With the tap in a rigid holder that
can break the tap or strip the thread. `M29 S` before `G84` taps rigid whether
or not that parameter is set (FANUC Series 0i-F operator's manual
B-64604EN-2/01, rigid tapping). A user had to know to turn the option on;
now a user whose control must not get `M29` has to turn it off.

**What users see change:**

- Every Doosan DNM program with a tap gets `M29 S<rpm>` before each `G84`
  group. This includes saved projects that never set the option, because an
  unset option takes the script default.
- A tap section with no spindle speed is refused by name ("rigid tap M29
  needs the section's spindle speed"). The post refused such a tap before
  too, for another reason (the spindle-stopped refusal, or the tap-pitch
  refusal at 0 rpm), so no program that posted before is refused by this.
- With `rigidTapM29` set off, the output is byte for byte what the post wrote
  by default before (pinned by the unchanged golden
  `crates/post/tests/golden/rigid_tap/doosan-dnm_off.nc`).
- No change for chip-break (peck) taps (#3482) and left-hand taps (#5137):
  this post declares neither `tapChipBreak` nor `leftHandTapping`, so the
  engine refuses both by name, with the option on or off.

**Dropped:**

- The same change for `fanuc.cps` (#2603). Out of scope: the issue covers
  the Doosan DNM post only. The Fanuc post's peck tap (#3482) also depends on
  the option, so its default is a separate decision.
- A project-file migration that writes `rigidTapM29: false` into old
  projects to keep their output. Dropped: the point of the change is that
  old projects also tap rigid.

**Cost to change later:** one default and two fallbacks in the post, the
pins in `crates/post/tests/script_cycles/doosan_rigid_tap.rs`, and the
Doosan goldens with a tap.
