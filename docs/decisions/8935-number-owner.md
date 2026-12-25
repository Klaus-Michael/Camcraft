# 8935 - whose number a number field holds

## #8935 - a typed number that is left behind is dropped, with a word

**What was decided.** A number field takes the thing that it edits into its
id: the operation, tool, holder, setup, fixture or machine, by its entity,
and the document. When another thing takes the page before the number is
ended (Enter, Tab or a press beside the field), the number is dropped and the
status line says "`<name>`: the number that was typed there was not applied".
Mouse, Enter, Tab and Escape work as before.

**Why.** The number was kept by its place on the screen, so with equal stored
numbers it landed in the next thing, which nobody edited. The field alone
takes the id, not the page: the scroll, the groups and the tabs of a page stay
as the user left them.

**Considered and dropped.** Landing the number in the thing where it was
typed. The page is already of the other thing when the field goes, and a write
to an operation that is not on the page would be an edit that the user does
not see. A door that waits for the field can do this later, page by page.

**Cost to change later.** Small: `fields_owner.rs` is the one place that knows
that a number was left behind.
