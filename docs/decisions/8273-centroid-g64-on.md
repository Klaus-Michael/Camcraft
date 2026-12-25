## #8273 - Centroid CNC12 Mill: the Smoothing check box writes G64 ON and G64 OFF

A Centroid CNC12 user reported that the Smoothing check box changed
nothing on the control. The post wrote only the comment
`SMOOTHING ... (SET G64 PRESET AT CONTROL)`; the motion was the same with
the check box off. This record covers part 4 of #8273.

**Decided.**

1. **G64 ON for a smoothed operation, G64 OFF after it**
   (`assets/posts/centroid-mill.cps`, `smoothOn` / `smoothOff`). An
   operation whose stream asks for smoothing (`PARAM Smoothing`, #616)
   gets `G64 ON` before its first feed move (G01/G02/G03, spindle on),
   and `G64 OFF` at its end, before the next operation and its tool
   change. The CNC12 Mill
   Operator's Manual v4.20, section 12.23 (as quoted on the issue): these
   words switch smoothing until the end of the job and change no
   parameter. Without a G64 word, parameter P220 decides.
2. **No preset is written.** `G64 ON P1`..`P99` (or a preset name) loads
   a preset into P220-P231, and that change stays after the job. The post
   never writes it. A preset number as a post option can come later.
3. **The operations without the ask stay without smoothing.** The app
   sends `PARAM Smoothing` only for the kinds of `app::smoothing::of`;
   drilling, tapping, threading, probing and facing send none, so they get
   neither word - as Centroid's smoothing manual recommends for drill, tap
   and thread mill work. The post also guards it on its own side: G64 ON
   waits for a feed move with the spindle on, so a section that is only a
   canned cycle (drill, tap, bore) or a spindle-stopped probe never gets
   it, and a canned cycle closes any smoothing the section opened
   (`G64 OFF` before the cycle word) and keeps it off for the rest of the
   section.

**The deviation is the control's.** Haas (G187 E) and LinuxCNC (G64 P)
write the asked deviation. `G64 ON` has no deviation word; the control
uses its own setting (P220 and the parameters after it). The asked
deviation stays in the comment, now
`SMOOTHING ROUGH 0.05 MM ASKED - G64 ON USES THE CONTROL TOLERANCE`. This
is no new gap: the old comment also left the tolerance to the control
("SET G64 PRESET AT CONTROL"). The fixture check of #5773 reads the asked
deviation as before.

**Dropped.** A refusal, as the classic Haas control refuses a tolerance it
cannot enforce (#5083): the CNC12 control has a smoothing mode that the
post can switch, and the user asked for it; a refusal would leave the
check box useless on this control.

**Changed behaviour.** Centroid CNC12 Mill programs with Smoothing on
have `G64 ON` / `G64 OFF` lines around each smoothed operation; the
comment text changes. Programs with Smoothing off do not change.
A control with P220=1 (smoothing on for every job) used to run the whole
program smoothed. Now, after the first smoothed operation's `G64 OFF`,
the operations without a smoothing ask run unsmoothed until the next
`G64 ON` or the end of the job: per the CNC12 Mill Operator's Manual,
section 12.23, `G64 ON` / `G64 OFF` hold until the next G64 word or the
end of the job, and only then does P220 decide again.

**Pins.** `script_centroid_smoothing::a_smoothed_operation_runs_between_g64_on_and_g64_off`
`script_centroid_smoothing::an_operation_without_the_ask_gets_no_smoothing_word_and_no_preset_is_written`,
`script_centroid_smoothing::two_smoothed_operations_around_a_plain_one_each_get_their_own_g64_on_and_off`,
`script_centroid_smoothing::smoothed_operations_across_two_setups_and_tool_changes_keep_on_off_order`,
`script_centroid_smoothing::a_canned_cycle_section_gets_no_g64_on_even_with_the_ask`
and `script_centroid_smoothing::a_feed_move_before_a_canned_cycle_has_its_smoothing_closed_before_the_cycle`
(camcraft-post `script_goldens`).
