# 8626 - the lying bar is exact: the spare-vise rows follow the exact-bar law

## #8626 - the spare-vise test follows #8513's exact lying bar, and the #8475
## rule keeps its pin on the tilted stock

**What was decided.** The #8475 test `a_clamp_at_a_stock_that_is_read_to_a_cell_does_not_excuse_the_vise`
was red on `main` after #8475 and #8513 both landed. It is updated to the
law #8513 made true, and the rule of #8475 keeps a pin on stock that is
still read to a cell:

- On the exact cut lying bar (`seen::flat_on_a_bar`, faces read to 0.02 mm),
  the new test `steel_beside_a_cut_lying_bar_excuses_the_vise_only_when_it_touches`
  pins: steel that touches (0 mm off, the contact limit is 0.04 mm) excuses
  the empty vise — it becomes a Note, not a Hold — and steel 0.05 mm or
  1 mm off leaves the vise held.
- The old test name stays as the pin on `alone::tilted()`: the faced block
  turned by 30 degrees about X in Setup2, whose sides are read to a cell
  (0.625 mm). An imported mesh stands at its turned side edge
  (`y = 26.86·cos30 + 13.5·sin30`, from that edge plus the offset outward),
  and the vise at the right height stays held at 0 mm and 1 mm off, with the
  hold text "read to 0.625 mm only". `tilted()` becomes `pub(super)` for it.

**Why.** #8513 made the lying bar the last standard stock shape whose exact
read was destroyed at construction, so the old expectation described a stock
shape that no longer exists. Two independent measurements on `main`
4a572670ed (the distance tables qsmits posted on #8626, and the maintainer
session's probe of the failing test on the joint tree) show the 1 mm case
leaves the vise held on `main`: the code is right and the test was out of
date, so the fix is a test change with no source file touched (issue
checklist item 1). The pin on `tilted()` keeps checklist item 2: a stock
shape that is still read to a cell keeps the #8475 rule under test, and the
row goes red when the `s.held.exact() || is_chuck(t)` condition of
`seat_check_alone.rs` is taken out (measured by qsmits on the end-face
placement of the mesh).

**Considered and dropped.** (1) Changing `seat_check_alone.rs` or the vise
wording: dropped — both measurements show the code on `main` is correct, and
a change would weaken a verified rule. (2) A new fixture that drops the
exact history (a clip under the stock, a budget-refused cut): dropped —
`tilted()` is an existing, already tested cell-read shape (0.625 mm), the
"another cut shape" the issue names. (3) Keeping the "read to" assertion on
the exact bar: dropped — an exact stock has no cell reading to report, and
that suffix is the whole point of the cell-read case. (4) Opening the PR as
a draft: dropped on the maintainer session's explicit order of
2026-12-24 ("open the PR READY").

**Cost to change later.** If a future change makes the tilted block exact,
the pin's "read to 0.625 mm only" expectation fails and the pin must move to
whatever stock shape is still read to a cell. The bar rows follow the
contact band; a tolerance change moves the 0.05 mm row, not the 1 mm row.
The mutation check of this exact side-edge placement is qsmits's pending
result on #8626; if it does not cover this placement, the mesh must move to
a face of the block (the end face at X 32 was measured red under the
mutation).