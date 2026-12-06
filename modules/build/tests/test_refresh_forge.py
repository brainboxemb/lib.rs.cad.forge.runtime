"""Inventory maintenance tests use no network and never change the active pin."""

import copy
import io
import json
import tempfile
import unittest
from contextlib import redirect_stdout
from pathlib import Path
from unittest.mock import patch

from buildctl import refresh_forge
from buildctl.refresh_forge import (
    REPO,
    apply_metadata,
    fixture_paths,
    git,
    package_namespace,
    record,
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

    def test_update_command_with_two_real_local_git_snapshots(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            upstream, runtime = root / "upstream", root / "runtime-checkout"
            for repo in (upstream, runtime):
                repo.mkdir()
                git(repo, "init", "-q")
                git(repo, "config", "user.name", "Fixture")
                git(repo, "config", "user.email", "fixture@example.invalid")

            def put(repo, path, text):
                target = repo / path
                target.parent.mkdir(parents=True, exist_ok=True)
                target.write_text(text, encoding="utf-8")

            def snapshot(step):
                put(upstream, "step.txt", step + "\n")
                git(upstream, "add", "-A")
                git(upstream, "commit", "-qm", step)
                git(upstream, "tag", "snapshot/" + step)
                return git(upstream, "rev-parse", "HEAD").decode().strip()

            put(
                upstream,
                "pyproject.toml",
                '[project]\nname="cbpf"\nversion="0.1.0"\n',
            )
            put(upstream, "src/cbpf/__init__.py", "x = 1\n")
            put(upstream, "examples/box/model.py", "model = 1\n")
            put(upstream, "examples/box/expected-ir.yml", "model: 1\n")
            put(upstream, "examples/box/connector-fixture.json", "[]\n")
            old = snapshot("step0107")
            tree = tree_rows(git(upstream, "ls-tree", "-r", "-z", old))
            source = record(
                upstream, tree, "src/cbpf/__init__.py", "cbpf/__init__.py"
            )
            fixtures = [
                record(upstream, tree, "examples/" + name, name)
                for name in ("box/expected-ir.yml", "box/model.py")
            ]
            replay = [
                record(upstream, tree, "examples/box/" + name, name)
                for name in ("model.py", "connector-fixture.json")
            ]
            for row in replay:
                del row["target"]
            files = {
                "runtime/sources.json": {
                    "schema": 1,
                    "stdlib": {},
                    "forge": {
                        "repo": REPO,
                        "commit": old,
                        "step": "step0107",
                        "package_version": "0.1.0",
                        "files": [source],
                        "fixtures": fixtures,
                    },
                },
                "runtime/execution-replay.json": {
                    "schema": 1,
                    "repo": REPO,
                    "commit": old,
                    "cases": [{"name": "box", "files": replay}],
                },
                "LICENSES/source-status.json": {
                    "forge_dev": {
                        "revision": old,
                        "license": "UNKNOWN",
                        "redistribution_approved": False,
                    }
                },
            }
            for path, data in files.items():
                put(runtime, path, json.dumps(data, indent=2) + "\n")
            git(runtime, "add", "-A")
            git(runtime, "commit", "-qm", "initial pins")
            put(upstream, "src/cbpf/future.py", "y = 2\n")
            put(upstream, "examples/box/model.py", "model = 1  # retained IR\n")
            new = snapshot("step0108")
            canonical = f"https://github.com/{REPO}.git"

            def local_git(work, *args):
                rewritten = [
                    upstream.as_uri() if arg == canonical else arg for arg in args
                ]
                return git(work, *rewritten)

            with (
                patch.object(refresh_forge, "ROOT", runtime),
                patch.object(refresh_forge, "git", local_git),
                redirect_stdout(io.StringIO()),
            ):
                with patch("sys.argv", ["refresh", "--step", "step0108", "--apply"]):
                    refresh_forge.main()
                actual = {
                    path: json.loads((runtime / path).read_text(encoding="utf-8"))
                    for path in files
                }
                updated = actual["runtime/sources.json"]["forge"]
                self.assertEqual(updated["commit"], new)
                self.assertEqual(
                    [row["target"] for row in updated["files"]],
                    ["cbpf/__init__.py", "cbpf/future.py"],
                )
                self.assertEqual(updated["fixtures"][0], fixtures[0])
                self.assertEqual(
                    actual["runtime/execution-replay.json"]["commit"], new
                )
                self.assertEqual(
                    actual["LICENSES/source-status.json"]["forge_dev"]["revision"], new
                )
                git(runtime, "add", *files)
                git(runtime, "commit", "-qm", "updated pins")
                before = {path: (runtime / path).read_bytes() for path in files}
                with patch("sys.argv", ["refresh"]):
                    refresh_forge.main()
                with patch("sys.argv", ["refresh", "--step", "step0108", "--apply"]):
                    refresh_forge.main()
                self.assertEqual(
                    {path: (runtime / path).read_bytes() for path in files}, before
                )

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
