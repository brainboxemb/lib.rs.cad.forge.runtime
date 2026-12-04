"""The source inventory is deterministic and does not authorize distribution."""
import json
from pathlib import Path
import unittest

from buildctl.release_inventory import describe, inventory, INPUTS, MANIFESTS


class ReleaseInventoryTests(unittest.TestCase):
    def fixture(self):
        data = {path: b"notice" for path in INPUTS}
        data["runtime/sources.json"] = json.dumps({
            "forge": {"repo": "example/forge", "step": "step0001", "commit": "a"*40,
                      "package_version": "0.1.0", "files": [{}]},
            "stdlib": {"repo": "example/python", "commit": "b"*40, "files": [{}]},
        }).encode()
        data["rust-toolchain.toml"] = b'[toolchain]\nchannel="1.99.1"\n'
        for i, path in enumerate(MANIFESTS):
            data[path] = f'[package]\nname="crate{i}"\nversion="0.1.0"\nlicense="MIT"\n'.encode()
            lock = path.removesuffix("Cargo.toml") + "Cargo.lock"
            data[lock] = f'[[package]]\nname="crate{i}"\nversion="0.1.0"\n'.encode()
            if i == 3:
                data[lock] += b'[[package]]\nname="wasmtime"\nversion="48.0.10"\nsource="registry+https://example.invalid"\nchecksum="abc"\n'
        return data

    def test_inventory_tracks_exact_inputs(self):
        data = self.fixture()
        first = describe("c"*40, data.__getitem__)
        self.assertEqual(first, describe("c"*40, data.__getitem__))
        self.assertEqual(first["runtime_revision"], "c"*40)
        self.assertEqual(len(first["workspaces"]), 4)
        self.assertEqual(first["wasmtime"]["version"], "48.0.10")
        self.assertNotIn("result", first)
        self.assertNotIn("qualified", first)
        self.assertIn("not a linked-binary SBOM", " ".join(first["limitations"]))
        data["Cargo.lock"] += b"\n"
        second = describe("c"*40, data.__getitem__)
        self.assertNotEqual(first["workspaces"][0]["lock_sha256"], second["workspaces"][0]["lock_sha256"])

    def test_reject_inconsistent_lock(self):
        data = self.fixture()
        data["Cargo.lock"] = data["Cargo.lock"].replace(b'0.1.0', b'0.2.0')
        with self.assertRaisesRegex(ValueError, "Package identity"):
            describe("c"*40, data.__getitem__)

    def test_require_immutable_revision(self):
        with self.assertRaisesRegex(ValueError, "immutable"):
            inventory(Path("."), "dev")
