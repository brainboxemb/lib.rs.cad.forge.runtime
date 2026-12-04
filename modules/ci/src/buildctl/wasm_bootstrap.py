"""Isolated fixed-source WASM bootstrap; no production runtime changes."""
import argparse
import base64
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import tomllib

ROOT = Path(__file__).resolve().parents[4]
PROBE = ROOT / "experiments" / "wasm-bootstrap"
TARGET = "wasm32-unknown-unknown"
OUT = ROOT / "build"
TARGET_DIR = ROOT / ".cache" / "wasm-bootstrap-target"


def forge_guest_environment(target_dir: Path) -> dict[str, str]:
    """One Cargo codegen profile for every Forge guest ABI variant.

    Keep the already-qualified dynamic/staged optimization level, entropy
    denial, and memory/stack bounds. Only the fixed fixture variant previously
    used the default opt-level=0, forcing a second full dependency build.
    """
    return dict(os.environ, CARGO_TARGET_DIR=str(target_dir),
                CARGO_PROFILE_DEV_OPT_LEVEL="1",
                CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUSTFLAGS=
                '--cfg=getrandom_backend="unsupported" -Clink-arg=--max-memory=268435456 -Clink-arg=-zstack-size=16777216')


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("action", choices=("lock", "build"))
    action = parser.parse_args().action
    OUT.mkdir(exist_ok=True)
    original = (ROOT / "Cargo.lock").read_bytes()
    try:
        if action == "lock":
            bootstrap_lock(original)
        else:
            build()
    finally:
        if (ROOT / "Cargo.lock").read_bytes() != original:
            raise RuntimeError("Probe changed the production lock")


def bootstrap_lock(original: bytes, *, probe: Path = PROBE,
                   prefix: str = "wasm-bootstrap") -> None:
    lock = probe / "Cargo.lock"
    if lock.exists():
        raise RuntimeError("Probe lock already exists; use locked build")
    # Seed with the qualified native resolution; Cargo may prune unrelated packages.
    lock.write_bytes(original)
    metadata(locked=False, probe=probe, prefix=prefix)
    metadata(locked=True, probe=probe, prefix=prefix)
    data = lock.read_bytes()
    (OUT / f"{prefix}-Cargo.lock").write_bytes(data)
    before = packages(original)
    after = packages(data)
    report = {"sha256": hashlib.sha256(data).hexdigest(),
              "packages": len(after), "added": sorted(after - before),
              "removed": sorted(before - after)}
    (OUT / f"{prefix}-lock.json").write_text(json.dumps(report, indent=2), encoding="utf-8")
    print("PROBE_LOCK_BASE64_BEGIN")
    encoded = base64.b64encode(data).decode("ascii")
    for start in range(0, len(encoded), 120):
        print(encoded[start:start + 120])
    print("PROBE_LOCK_BASE64_END")


def build() -> None:
    lock = PROBE / "Cargo.lock"
    if not lock.is_file():
        raise RuntimeError("Commit the explicitly resolved probe lock first")
    before = lock.read_bytes()
    metadata(locked=True)
    subprocess.run(["rustup", "target", "add", TARGET], check=True, timeout=300)
    # Unsupported entropy is an explicit error, never a successful fake RNG.
    env = dict(os.environ, CARGO_TARGET_DIR=str(TARGET_DIR),
               CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUSTFLAGS=
               '--cfg=getrandom_backend="unsupported" -Clink-arg=--max-memory=268435456 -Clink-arg=-zstack-size=16777216')
    subprocess.run(["cargo", "build", "--locked", "--manifest-path", str(PROBE / "Cargo.toml"),
                    "--target", TARGET], env=env, check=True, timeout=1500)
    if lock.read_bytes() != before:
        raise RuntimeError("Locked probe build changed its lock")
    wasm = TARGET_DIR / TARGET / "debug" / "forge_wasm_bootstrap.wasm"
    evidence = OUT / "wasm-bootstrap-engine.json"
    provenance = {"wasm_sha256": hashlib.sha256(wasm.read_bytes()).hexdigest(),
                  "wasm_bytes": wasm.stat().st_size,
                  "lock_sha256": hashlib.sha256(before).hexdigest(),
                  "rustc": subprocess.check_output(["rustc", "-V"], text=True).strip(),
                  "target": TARGET, "scope": "fixed-source only"}
    (OUT / "wasm-bootstrap-provenance.json").write_text(json.dumps(provenance, indent=2), encoding="utf-8")
    shutil.copyfile(wasm, OUT / wasm.name)
    subprocess.run(["node", str(PROBE / "run.mjs"), str(wasm), str(evidence)],
                   check=True, timeout=60)


def metadata(*, locked: bool, probe: Path = PROBE,
             prefix: str = "wasm-bootstrap") -> None:
    command = ["cargo", "metadata", "--format-version", "1",
               "--filter-platform", TARGET, "--manifest-path", str(probe / "Cargo.toml")]
    if locked:
        command.append("--locked")
    with (OUT / f"{prefix}-metadata.json").open("w", encoding="utf-8") as stream:
        subprocess.run(command, stdout=stream, check=True, timeout=300)


def packages(data: bytes) -> set[tuple[str, str, str]]:
    return {(p["name"], p["version"], p.get("source", "local"))
            for p in tomllib.loads(data.decode("utf-8"))["package"]}


if __name__ == "__main__":
    main()
