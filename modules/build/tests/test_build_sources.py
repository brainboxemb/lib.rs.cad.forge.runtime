"""Deterministic source-fetch retry and exact-byte verification tests."""

import io
import json
import os
import tempfile
import unittest
import urllib.error
from pathlib import Path
from unittest.mock import patch

from buildctl.sources import git_blob, materialize, prepare


class SourceDownloadTests(unittest.TestCase):
    def setUp(self):
        self.directory = tempfile.TemporaryDirectory()
        self.addCleanup(self.directory.cleanup)
        root = Path(self.directory.name)
        self.cache = root / "cache"
        self.cache.mkdir()
        self.target = root / "target.py"
        self.data = b"pass\n"
        self.source = {"repo": "example/example", "commit": "a" * 40}
        self.row = {
            "path": "target.py",
            "bytes": len(self.data),
            "blob": git_blob(self.data),
        }
        self.cached = self.cache / self.row["blob"]

    def run_download(self):
        materialize(self.source, self.row, self.target, self.cache)

    @patch("buildctl.sources.time.sleep")
    @patch("buildctl.sources.urllib.request.urlopen")
    def test_transient_then_success_and_cache_hit(self, open_url, sleep):
        open_url.side_effect = [
            urllib.error.URLError(ConnectionResetError(10054, "reset")),
            urllib.error.HTTPError("url", 503, "busy", {}, None),
            io.BytesIO(self.data),
        ]
        self.run_download()
        self.assertEqual(open_url.call_count, 3)
        self.assertEqual([x.args[0] for x in sleep.call_args_list], [0.5, 1.0])
        self.assertEqual(self.target.read_bytes(), self.data)
        self.assertEqual(self.cached.read_bytes(), self.data)
        self.target.unlink()
        self.run_download()
        self.assertEqual(open_url.call_count, 3)
        self.assertEqual(self.target.read_bytes(), self.data)

    @patch("buildctl.sources.time.sleep")
    @patch("buildctl.sources.urllib.request.urlopen")
    def test_retry_exhausted(self, open_url, sleep):
        open_url.side_effect = TimeoutError("timeout")
        with self.assertRaises(TimeoutError):
            self.run_download()
        self.assertEqual(open_url.call_count, 3)
        self.assertEqual(sleep.call_count, 2)
        self.assertFalse(self.target.exists())
        self.assertFalse(self.cached.exists())

    @patch("buildctl.sources.time.sleep")
    @patch("buildctl.sources.urllib.request.urlopen")
    def test_permanent_http_error_is_not_retried(self, open_url, sleep):
        open_url.side_effect = urllib.error.HTTPError("url", 404, "missing", {}, None)
        with self.assertRaises(urllib.error.HTTPError):
            self.run_download()
        self.assertEqual(open_url.call_count, 1)
        sleep.assert_not_called()
        self.assertFalse(self.cached.exists())

    @patch("buildctl.sources.time.sleep")
    @patch("buildctl.sources.urllib.request.urlopen")
    def test_bad_content_is_not_retried_or_cached(self, open_url, sleep):
        open_url.return_value = io.BytesIO(b"fail\n")
        with self.assertRaisesRegex(ValueError, "Source mismatch"):
            self.run_download()
        self.assertEqual(open_url.call_count, 1)
        sleep.assert_not_called()
        self.assertFalse(self.target.exists())
        self.assertFalse(self.cached.exists())


class SourcePreparationTests(unittest.TestCase):
    def test_repeat_preparation_preserves_verified_frozen_tree(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            (root / "src").mkdir()
            local = root / "python/_forge_runtime"
            local.mkdir(parents=True)
            (local / "runner.py").write_bytes(b"pass\n")
            cache = root / ".cache/python-sources"
            cache.mkdir(parents=True)
            data = b"x = 1\n"
            blob = git_blob(data)
            (cache / blob).write_bytes(data)
            manifest = {
                "stdlib": {"repo": "example/python", "commit": "a" * 40, "files": []},
                "forge": {
                    "repo": "example/forge",
                    "commit": "b" * 40,
                    "step": "step0001",
                    "package_version": "0.1.0",
                    "files": [
                        {
                            "target": "forge/a.py",
                            "path": "a.py",
                            "blob": blob,
                            "bytes": len(data),
                        }
                    ],
                },
            }
            (root / "inventory.json").write_text(json.dumps(manifest), encoding="utf-8")
            (root / "patches.json").write_text("[]", encoding="utf-8")
            config = {
                "inventory": "inventory.json",
                "patches": "patches.json",
                "destination": "src/frozen",
            }
            evidence = root / "report.json"
            with patch("buildctl.sources._fetch") as fetch:
                prepare(root, config, evidence)
                frozen = root / "src/frozen/forge/a.py"
                os.utime(frozen, (1000000000, 1000000000))
                before = frozen.stat().st_mtime_ns
                old_report = evidence.read_bytes()
                prepare(root, config, evidence)
                self.assertEqual(frozen.stat().st_mtime_ns, before)
                self.assertEqual(evidence.read_bytes(), old_report)
                fetch.assert_not_called()
                # A changed generated destination must be restored from verified bytes.
                frozen.write_bytes(b"x = 9\n")
                prepare(root, config, evidence)
                self.assertEqual(frozen.read_bytes(), data)
                fetch.assert_not_called()
