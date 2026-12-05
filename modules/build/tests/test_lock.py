"""Cargo lock policy tests; no Rust compiler required."""
from pathlib import Path
import tempfile
import unittest

from buildctl.lock import versions


class LockTests(unittest.TestCase):
    def test_lock_version_inventory(self):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "Cargo.lock"
            path.write_text('[[package]]\nname="example"\nversion="1"\n[[package]]\nname="example"\nversion="2"\n')
            self.assertEqual(versions(path, "example"), {"1", "2"})
            self.assertEqual(versions(path, "missing"), set())
