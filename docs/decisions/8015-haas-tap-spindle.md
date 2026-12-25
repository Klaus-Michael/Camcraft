## #8015 - a Haas G84 tap with a stated speed starts a stopped spindle for its own moves

**Decided.** A dialect fact, `Dialect::tap_starts_spindle` (true for Haas only), makes the
G-code reader run the moves of a `G84` tap with the spindle turning clockwise. This holds
only when the program has the spindle stopped and has stated a speed over zero (`S` > 0).
Those moves go in their own section. After the cycle block the spindle is stopped again.
The stopped-spindle checks (`camcraft-sim check` and the app's `simulate_nc_text`) read
the section state. Because of that, neither check needed a change, and such a tap is no
longer a `FAIL spindle`.

**Source.** Haas application note AP-602 X1, "G84 Tapping Canned Cycle", April 2016, p. 2
(public, haascnc.com): "You do not need to command a spindle start (M03 / M04) before G84.
The canned cycle starts and stops the spindle as needed." The same page says: "The RPM, S
value, can be commanded on the G84 line, or just prior to it." The Haas web pages of the
operator's manual refuse automated reads, so pages 224 and 371 of the 2025 manual were not
read for this decision.

**Limits.**
- **No speed: still a finding.** A `G84` with no `S` word, or with `S0`, stays a
  stopped-spindle cut. The cycle has no speed to start. CamCraft's own Haas post
  (`assets/posts/haas.cps`, `tapPitchHolds`) refuses such a tap.
- **G74: still a finding.** No public Haas mill text that we found says that the control
  starts the spindle for the left-hand tap. The program's own `M4` stays required.
- **After the cycle: stopped.** The note says the cycle "starts and stops the spindle as
  needed". A later cut with no spindle word stays a finding.

**Dropped.**
- **Not watching `G84` moves in each check.** This needs a flag on each move in two crates.
- **Naming the cycle moves NOT JUDGED.** The note states the behaviour, so a measured PASS
  is the true answer.
- **Treating `G74` like `G84`.** There is no public source for it.

**Cost to change.** One field in each dialect profile, and one condition in
`execute_cycle`. If a public Haas text later gives `G74` the same start, widen the
condition to `CycleType::TapLeft` and change the pins.
