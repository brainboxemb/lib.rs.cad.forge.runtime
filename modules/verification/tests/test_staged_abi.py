import unittest
from pathlib import Path

from buildctl.config import load, select
from buildctl.staged_abi import CASES, verify


class StagedAbiTests(unittest.TestCase):
    def test_isolated_profile(self):
        config = load(Path("build.yml"))
        self.assertEqual(
            select(config, "wasmtime-staged-abi")["actions"],
            ["validate", "wasmtime-staged-abi-build"],
        )
        for profile in (
            "fast",
            "runtime",
            "preview",
            "wasmtime-probe",
            "wasmtime-resources",
        ):
            self.assertNotIn(
                "wasmtime-staged-abi-build", select(config, profile)["actions"]
            )

    def test_exact_independent_evidence(self):
        rows = [
            dict(
                name=name,
                peer_calls=calls,
                policy_calls=calls,
                failure=failure,
                authorized=failure is None,
                guest_success=name != "guest-trap",
                reply_bytes_verified=True,
            )
            for name, (calls, failure) in CASES.items()
        ]
        report = {
            "result": "passed",
            "unexpected_import_denied": True,
            "numeric_abi_denied": True,
            "cases": rows,
        }
        self.assertTrue(verify(report))
        for key, value in [
            ("authorized", True),
            ("failure", None),
            ("peer_calls", 1),
            ("guest_success", False),
            ("reply_bytes_verified", False),
        ]:
            changed = [dict(row) for row in rows]
            changed[1][key] = value
            self.assertFalse(verify(dict(report, cases=changed)))
