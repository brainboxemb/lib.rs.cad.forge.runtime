"""Run exact locked Wasmtime fixed-WAT callback qualification only."""

import hashlib
import json
import os
import subprocess

from .guest_build import OUT, ROOT

PROBE = ROOT / "crates/forge-runtime-host"
TARGET = ROOT / "target"
CASES = {
    "success": (2, None),
    "unknown-command": (0, "Policy"),
    "oob-input": (0, "Policy"),
    "overflow-input": (0, "Policy"),
    "oob-output": (0, "Policy"),
    "oversize-input": (0, "Quota"),
    "oversize-output": (0, "Quota"),
    "overlap": (0, "Policy"),
    "short-output": (0, "Quota"),
    "malformed": (0, "Policy"),
    "duplicate": (0, "Policy"),
    "excess-call": (2, "Quota"),
    "host-failure": (1, "Host"),
    "guest-trap": (1, "Guest"),
    "forged-success": (0, "Sequence"),
    "stale-binding": (2, "Stale"),
    "wrong-measurement": (2, "Measurement"),
    "empty-name": (0, "Quota"),
    "oversize-name": (0, "Quota"),
    "overflow-name": (0, "Policy"),
    "oob-name": (0, "Policy"),
    "invalid-name-utf8": (0, "Policy"),
    "name-input-overlap": (0, "Policy"),
    "name-output-overlap": (0, "Policy"),
    "fresh-recovery": (2, None),
}


def verify(report: dict) -> bool:
    """Check the staged callback ABI report against the fixed expected cases."""
    if (
        report.get("result") != "passed"
        or report.get("unexpected_import_denied") is not True
        or report.get("numeric_abi_denied") is not True
    ):
        return False
    rows = report.get("cases")
    if not isinstance(rows, list) or [row.get("name") for row in rows] != list(CASES):
        return False
    for row, (calls, failure) in zip(rows, CASES.values(), strict=True):
        if (
            row.get("peer_calls") != calls
            or row.get("policy_calls") != calls
            or row.get("failure") != failure
        ):
            return False
        if row.get("reply_bytes_verified") is not True:
            return False
        if row.get("authorized") is not (failure is None):
            return False
        if row.get("guest_success") is not (row["name"] != "guest-trap"):
            return False
    return True


def main() -> None:
    """Build and run the staged callback ABI qualification."""
    OUT.mkdir(exist_ok=True)
    lock = ROOT / "Cargo.lock"
    before = lock.read_bytes()
    report = OUT / "staged-abi-results.json"
    report.unlink(missing_ok=True)
    try:
        subprocess.run(
            [
                "cargo",
                "build",
                "--locked",
                "--manifest-path",
                str(PROBE / "Cargo.toml"),
                "--profile",
                "host",
                "--features",
                "staged-abi",
                "--bin",
                "staged-abi",
            ],
            env=dict(os.environ, CARGO_TARGET_DIR=str(TARGET)),
            check=True,
            timeout=1500,
        )
        binary = TARGET / "host/staged-abi"
        subprocess.run([str(binary), str(report)], check=True, timeout=60)
        if not verify(json.loads(report.read_text())):
            raise RuntimeError("Fixed staging ABI evidence mismatch")
        (OUT / "staged-abi-verification.json").write_text(
            json.dumps(
                {
                    "result": "passed",
                    "cases": len(CASES),
                    "lock_sha256": hashlib.sha256(before).hexdigest(),
                    "binary_sha256": hashlib.sha256(binary.read_bytes()).hexdigest(),
                },
                indent=2,
            )
        )
    finally:
        if lock.read_bytes() != before:
            raise RuntimeError("Qualification changed a committed lock")


if __name__ == "__main__":
    main()
