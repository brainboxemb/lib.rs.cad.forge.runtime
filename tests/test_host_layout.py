"""Qualification executables are not default consumer-library functionality."""
from pathlib import Path
import tomllib
import unittest


class HostLayoutTests(unittest.TestCase):
    def test_explicit_harness_targets_and_features(self):
        root = Path("crates/forge-runtime-host")
        manifest = tomllib.loads((root / "Cargo.toml").read_text(encoding="utf-8"))
        self.assertFalse(manifest["package"]["autobins"])
        targets = {row["name"]: row for row in manifest["bin"]}
        for name, feature in (("forge-wasmtime-probe", "qualification"),
                              ("staged-abi", "staged-abi"),
                              ("staged-source", "staged-abi")):
            row = targets[name]
            self.assertEqual(row["required-features"], [feature])
            self.assertTrue(row["path"].startswith("tests/qualification/"))
            self.assertTrue((root / row["path"]).is_file())
        self.assertEqual(targets["forge-validation-worker"]["required-features"], ["validation-worker"])
        self.assertFalse((root / "src/main.rs").exists())
        self.assertTrue((root / "tests/qualification/source_input.rs").is_file())

    def test_execution_feature_excludes_cad_compatibility_policy(self):
        root = Path("crates/forge-runtime-host")
        manifest = tomllib.loads((root / "Cargo.toml").read_text(encoding="utf-8"))
        self.assertNotIn("staged-abi", manifest["features"]["execution"])
        self.assertIn("execution", manifest["features"]["staged-abi"])
        for path in ("src/consumer.rs", "src/host_core.rs", "src/named_callback.rs"):
            source = (root / path).read_text(encoding="utf-8").split("#[cfg(test)]", 1)[0]
            for forbidden in ("staged_box", "staged_parameters", "staged_holes",
                              "named_policy", "solid.box", "solid.sphere", "SolidCraft", "CommandEffect"):
                self.assertNotIn(forbidden, source, f"{path}: {forbidden}")
