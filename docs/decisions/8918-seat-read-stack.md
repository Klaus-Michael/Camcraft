## #8918 - The seat check reads the columns in at most 64 blocks

**Decided.** `read_columns` divides the columns of a stock into 64 blocks at most, for a grid of each size. A worker that
waits for a block takes the next one on top of its own stack, so the number of blocks is the bound on that stack.

**Why.** The loop had no lower limit for a block. The number of splits grew with the grid and with the number of workers,
and a debug build ran out of the 2 MB of a worker.

**Dropped.**

- Rows as items: the number of rows grows with the part, so the depth has no bound.
- A fixed number of columns for each block: the same.
- A larger stack for the shared pool: the depth still grows, only later. It also costs memory for each worker.

**Cost to change later.** One constant. More blocks use more than 64 workers, and need more stack.
