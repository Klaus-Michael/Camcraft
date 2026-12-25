## #7054 - S5: the post job says its stages, and Cancel stops the work

Slice S5 of part 2 (the post job), after S4.

**What was decided**

- The card and the Jobs row show the real stage: copying the document;
  building streams; checking stock, operation k of n; running post (mount
  i of m, or operation i of n); checks passed; writing. A meter under it goes up over the
  whole post. The script run has the largest share, because the S2
  measurement found it to be the slow part.
- The meter is never full. "Checks passed" comes only after every check of
  the worker. "Writing" is set by the write step itself, after the window
  has compared the document, so a post that is refused as out of date never
  says it. The write takes one frame, so the word is seldom seen.
- A cancelled post keeps its card until its worker ends: "stopping -
  nothing is written", with no Cancel button.
- Cancel, a new document, Quit and a newer press stop the worker, not only
  its answer. Stop points: before each stage, between two operations when
  the streams are built and when the stock is cut, between two mounts, at
  each record of the script run, and inside one script call.
- Inside a script call the stop uses the script engine's own budget
  evaluation (`evaluate_async_with_budget` of boa_engine): the script
  yields after a fixed amount of work and the driver looks at the stop.
  Limit: a callback that a built-in function runs (`forEach`, `sort`,
  `replace`) does not yield. There the stop waits until the built-in
  ends: up to 18 s in a script made for the test. The end is still a
  refusal, and the card says that the post is stopping.
- A stop is a refusal. It wins over each other end of the check, and a
  stock check that was stopped is a blocking problem, not a "not judged"
  note. A stop is final for its job.
- Only the run of the program stops inside a script. A script that is read
  for its manifest runs to its end, because those answers are kept for
  later posts. So are the other checks of the gate (at most 0.35 s in S2).
- The Post dialog's hold (S4) has the same stop: a dropped hold ends early.
- A thread without a watch (the window, the CLI, MCP) runs as before.

**Why**

Until now a cancelled post ran on to its end, up to 16 s, and the next
post waited for it. The card said only "checking".

**Dropped**

- A stop inside the cut of one operation: the whole stock check takes at
  most 0.3 s (S2).
- The cancel flag of the generators (`camcraft_motion::cancel`) on the post
  worker: checks that share code with the generators would then read an
  error where they expect a verdict.
- A thread that is killed: it leaves locks and memory behind.

**Cost to change later**

The stages are one enum (`camcraft_post::watch::Stage`). A new stage needs
one `enter` call, its words on the card and its share of the meter.
