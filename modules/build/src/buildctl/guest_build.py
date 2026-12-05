"""Shared Cargo configuration and locked guest metadata helpers."""

import os
import subprocess
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[4]
PROBE = ROOT / "crates" / "forge-runtime-guest"
TARGET = "wasm32-unknown-unknown"
OUT = ROOT / "build"


def forge_guest_environment(target_dir: Path) -> dict[str, str]:
    """One Cargo codegen profile for every Forge guest ABI variant.

    Keep the already-qualified dynamic/staged optimization level, entropy
    denial, and memory/stack bounds. Only the fixed fixture variant previously
    used the default opt-level=0, forcing a second full dependency build.
    """
    return dict(
        os.environ,
        CARGO_TARGET_DIR=str(target_dir),
        CARGO_PROFILE_GUEST_OPT_LEVEL="1",
        CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUSTFLAGS='--cfg=getrandom_backend="unsupported" -Clink-arg=--max-memory=268435456 -Clink-arg=-zstack-size=16777216',
    )


def metadata(*, probe: Path = PROBE, prefix: str = "forge-runtime-guest") -> None:
    """Record locked Cargo metadata for the selected guest crate."""
    command = [
        "cargo",
        "metadata",
        "--locked",
        "--format-version",
        "1",
        "--filter-platform",
        TARGET,
        "--manifest-path",
        str(probe / "Cargo.toml"),
    ]
    with (OUT / f"{prefix}-metadata.json").open("w", encoding="utf-8") as stream:
        subprocess.run(command, stdout=stream, check=True, timeout=300)


def packages(data: bytes) -> set[tuple[str, str, str]]:
    """Extract exact package names, versions and sources from lock bytes."""
    return {
        (p["name"], p["version"], p.get("source", "local"))
        for p in tomllib.loads(data.decode("utf-8"))["package"]
    }
