import json
import re
import unittest
from pathlib import Path

ENGINE = Path(__file__).resolve().parent.parent / "engines" / "lince"


class EngineDirTest(unittest.TestCase):
    def test_makefile_targets(self):
        text = (ENGINE / "Makefile").read_text()
        targets = set(re.findall(r"^([A-Za-z_][\w-]*):", text, re.MULTILINE))
        for target in ("compile", "index", "serve", "clean"):
            self.assertIn(target, targets)

    def test_readme_sections(self):
        lines = (ENGINE / "README.md").read_text().splitlines()
        for section in (
            "## Tokenization",
            "## Scoring",
            "## Differences from Lucene",
            "## Documented count differences",
        ):
            self.assertIn(section, lines)

    def test_details_is_list_of_strings(self):
        details = json.loads((ENGINE / "details.json").read_text())
        self.assertIsInstance(details, list)
        self.assertTrue(details)
        for item in details:
            self.assertIsInstance(item, str)


if __name__ == "__main__":
    unittest.main()
