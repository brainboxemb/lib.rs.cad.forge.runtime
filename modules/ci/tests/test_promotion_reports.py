"""Reject changed archived qualification evidence without executing archived code."""

import hashlib
import io
import json
import unittest
import zipfile

from buildctl.promotion_reports import verify_archive


class PromotionReportTests(unittest.TestCase):
    def setUp(self):
        def sha(data):
            return hashlib.sha256(data).hexdigest()

        self.lock = b"committed lock"
        guest = b"guest fixture"
        worker = b"worker fixture"
        source = {
            "forge": "a" * 40,
            "forge_step": "step0107",
            "forge_package_version": "0.1.0",
            "stdlib": "b" * 40,
        }
        profile = {"profile": "extended", "actions": ["validate", "runtime"]}
        self.expected = {
            "revision": "c" * 40,
            "toolchain": {"rust": "1.99.1"},
            "profiles": {"linux": profile},
            "sources": source,
            "lock_sha256": sha(self.lock),
        }
        identity = {
            "runtime_revision": self.expected["revision"],
            "forge_step": source["forge_step"],
            "forge_revision": source["forge"],
            "guest_sha256": sha(guest),
        }
        self.members = {
            "report.json": {
                "result": "passed",
                "platform": "linux",
                "profile": "extended",
                "toolchain": self.expected["toolchain"],
                "plan": profile,
                "actions": [
                    {"name": name, "result": "passed"} for name in profile["actions"]
                ],
                "cargo_lock_sha256": sha(self.lock),
            },
            "Cargo.lock": self.lock,
            "sources.json": source,
            "validation-guest.json": {
                "schema": 2,
                "identity": identity,
                "guest": "forge_source_input.wasm",
                "lock_sha256": [sha(self.lock)],
            },
            "validation-worker/manifest.json": {
                "schema": 2,
                "identity": identity,
                "result": "passed",
                "executable": "forge-validation-worker",
                "executable_sha256": sha(worker),
                "lock_sha256": [sha(self.lock)],
            },
            "forge_source_input.wasm": guest,
            "validation-worker/forge-validation-worker": worker,
        }

    def archive(self):
        stream = io.BytesIO()
        with zipfile.ZipFile(stream, "w") as archive:
            for name, value in self.members.items():
                archive.writestr(
                    name, value if isinstance(value, bytes) else json.dumps(value)
                )
        data = stream.getvalue()
        artifact = {
            "id": 123,
            "name": "evidence-Linux-X64",
            "size_in_bytes": len(data),
            "digest": "sha256:" + hashlib.sha256(data).hexdigest(),
        }
        return data, artifact

    def verify(self):
        return verify_archive(*self.archive(), self.expected)

    def test_exact_report(self):
        self.assertEqual(self.verify()["action_count"], 2)

    def test_archive_digest(self):
        data, artifact = self.archive()
        artifact["digest"] = "sha256:" + "0" * 64
        with self.assertRaisesRegex(ValueError, "digest mismatch"):
            verify_archive(data, artifact, self.expected)

    def test_skipped_or_changed_action(self):
        report = self.members["report.json"]
        report["actions"][0]["result"] = "skipped"
        with self.assertRaisesRegex(ValueError, "qualification report"):
            self.verify()
        report["actions"].pop()
        with self.assertRaisesRegex(ValueError, "qualification report"):
            self.verify()

    def test_changed_lock_or_source(self):
        self.members["Cargo.lock"] = b"changed"
        with self.assertRaisesRegex(ValueError, "lock mismatch"):
            self.verify()
        self.members["Cargo.lock"] = self.lock
        self.members["sources.json"] = {**self.expected["sources"], "forge": "d" * 40}
        with self.assertRaisesRegex(ValueError, "source identity"):
            self.verify()

    def test_changed_binary(self):
        for name in (
            "forge_source_input.wasm",
            "validation-worker/forge-validation-worker",
        ):
            with self.subTest(name=name):
                original = self.members[name]
                self.members[name] = b"changed"
                with self.assertRaisesRegex(ValueError, "identity mismatch"):
                    self.verify()
                self.members[name] = original

    def test_missing_member(self):
        del self.members["validation-guest.json"]
        with self.assertRaises(KeyError):
            self.verify()
