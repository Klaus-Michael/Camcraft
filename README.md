<p align="center"><img src="assets/logo/camcraft-logo.png" alt="CamCraft logotype" width="160"></p>

# CamCraft

A CAM system that turns 3D models into NC programs (G-code) for CNC milling
machines and lathes. Written in Rust on a Flecs ECS core with an egui
interface.

**Website: [camcraft.cc](https://www.camcraft.cc/)** ·
**Video tutorials: [CamCraft Tutorials on YouTube](https://www.youtube.com/@CamCraftTutorials/)**

CamCraft is a clean-room implementation of HSMWorks' user-visible behavior:
its operation types, parameters and workflow, specced from published
documentation and general machining knowledge. "HSMWorks" is a trademark of
Autodesk; this project is independent and unaffiliated. No HSMWorks code,
text, assets or post processors were used.

> **Status: pre-1.0, for testing.** Every toolpath is verified against the
> part, the stock and the fixtures before it can be posted, and anything that
> cannot be proven safe is refused by name. Still, check every program in
> your machine's own simulation and dry-run it before cutting metal.

> **Experimental work in progress - use with caution.** CamCraft is under
> heavy, fast-moving development. Features land daily, some are half-built
> on purpose, and a release can change behaviour you relied on yesterday.
> Treat every posted program as a first draft: simulate it, dry-run it with
> the spindle off and the Z raised, and keep a hand on the feed hold. Our
> unofficial testing philosophy, borrowed from a certain tiny lord with a
> very large castle:
>
> *"Some of you may die, but it's a sacrifice I am willing to make."*
>
> Please don't let that be your spindle, your vise or your fingers. Report
> anything odd as an issue - a crash, a toolpath that looks wrong, or a
> refusal you think is mistaken - so the next person doesn't find it the
> hard way.

![CamCraft main window: the model browser on the left, a 3D viewport in the middle showing a block with a round hole on a vise, and the WCS (G54) properties panel on the right.](screenshot.png)

## Download

The quickest way is the [download page](https://www.camcraft.cc/download/) on
the website. To get the file from GitHub instead (no account needed), open the
[latest release](https://github.com/NeoTech/Camcraft/releases/latest), scroll
to **Assets**, and click the one file for your computer. Ignore the files
named **Source code**.

| Your computer | The one file to download | Then |
|---|---|---|
| Windows | `camcraft-<version>-win-x64-setup.exe`, e.g. `camcraft-0.30.0-win-x64-setup.exe` | Double-click it and follow the installer. If Windows warns you, click **More info**, then **Run anyway**. |
| Mac with Apple Silicon (M1 or later) | `camcraft-<version>-macos-arm64.dmg`, e.g. `camcraft-0.30.0-macos-arm64.dmg` | Open it and drag CamCraft to Applications. If macOS blocks it, see the steps on the install page. |
| Linux | `camcraft-<version>-linux-x86_64.AppImage`, for example `camcraft-0.30.0-linux-x86_64.AppImage`, or the `.deb` on Ubuntu or Debian | Allow the file to run as a program, then double-click it. |

Step-by-step instructions, other formats (Snap, Flatpak, Arch, RPM, ZIP) and
building from source: [the install page](https://neotech.github.io/Camcraft/guide/getting-started/install/).
Intel Macs have no ready-made download yet; ask on [Discord](https://discord.gg/bBWjkAgX5).

## What it does

- **Import** STL, OBJ and STEP models; repair meshes (weld vertices, fill
  holes).
- **Set up** stock, work offsets (G54–G59), fixtures and machines (mill,
  5-axis, lathe, mill-turn (a lathe with live tooling), and the Tormach 770MX, 770MX (ML), 770M,
  1100M, 1100MX, 1500MX, PCNC 440, PCNC 770 (earlier and Series 3) and
  PCNC 1100 (Series I, II and 3) mills, and generic grblHAL, TinyG and
  LinuxCNC 3-axis machines).
- **2D milling:** face, contour (with G41/G42 compensation), pocket,
  adaptive clearing, slot, trace, engrave, chamfer, circular, bore and
  thread milling.
- **3D milling:** adaptive roughing per level, waterline, parallel,
  scallop, radial, spiral, morph, flow, pencil and steep/shallow finishing.
- **Drilling:** spot, drill, peck, deep, tap and bore cycles, with hole
  recognition.
- **Multi-axis:** 3+2 indexing, rotary contour/parallel/offset, 5-axis
  contour and swarf.
- **Turning:** facing, profile roughing and finishing, grooving, parting,
  threading, boring and axial drilling.
- **Area control:** pick faces, edges or loops, then set containment,
  offset, extension and extra or open boundaries on every operation that
  has an area.
- **Verify and simulate:** a solid-law verifier (gouge, rest, rapid and
  fixture checks), stock simulation with playback, and a deviation view.
- **Post:** Fanuc, Haas, Mazak, Sinumerik, Heidenhain, Tormach PathPilot,
  grblHAL, Synthetos TinyG, LinuxCNC and Fanuc Lathe, written as scriptable `.cps`
  post processors.
- **Setup sheets:** the Setups page lists each setup's tools in change
  order with cut and rapid lengths and estimated time, and **Export setup
  sheets…** writes one text page per setup. Posting does not write them.

## For developers

To build from source, you need Rust 1.95 or newer (edition 2024).

```sh
cargo build --release -p camcraft-ui        # the desktop app
cargo run   --release -p camcraft-ui        # build and start it
cargo build --release -p camcraft-app --bin camcraft-cli   # headless CLI
cargo build --release -p camcraft-post --bin post          # standalone post processor
```

### Arch Linux package

The `aur/` directory contains a source package recipe for the tagged
CamCraft release. On Arch Linux, build and install it with:

```sh
cd aur
makepkg -si
```

The recipe installs the desktop app, command-line tools, and assets together.
The release workflow builds and checks the Arch package after its Linux job
and attaches the package to tagged releases. Publishing the recipe to the
AUR is a separate step after its Arch build is validated.

FreeBSD is not a supported platform. Releases carry no FreeBSD package.

Windows, Linux, and macOS desktop releases are built on GitHub.
The core crates also build and test on macOS.

## Workspace layout

| Crate | Role |
|---|---|
| `crates/geometry` | Meshes, slicing, 2D regions, mesh repair |
| `crates/cl` | The cutter-location (CL) move stream |
| `crates/tools` | Tool library and tool laws |
| `crates/motion` | Toolpath generators (2D, 3D, drilling, multi-axis, turning) |
| `crates/sim` | Stock simulation and the verifier |
| `crates/post` | The `.cps` post-processor engine |
| `crates/app` | Document model, commands (undo/redo), operations, posting |
| `crates/ui` | The egui desktop interface |
| `crates/kernel` | Shared kernel types |

`assets/` holds the post processors, machine definitions, UI icons, fonts
and themes. `testdata/` holds the test models.

## Testing

```sh
cargo test -p camcraft-app -p camcraft-motion -p camcraft-sim \
           -p camcraft-geometry -p camcraft-cl -p camcraft-tools -p camcraft-post
cargo test -p camcraft-ui                        # run from crates/ui
cargo test --release -p camcraft-app -p camcraft-motion -- --ignored   # slow verdicts
```

Golden toolpath and G-code outputs live under each crate's `tests/golden/`.
Gates run locally through `cargo xtask gate` (see Contributing). GitHub
Actions runs only on a pushed release tag (`release.yml`).

## Project documents

- The roadmap is the repo's open GitHub issues. The old milestone archive,
  `ROADMAP.md`, was retired; read it from git history
  (`git show v0.14.0:ROADMAP.md`).
- `RECOMMENDED.md`: the decision ledger, with what was chosen, why, and
  what was dropped.
- [Machine onboarding](docs/MACHINE-ONBOARDING.md): source facts, registration,
  software-test seams, and current limitations for machine definitions/posts.
- [2D Contour on a whole model](docs/user-guide/contour-whole-model.md): how
  the contour follows lower outlines, the thin strip of a slow chamfer, and
  its notes.
- [SolidCraft and CamCraft over MCP](docs/user-guide/solidcraft-camcraft-mcp.md):
  one external agent, a local CAD-to-CAM walkthrough, and cross-app safety limits.
- [Testing in Milling Machine Simulator 2](docs/user-guide/milling-machine-simulator-2.md):
  the horizontal A/B five-axis machine file, the post option, an air-cut kit and
  what to check in the game.
- `AGENTS.md`: engineering rules (clean-room protocol, the never-crash /
  never-gouge directive, layering, testing).
- `RELEASE_NOTES.md`, `TESTING.md`: the current release.

## Reporting issues

Use the issue templates on GitHub: **Toolpath / path planning bug** for
anything about the machine's motion, **UI / UX bug** for the interface, and
the general bug and feature templates for the rest. If a path would gouge or
collide and the app did not warn you, please say so. Those reports matter
most.

## Community

Questions and discussion: join the CamCraft Discord server at
<https://discord.gg/bBWjkAgX5>. Bug reports and feature requests still go to
the GitHub issues, so the work stays tracked.

## Contributing

CamCraft is built largely by AI coding agents working under
[`AGENTS.md`](AGENTS.md), with a human maintainer approving what lands.
Outside contributors follow the same flow. The full rules live in
`AGENTS.md` ("Issue Law" and "Commits and Releases"); this is the short
version. To find work that fits your AI subscription, read
[How you can help, by AI budget](#how-you-can-help-by-ai-budget).

CamCraft releases list public GitHub logins in Settings > About. If you
prefer to leave your login out of future releases, ask the maintainer to add
it to [the contributor exclude list](assets/contributors-exclude.txt).

### Tools

- **`git`** for branches and commits. Never force-push `main` or a branch
  with an open PR.
- **`gh`** (the GitHub CLI) for everything on GitHub: reading, filing,
  claiming and commenting on issues, and opening pull requests. Agents load
  the `gh-issues` skill for issue work.
- **`graphify`** keeps a knowledge graph of the repo in `graphify-out/`
  (generated, never committed or hand-edited). Agents query it before
  grepping (`graphify query "<question>"`) and refresh it after code changes
  (`graphify update`).
- **`cargo xtask gate`** runs the test gates, the same on Windows, macOS
  and Linux (the `xtask/` crate; nothing to install beyond cargo):
  `cargo xtask gate quick` per change (only the test functions and suites
  the diff touches), `cargo xtask gate batch` before a batch of commits,
  `cargo xtask gate release` at a release cut, and
  `cargo xtask gate test <name> [--crate c] [--exact]` for a single test.
  `--dry-run` prints the plan without running it. `cargo xtask decisions
  --version X.Y.Z` gathers the decision files at a cut.
- **`scripts/gate.ps1`** (`-Tier quick`, `-Test <name>`, ...) and
  **`scripts/gate.sh`** (`quick [base]`, `test <name> [crate] [--exact]`,
  ...) are thin wrappers over `cargo xtask gate`, kept so the old commands
  still work.
- Project agents and skills for Claude Code live in `.claude/agents/` and
  `.claude/skills/` (gate runner, graph updater, PR reviewer).

### How you can help, by AI budget

Pick work that fits your AI subscription. A large issue on a small plan
uses all the quota, and the PR stops before it is complete.

| Your budget | Pick | Do not pick |
|---|---|---|
| No AI subscription | Test on a real machine (air cuts or foam cuts). Report bugs with the posted program. Send the programming manual of your control. Check the docs. | Code issues. |
| Small plan (about USD 20 each month; a few hours of this project each week) | `effort:low` issues: docs, labels, a test fixture, a string. Work on one small PR at a time. Review one small PR. | `effort:medium` and higher. Two PRs at the same time. |
| Medium plan | `effort:medium` issues: one crate, a known pattern. | `effort:high` and `effort:max`. |
| Large plan or team seats | `effort:high` and `effort:max` issues, reviews, research. | - |

**If you run out of quota.** Open the PR as a draft with the work that you
have. Tick "Allow edits by maintainers". Write the comment `help me finish`.
The maintainers build, test and complete the PR.

**You do not need a big disk.** The review machines build and test each PR.
Run only the tests of your change, or no tests.

**Use the fork flow.**

1. Work on a branch in your fork.
2. Open the PR from that branch into `NeoTech/Camcraft:main`.
3. Push the review fixes to the same branch.
4. Merge `main` into the branch. Do not rebase or force-push an open PR.

Do not push to `NeoTech/Camcraft`. Ask questions about ownership on the PR.
A maintainer gives the answer.

### Issues

Work is the open GitHub issues, picked by priority, `P1` to `P9`, lowest
number first and oldest first within a number: `P1` is wrong output, gouge,
crash or data loss; `P2` a broken main; `P3` wrong behaviour a user hits;
`P4` work the maintainer asked for; `P5` agent surface and tooling; `P6`
accepted enhancements; `P7` owed polish; `P8` ideas needing research; `P9`
someday (AGENTS.md "Priorities" has the table). `P1`-`P3` are defects only.
Each issue carries one `P*` label and one or
more `area:*` labels. Issues opened by an agent also carry `source:agent`.

**`P?` means paused.** The maintainer puts `P?` on an issue (in place of
`P1`..`P9`) to hold it: nobody picks it up, claims it or changes its
priority until the maintainer swaps `P?` for a real priority or closes it.
Comments with relevant facts (a duplicate, a related fix) are still
welcome.

**`needs-research` issues are not work items yet.** The label marks a large
idea with open questions (a new machine type, a documentation site, a new
kernel): research and decisions come first, and the outcome is a set of
smaller, concrete issues, each with its own `P*`, `area:*` and a "Done means"
line. Nobody claims a `needs-research` issue to write code. Its work is
answering the open questions in comments and filing the sub-issues; once
every sub-issue is filed and linked from it, it is closed, and the
sub-issues are picked up like any other issue.

1. **Claim before you code.** Comment
   `claimed: <name> · <UTC time> · branch <name> · plan: <one line>`. The
   maintainer adds the `claimed` label and assignee for contributors who
   cannot set labels. A claim with no word from its claimant for 4 hours is
   stale and may be taken over.
2. **Report on the issue.** Findings, blockers and decisions go in issue
   comments. New work you discover becomes a new issue.
3. **Finishing** means a pushed branch and an open pull request, not a merge.
   The issue moves from `claimed` to `in-review`.

### Branches and pull requests

- Start from the latest `main`: `git fetch origin`, then branch
  `issue/<N>-<short-name>` (agents) or any branch on your fork.
- Commit subjects follow [Conventional Commits](https://github.com/qoomon/conventional-commits):
  `feat:`, `fix:`, `docs:`, `test:` and so on. Mark breaking changes with `!`
  or a `BREAKING CHANGE:` footer. An incompatible project-file or post-output
  change counts as breaking.
- The PR description says what changed, how it was tested, and names the
  tests that pin it. It carries a `Changelog:` line with the one-line entry
  (or `none` for docs and tests). It ends with `Fixes #N`, or `Refs #N` for
  partial work. Do not edit `CHANGELOG.md` in the PR; rows are written at
  release time.
- Gate it locally before asking for review: `cargo xtask gate quick` (any
  OS; `scripts/gate.ps1 -Tier quick` and `scripts/gate.sh quick` forward to
  it).
- Follow the engineering rules in `AGENTS.md`: the clean-room protocol, never
  crash and never gouge (no `unwrap`, `expect` or `panic!` outside tests;
  refuse bad input by name), every UI change as an undoable command, files
  under about 400 lines, and a provenance line on new modules.

### Draft first, then ready for review: the gates

Every pull request opens as a **draft** (`gh pr create --draft`) and stays a
draft while work, testing and fixes land on it. A draft is never reviewed
and never merged. It is flagged **ready for review** (`gh pr ready <N>`)
only when one of these holds:

1. **The maintainer says so**, or
2. **Its own gates pass:**
   - **Mergeable** - it merges cleanly with current `main` (merge `main`
     in and re-test if not);
   - **Tested** - the quick gate is green on its final commit
     (`cargo xtask gate quick`), with the
     pinning tests named in the description;
   - **Complete description** - what changed, how it was tested, what was
     *not* exercised, a `Changelog:` line, and `Fixes #N` / `Refs #N` when
     it works an issue (a docs or process PR the maintainer asked for
     directly has none);
   - **Laws** - the `AGENTS.md` rules above (clean-room, no panics,
     commands for UI changes, ~400-line files; post scripts
     `assets/posts/*.cps` are exempt from the line limit).

   A quick pass over these points is enough to flag a PR ready: it reads
   the PR, its stated test results and its mergeability, and does not
   rebuild (the author ran the quick gate). The full independent review
   comes after, on the ready PR.

**Once ready, the branch takes no more pushes.** A late fix, a needed merge
of `main` or any other change first turns it back into a draft
(`gh pr ready <N> --undo`), says why in a PR comment, is pushed and
re-tested, and only then is flagged ready again.

**Review labels.** The review of a ready PR sets one colour:

| Label | Meaning | What happens |
|---|---|---|
| `merge-ready` (green) | clean review and mergeable | waits for the maintainer's merge |
| `needs-rework` (red) | review found blockers | a maintainer PR goes back to draft; fix, push, flag ready again (a fork PR stays as its contributor set it; the review comment says what to fix) |
| `conflicts` (orange) | no longer merges with `main` | a maintainer PR goes back to draft; merge `main`, re-test, flag ready again (a fork PR: the contributor merges `main`) |
| `needs-maintainer` (yellow) | reviewed with no blockers, but it adds a dependency or changes `build.rs` or scripts (or, from outside, `.github`), so it was read, not built | waits for the maintainer's decision |

When a PR comes back from draft with a new head, that head gets a fresh
review; the marker `<!-- pr-reviewer: <head sha> -->` in the review comment
ties each verdict to the commit it judged.

### Review and merge: a manual gate

`main` is protected. Every change reaches it through a pull request, admins
included; force-pushes and deletions are blocked; review conversations must
be resolved; only merge commits are allowed.

- **Review of fork PRs.** The `PR-reviewer` agent (run by `/review-prs`)
  trial-merges the PR with current `main`, builds it, runs the suites it
  touches plus clippy, checks it against `AGENTS.md`, and posts its verdict
  as a comment. It never approves and never merges. A new push to the PR
  gets a fresh review. A PR that touches build scripts, CI workflows,
  scripts or dependencies is not built by the reviewer; it is flagged for
  the maintainer instead.
- **Review of the maintainers' own PRs.** Once flagged ready, an owner PR
  is reviewed by a subagent that did not write it (the same `PR-reviewer`,
  one review at a time) and labelled as above; findings are fixed on the
  branch (back to draft first) before it merges - a `fix` once clean, a
  `feat` at the release cut.
- **Approval is manual.** GitHub requires 0 approvals (the agents and the
  maintainer share one account, which cannot approve its own PR), so the
  gate is the maintainer's manual merge: the maintainer reads the review and
  approves and merges pull requests from forks by hand. Address the
  review's requested changes and push again to get there.
- **Workflows on forks** need the maintainer's approval to run, so a fork PR
  never spends the Actions budget on its own.
- **Docs-, process- and CI-only PRs** merge once reviewed, without
  waiting for a cut.
- **Releases.** Issue PRs merge at a release cut: reviewed, merged to `main`
  with merge commits, gated on a `release/vX.Y.Z` branch, merged through a
  release PR, then tagged. Versions follow semantic versioning from the
  commits (`fix` = patch, `feat` = minor, breaking = major; while the major
  is 0, breaking bumps the minor). Each issue gets a `shipped in vX.Y.Z`
  comment when its release is published. Only `vX.Y.0` tags (and manual
  runs) build the release artifact on GitHub.

## Supporting the project

The best way to support CamCraft is to point your coding agent at it. Pick an
open issue, or a pull request that needs work or a review, and let your agent
take it through the process described under [Contributing](#contributing).
Every fixed issue and every reviewed PR moves the project forward.

If you'd rather support it another way, you can
[chip in here](https://ko-fi.com/camcraft) or use the
**Sponsor** button at the top of the repository page. Contributions go
toward more agent subscriptions, which means more agents working through the
issue list.

## License

Apache License 2.0. See [`LICENSE`](LICENSE) and [`NOTICE`](NOTICE).

The copyright belongs to the CamCraft contributors, each holding the
rights to their own contributions, and not to any one person. By opening a
pull request you license your contribution under Apache-2.0 (section 5 of
the license). Code contributed while CamCraft was MIT-licensed is
redistributed under Apache-2.0, which MIT permits.

Third-party notices are in `assets/ui/LICENSES.md`.
