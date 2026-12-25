## #8171 - Rotary Parallel with a flat or bull-nose tool cuts each turn through the A pole at the pole

**What was decided.** Option 1 of the issue. After the seat of a flat or
bull-nose Rotary Parallel program (`rotary_parallel_shaped`), each move
whose pose turns through the letters' pole (the tool axis along +Y or -Y)
is cut at the pole into up to three moves: the arc up to a pose 1e-8 rad
short of the pole, a turn in place of 2e-8 rad across it, and the arc on.
The tip and the pose are cut at the same share of the move, so the pieces
are the proved motion (the tip on the same line, the pose on the same great
circle). The law is #8119's `walk_letters`, moved to a module that any
seated rotary kind can call (`multiaxis/rotary_shaped_letters.rs`,
`split_at_poles`).

**Why.** The seat proves a turning move with the pose on its great circle.
The verifier walks the pose on the lerped letters (`A = asin(-y)`,
`B = atan2(x, z)`). Through the pole `B` flips by 180 degrees, and the lerp
of that flip swings the axis off the proved circle: on the turned bar of
the unit suite, 8 rapids across the four flat and bull-nose programs walked
their letters up to 0.036 rad off the circle (the red pin
`no_move_walks_its_letters_off_the_circle_the_seat_proved`, red on main).
After the split, every move of those programs stays within 1e-7 rad.

**Why 1e-8 rad short of the pole.** Much nearer than that, the cut pose's
`x` and `z` sit near the float noise of the move's ends, so `atan2` reads
its `B` off by about 0.002 degrees whenever the ends' `B` is not exactly 0
or 180 (a bar tilted about Y, whose rotary line is still square to Y). The
pieces' letters then walk 2e-7 to 4e-7 rad off the circle, past the 1e-7
bound, and the law would leave the turn whole. A first draft stopped
1e-12 rad short and was left whole on such bars for this reason (float
precision at the pole, not the axis). In the law's own scan of turns
about a bar tilted 0 to 45 degrees about Y (7 tilts, 17 turns of 15 to
170 degrees), 1e-12 cut 57 of 119, 1e-9 cut 116 (the three left whole
turn 160 degrees or more on a bar tilted 20 or 45 degrees), and 1e-8 cut
all 119. At 1e-8 the `A` letter still reads the pole exactly, so the
letters' error there is at most 1e-8 rad, under the 1e-7 bound.

**One difference from #8119's law.** #8119 refuses by name a turn whose
letters leave the circle with no pole on it (the `B` wrap at 180 degrees,
met by a part turned about Y). Here such a move, and a turn through the
pole whose pieces would still leave the circle (a `-0` pose component that
reads `B = -180`), is left as it stands, as on main. Rotary Parallel takes its axis from
the model or the machine, so a refusal there would refuse programs that
main generates and verifies today; this change only takes a stray away and
never adds a refusal. The wrap is #8085's verifier law (`short_letters`).

**Considered and dropped.**
- Option 2 of the issue (the verifier walks the machine's joints): wider, it
  changes what verify reads for every rotary kind; it remains open as the
  follow-up that could remove the generator splits (#8169).
- Rotary Guided's halving law (`held_to_letters`, #8120): it bounds the
  stray to `room / reach`, not to 1e-7 rad, and it skips rapids, which are
  the moves this issue is about.
- Calling the split from the shared `Seat::path`: that would also change
  Rotary Guided's program; Guided keeps its own law until #8169 unifies them.

**Safety.** The posted moves of a flat or bull-nose Rotary Parallel program
change (a rapid through the pole becomes up to three rapids on the same
motion). The post of these programs is still held by name (`RestUnjudged`),
so no program reaches a machine through this change. Measured against main
on 26 programs generated through the app, which runs the verifier (three
turned bars, a flat end mill and a bull nose, three stepover / direction /
tolerance sets, and a clearance 0.3 mm and 1 mm over the bar): main has one
move off the circle in each of the 26 (up to 0.058 rad), the head none.
Both give the same findings on every program (only the rest held by name)
and refuse none: no finding that main gives is lost.

**Cost to change later.** One call in `rotary_parallel_shaped` and one
module. #8119 can call `split_at_poles` instead of its own copy; #8169
then has one module to unify with Guided's law.
