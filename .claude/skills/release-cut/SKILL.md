---
name: release-cut
description: Cut a CamCraft minor or major release, step by step - the cut list and the cut line (the maintainer names what the cut includes; an open P1/P2 that is not listed goes under Known issues), review and merge of the waiting breaking PRs, the split point and the release branch with decisions, release notes and changelog rows, the release gate on the cut runner (`cut.yml` stage gate), the release PR, cut fixes (main first, then copy), the tag on the gated tip (`cut.yml` stage tag), `release.yml`, the merge back to main, the `shipped in` comments and the documentation site check. Use when the maintainer asks for a cut, a release, a tag or "ship X.Y.0", or when you must know what an issue or PR that is not on the cut list does to a cut.
---

# release-cut - split, gate, tag, merge back

Read first: `docs/process/release.md` (AGENTS.md **Process layers**).

The rules are in `docs/process/release.md`, "Commits and Releases":
"Versioning is semantic", "When to cut", "A cut goes split -> gate -> tag ->
merge back", "Every cut tag is published". This skill has the procedure. If
the two disagree, that layer is correct.

Cuts and tags stay with the maintainer. Do not start a cut without his
instruction. While the coordinator group is on, a `Council:` line with all
votes stands in for his instruction and his answers in this skill, and the
question dialog is not used (AGENTS.md **Council stands in**). Only minor and major versions are cut: there are no patch cuts.

A cut holds nothing on `main` (**No cut freeze**). Merges, reviews, workers,
post-merge runs and PR tests continue. Send no `FREEZE`. Set no manual hold.
All work of the cut is in a worktree of the release branch.

## Step 1 - The cut list and the cut line, then review and merge

The cut list (`docs/process/release.md` **The cut list**, **The cut line**;
replaces the start condition of #1424):

1. A cut does not clear all `P1` and `P2` issues. The maintainer decides
   what the cut includes. Read the label first (#5153 part 6):
   `gh issue list --state open --label cut-list --limit 200` and
   `gh pr list --state open --label cut-list --limit 200`. When at least one
   item has the label, the cut list is those items, and items 2 and 3 are
   skipped: the cut starts with no dialog for each item.
2. List the candidates one time:
   - each open `P1` and `P2` issue
     (`gh issue list --state open --search 'label:P1,P2' --limit 200`);
   - each open breaking PR. A `feat` PR is not a candidate. Each of the two
     merges when it is reviewed (AGENTS.md "When PRs merge").
3. Ask the maintainer one time, in the question dialog (`AskUserQuestion`):
   each candidate with "in" or "out" recommended and one line of reason.
   Recommend "in" only for an item that has a PR open or a fix that takes
   less than about one hour. His answer is the cut list.
4. The cut line: the list is now closed. Record the UTC time and the list
   in the release PR body.
5. Nothing is added after the cut line. This includes a new `P1`, a defect
   that the review of a listed PR finds in other code, and a PR that got
   `clean-head` or `merge-ready` later. File the issue. Tell the maintainer in one line if
   it is a `P1`. Continue. Do not ask to add it.
6. Only the maintainer adds an item, in his own words. No agent holds,
   delays or restarts a cut for an item that is not on the list.
7. Name each open `P1` or `P2` that is not on the list under "Known issues"
   (step 2 and step 3). Its fix merges after the tag and ships in the next
   minor.
8. A listed item that is not ready when the others are merged: ask the
   maintainer one time (wait for it, or remove it from the list). If removed
   from the list, remove its `cut-list` label.
9. Always in the cut, without a list entry: a fix for a split point that
   does not build or whose gate is red, and a fix for a failure of the cut's
   own release gate.

Review and merge:

1. Each open `in-review` breaking PR gets a review by a subagent
   that did not write it (`/code-review` on the PR, or a reviewer that gets
   the diff and not the author's conclusion). Fix the findings on that
   branch and push.
2. A PR that does not merge cleanly is refreshed at merge time, in the order
   that `cargo xtask merge-plan` gives (AGENTS.md "Refresh only at merge
   time"): `git merge origin/main` on its branch, quick gate, push. An old
   branch that still appends to `RECOMMENDED.md` keeps the two sides.
3. Stacked PRs: retarget each child to `main` before you merge its parent
   (AGENTS.md "Overlapping issues stack"). Then merge the parent first.
4. Remove a worktree that holds the branch before the merge. The local
   branch delete fails if you do not.
5. `gh pr merge M --merge --match-head-commit <full sha of the check>
   --delete-branch`. Use merge commits, never squash
   or rebase: the branch commits keep the hashes that the issue comments
   name.
6. A breaking PR of the list that the cut waits for merges before the split
   (step 2). A breaking PR does not wait for a cut (AGENTS.md "When PRs
   merge").

## Step 2 - Split point and release branch

1. The previous cut is on `main`: `git fetch origin --tags`, then
   `git merge-base --is-ancestor v<previous> origin/main`. If it is not, do
   step 5 of that cut first.
2. Name the split point: a commit of `origin/main` that has each listed PR
   that the cut waits for. Take one with a green post-merge run when there
   is one (`gh run list --workflow post-merge.yml --branch main --event
   push --limit 50 --json headSha,conclusion`). Record its full sha.
3. Make the branch in a worktree of its own:
   `git worktree add --no-track -b release/vX.Y.0
   .claude/worktrees/release-X.Y.0 <split sha>`. Do items 4-10 there.
   `main` is not frozen: do not pull or merge it into this branch.
4. Find the cut range: the previous tag to the split point
   (`git log --merges --first-parent v<previous>..<split sha>`). Leave out
   each commit that the previous cut copied:
   `git log --format=%B split/v<previous>..v<previous> |
   sed -n 's/^(cherry picked from commit \([0-9a-f]*\))$/\1/p'`
   (a cut before #5684 has no `split/` tag and copied nothing).
   The version is the highest bump of the range (**Versioning is semantic**).
5. Run `cargo xtask decisions --version X.Y.0`. It appends each
   `docs/decisions/*.md` to `RECOMMENDED.md` under a `vX.Y.0` heading and
   removes the files.
6. Write `RELEASE_NOTES.md`.
   - While the major is 0, a breaking change bumps MINOR. The notes then say
     "breaking" first.
   - Add a "Known issues" section: each open `P1` or `P2` that is not on
     the cut list, by number and title.
   - Add a "Process changes" section: each `PROCESS_VERSION` since the
     previous tag up to the split point, from the pinned issue #681.
7. `cargo xtask release-notes` reads each train PR, not its riders. For
   each train of the range, read its riders from the train body. Put each
   breaking rider in the "Breaking" part of the release notes, and write the
   changelog row of each rider. Then write the `CHANGELOG.md` rows for each
   PR of the cut range: one row for
   each behaviour PR, from its `Changelog:` line, plus the rows marked
   `Unreleased`. Fix PRs merge between cuts, thus include them. A PR that
   merged after the split gets no row, unless it is a cut fix. The row
   format:
   `| <short merge commit> | <YYYY-MM-DD> | <change, one line> (#N, PR #M) | X.Y.0 |`.
8. Run `cargo xtask contributors` with `gh` available to refresh
   `assets/ui/contributors.json` from public GitHub logins.
9. Commit items 5-8 together: `docs: X.Y.0 release notes; changelog`.
10. Run `cargo xtask release --version X.Y.0 --no-tag --skip-gate`. It
    commits the version bump and makes no tag. It refuses `--no-tag` on main.
    - Its local zip (and, on Windows with `--installer`, the installer) is a
      hand-test build only. `release.yml` builds the published zip, installer
      and packages from the tag.
    - A packaging failure after its phase 4 does not undo the bump commit.
11. Two checks stay local, on Windows, before the push:
    - The pixel-snapshot lanes, working directory `crates/ui`:
      `cargo test -p camcraft-ui --lib -- --ignored snapshot` and
      `cargo test -p camcraft-ui --test gpu_render -- --ignored snapshot`.
      The goldens were made on Windows. Make them new here, in one commit,
      only after a human looks at the `.diff.png`.
    - Optional: the Windows arms of the per-OS pinned readings (for example
      the move counts of issue 1402 in `crates/app/tests/pocket3d_hsm.rs`).
      The Linux runner checks only the Linux arm.
    - A cut without a Windows machine skips the two checks and says so in the
      release PR.

## Step 3 - Release PR and release gate on the cut lanes

1. `git push -u origin release/vX.Y.0`.
2. Open the release PR: `gh pr create --draft --base main --title
   "chore(release): X.Y.0"`. Add `held-for-merge` and the comment "until the
   tag vX.Y.0" (**The release PR**). Then flag it ready for its review.
   - The body has the cut list, the UTC time of the cut line, the full
     sha of the split point, and the step table of the cut
     (`cargo xtask cut-times --file gate-logs/cut-times-vX.Y.0.tsv table`).
   - A comment names each open `P1` / `P2` that is not on the cut list, as
     "Known issues".
   - `main` moves. A `conflicts` label on this PR before the tag is normal.
     Do not refresh it.
3. Start the gate: `gh workflow run cut.yml -f version=X.Y.0 -f stage=gate`
   (or Actions -> Cut -> Run workflow, `version` X.Y.0, `stage` gate).
   - It checks out `release/vX.Y.0`.
   - It refuses a branch whose `Cargo.toml` or `RELEASE_NOTES.md` does not
     name X.Y.0, or whose tag or `split/` tag exists.
   - It refuses what `.github/scripts/cut-branch-check.sh` refuses: a merge
     commit after the split point, and a commit there that is neither a
     release commit nor a `cherry-pick -x` of a commit of `main`.
   - The gate stage is sharded (#5153): one job for each entry of the
     repository variable `CUT_GATE_RUNNERS`. Each job runs
     `cargo xtask gate release --no-snapshots --lane k/n` (`gate` skill,
     "Lanes for separate runners"). With the variable unset it is one lane
     on the cut runner, as before. The `runners` skill has "The gate lanes".
   - Each lane uploads its own `cut-lane-k` artifact (its `gate-logs/`,
     `gate-output.txt`, and `lane-tip.txt`).
   - The `verdict` job makes one verdict. It reads the lane records with
     `cargo xtask gate-verdict`, and it is green only when every lane
     reports green. It uploads the lane logs as `gate-logs-vX.Y.0-<n>`.
   - When green, it records the tested commit in `cut-tip-vX.Y.0`. Every
     lane must have tested the same commit.
   - The `dry_run` input prints the plan of each lane only. Use it to try a
     new runner.
4. Red: nothing is tagged. A red cut gate holds the cut only. Read the logs
   and decide which case it is (**Re-cut only for a fix**). Do not use
   "re-run failed jobs": the lane artifacts of the first attempt stay in the
   run, and the verdict would then read two records for a lane.
   - A runner fault or an unreliable test: start the gate again on the same
     commit as a new run (`gh workflow run cut.yml`). File an issue for the
     unreliable test. **Local full rerun** comes first.
   - An error of the cut in the code: item 5.
   - An error in a release commit (notes, changelog row, version, golden):
     correct it on the release branch, push, and start the gate again.
5. A cut fix goes to `main` first, then to the release branch (**Cut fix**).
   - The fix has its issue, PR, review and merge on `main` as each fix does.
     The holds of `main` apply to it.
   - Copy it in the release worktree: `git fetch origin`, then
     `git cherry-pick -x -m 1 <merge sha on main>`, then `git push`.
   - A copy with a hand edit keeps the `-x` line. Name the hunk in a comment
     on the release PR.
   - A decision file that the copy brings stays a file. The next cut gathers
     it.
   - After a limited fix, `--only` / `--failed` (`gate` skill) run only the
     red steps locally. Then start the gate again on the new tip.
6. The review of the release PR is on the gated tip. A later push needs a
   new gate run and a delta review.

## Step 4 - Tag the gated tip, on the cut runner

1. Check the two conditions: a green gate run, and a counted clean review of
   its tested tip on the release PR.
2. Start Cut again: `gh workflow run cut.yml -f version=X.Y.0 -f stage=tag`.
   The head of `main` does not matter.
3. It takes `tip`, the commit of the newest green gate run for X.Y.0. It
   refuses unless all of these are true:
   - `release/vX.Y.0` on origin is at `tip`.
   - The release PR (open, into `main`, from this repository) has `tip` as
     its head.
   - The release PR has a counted clean review of `tip`
     (`.github/scripts/cut-review-check.sh`, #5727): the newest review or
     comment of a collaborator whose first line is the marker of `tip`,
     with a clean verdict, no BLOCKER and an `Agent:` line. The workflow
     reads only the marker, the account, the verdict and the `Agent:` line.
     The evidence rows of the review level are still yours (item 1).
   - `.github/scripts/cut-branch-check.sh` accepts `tip`. It prints the
     split point. A tip that `main` already has is refused.
   - `Cargo.toml` at `tip` says X.Y.0.
   - The tags `vX.Y.0` and `split/vX.Y.0` are free.
4. Then it makes `git tag -a vX.Y.0 <tip>` and `git tag -a split/vX.Y.0
   <split point>`, pushes the two in one atomic push, and starts
   `release.yml` on `vX.Y.0` (`gh workflow run release.yml --ref vX.Y.0`). A
   tag pushed with the workflow token starts no workflow, thus the explicit
   start. On a tag ref, `release.yml` publishes as on a pushed tag.
5. `dry_run` does each check and makes no tag.
6. A refusal names its cause. A branch that moved after the gate needs a new
   gate run (step 3). No merge to `main` causes a refusal.
7. Fallback when the runner is down, or when GitHub refuses the tag push of
   the workflow: after a green gate of `tip` (local when the runner is
   down), check the conditions of item 1 and that the open release PR has
   `tip` as its head. Then run
   `bash .github/scripts/cut-branch-check.sh <tip> origin/main`,
   make the two annotated tags as in item 4 and
   `git push --atomic origin refs/tags/vX.Y.0 refs/tags/split/vX.Y.0`. A
   hand push of `vX.Y.0` starts `release.yml`: do not start it a second time.
8. Comment `shipped in vX.Y.0` on each issue that a PR of the cut range or a
   cut fix closed, and remove each `cut-list` label that remains after the
   tag.

Never move an existing tag and never push it again. Never force-push. A fix
after the tag merges to `main` and ships in the next minor.

## The time of each step of a cut (#5347)

1. Start each cut on one machine with one absolute `--file` path (for example
   `<main-checkout>/gate-logs/cut-times-vX.Y.0.tsv`, or remove an old
   `gate-logs/cut-times.tsv` before starting) so every checkout and worktree
   writes to the same file and previous cuts do not mix into the table. Record
   all five steps (`cut list`, `merge`, `release branch`, `gate`, `tag`) on that
   machine, wrapping the `gate` and `tag` workflow runs:
   `cargo xtask cut-times --file <abs-path> start "<step>"`, then `end "<step>"`.
2. When the release PR is opened (Step 3 item 2), include the current table:
   `cargo xtask cut-times --file <abs-path> table`. Update the table in the
   release PR body again after the tag (Step 4) so `gate` and `tag` are
   included with the wall-time total.
3. When the wall-time total is over the three-hour limit, print the report:
   `cargo xtask cut-times --file <abs-path> report --threshold 3h`.
   Add the report and its named slowest steps to the release PR body.

## Step 5 - Merge back to main

1. Remove `held-for-merge` from the release PR, with a comment that names the
   tag (**Merge back**).
2. If the PR conflicts: in the release worktree, `git fetch origin && git
   merge origin/main`. Never rebase.
   - `CHANGELOG.md`: keep the two sides.
   - A file of `docs/decisions/`: keep the file of `main`.
   - If `cargo metadata --locked --format-version 1` fails, run
     `cargo update -w` and check that the diff of `Cargo.lock` has version
     lines of our packages only.
3. Check that no decision file of `main` is lost or old. Each line of output
   is a fault:

   ```bash
   git diff --name-only --diff-filter=AM split/vX.Y.0 origin/main -- docs/decisions |
     while read -r f; do git diff --quiet origin/main HEAD -- "$f" || echo "$f"; done
   ```

4. Run the quick gate, push, and get the review that the delta class needs
   (**A clean merge of main keeps its review**).
5. Merge it as each PR of `main`, with a merge commit and `--delete-branch`
   (the tag keeps the commits). The holds of `main` apply.
6. Check `git fetch origin && git merge-base --is-ancestor vX.Y.0
   origin/main`. Remove each `in-review` label that is left. Remove the
   release worktree. The next cut can start now.

## Step 6 - Check the documentation site (#688)

- The same tag run makes the Zola site in `site/` from the tagged tree and
  deploys it to GitHub Pages (`release.yml` jobs `site` and `pages`).
  `pages` waits for `publish`, thus the download links of the site never
  point at a release that does not exist.
- The browser build (`wasm`, #1103) is served at `/app/`. A failed wasm
  build leaves `/app/` as the "not part of this copy" page with a warning.
  It does not fail the cut.
- Commit nothing for the site. Add no trigger.
- The cut is complete when the `pages` job is green and
  `https://neotech.github.io/Camcraft/` shows "CamCraft X.Y.Z".
- Run a red `pages` job again (Actions "Re-run failed jobs"). Never repair
  it by moving the tag.
- Local preview: `zola build` in `site/` (`site/README.md`).
