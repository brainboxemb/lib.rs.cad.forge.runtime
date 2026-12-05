"""Generated source equality uses bytes, not timestamps or a cached manifest."""

import os
import tempfile
import unittest
from pathlib import Path

from buildctl.generated import sync_tree


class GeneratedTreeTests(unittest.TestCase):
    def test_equal_tree_retains_file_times_and_changed_bytes_replace(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            source, dest = root / "source", root / "dest"
            source.mkdir()
            (source / "empty").mkdir()
            (source / "module.py").write_bytes(b"x = 1\n")
            self.assertTrue(sync_tree(source, dest))
            old = dest / "module.py"
            os.utime(old, (1000000000, 1000000000))
            before = old.stat().st_mtime_ns
            self.assertFalse(sync_tree(source, dest))
            self.assertEqual(old.stat().st_mtime_ns, before)

            # Same size and timestamp but different bytes must not pass.
            (source / "module.py").write_bytes(b"x = 2\n")
            os.utime(source / "module.py", (1000000000, 1000000000))
            self.assertTrue(sync_tree(source, dest))
            self.assertEqual(old.read_bytes(), b"x = 2\n")
            self.assertNotEqual(old.stat().st_mtime_ns, before)
            (dest / "stale.py").write_bytes(b"pass\n")
            self.assertTrue(sync_tree(source, dest))
            self.assertFalse((dest / "stale.py").exists())
            self.assertTrue((dest / "empty").is_dir())

    def test_reject_overlapping_directories_and_links(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            source = root / "source"
            source.mkdir()
            with self.assertRaisesRegex(ValueError, "Overlapping"):
                sync_tree(source, source / "dest")
            external = root / "external"
            external.write_bytes(b"secret")
            try:
                (source / "link").symlink_to(external)
            except OSError:
                self.skipTest("symlinks unavailable")
            with self.assertRaisesRegex(ValueError, "Link"):
                sync_tree(source, root / "dest")
