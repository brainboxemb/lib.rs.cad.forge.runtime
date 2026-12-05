"""The source inventory is deterministic and does not authorize distribution."""

import json
import unittest
from pathlib import Path

from buildctl.release_inventory import INPUTS, MANIFESTS, describe, inventory


class ReleaseInventoryTests(unittest.TestCase):
    def fixture(self):
        data = {path: b"notice" for path in INPUTS}
        data["runtime/sources.json"] = json.dumps(
            {
                "forge": {
                    "repo": "example/forge",
                    "step": "step0001",
                    "commit": "a" * 40,
                    "package_version": "0.1.0",
                    "files": [{}],
                },
                "stdlib": {"repo": "example/python", "commit": "b" * 40, "files": [{}]},
            }
        ).encode()
        data["LICENSES/source-status.json"] = json.dumps(
            {
                "forge_dev": {
                    "license": "UNKNOWN",
                    "revision": "a" * 40,
                    "redistribution_approved": False,
                }
            }
        ).encode()
        data["rust-toolchain.toml"] = b'[toolchain]\nchannel="1.99.1"\n'
        data["Cargo.lock"] = b""
        for i, path in enumerate(MANIFESTS):
            data[path] = (
                f'[package]\nname="crate{i}"\nversion="0.1.0"\nlicense="MIT"\n'.encode()
            )
            data["Cargo.lock"] += (
                f'[[package]]\nname="crate{i}"\nversion="0.1.0"\n'.encode()
            )
        for name in ("rustpython-vm", "rustpython-stdlib"):
            data["Cargo.lock"] += (
                f'[[package]]\nname="{name}"\nversion="0.6.1"\n'
                f'source="git+https://example.invalid/python#{"b" * 40}"\n'
            ).encode()
        data["Cargo.lock"] += (
            b'[[package]]\nname="wasmtime"\nversion="48.0.10"\nsource="registry+https://example.invalid"\nchecksum="abc"\n'
        )
        return data

    def test_inventory_tracks_exact_inputs(self):
        data = self.fixture()
        first = describe("c" * 40, data.__getitem__)
        self.assertEqual(first, describe("c" * 40, data.__getitem__))
        self.assertEqual(first["runtime_revision"], "c" * 40)
        self.assertEqual(len(first["workspace"]["members"]), 3)
        self.assertEqual(first["wasmtime"]["version"], "48.0.10")
        self.assertEqual(first["rustpython"]["rustpython-vm"]["version"], "0.6.1")
        self.assertEqual(first["forge_license_status"]["license"], "UNKNOWN")
        self.assertFalse(first["forge_license_status"]["redistribution_approved"])
        self.assertNotIn("result", first)
        self.assertNotIn("qualified", first)
        self.assertIn("not a linked-binary SBOM", " ".join(first["limitations"]))
        data["Cargo.lock"] += b"\n"
        second = describe("c" * 40, data.__getitem__)
        self.assertNotEqual(
            first["workspace"]["lock_sha256"], second["workspace"]["lock_sha256"]
        )

    def test_workspace_package_inheritance(self):
        data = self.fixture()
        for i, path in enumerate(MANIFESTS):
            data[path] = (
                f'[package]\nname="crate{i}"\nversion.workspace=true\n'
                "license.workspace=true\n"
            ).encode()
        data["Cargo.toml"] += b'\n[workspace.package]\nversion="0.1.0"\nlicense="MIT"\n'
        result = describe("c" * 40, data.__getitem__)
        self.assertEqual(result["runtime"]["version"], "0.1.0")
        self.assertEqual(
            [m["package"]["license"] for m in result["workspace"]["members"]],
            ["MIT"] * 3,
        )
        data["Cargo.toml"] = data["Cargo.toml"].replace(b"0.1.0", b"0.2.0")
        with self.assertRaisesRegex(ValueError, "Package identity"):
            describe("c" * 40, data.__getitem__)

    def test_reject_inconsistent_lock(self):
        data = self.fixture()
        data["Cargo.lock"] = data["Cargo.lock"].replace(b"0.1.0", b"0.2.0")
        with self.assertRaisesRegex(ValueError, "Package identity"):
            describe("c" * 40, data.__getitem__)

    def test_reject_mismatched_rustpython_source(self):
        data = self.fixture()
        data["Cargo.lock"] = data["Cargo.lock"].replace(b"b" * 40, b"d" * 40)
        with self.assertRaisesRegex(ValueError, "frozen stdlib revision"):
            describe("c" * 40, data.__getitem__)

    def test_reject_stale_forge_license_status(self):
        data = self.fixture()
        data["LICENSES/source-status.json"] = data[
            "LICENSES/source-status.json"
        ].replace(b"a" * 40, b"e" * 40)
        with self.assertRaisesRegex(ValueError, "license status"):
            describe("c" * 40, data.__getitem__)

    def test_require_immutable_revision(self):
        with self.assertRaisesRegex(ValueError, "immutable"):
            inventory(Path("."), "dev")
