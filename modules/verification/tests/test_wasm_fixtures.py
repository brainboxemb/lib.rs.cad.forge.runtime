import json
import tempfile
import tomllib
import unittest
from pathlib import Path

from buildctl.config import load, select
from buildctl.references import reference_names, verify_case_names


class WasmFixtureTests(unittest.TestCase):
    def test_isolated_profiles(self):
        config = load(Path("build.yml"))
        self.assertNotIn("wasm-forge-lock", config["profiles"])
        self.assertEqual(
            select(config, "wasm-forge")["actions"],
            ["validate", "prepare-forge", "references", "wasm-forge-build"],
        )
        for profile in ("fast", "runtime", "preview", "qualify"):
            self.assertNotIn("wasm-forge-build", select(config, profile)["actions"])

    def test_reference_inventory_is_additive_and_rejects_missing_cases(self):
        root = Path(__file__).resolve().parents[3]
        manifest = json.loads((root / "runtime/sources.json").read_text())
        baseline = reference_names(root)
        with tempfile.TemporaryDirectory() as directory:
            candidate = Path(directory)
            (candidate / "runtime").mkdir()
            (candidate / "runtime/reference-cases.json").write_bytes(
                (root / "runtime/reference-cases.json").read_bytes()
            )
            path = candidate / "runtime/sources.json"
            fixtures = manifest["forge"]["fixtures"]
            extra = [
                {"target": "future_model/model.py"},
                {"target": "future_model/expected-ir.yml"},
            ]
            fixtures.extend(extra)
            path.write_text(json.dumps(manifest))
            self.assertEqual(
                reference_names(candidate), sorted([*baseline, "future_model"])
            )
            fixtures.pop()
            path.write_text(json.dumps(manifest))
            with self.assertRaises(ValueError):
                reference_names(candidate)
            fixtures.pop()
            fixtures[:] = [
                row for row in fixtures if not row["target"].startswith("absolute_box/")
            ]
            path.write_text(json.dumps(manifest))
            with self.assertRaises(ValueError):
                reference_names(candidate)
        rows = [{"name": name} for name in baseline]
        verify_case_names(rows, baseline)
        for altered in (rows[:-1], [*rows[:-1], rows[0]], list(reversed(rows))):
            with self.assertRaises(ValueError):
                verify_case_names(altered, baseline)

    def test_exact_native_dependencies(self):
        root = tomllib.loads(Path("Cargo.toml").read_text(encoding="utf-8"))
        native = root["dependencies"]
        common = root["workspace"]["dependencies"]
        probe = tomllib.loads(
            Path("crates/forge-runtime-guest/Cargo.toml").read_text(encoding="utf-8")
        )["dependencies"]

        def normalize(value):
            if isinstance(value, str):
                return {"version": value}
            return {k: v for k, v in value.items() if k != "optional"}

        self.assertEqual(set(native), set(probe))
        self.assertTrue(all(v.get("workspace") is True for v in native.values()))
        self.assertTrue(all(v.get("workspace") is True for v in probe.values()))
        self.assertTrue(set(native) <= set(common))
        self.assertEqual(
            {k: normalize(v) for k, v in native.items()},
            {k: normalize(v) for k, v in probe.items()},
        )
