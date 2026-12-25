## #8661 - A refused post gives its reason without the words of the gate and the engine

**Decided.** One function, `post_refusal::words::shop_text`, gives the words for each
place of the window that shows a refused or warned post. "post blocked", the count of
the warnings, the advice for MCP clients and the place and call stack of a script error
go. The raw text stays in MCP, scripts, the log and the folded "Gate report".

- **The mark "[script message]" stays** (#8383): it says that a text is not CamCraft's
  own. What stands after the first mark is not touched.
- **Nothing of CamCraft's own finding goes** (review of PR #8673). CamCraft's own part ends
  at the first script mark. The head is read at the start only. A script error is read only
  where the own part ends with "post engine: post script: ", and the name before it stays.
  The count is taken away in its exact form and place only; where two places can be the
  count, or the list is shorter than the number, all stays. So a name or a message with the
  gate's words can leave some of those words on the screen, but takes no finding away.
- **Dropped:** to change the text at its source. MCP clients and scripts read it, and the
  count and the head are of use there.

**Cost to change later:** one function and its table test.

## #8732 - Only the engine's own place goes from a script's reason

**Decided.** `script_reason` ends the text at the first `(<file>.cps:<line>:<column>)` that
the end of the text or a stack line follows. The engine's text has no new line (#8341), so a stack
line is four or more spaces and `at <name> (<place>)`. Before,
it ended at the first " (" with ".cps:" inside the brackets, or at the first four spaces and
"at ", so a script's own "(see shop.cps: line 12) - use tool 6" or "set A    at least 3 mm"
lost the words that tell the user what to do.

- **Why:** the engine writes its place and its stack at the end only, so only a place of that
  exact form at that position is the engine's. Two pins hold the two texts of the report.
- **Limit:** a script that ends its own message in such brackets, or writes a stack line of
  that form itself, loses that part, as before. "Gate report" has the full text.
- **Dropped:** to read the stack from the end back (the stack can be longer than any fixed
  count of lines).

**Cost to change later:** one function and its table test.
