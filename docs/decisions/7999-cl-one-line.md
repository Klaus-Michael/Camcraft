## #7999 - The CL text keeps one record on each line

**What was decided**

1. `cnc_line::text` checks each record before it writes the CL text. A `TOOL` name, a `PARAM` name, a string `PARAM` value and a `WARN` text must hold no control character. A record that holds one is refused with `CncError::Text`, which names the record and the field.
2. The post engine (`Stream::records`), the post preview (`preview.rs`) and the app's post preview (`post_preview.rs`) call `cnc_line::text` in place of `cnc::serialize`.
3. `cnc::serialize` stays as it is for the tests that build CL text.
4. The guard refuses every control character (`char::is_control`), also a tab or a lone carriage return, which do not split a CL line. The tool rename and the operation labels refuse the same set.

**Why**

- A line break in one of those strings made `cnc::parse` read extra records. A tool name with a line break posted a move, `LIN 9 8 -50`, that no operation holds, with no diagnostic.
- A refusal is the visible outcome that the Prime Directive asks for. The program is not written.

**What was considered and dropped**

- **Replace each control character with a space at the writer.** It keeps the post running. It changes a name or a text with no word to the user.
- **Make `cnc::serialize` return a `Result`.** About 440 calls in the tests would change.
- **Check the names only where they enter (add, import, project load).** Those checks are #8000 (tool names) and are in place too. The writer guard covers each path, also a future one.
- **Refuse only `\n` and `\r`.** A tab in a TOOL name or a PARAM value posted as a space before, and in a WARN text as a tab. One rule for each control character matches the checks at the rename and the labels.

**Cost to change later**

One function and three call sites.
