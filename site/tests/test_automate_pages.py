# The automate pages against the sources (#5663). Provenance: our own checks of our own pages.
import re
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]


def read(path):
    return " ".join((ROOT / path).read_text(encoding="utf-8").split())


class AutomatePages(unittest.TestCase):
    def test_cli_page_quotes_the_script_argument_refusal(self):
        source = read("crates/app/src/cli.rs")
        quoted = re.search(r'eprintln!\("(camcraft-cli: script takes exactly one [^"]+)"\)', source)
        self.assertIsNotNone(quoted)
        self.assertIn(quoted.group(1), read("site/content/guide/automate/cli.md"))

    def test_cli_page_names_the_post_option_flag(self):
        self.assertIn("--post-option <key=value>", read("site/content/guide/automate/cli.md"))

    def test_cli_page_states_hurco_export_gauge_length_refusal(self):
        cli = read("site/content/guide/automate/cli.md")
        self.assertNotIn("Its result has `warnings`", cli)
        self.assertIn("refuses a tool whose holder states no gauge length", cli)

    def test_chat_panel_text_says_that_delete_tools_ask(self):
        self.assertIn("each `delete_` tool", read("site/content/guide/automate/mcp.md"))

    def test_ai_page_does_not_call_shipped_work_coming(self):
        self.assertNotIn("remain coming work", read("site/content/guide/automate/ai.md"))


if __name__ == "__main__":
    unittest.main()
