## #8490 - The first-traverse warnings follow the mounted post file's content

**What was decided.** The cache key of the operation page's first-traverse
warnings and the key of the post hold carry the SHA-256 digest of the text
of the mounted post script, not the file's modified time. A mounted file
post whose script does not read carries a fixed marker digest, so its key
moves when the file goes away or breaks. A builtin post carries `None`: its
text is interned once per process.

**Why.** An edit of the post file outside the app moves no observed ECS
component: the path signature and the first-traverse revision stay, and the
edit can keep the file's modified time. The cached warnings and the hold key
then stay on the old post, and the page shows warnings the new script would
not give, or misses new ones. The trust that a shipped post starts at the
top of the axis reads the script text against a compile-time digest, so the
text is the input that decides; the key follows the input.

**Considered and dropped.**

- The modified time (the old hold key): the reported repro keeps the time;
  a same-length comment edit is invisible to it.
- Modified time and size together: the same repro defeats size when the edit
  replaces characters one to one.
- A stat fast path before the digest read: it would skip the digest exactly
  when time and size are unchanged, which is the reported repro.

**Cost to change later.** Every read of the cached warning reads the small
post file and compares its text with the kept text (about 0.010 ms per
read); only a changed text computes a new SHA-256 (about 0.5 ms). A still
frame computes no digest, and the counter test
`a_still_frame_computes_no_script_digest` pins it. The text still decides
the key: a time-preserving edit moves the hold key, which is the whole
point of this change.

## Review fix of the frame-cost BLOCKER (2026-12-24)

**Chosen.** The kept script cache
(`crates/app/src/operation/first_traverse_script_cache.rs`): the last text
and its digest per post path; SHA-256 runs only when the read text differs
from the kept text; a per-path compute count feeds the counter test. The
review NIT rides the same head: the cached warning read takes the `setup`
field in place instead of cloning the whole operation.

**Why.** The first counted review of head
928f883475b7c16a22f2bdc09bffad61d02dcfd8 measured a cache hit re-reading
and re-hashing the mounted script: 34 digests per still frame at 10
operations, about 17 ms, against the "Frame cost" rule (frame target under
10 ms; a still frame computes nothing). Read and compare keeps the key on
the text at about 0.3 ms per still frame.

**Dropped.** Keep the per-call digest: the review measurement shows it
misses the frame rule. A (len, mtime) fast path before the digest: the
reported repro keeps the modified time (above).