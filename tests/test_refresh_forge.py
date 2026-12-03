"""Inventory maintenance tests use no network and never change the active pin."""
import unittest
from buildctl.refresh_forge import fixture_targets, fixture_paths, tree_rows, NEW_CASES


class InventoryTests(unittest.TestCase):
    def test_retains_prior_targets_and_adds_eight_pairs(self):
        old = {"fixtures": [{"target": f"case{i}/model.py"} for i in range(75)]}
        result = fixture_targets(old)
        self.assertEqual(len(result), 91)
        self.assertTrue(set(r["target"] for r in old["fixtures"]) <= set(result))
        for case in NEW_CASES:
            self.assertIn(f"{case}/model.py", result)
            self.assertIn(f"{case}/expected-ir.yml", result)
        with self.assertRaises(ValueError):
            fixture_targets({"fixtures": old["fixtures"][:-1]})

    def test_preserves_non_example_source_locations(self):
        old = {"step": "step0063", "fixtures": [
            {"target": f"case{i}/model.py", "path": f"step0063/tests/fixtures/case{i}.py"}
            for i in range(75)]}
        paths = fixture_paths(old)
        self.assertEqual(paths["case0/model.py"], "step0077/tests/fixtures/case0.py")
        self.assertEqual(paths["tube_round/model.py"], "step0077/examples/tube_round/model.py")

    def test_exact_regular_git_objects_only(self):
        blob = "a" * 40
        entry = f"100644 blob {blob}\tstep0077/src/forge/__init__.py\0".encode()
        self.assertEqual(tree_rows(entry), {"step0077/src/forge/__init__.py": blob})
        for invalid in (entry.replace(b"100644", b"120000"),
                        entry.replace(b"step0077/", b"../"), entry + entry):
            with self.assertRaises(ValueError):
                tree_rows(invalid)
