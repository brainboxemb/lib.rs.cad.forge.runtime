"""Shared guest Cargo lock helper and absence of historical bootstrap profiles."""
from pathlib import Path
import unittest

from buildctl.config import load, select
from buildctl.guest_build import packages


class GuestBuildTests(unittest.TestCase):
    def test_retired_bootstrap_is_not_a_build_input(self):
        config = load(Path("build.yml"))
        self.assertNotIn("wasm-probe", config["profiles"])
        self.assertNotIn("wasm-lock", config["actions"])
        self.assertNotIn("wasm-build", config["actions"])
        # Old local checkouts can contain ignored build products. Only the
        # old manifests must be gone from the active source tree.
        self.assertFalse(any(Path("experiments").glob("*/Cargo.toml")))
        self.assertTrue(Path("crates/forge-runtime-guest/Cargo.toml").is_file())
        self.assertTrue(Path("crates/forge-runtime-host/Cargo.toml").is_file())
        self.assertNotIn("wasmtime-resource-build", select(config, "fast")["actions"])

    def test_lock_package_identity(self):
        self.assertEqual(packages(b'[[package]]\nname="probe"\nversion="1"\n'),
                         {("probe", "1", "local")})
