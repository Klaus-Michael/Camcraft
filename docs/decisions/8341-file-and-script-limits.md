## #8341 - Bounded file reads, a step budget for post scripts, output byte limits, and marked script text

- **What was decided**:
  1. **Bounded file reads**: `read_bounded_bytes` / `read_bounded_text` (`camcraft_post::data_dir`) read a regular file up to a byte limit: projects `MAX_PROJECT_BYTES` = 4 GiB (the limit of a model file), machine and post files `MAX_BYTES` = 4 MiB, fixture/component/holder/tool libraries `MAX_LIBRARY_BYTES` = 1 GiB, DXF `drawing::ImportLimits::default().max_bytes`, STEP tool bodies `import::MAX_FILE_BYTES`. A symbolic link that the user selects is followed, as `std::fs::read` does. Only the NC path of the MCP simulation refuses a link (`read_bounded_regular_file`). Each error names the file and keeps its `ErrorKind`.
     **A file that CamCraft writes opens again**: projects and libraries hold meshes as text (about 380 bytes for one facet in a project, about 200 in a fixture library), so their limits are far above an ordinary model. The writers of projects, libraries, machines and posts check the same constant (`check_written_size`) and refuse by name before the old file is touched.
  2. **A step budget for top-level code** (`js_limits.rs`): the top-level code of a script runs in slices of 65,536 VM steps (`Script::evaluate_async_with_budget` of Boa 0.21.1) and stops at `TOP_LEVEL_STEPS` = 200 million. A script cannot catch the stop. It is a count, not a time: the same script gets the same answer on a busy computer. The limit ends with the top-level code; hooks keep the loop, recursion and stack limits that they had.
  3. **A listing judges each script alone**: each script has its own full budget. A listing also stops at `MAX_SCAN_FILES` = 256 files, `MAX_SCAN_BYTES` = 32 MiB or `LISTING_STEPS` = 800 million steps. The files are sorted first. A file past a total limit keeps its row, which says that it was not read, and it can still be selected by its path. The machine folder does the same for files and bytes.
  4. **Built-in calls**: `repeat`, `padStart` and `padEnd` make at most 1 MiB, `join` takes at most 131,072 items and gives at most 4 MiB, `sort` / `toSorted` take at most 16,384 items. `eval` and `new Function` are refused.
  5. **Output and messages**: one line 65,536 bytes, the program 4 to 64 MiB by its record count, 1,024 messages of 4,096 bytes, 65,536 message bytes in total. The checks are in JS closures and again in Rust at the drain, so `OUT.push` and `try`/`catch` do not pass them.
  6. **Script text is marked**: `message()` text and the text of a script error (`PostError::shown`) get the prefix `[script message] `, lose control characters and are cut at 512 bytes in refusals and MCP results. `PostOutput.warnings` keeps the raw data for the UI findings.
- **Why**: a very large file, or a script with a hang in its top-level code, stopped the window. A limit must refuse only the input that is over it, and it must stop the work while it runs.
- **What stays open**:
  - Boa 0.21.1 does not count a function that a built-in calls back (`forEach`, a getter, a `sort` comparator). The loop limit of 1,000,000 for each call still bounds that code, but nested calls inside a callback can run for a long time.
  - String addition has no limit: `a += a` in a loop doubles the string each time. Boa has no limit for the size of a string or of the heap.
- **Considered and dropped**:
  - A wall-clock limit (2 s for a script, 3 s for a listing), the first version of this change: a busy computer refused valid posts, and one slow script stopped the posts after it.
  - The `fuzz` feature of Boa, which counts each instruction, callbacks included: it adds the new crate `arbitrary`, and Boa describes it as a fuzzing aid.
  - `MAX_BYTES` (4 MiB) for projects and libraries: real ones can be larger.
  - 64 MiB for projects and 16 MiB for libraries, an earlier version of this change: an STL of 10 MB (200,000 facets) made a project of 76 MB that saved and did not open again.
  - No limit in the save, only a higher limit in the read: a model near the import limit of 30,000,000 facets makes a project over 4 GiB.
  - Marked text inside `PostOutput.warnings`: it would change the UI finding labels and the `WarnInfo` match.
- **Cost to change later**: Low; every cap is one constant in `data_dir.rs`, `js_limits.rs`, `js_host.rs` or `engine/output.rs`.
