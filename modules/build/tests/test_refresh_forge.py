"""Inventory maintenance tests use no network and never change the active pin."""

import json
import unittest
from pathlib import Path

from buildctl.refresh_forge import (
    REPO,
    fixture_paths,
    package_namespace,
    tree_rows,
    verify_snapshot,
)


class InventoryTests(unittest.TestCase):
    def test_retains_prior_targets_and_adds_explicit_pairs(self):
        old = {
            "step": "step0077",
            "fixtures": [
                {
                    "target": "custom/model.py",
                    "path": "step0077/tests/fixtures/custom.py",
                },
                {"target": "box/model.py", "path": "examples/box/model.py"},
            ],
        }
        paths = fixture_paths(old, ["loft"])
        self.assertEqual(
            paths,
            {
                "custom/model.py": "tests/fixtures/custom.py",
                "box/model.py": "examples/box/model.py",
                "loft/model.py": "examples/loft/model.py",
                "loft/expected-ir.yml": "examples/loft/expected-ir.yml",
            },
        )
        for case in ("box", "../outside", "a/b"):
            with self.assertRaises(ValueError):
                fixture_paths(old, [case])
        with self.assertRaises(ValueError):
            fixture_paths({"step": "step0077", "fixtures": old["fixtures"] * 2}, [])

    def test_snapshot_requires_exact_full_commit_and_tag(self):
        sha = "a" * 40
        row = f"{sha}\trefs/tags/snapshot/step0084\n".encode()
        verify_snapshot("step0084", sha, row)
        for step, revision, listing in [
            ("dev", sha, row),
            ("step0084", sha[:8], row),
            ("step0085", sha, row),
            ("step0084", "b" * 40, row),
            ("step0084", sha, row + row),
        ]:
            with self.assertRaises(ValueError):
                verify_snapshot(step, revision, listing)

    def test_live_inventory_uses_root_relative_paths_and_bound_license(self):
        root = Path(__file__).resolve().parents[3]
        forge = json.loads((root / "runtime/sources.json").read_text())["forge"]
        replay = json.loads((root / "runtime/execution-replay.json").read_text())
        self.assertEqual(REPO, "brainboxemb/lib.py.cad.cbpf")
        self.assertEqual(forge["repo"], REPO)
        self.assertEqual(replay["repo"], REPO)
        self.assertEqual(replay["commit"], forge["commit"])
        self.assertTrue(
            all(row["path"] == "src/" + row["target"] for row in forge["files"])
        )
        self.assertTrue(
            all(
                row["path"].startswith(("examples/", "tests/"))
                for row in forge["fixtures"]
            )
        )
        status = json.loads((root / "LICENSES/source-status.json").read_text())[
            "forge_dev"
        ]
        self.assertEqual(status["revision"], forge["commit"])
        self.assertEqual(status["license"], "UNKNOWN")
        self.assertFalse(status["redistribution_approved"])

    def test_package_namespace_is_explicit_and_unambiguous(self):
        for name in ("forge", "cbpf"):
            inventory = {"files": [{"target": f"{name}/__init__.py"}]}
            self.assertEqual(package_namespace(inventory), name)
        for targets in ([], ["other/a.py"], ["forge/a.py", "cbpf/a.py"]):
            with self.assertRaises(ValueError):
                package_namespace({"files": [{"target": target} for target in targets]})

    def test_exact_regular_git_objects_only(self):
        blob = "a" * 40
        entry = f"100644 blob {blob}\tsrc/forge/__init__.py\0".encode()
        self.assertEqual(tree_rows(entry), {"src/forge/__init__.py": blob})
        for invalid in (
            entry.replace(b"100644", b"120000"),
            entry.replace(b"src/", b"../"),
            entry + entry,
        ):
            with self.assertRaises(ValueError):
                tree_rows(invalid)
