"""Preserve one codegen fingerprint and resource policy for all Forge guests."""

import unittest
from pathlib import Path
from unittest.mock import patch

from buildctl.guest_build import forge_guest_environment


class GuestBuildEnvironmentTests(unittest.TestCase):
    def test_explicit_identical_flags_and_optimization(self):
        target = Path("cache/forge-wasm")
        with patch.dict(
            "os.environ",
            {
                "CARGO_PROFILE_GUEST_OPT_LEVEL": "0",
                "CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUSTFLAGS": "unexpected",
                "CARGO_TARGET_DIR": "other",
            },
        ):
            env = forge_guest_environment(target)
        self.assertEqual(env["CARGO_TARGET_DIR"], str(target))
        self.assertEqual(env["CARGO_PROFILE_GUEST_OPT_LEVEL"], "1")
        self.assertEqual(
            env["CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUSTFLAGS"],
            '--cfg=getrandom_backend="unsupported" -Clink-arg=--max-memory=268435456 -Clink-arg=-zstack-size=16777216',
        )
