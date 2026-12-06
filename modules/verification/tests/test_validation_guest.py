"""Guest preparation is a build input, not a native-worker qualification."""

import hashlib
import json
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

from buildctl import validation_worker as worker
from buildctl.config import load, select


class ValidationGuestTests(unittest.TestCase):
    def test_guest_profile_does_not_build_native_host(self):
        plan = select(load(Path("build.yml")), "validation-guest")
        self.assertEqual(
            plan["actions"], ["validate", "prepare-forge", "validation-guest-build"]
        )
        self.assertNotIn("validation-worker-build", plan["actions"])

    def test_manifest_binds_exact_guest_and_never_claims_acceptance(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            guest = root / "guest"
            host = root / "host"
            out = root / "build"
            for p in (guest, host, out, root / "runtime"):
                p.mkdir()
            (root / "Cargo.lock").write_bytes(b"lock")
            (root / "runtime/sources.json").write_text(
                json.dumps({"forge": {"step": "step0077", "commit": "b" * 40}}),
                encoding="utf-8",
            )
            module = out / "forge_project_input.wasm"
            module.write_bytes(b"guest")
            manifest = out / "validation-guest.json"
            manifest.write_text('{"result":"passed"}', encoding="utf-8")
            with (
                patch.multiple(worker, ROOT=root, OUT=out, GUEST=guest, HOST=host),
                patch.object(
                    worker, "build_guest", return_value=(module, b"raw", b"guest", [])
                ) as build,
                patch.object(
                    worker.subprocess, "check_output", return_value="a" * 40 + "\n"
                ) as revision,
                patch.object(worker.subprocess, "run") as native,
            ):
                with patch.object(worker.sys, "argv", ["worker", "--guest-only"]):
                    worker.main()
                build.assert_called_once_with(project=True)
                revision.assert_called_once()
                native.assert_not_called()
            observed = json.loads(manifest.read_text(encoding="utf-8"))
            self.assertEqual(
                observed,
                {
                    "schema": 2,
                    "guest": module.name,
                    "identity": {
                        "runtime_revision": "a" * 40,
                        "forge_step": "step0077",
                        "forge_revision": "b" * 40,
                        "guest_sha256": hashlib.sha256(b"guest").hexdigest(),
                    },
                    "lock_sha256": [hashlib.sha256(b"lock").hexdigest()],
                },
            )
            self.assertFalse((out / "validation-worker").exists())
