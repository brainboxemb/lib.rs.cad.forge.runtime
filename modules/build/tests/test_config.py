"""Unit tests for the generic build graph and portable inventory."""

import json
import tempfile
import unittest
from pathlib import Path

from buildctl.config import load, resolve, select
from buildctl.sources import git_blob, patch_bytes, safe_path, verify


class ConfigurationTests(unittest.TestCase):
    def test_default_and_explicit_gate(self):
        config = load(Path("build.yml"))
        self.assertEqual(config["default_profile"], "fast")
        self.assertEqual(select(config)["profile"], config["selected_profile"])
        self.assertEqual(
            select(config, "fast")["actions"],
            ["validate", "python-style", "dependencies", "unit"],
        )
        self.assertEqual(select(config, "fast")["matrix"], [])
        runtime = select(config, "runtime")["actions"]
        self.assertEqual(runtime[-1], "runtime")
        self.assertLess(runtime.index("prepare-forge"), runtime.index("references"))
        self.assertNotIn("references", select(config, "fast")["actions"])
        self.assertEqual(select(config, "preview")["matrix"], ["windows-latest"])
        self.assertEqual(select(config, "preview")["secondary_profile"], "runtime")
        self.assertEqual(
            select(config, "qualify")["matrix"], ["windows-latest", "macos-latest"]
        )
        self.assertEqual(select(config, "qualify")["secondary_profile"], "runtime")
        self.assertEqual(select(config, "fast")["matrix"], [])
        self.assertEqual(select(config, "runtime")["platforms"], ["linux"])

    def test_cbpf_update_combines_required_actions_without_transport_stress(self):
        plan = select(load(Path("build.yml")), "cbpf-update")
        self.assertEqual(plan["matrix"], [])
        self.assertEqual(
            set(plan["actions"]),
            {
                "validate",
                "python-style",
                "forge-inventory",
                "dependencies",
                "unit",
                "prepare-forge",
                "references",
                "runtime",
                "wasmtime-source-input-build",
                "validation-guest-build",
                "execution-guest-build",
                "execution-replay-build",
            },
        )

    def test_unified_runtime_qualifies_one_guest_on_both_platforms(self):
        config = load(Path("build.yml"))
        plan = select(config, "unified-runtime")
        self.assertEqual(plan["matrix"], ["windows-latest"])
        self.assertEqual(plan["secondary_profile"], "unified-runtime-platform")
        self.assertEqual(plan["actions"][-1], "unified-runtime-build")
        self.assertIn("prepare-forge", plan["actions"])
        self.assertNotIn("validation-worker-build", plan["actions"])
        self.assertNotIn("validation-guest-build", plan["actions"])
        self.assertNotIn("execution-guest-build", plan["actions"])
        self.assertEqual(
            select(config, "unified-runtime-platform")["actions"], plan["actions"]
        )

    def test_extended_retains_unified_runtime_on_each_platform(self):
        config = load(Path("build.yml"))
        primary = select(config, "extended")
        self.assertEqual(primary["matrix"], ["windows-latest"])
        secondary = select(config, primary["secondary_profile"])
        for plan in (primary, secondary):
            self.assertEqual(plan["actions"].count("unified-runtime-build"), 1)
            self.assertIn("validation-worker-build", plan["actions"])
            self.assertIn("project-execution-build", plan["actions"])
        self.assertNotIn("unified-runtime-build", select(config, "fast")["actions"])

    def test_reject_cycle_and_unknown(self):
        with self.assertRaises(ValueError):
            resolve({"a": {"needs": ["a"]}}, ["a"])
        with self.assertRaises(ValueError):
            resolve({}, ["a"])

    def test_source_pins_match_portable_patches(self):
        manifest = json.loads(Path("runtime/sources.json").read_text())
        forge = manifest["forge"]
        self.assertRegex(forge["step"], r"^step[0-9]{4}$")
        self.assertRegex(forge["commit"], r"^[0-9a-f]{40}$")
        self.assertTrue(forge["package_version"])
        for group in ("files", "fixtures"):
            rows = forge[group]
            self.assertTrue(rows)
            self.assertEqual(len({row["target"] for row in rows}), len(rows))
            for row in rows:
                self.assertRegex(row["blob"], r"^[0-9a-f]{40}$")
                self.assertGreaterEqual(row["bytes"], 0)
        self.assertIn("cbpf/__init__.py", {row["target"] for row in forge["files"]})
        self.assertTrue(
            all(
                row["path"] == "src/" + row["target"]
                and row["target"].startswith("cbpf/")
                for row in manifest["forge"]["files"]
            )
        )
        self.assertTrue(
            all(
                row["path"].startswith(("examples/", "tests/"))
                for row in manifest["forge"]["fixtures"]
            )
        )
        self.assertEqual(
            manifest["stdlib"]["commit"], "a38bf3b54f78e3346f5a64e8b1201caeea4cc14b"
        )
        self.assertNotIn(
            "collections/_defaultdict.py",
            {row["target"] for row in manifest["stdlib"]["files"]},
        )
        stdlib = {row["target"]: row["blob"] for row in manifest["stdlib"]["files"]}
        self.assertEqual(
            stdlib["encodings/_win_cp_codecs.py"],
            "4f8eb886794404f4272c985166c789567e7fbda0",
        )
        self.assertEqual(
            stdlib["encodings/mbcs.py"], "baf46cbd4836bda6bb8ddccff7c282048383e0a2"
        )
        self.assertEqual(
            stdlib["encodings/oem.py"], "2c3426ba48ba5ad561b800336e65ec2d4c4ec006"
        )
        for patch in json.loads(Path("patches/rustpython/portable.json").read_text()):
            self.assertEqual(stdlib[patch["path"]], patch["blob"])

    def test_exact_patches_and_corrupt_source(self):
        data = b"x = 1\n"
        row = {
            "path": "test.py",
            "blob": git_blob(data),
            "bytes": len(data),
            "edits": [{"old": "x = 1", "new": "x = 2"}],
        }
        verify(data, row)
        self.assertEqual(patch_bytes(data, row), b"x = 2\n")
        with self.assertRaises(ValueError):
            verify(b"x = 3\n", row)
        with self.assertRaises(ValueError):
            patch_bytes(data, dict(row, edits=[{"old": "missing", "new": ""}]))

    def test_destination_guards(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            self.assertEqual(safe_path(root, "forge/model.py"), root / "forge/model.py")
            for name in ("../escape.py", "/root.py", "C:/file.py", "a\\b.py"):
                with self.assertRaises(ValueError):
                    safe_path(root, name)
