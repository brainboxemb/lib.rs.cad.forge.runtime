"""Probe profile isolation and fixed-source boundary checks."""
from pathlib import Path
import tomllib
import unittest

from buildctl.config import load, select
from buildctl.wasm_bootstrap import packages


class WasmBootstrapTests(unittest.TestCase):
    def test_isolated_profiles(self):
        config = load(Path("build.yml"))
        self.assertEqual(select(config, "wasm-lock")["actions"], ["validate", "wasm-lock"])
        self.assertEqual(select(config, "wasm-probe")["actions"], ["validate", "wasm-build"])
        self.assertNotIn("wasm-build", select(config, "runtime")["actions"])
        self.assertNotIn("wasm-lock", select(config, "fast")["actions"])

    def test_probe_vm_matches_native_pin(self):
        native = tomllib.loads(Path("Cargo.toml").read_text(encoding="utf-8"))
        probe = tomllib.loads(Path("experiments/wasm-bootstrap/Cargo.toml").read_text(encoding="utf-8"))
        for name, dependency in probe["dependencies"].items():
            expected = native["dependencies"][name]
            if isinstance(expected, dict):
                expected = {key:value for key,value in expected.items() if key != "optional"}
            if isinstance(dependency, str):
                dependency = {"version": dependency}
            if isinstance(expected, str):
                expected = {"version": expected}
            self.assertEqual(dependency, expected, name)
        self.assertNotIn("rustpython-stdlib", probe["dependencies"])

    def test_lock_package_identity(self):
        self.assertEqual(packages(b'[[package]]\nname="probe"\nversion="1"\n'),
                         {("probe", "1", "local")})
