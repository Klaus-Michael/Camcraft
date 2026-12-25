## #8377 - each test post helper posts into a temp folder of its own

**Recommended default, taken unattended** (AGENTS.md "Autonomous Work
Law"). The maintainer can overturn it.

**What was decided.** Three test helpers posted to one temp name per
process: `assert_same_local_xy` in `tilt_a180_routes.rs`
(`camcraft_2599_<pid>.nc`, three callers), `posted_xy` in
`tilt_basis0_edited_file.rs` (`camcraft_2739_<pid>.nc`, two callers) and
`turns_a_first` in `posting_rotaries_first.rs` (`camcraft_3100_<pid>.nc`,
two callers). Tests of one binary run on threads of one process, so one
test's `remove_file` could land between the writer's metadata read and its
write-permission open in another test (`posting_write::previous`). The
writer then refuses with `No such file or directory`, which is the
failure the issue saw. Each helper now posts to `post.nc` inside a
`tempfile::tempdir()` of its own call. The folder is removed when the
helper returns, also when it panics. No product code changes.

**Why this shape.** A fresh temp folder is unique by construction, for
each call, thread and process, with no tag to keep distinct by hand. It
also cleans up on a panic, where the old `remove_file` after the post was
skipped. `tempfile` is already a dev-dependency of `camcraft-app`, so no
dependency is added.

**Considered and dropped.**

1. A tag argument in the file name (the issue's smallest fix). It works
   while each caller passes a different tag; a copied call with the same
   tag brings the race back, and nothing checks that. The temp folder
   needs no such care.
2. A process-wide counter in the name. Unique too, but it needs a
   `static` in each of the three files and leaves the cleanup as it was.

**Pins.** One test in each file puts a folder at the old shared name of
that file and runs the helper: on `main` the post is refused (`Is a
directory`), so the helper no longer shares that name with any test.
The pins do not catch a move to a *different* fixed shared name; the
mutation table of the PR records this.

**Cost to change later.** None: test code only.
