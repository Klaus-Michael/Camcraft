## #8386 - The browser app reads one clock, and a test holds it

**Decided:** each source of `camcraft-app` and `camcraft-ui` that can run in
the browser reads `camcraft_app::clock::Instant`. A unit test of the clock
module scans both crates and names each file that reads std's `Instant`. Files
that are native only are in a list with the reason.

**Why:** std's `Instant::now()` panics on `wasm32-unknown-unknown`. The live
approval window called it in each frame, so the browser app of 0.33.0 stopped
on its first frame. The build was green, because a build does not start the
app.

**Dropped:** clippy `disallowed-methods`, because it cannot tell the native
files from the shared ones without an `allow` in each of them. A browser test
in CI: it needs a browser on the runners, which is a separate decision.

**Cost to change later:** low. The list and the scan are in one test.
