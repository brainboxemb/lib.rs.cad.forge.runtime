from pathlib import Path
import unittest

from buildctl.config import load, select
from buildctl.wasmtime_probe import matches


class WasmtimeProbeTests(unittest.TestCase):
    def test_isolated_profile(self):
        config = load(Path("build.yml"))
        self.assertEqual(select(config,"wasmtime-lock")["actions"],["validate","wasmtime-lock"])
        self.assertEqual(select(config,"wasmtime-probe")["actions"],
                         ["validate","prepare-forge","references","wasm-forge-build","wasmtime-build"])
        for profile in ("fast","runtime","preview","qualify","wasm-forge"):
            self.assertNotIn("wasmtime-build",select(config,profile)["actions"])

    def test_diagnostics_and_ir_are_not_inferred_from_success(self):
        expected={"kind":"diagnostic","expected":{"code":"X","line":2,"path":"<bundled>"}}
        observed={"ok":False,"diagnostic":{"code":"X","location":{"line":2,"path":"<bundled>"}}}
        self.assertTrue(matches(expected,observed))
        observed["diagnostic"]["location"]["line"]=3
        self.assertFalse(matches(expected,observed))
        self.assertFalse(matches({"expected_ir":{"x":1}},{"ok":True,"ir":{"x":2}}))
        self.assertTrue(matches({"expected_ir":{"x":1}},{"ok":True,"ir":{"x":1.0}}))
