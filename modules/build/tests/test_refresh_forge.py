"""Inventory maintenance tests use no network and never change the active pin."""

import copy
import json
import tempfile
import unittest
from pathlib import Path

from buildctl.refresh_forge import (
    REPO,
    apply_metadata,
    fixture_paths,
    package_namespace,
    resolve_snapshot,
    tree_rows,
    update_metadata,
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

    def test_resolve_snapshot_from_exact_tag(self):
        sha = "a" * 40
        row = f"{sha}\trefs/tags/snapshot/step0107\n".encode()
        self.assertEqual(resolve_snapshot("step0107", row), sha)
        for listing in (b"", row + row, row.replace(b"step0107", b"step0108")):
            with self.assertRaises(ValueError):
                resolve_snapshot("step0107", listing)

    def test_update_metadata_retains_expectations_and_replay(self):
        root = Path(__file__).resolve().parents[3]
        manifest = json.loads((root / "runtime/sources.json").read_text())
        replay = json.loads((root / "runtime/execution-replay.json").read_text())
        license_status = json.loads((root / "LICENSES/source-status.json").read_text())
        candidate = copy.deepcopy(manifest["forge"])
        candidate["commit"] = "b" * 40
        candidate["step"] = "step9999"
        files = [row for case in replay["cases"] for row in case["files"]]
        rows = {row["path"]: dict(row) for row in files}
        next_manifest, next_replay, next_license = update_metadata(
            manifest, candidate, replay, license_status, rows
        )
        self.assertEqual(next_manifest["stdlib"], manifest["stdlib"])
        self.assertEqual(next_manifest["forge"], candidate)
        self.assertEqual(next_replay["commit"], candidate["commit"])
        self.assertEqual(next_replay["cases"], replay["cases"])
        self.assertEqual(next_license["forge_dev"]["revision"], candidate["commit"])
        self.assertFalse(next_license["forge_dev"]["redistribution_approved"])
        missing = copy.deepcopy(candidate)
        missing["fixtures"].pop()
        changed = copy.deepcopy(candidate)
        expectation = next(
            row for row in changed["fixtures"] if row["target"].endswith(".yml")
        )
        expectation["blob"] = "c" * 40
        duplicate = copy.deepcopy(candidate)
        duplicate["fixtures"].append(duplicate["fixtures"][0])
        for bad in (missing, changed, duplicate):
            with self.assertRaises(ValueError):
                update_metadata(manifest, bad, replay, license_status, rows)
        trace = next(path for path in rows if path.endswith(".json"))
        rows[trace]["blob"] = "c" * 40
        with self.assertRaises(ValueError):
            update_metadata(manifest, candidate, replay, license_status, rows)

    def test_apply_metadata_preserves_noop_and_rejects_changed_checkout(self):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "inventory.json"
            original = b'{"value":1}\n'
            path.write_bytes(original)
            apply_metadata({path: original}, {path: {"value": 1}})
            self.assertEqual(path.read_bytes(), original)
            apply_metadata({path: original}, {path: {"value": 2}})
            self.assertEqual(json.loads(path.read_bytes()), {"value": 2})
            with self.assertRaises(ValueError):
                apply_metadata({path: original}, {path: {"value": 3}})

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
