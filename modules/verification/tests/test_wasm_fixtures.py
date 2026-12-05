import tomllib
import unittest
from pathlib import Path

from buildctl.config import load, select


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
