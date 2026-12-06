import unittest
from pathlib import Path

from buildctl.config import load, select
from buildctl.staged_python import CASES, fixtures, verify


class StagedPythonTests(unittest.TestCase):
    def test_isolated_profile(self):
        config = load(Path("build.yml"))
        self.assertEqual(
            select(config, "wasmtime-staged-python")["actions"],
            ["validate", "prepare-forge", "wasmtime-staged-python-build"],
        )
        for profile in (
            "fast",
            "runtime",
            "preview",
            "wasmtime-resources",
            "wasmtime-staged-abi",
        ):
            self.assertNotIn(
                "wasmtime-staged-python-build", select(config, profile)["actions"]
            )

    def test_fixed_source_inventory(self):
        data = fixtures()
        self.assertEqual(len(data), len(CASES))
        self.assertEqual(data[0], data[1])
        self.assertEqual(data[0], data[-1])
        self.assertEqual(sum(f["stage"] for f in data), 4)
        self.assertFalse(any(f["resource"] for f in data))

    def test_independent_evidence(self):
        rows = []
        for name, (attempts, calls, delivered, failure, ok, caught) in CASES.items():
            python = {"ok": ok}
            if caught is not None:
                python["caught"] = caught
            if name in ("forge-box", "fresh-recovery", "caught-excess"):
                python.update(
                    bodies=["FixtureBody"], volumes_mm3=[24000], native_calls=1
                )
            if name == "forge-host-failure":
                python["diagnostic"] = {
                    "code": "BACKEND_COMMAND_FAILED",
                    "details": {"operation": "solid.box"},
                }
            if name == "syntax-error":
                python["diagnostic"] = {"code": "MODEL_SYNTAX_ERROR"}
            rows.append(
                dict(
                    name=name,
                    attempts=attempts,
                    peer_calls=calls,
                    policy_calls=calls,
                    delivered=delivered,
                    failure=failure,
                    authorized=failure is None,
                    python=python,
                )
            )
        report = dict(
            result="passed",
            imports=["forge_stage.call"],
            exports=[
                "forge_fixed_fixture",
                "forge_fixed_result_len",
                "forge_fixed_result_ptr",
                "memory",
            ],
            cases=rows,
        )
        self.assertTrue(verify(report))
        for key, value in (
            ("authorized", True),
            ("attempts", 0),
            ("delivered", 1),
            ("failure", None),
        ):
            changed = [dict(row) for row in rows]
            changed[2][key] = value
            self.assertFalse(verify(dict(report, cases=changed)))
