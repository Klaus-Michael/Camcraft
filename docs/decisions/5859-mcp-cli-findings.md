## #5859 - MCP, scripts and the CLI show the findings of a post as data (item I4)

**Decided.** A post that the gate or a warning refuses gives its findings
as data next to its text, and a written post gives its warnings the same
way. The shape is the one that `verify` returns: `op`, `move`, `kind`,
`message`, `blocks_post`, with `gate_kind` (and `ops`) for a gate problem.
The texts, the existing fields and which posts are refused do not change.

- **The refusal carries the findings inside the app.** The post's inner
  functions refuse with `posting::refusal::Refusal`: the reason, the engine
  warnings and the gate problems. The public functions that answer
  `Err(String)` stay and give the reason alone. No text is matched or split
  to find data. The findings never decide a refusal.
  The engine warnings of a swallowed record (#7820) and of a held Agie job
  are in its field `beside`, not in `findings`. The window groups `findings`
  in place of the reason, so there it could drop a part of the reason such
  as "the program is incomplete". Clients get the same JSON either way.
- **An MCP refusal carries them in `structuredContent`.** This answers open
  question 1 of the hand-over. The server gives each success its data in
  `structuredContent` next to the text, and the MCP specification
  (2025-06-18) allows both on a result with `isError: true`. So a refused
  `post` or `preview_post` keeps `content` byte for byte and adds
  `structuredContent: { reason, findings }`. `reason` repeats the text for
  a client that shows only the structured part. A refusal that has only a
  text (no operations, an unknown post, a stale operation) stays as it
  was: no empty list that reads as "no findings".
- **The other doors give the same object.** A refused `cam.post` throws an
  Error with `findings`. When the refusal ends a run, the CLI prints
  `{reason, findings}` as one JSON line on stdout, which was empty then;
  stderr does not change. `--ui call` and `--ui script` do the same.
- **A written post** has `findings` next to `warning`, always a list.
  `process -o` prints verify's report as before, with the new key
  `post_findings`. `preview_post` has `findings` next to `warnings`. The
  line that the stock simulation did not judge the program is no finding:
  it is in `not_judged`, as in the answers of `post` and `verify`.
- **`op` is the operation's label**, as `verify` gives it, so a client can
  join the two answers. Names are unique and each tool takes a label or a
  key. The message keeps the key that the text names.
- **The document preview posts records, not text.** Its warnings keep their
  data. The engine reads the records through their CL text, so the program
  is the same.

**A choice for the maintainers: the size.** #6126 made the refusal text
short (8 KB at most) when thousands of warnings hold a post. The findings
list has every warning, as `verify` and `preview_post` have, so such an
answer is long again for a client that shows the structured part. Measured
on the deep contour of the #6126 test (1176 warnings): the refusal text is
345 characters, the structured part 162659; `verify` gives 158947. The chat
panel of the app already drops `structuredContent` over its budget. A cap
with a count of the omitted findings, as the read-back report has, is
possible; it is not done, because a list that is cut can hide the finding
that a client looks for.

**Dropped.** A new read-only tool that returns the last refusal's findings
(a second call, and stale data if another post runs between); JSON inside
the error text (it changes the text); a second shape for the post path.

**Not in this PR.** The UI's use of the findings (I3), the read-back values
(I5), `get_readback` (its refusal keeps only the text) and the export gate
#5764.

**Cost to change later.** Low for the inside. The names `reason`,
`findings` and `post_findings` are read by clients and pinned by tests.
