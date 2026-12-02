"""Python output and lock-policy tests; no RustPython runtime required."""
import importlib.util
from pathlib import Path
import tempfile
import unittest

from buildctl.lock import versions

SPEC = importlib.util.spec_from_file_location("runtime_output", Path("python/_forge_runtime/output.py"))
MODULE = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(MODULE)


class OutputTests(unittest.TestCase):
    def test_bounded_utf8_text(self):
        log = MODULE.BuildLog()
        self.assertEqual(log.write("café"), 4)
        self.assertEqual(log.write("x" * 20000), 20000)
        self.assertEqual(len(log.text), 16384)
        self.assertTrue(log.truncated)
        self.assertTrue(log.text.startswith("café"))

    def test_lock_version_inventory(self):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "Cargo.lock"
            path.write_text('[[package]]\nname="example"\nversion="1"\n[[package]]\nname="example"\nversion="2"\n')
            self.assertEqual(versions(path, "example"), {"1", "2"})
            self.assertEqual(versions(path, "missing"), set())
