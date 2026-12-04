"""Reject any change of the consumer's accepted dependency identities."""
import unittest

from buildctl.config import load, select
from buildctl.git_consumer import CONSUMER, verify_lock
from pathlib import Path


class GitConsumerTests(unittest.TestCase):
    def setUp(self):
        self.rev = "a" * 40
        self.external = {"name": "serde_json", "version": "1.0.154",
                         "source": "registry+example", "checksum": "abc"}
        self.members = [{"name": name, "version": "0.1.0"}
                        for name in ("forge-runtime", "forge-wasmtime-probe")]
        self.workspace = [*self.members, self.external]
        self.consumer = [{"name": CONSUMER, "version": "0.0.0"},
                         *[dict(row, source="git+file:///runtime?rev=" + self.rev + "#" + self.rev)
                           for row in self.members], dict(self.external)]

    def test_exact_consumer_graph(self):
        self.assertEqual(verify_lock(self.workspace, self.consumer, self.rev), 1)
        for key, value in (("checksum", "other"), ("version", "2.0"), ("source", "registry+other")):
            with self.subTest(key=key):
                rows = [*self.consumer[:-1], dict(self.external, **{key: value})]
                with self.assertRaisesRegex(ValueError, "Unaccepted"):
                    verify_lock(self.workspace, rows, self.rev)

    def test_unpinned_or_missing_member(self):
        rows = [self.consumer[0], dict(self.consumer[1], source="git+file:///runtime#"+"b"*40),
                *self.consumer[2:]]
        with self.assertRaisesRegex(ValueError, "Unaccepted"):
            verify_lock(self.workspace, rows, self.rev)
        with self.assertRaisesRegex(ValueError, "both exact"):
            verify_lock(self.workspace, self.consumer[:1]+self.consumer[2:], self.rev)

    def test_release_candidate_profile(self):
        plan = select(load(Path("build.yml")), "git-consumer")
        self.assertEqual(plan["actions"], ["validate", "prepare-forge", "validation-guest-build", "git-consumer-build"])
        self.assertNotIn("git-consumer-build", select(load(Path("build.yml")), "extended")["actions"])
