"""Build the one source-execution guest and its immutable consumer identity."""

import argparse
import hashlib
import json
import subprocess
from pathlib import Path

from .generated import sync_tree
from .guest_build import OUT, PROBE, ROOT, TARGET, forge_guest_environment
from .wasm_exports import restrict_exports


def prepare_guest(abi: int = 1) -> tuple[Path, bytes, list[dict]]:
    """Build the selected execution ABI and record its exact guest identity."""
    if abi not in (1, 2):
        raise ValueError("Unsupported execution guest ABI")
    OUT.mkdir(exist_ok=True)
    manifest = OUT / ("execution-guest.json" if abi == 1 else "execution-guest-v2.json")
    manifest.unlink(missing_ok=True)
    lock = (ROOT / "Cargo.lock").read_bytes()
    try:
        sync_tree(ROOT / "src/frozen", PROBE / "src/frozen")
        subprocess.run(["rustup", "target", "add", TARGET], check=True, timeout=300)
        subprocess.run(
            [
                "cargo",
                "build",
                "--locked",
                "--manifest-path",
                str(PROBE / "Cargo.toml"),
                "--profile",
                "guest",
                "--target",
                TARGET,
                "--no-default-features",
                "--features",
                "source-input,staged-callback" if abi == 1 else "large-payload",
            ],
            env=forge_guest_environment(ROOT / "target"),
            check=True,
            timeout=1500,
        )
        raw = (ROOT / "target" / TARGET / "guest/forge_wasm_fixtures.wasm").read_bytes()
        guest, exports = restrict_exports(raw, source_input=True, transport=abi == 2)
        module = OUT / (
            "forge_staged_source.wasm" if abi == 1 else "forge_execution_v2.wasm"
        )
        module.write_bytes(guest)
        revision = subprocess.check_output(
            ["git", "rev-parse", "HEAD"], cwd=ROOT, text=True
        ).strip()
        forge = json.loads((ROOT / "runtime/sources.json").read_text(encoding="utf-8"))[
            "forge"
        ]
        manifest.write_text(
            json.dumps(
                {
                    "schema": 1,
                    "guest": module.name,
                    "identity": {
                        "runtime_revision": revision,
                        "forge_revision": forge["commit"],
                        "sha256": hashlib.sha256(guest).hexdigest(),
                        "abi": abi,
                    },
                    "lock_sha256": hashlib.sha256(lock).hexdigest(),
                },
                indent=2,
            ),
            encoding="utf-8",
        )
        return module, guest, exports
    finally:
        if (ROOT / "Cargo.lock").read_bytes() != lock:
            raise RuntimeError("Execution guest changed committed lock")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--abi", type=int, choices=(1, 2), default=1)
    prepare_guest(parser.parse_args().abi)
