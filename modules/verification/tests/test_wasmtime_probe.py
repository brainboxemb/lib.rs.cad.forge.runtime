import json
import unittest
from pathlib import Path

from buildctl.config import load, select
from buildctl.references import diagnostic_names, reference_names
from buildctl.sandbox_canaries import OPERATIONS
from buildctl.wasmtime_probe import expected_cases, matches


class WasmtimeProbeTests(unittest.TestCase):
    def test_isolated_profile(self):
        config = load(Path("build.yml"))
        self.assertNotIn("wasmtime-lock", config["profiles"])
        self.assertEqual(
            select(config, "wasmtime-probe")["actions"],
            [
                "validate",
                "prepare-forge",
                "references",
                "wasm-forge-build",
                "wasmtime-build",
            ],
        )
        self.assertEqual(
            select(config, "wasmtime-capabilities")["actions"],
            ["validate", "prepare-forge", "references", "wasmtime-capability-build"],
        )
        self.assertEqual(
            select(config, "wasmtime-resources")["actions"],
            ["validate", "prepare-forge", "references", "wasmtime-resource-build"],
        )
        for profile in (
            "fast",
            "runtime",
            "preview",
            "qualify",
            "wasm-forge",
            "wasmtime-probe",
            "wasmtime-capabilities",
        ):
            self.assertNotIn(
                "wasmtime-resource-build", select(config, profile)["actions"]
            )
        for profile in (
            "fast",
            "runtime",
            "preview",
            "qualify",
            "wasm-forge",
            "wasmtime-probe",
        ):
            self.assertNotIn(
                "wasmtime-capability-build", select(config, profile)["actions"]
            )
        for profile in ("fast", "runtime", "preview", "qualify", "wasm-forge"):
            self.assertNotIn("wasmtime-build", select(config, profile)["actions"])

    def test_diagnostics_and_ir_are_not_inferred_from_success(self):
        expected = {
            "kind": "diagnostic",
            "expected": {"code": "X", "line": 2, "path": "<bundled>"},
        }
        observed = {
            "ok": False,
            "diagnostic": {"code": "X", "location": {"line": 2, "path": "<bundled>"}},
        }
        self.assertTrue(matches(expected, observed))
        observed["diagnostic"]["location"]["line"] = 3
        self.assertFalse(matches(expected, observed))
        self.assertFalse(
            matches({"expected_ir": {"x": 1}}, {"ok": True, "ir": {"x": 2}})
        )
        self.assertTrue(
            matches({"expected_ir": {"x": 1}}, {"ok": True, "ir": {"x": 1.0}})
        )

    def test_exact_capability_mode_and_baseline_count(self):
        root = Path(__file__).resolve().parents[3]
        names = reference_names(root) + diagnostic_names(root)
        source = json.loads((root / "runtime/sources.json").read_text())["forge"]
        baseline = {
            "forge": source["commit"],
            "case_names": names,
            "cases": [{"name": name} for name in names],
        }
        self.assertEqual(expected_cases(baseline, False), baseline["cases"])
        with self.assertRaises(RuntimeError):
            expected_cases(baseline, True)
        canary = {
            "name": "python_host_capabilities",
            "kind": "ast",
            "expected": {name: "denied" for name in OPERATIONS},
        }
        combined = dict(baseline, capability_cases=[canary])
        self.assertEqual(
            expected_cases(combined, True), baseline["cases"] + [canary]
        )
        with self.assertRaises(RuntimeError):
            expected_cases(combined, False)
        with self.assertRaises(RuntimeError):
            expected_cases(
                dict(combined, cases=baseline["cases"][:-1]), True
            )
        substituted = [*baseline["cases"][:-1], baseline["cases"][0]]
        with self.assertRaises(RuntimeError):
            expected_cases(dict(combined, cases=substituted), True)
        canary["expected"]["network"] = "allowed"
        with self.assertRaises(RuntimeError):
            expected_cases(combined, True)
