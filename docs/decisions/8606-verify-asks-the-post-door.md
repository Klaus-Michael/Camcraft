## #8606 - Verify also runs the checks that only a post made

**Decided.** The `verify` of MCP and of scripts reads `posting::verify_report`:
the program gate, and then the checks that the document's own post makes when
it writes a file. These are one work offset for two placements
(`shared_offset_word`), and a post that does not serve the machine kind or an
operation of it (`post_serves`).

**Why.** The gate judges the program. Which file holds which setup, and the
script that writes it, are known at the post. So `verify` answered `ok: true`
for a program that the document's own post then refused.

- The files are grouped as the post groups them: by machine and post, one for
  each setup, or one for each operation. Two placements in two files are no
  problem.
- Each check is the function that the post calls. There is no second copy of
  a rule.
- As `program_plan` come: a post script that cannot be read, a by-part pattern
  folder in one file for each operation, a program number of a split post past
  O9999, a stored post option that the script does not accept, a default
  machine file that does not read, and the rules of an Agie Wire EDM job
  (one mount, One program, the machine, a millimetre document, the group).

**Dropped.**
- To run the dry post of the Post dialog (`posting::post_hold`) after the gate:
  it finds each refusal, but it simulates the stock one more time, and that is
  the long part of `verify`. It is the way to go when the simulation is kept.
- To put the checks in `verification_report`: each post reads that gate, also a
  post with a script that the caller names. A shared offset would then stop a
  post that writes one file for each operation, where it is no problem.
- To make a post and throw the text away: `verify` would simulate the stock
  one more time.

**Not covered.** A refusal of the post script itself while it writes, and the
controller files and the job name of an Agie job. `verify` has no post argument. A post that a caller names in
the `post` call is judged by that call only.

**A job with no post chosen.** Most machine files name their post, and the
machine brings it into the job. A few name none, for example `lathe.mch`. The
document then keeps the default post, a mill post, and `verify` answers
`ok: false` with `post_serves`, because `post` without a post name refuses
there too. The answer is `select_post`. Two turning tests that named the post
only in the call of `post` now select it first, as a user does.

**Cost.** `verify` reads each post script one time more.
