"""Check package identity, declared metadata and bounded notice collection."""

import tempfile
import unittest
from pathlib import Path

from buildctl.dependency_licenses import summarize_graph


class DependencyLicensesTests(unittest.TestCase):
    def fixture(self, root):
        for name in ("local", "dep", "unused"):
            directory = root / name
            directory.mkdir()
            (directory / "Cargo.toml").write_text("", encoding="utf-8")
        (root / "dep/LICENSE-MIT").write_text("test notice", encoding="utf-8")
        (root / "outside.txt").write_text("not a package notice", encoding="utf-8")
        packages = [
            {
                "id": "local",
                "name": "local",
                "version": "0.1.0",
                "source": None,
                "manifest_path": str(root / "local/Cargo.toml"),
                "license": "MIT",
            },
            {
                "id": "dep",
                "name": "dep",
                "version": "1.0.0",
                "source": "registry+test",
                "manifest_path": str(root / "dep/Cargo.toml"),
                "license": "MIT OR Apache-2.0",
                "license_file": "../outside.txt",
            },
            {
                "id": "unused",
                "name": "unused",
                "version": "1.0.0",
                "source": "registry+test",
                "manifest_path": str(root / "unused/Cargo.toml"),
            },
        ]
        nodes = [
            {"id": "local", "features": [], "deps": [{"pkg": "dep"}]},
            {"id": "dep", "features": ["z", "a"], "deps": []},
        ]
        lock = [
            {"name": "local", "version": "0.1.0"},
            {
                "name": "dep",
                "version": "1.0.0",
                "source": "registry+test",
                "checksum": "abc",
            },
        ]
        return {
            "packages": packages,
            "resolve": {"root": "local", "nodes": nodes},
        }, lock

    def test_graph_uses_locked_identity_and_relative_notice_paths(self):
        with tempfile.TemporaryDirectory() as temporary:
            metadata, lock = self.fixture(Path(temporary))
            rows = summarize_graph(metadata, lock)
            self.assertEqual([row["name"] for row in rows], ["dep", "local"])
            self.assertEqual(rows[0]["features"], ["a", "z"])
            self.assertEqual(rows[0]["declared_license"], "MIT OR Apache-2.0")
            self.assertEqual(
                [item["path"] for item in rows[0]["notice_files"]], ["LICENSE-MIT"]
            )
            self.assertEqual(len(rows[0]["notice_files"][0]["sha256"]), 64)
            self.assertNotIn(temporary, str(rows))

    def test_reject_unlocked_dependency(self):
        with tempfile.TemporaryDirectory() as temporary:
            metadata, lock = self.fixture(Path(temporary))
            with self.assertRaisesRegex(ValueError, "not in committed lock"):
                summarize_graph(metadata, lock[:1])
