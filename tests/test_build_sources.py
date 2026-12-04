"""Deterministic source-fetch retry and exact-byte verification tests."""
import io
import tempfile
import unittest
import urllib.error
from pathlib import Path
from unittest.mock import patch

from buildctl.sources import git_blob, materialize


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
        self.row = {"path": "target.py", "bytes": len(self.data), "blob": git_blob(self.data)}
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
