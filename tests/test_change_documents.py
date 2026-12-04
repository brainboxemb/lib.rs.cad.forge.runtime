"""Guard runtime-local change identities and the discoverable index."""
from pathlib import Path
import re
import unittest


class ChangeDocumentTests(unittest.TestCase):
    def test_change_ids_titles_and_index(self):
        directory = Path(__file__).resolve().parents[1] / "docs" / "changes"
        index = (directory / "README.md").read_text(encoding="utf-8")
        ids = []
        for path in sorted(directory.glob("*.md")):
            if path.name == "README.md":
                continue
            with self.subTest(path=path.name):
                match = re.fullmatch(r"(\d{4})-[a-z0-9][a-z0-9-]*\.md", path.name)
                self.assertIsNotNone(match)
                number = match.group(1)
                ids.append(int(number))
                title = path.read_text(encoding="utf-8").splitlines()[0]
                self.assertTrue(title.startswith(f"# Change {number} — "))
                self.assertIn(f"]({path.name})", index)
        self.assertEqual(ids, list(range(1, len(ids) + 1)))
        indexed = re.findall(r"\]\((\d{4}-[a-z0-9-]+\.md)\)", index)
        self.assertCountEqual(indexed, [p.name for p in directory.glob("*.md") if p.name != "README.md"])
