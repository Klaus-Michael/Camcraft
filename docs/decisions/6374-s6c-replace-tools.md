## #6374 - The tools that replace and restore threads (slice S6c)

**Decided.**

1. **Two MCP tools, nothing else.** `replace_threads` and `restore_threads` take
   a model and a list of thread ids. Both are all or nothing and one undo step.
   They call `EditThreadCallouts`; no rule of the geometry or of the refusals is
   new here. The answer is the `list_threads` readout, with the ids that
   changed and their tap-drill sizes.
2. **The readouts say it.** `list_threads` gives state `replaced`, the thread,
   the tap-drill size and the operations that cut it (`cut_by`). `detect_holes`
   and the operation notes say that a hole is the bore of a replaced thread.
   A model whose callouts do not match its facets says `callouts_stale`.
3. **A re-import says what it dropped.** The answer of `import_model` names the
   number of callouts that the new mesh removed.
4. **`cut_by` is empty or not known, never mixed.** With an operation that is not
   generated or not current there is no path to read. `cut_by` is then null and
   `cut_by_unknown` names the operation.
5. **`replaceable` is the rule of the replacement.** Both use one function, so a
   left-hand thread or one that is not verified reads `false`.
6. **The tool text says that the model changes.** The helical thread is gone
   from the geometry, and each operation on the model must be generated again.

**Why.** A thread that the user replaces and cannot see in a readout would look
like a plain hole. The tools add no way to a replacement that the command does
not allow already.

**Dropped.** A "replace all" argument: the ids come from `list_threads`, so the
caller names each thread it changes.

**Cost to change.** One file and the three readouts.

## #6374 - `replaceable` says false, and why, when replace_threads would refuse

**Decided.** A find with no thread profile in its record (an older record), and
each find of a tagged fixture, read `replaceable: false` with
`not_replaceable_reason`. One function states the rule, and the readout and the
command can not differ.

**Why.** An agent that reads `replaceable: true` calls the tool and gets a refusal.

**Dropped.** Changing `state`: it names the match of the size, and it stays so.

**Cost to change.** One function and one key.
