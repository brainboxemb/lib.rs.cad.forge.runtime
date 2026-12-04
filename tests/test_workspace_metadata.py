"""Cargo's standard workspace inheritance is the release identity source."""
from pathlib import Path
import tomllib
import unittest


class WorkspaceMetadataTests(unittest.TestCase):
    def test_common_metadata_and_direct_dependencies(self):
        root = tomllib.loads(Path("Cargo.toml").read_text(encoding="utf-8"))
        workspace = root["workspace"]
        self.assertEqual(workspace["package"]["license"], "MIT")
        self.assertFalse(workspace["package"]["publish"])
        self.assertEqual(workspace["dependencies"]["wasmtime"]["version"], "=48.0.10")
        self.assertEqual(workspace["dependencies"]["rustpython-vm"]["rev"],
                         "a38bf3b54f78e3346f5a64e8b1201caeea4cc14b")
        for path in [Path("Cargo.toml"), *(Path(p)/"Cargo.toml" for p in workspace["members"])]:
            member = tomllib.loads(path.read_text(encoding="utf-8"))
            for key in ("version", "license", "edition", "rust-version", "publish"):
                self.assertEqual(member["package"][key], {"workspace": True})
            for name, dependency in member["dependencies"].items():
                self.assertIn(name, workspace["dependencies"])
                self.assertTrue(dependency["workspace"])
