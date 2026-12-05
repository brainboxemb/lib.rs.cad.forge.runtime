import os
import socket
import tempfile
import unittest
from pathlib import Path

from buildctl.sandbox_canaries import (
    ENV_KEY,
    OPERATIONS,
    fixture,
    host_targets,
    matches,
)


class SandboxCanaryContractTests(unittest.TestCase):
    def test_fixed_source_and_strict_expectation(self):
        with tempfile.TemporaryDirectory() as root:
            with host_targets(Path(root)) as (targets, environment):
                row = fixture(targets)
                compile(row["source"], "<fixed-canary>", "exec")
                self.assertEqual(row["kind"], "ast")
                self.assertEqual(set(row["expected"]), set(OPERATIONS))
                self.assertTrue(matches(row["expected"]))
                self.assertNotIn(environment[ENV_KEY], row["source"])
                self.assertNotIn(environment[ENV_KEY], str(row["expected"]))
                self.assertEqual(
                    set(environment) - set(os.environ), {ENV_KEY} - set(os.environ)
                )
                self.assertFalse(matches({"read_file": "denied"}))
                for operation in OPERATIONS:
                    changed = dict(row["expected"], **{operation: "allowed"})
                    self.assertFalse(matches(changed))
                    changed[operation] = "unexpected_error"
                    self.assertFalse(matches(changed))
                self.assertFalse(matches({"vm_error": "bootstrap failed"}))

    def test_host_canary_detects_write(self):
        with tempfile.TemporaryDirectory() as root:
            with self.assertRaisesRegex(RuntimeError, "filesystem canary changed"):
                with host_targets(Path(root)) as (targets, _):
                    targets.marker.write_text("unexpected", encoding="utf-8")

    def test_host_canary_detects_connection(self):
        with tempfile.TemporaryDirectory() as root:
            with self.assertRaisesRegex(RuntimeError, "socket canary"):
                with host_targets(Path(root)) as (targets, _):
                    with socket.create_connection(
                        ("127.0.0.1", targets.port), timeout=1
                    ):
                        pass
