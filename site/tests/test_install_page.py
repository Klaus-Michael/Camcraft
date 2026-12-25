"""Provenance: first-install path for a user who is not a developer (#6360).

Plain file reads of the README and the install page; no site build.
"""

from pathlib import Path
import re
import unittest

ROOT = Path(__file__).resolve().parents[2]
INSTALL = (ROOT / "site/content/guide/getting-started/install.md").read_text()
README = (ROOT / "README.md").read_text()


def before(text, first, second):
    a, b = text.find(first), text.find(second)
    return a != -1 and b != -1 and a < b


class InstallPageTests(unittest.TestCase):
    def test_install_page_starts_with_which_file(self):
        self.assertRegex(INSTALL, r"(?m)^## Which file do I download")
        self.assertTrue(before(INSTALL, "## Which file do I download", "\n## Windows"))
        self.assertTrue(before(INSTALL, "## Which file do I download", "\n## Linux"))

    def test_install_page_has_per_system_steps_and_warnings(self):
        for item in ("SmartScreen", "More info", "Run anyway", "Open Anyway",
                     "You do not need a GitHub account", "Source code",
                     "Apple Silicon", "Properties", "Other formats"):
            with self.subTest(item=item):
                self.assertIn(item, INSTALL)

    def test_install_page_ends_with_next_first_part(self):
        tail = INSTALL.strip().splitlines()[-1]
        self.assertIn("Next: your first part", tail)
        self.assertIn("@/guide/getting-started/first-run.md", tail)

    def test_readme_download_block_above_what_it_does(self):
        what = "## What it does"
        for item in ("releases/latest", "-setup.exe", ".dmg", ".AppImage",
                     "macos-arm64.dmg", "Apple Silicon", "## Download"):
            with self.subTest(item=item):
                self.assertTrue(before(README, item, what))
        self.assertRegex(README, r"(?m)^## For developers")
        self.assertTrue(before(README, "## For developers", "cargo build --release -p camcraft-ui"))
        for note in ("pre-1.0", "dry-run"):
            with self.subTest(note=note):
                self.assertTrue(before(README, note, what))

    def test_readme_rust_version_matches_the_workspace(self):
        cargo = (ROOT / "Cargo.toml").read_text()
        match = re.search(r'(?m)^rust-version = "([^"]+)"', cargo)
        self.assertIsNotNone(match)
        version = match.group(1)
        self.assertRegex(README, rf"Rust {re.escape(version)} or newer")

    def test_removed_readme_formats_are_on_site_page(self):
        for item in ("DEB", "RPM", "TAR.GZ", "AppImage", "snap install --dangerous",
                     "flatpak install --user", "flatpak run io.github.NeoTech.Camcraft",
                     "pkg.tar.zst", "makepkg -si", "ZIP", "portable zip",
                     "camcraft-ui.exe", "Open Anyway", "TESTING.md"):
            with self.subTest(item=item):
                self.assertIn(item, INSTALL)


if __name__ == "__main__":
    unittest.main()
