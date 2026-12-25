## #8491 - the kept heights follow each setup that the stock comes through

**Chosen.** The key of the kept heights has the chain of a setup that takes
its stock from the setup before it: the name, the stock and the carry inputs
of each setup up to it, and the reason if the chain is broken. The reason
follows the machines of the setups too, so the key does not copy them. A
setup with its own stock has no chain in its key and pays nothing more.

**Why.** The top of a taken-over stock is read through all the setups before
it. The key had only the shown setup and the first one, so a change in the
middle left an old height on the page and its warning was missing.

**Dropped.**
- The document version as the key: each edit of a program would read all the
  heights again.
- A copy of each setup record: it holds the machine, and the key is made many
  times in a frame.

**Not covered.** Nothing in the program: generation, the checks and the post
read the heights themselves.

**Cost to change later.** Low: `crates/ui/src/height_memo_chain.rs`.
