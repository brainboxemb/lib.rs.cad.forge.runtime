from pathlib import Path
import tomllib
import unittest

from buildctl.config import load, select


class WasmFixtureTests(unittest.TestCase):
    def test_isolated_profiles(self):
        config = load(Path("build.yml"))
        self.assertEqual(select(config, "wasm-forge-lock")["actions"], ["validate", "wasm-forge-lock"])
        self.assertEqual(select(config, "wasm-forge")["actions"], ["validate", "prepare-forge", "references", "wasm-forge-build"])
        for profile in ("fast", "runtime", "preview", "qualify"):
            self.assertNotIn("wasm-forge-build", select(config, profile)["actions"])

    def test_exact_native_dependencies(self):
        native = tomllib.loads(Path("Cargo.toml").read_text(encoding="utf-8"))["dependencies"]
        probe = tomllib.loads(Path("experiments/wasm-forge-fixtures/Cargo.toml").read_text(encoding="utf-8"))["dependencies"]
        def normalize(value):
            if isinstance(value, str):
                return {"version": value}
            return {k: v for k, v in value.items() if k != "optional"}
        self.assertEqual({k: normalize(v) for k, v in native.items()},
                         {k: normalize(v) for k, v in probe.items()})
