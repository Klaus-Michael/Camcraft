## #2588 slice 2 - camcraft-sim check reads a sim job

**Decided.**

- `camcraft-sim check <file.nc> --job <directory|project>` takes the stock,
  the tools, the workholding and the work offset from a sim job. The G-code
  file stays an argument: the toolpath in the bundle is never read as the
  program.
- A program coordinate is the setup coordinate minus the job's work offset
  origin. The stock and the fixtures are moved by it. `--wcs` keeps its
  meaning, the machine position of an offset.
- Refused: a manifest frame other than `setup`; a bundle without exactly one
  G54..G59 offset on the setup's axes; a program section in another offset;
  `G10`, `G52` or `G92` in the program; `--stock`, `--tools`, `--fixture` and
  `--indexed-a` with `--job`; a tool with no number, a number listed two
  times, or no diameter or corner radius.
- A bull nose is cut with its corner. A rapid and the holder law still read
  the full disc of the tool, so they can only over-report on a bull or ball
  end. A stopped spindle proves a cut only under the flat bottom.
- A box stock is exact. An upright cylinder is cut and judged on a field of
  the 180-sided polygon around its circle (over the circle by 0.016 % of the
  radius at most). A mesh stock is not judged: the stock check reads each
  column on the rule that material leaves from above only, and an overhang
  breaks it.
- Workholding is judged box first, then closed mesh. A list that is not
  stated as complete, an unlisted file, a failure, a gap or an empty list is
  "not judged", and a hit still fails.
- Holder segments are judged one by one. A tapered segment is a cylinder of
  its larger diameter, and a note says so. A tool whose holder stack is not
  stated in full is "not judged" for the holder and fixture laws.
- A tool with no `kind` in `tools.json` is judged as an end, ball or bull
  mill, and a note names it: a job from another program can then hold a drill,
  which would be cut as a flat end. The export states the kind
  (`2588-sim-job-drills.md`).
- The part model and the planned toolpaths are **not compared**. The report
  says so in a note, not in a "not judged" line: they belong to no check of
  this command, and a "not judged" would make exit 0 impossible for every
  job, so the exit code would no longer tell a clean run from an open one.
- `--job <project>` runs the `camcraft-cli` beside `camcraft-sim`, never one
  from `PATH`, and removes the temporary folder.
- `camcraft-sim` re-exports `HolderStack` and `HolderBand`; no new crate edge.

**Dropped.** A box in place of a cylinder stock (a rapid in the corners would
be a finding, and a box-shaped pass says nothing about the disc). One
envelope cylinder for the whole holder (too many false hits beside a narrow
holder nose).

**Cost to change later.** Small: the mapping is in
`crates/simview/src/check/job/`.
