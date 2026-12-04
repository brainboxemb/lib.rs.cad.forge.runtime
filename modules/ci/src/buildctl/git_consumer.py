"""Qualify a conventional Cargo git/rev dependency, not a custom package format."""
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import tomllib

from .guest_build import ROOT, OUT

CONSUMER = "forge-runtime-consumer-smoke"
MEMBERS = {"forge-runtime", "forge-wasmtime-probe"}


def main():
    revision = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT, text=True).strip()
    lock = ROOT / "Cargo.lock"
    original = lock.read_bytes()
    workspace = tomllib.loads(original.decode())["package"]
    manifest = json.loads((OUT / "validation-guest.json").read_text(encoding="utf-8"))
    guest = OUT / manifest["guest"]
    if (manifest["schema"] != 2 or manifest["identity"]["runtime_revision"] != revision
            or manifest["lock_sha256"] != [hashlib.sha256(original).hexdigest()]
            or hashlib.sha256(guest.read_bytes()).hexdigest() != manifest["identity"]["guest_sha256"]):
        raise ValueError("Trusted guest identity does not match this checkout")
    toolchain = tomllib.loads((ROOT / "rust-toolchain.toml").read_text(encoding="utf-8"))["toolchain"]["channel"]
    env = dict(os.environ, CARGO_TARGET_DIR=str(ROOT / "target"),
               CARGO_NET_GIT_FETCH_WITH_CLI="true")
    try:
        with tempfile.TemporaryDirectory(prefix="forge-consumer-") as directory:
            consumer = Path(directory)
            (consumer / "src").mkdir()
            shutil.copyfile(ROOT / "examples/git_consumer/main.rs", consumer / "src/main.rs")
            (consumer / "Cargo.toml").write_text(_manifest(ROOT.as_uri(), revision), encoding="utf-8")
            consumer_lock = consumer / "Cargo.lock"
            consumer_lock.write_bytes(original)
            # This one resolution is confined to the independent consumer.
            # The accepted external identities are checked before any build.
            cargo = ["cargo", "+" + toolchain]
            host = next(line.split(": ", 1)[1] for line in subprocess.check_output(
                ["rustc", "+" + toolchain, "-vV"], text=True).splitlines() if line.startswith("host: "))
            subprocess.run([*cargo, "metadata", "--format-version", "1", "--filter-platform", host],
                           cwd=consumer, env=env, stdout=subprocess.DEVNULL, check=True, timeout=600)
            resolved = consumer_lock.read_bytes()
            rows = tomllib.loads(resolved.decode())["package"]
            count = verify_lock(workspace, rows, revision)
            if subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT, text=True).strip() != revision:
                raise RuntimeError("Runtime revision changed during consumer resolution")
            subprocess.run([*cargo, "run", "--locked", "--profile", "host", "--", str(guest)],
                           cwd=consumer, env=env, check=True, timeout=1500)
            if consumer_lock.read_bytes() != resolved:
                raise RuntimeError("Locked consumer build modified its own lock")
        (OUT / "git-consumer.json").write_text(json.dumps({
            "result": "passed", "runtime_revision": revision,
            "guest_sha256": manifest["identity"]["guest_sha256"],
            "workspace_lock_sha256": hashlib.sha256(original).hexdigest(),
            "external_packages": count, "cases": 3,
            "consumer_lock_sha256": hashlib.sha256(resolved).hexdigest(),
            "scope": "local Git dependency; no release or CAD acceptance",
        }, indent=2), encoding="utf-8")
    finally:
        if lock.read_bytes() != original:
            raise RuntimeError("Consumer changed the committed runtime lock")


def verify_lock(workspace: list[dict], consumer: list[dict], revision: str) -> int:
    """Accept only the existing external identities and exactly pinned local members."""
    def identity(row):
        return tuple(row.get(key) for key in ("name", "version", "source", "checksum"))

    accepted = {identity(row) for row in workspace if row.get("source")}
    versions = {row["name"]: row["version"] for row in workspace if not row.get("source")}
    seen, external, local_count = set(), 0, 0
    for row in consumer:
        name, source = row["name"], row.get("source", "")
        if name == CONSUMER and not source and row["version"] == "0.0.0":
            local_count += 1
        elif (name in MEMBERS and source.startswith("git+file:")
              and source.endswith("?rev=" + revision + "#" + revision)
              and row["version"] == versions.get(name)):
            if name in seen:
                raise ValueError(f"Duplicate consumer member: {name}")
            seen.add(name)
        elif identity(row) in accepted:
            external += 1
        else:
            raise ValueError(f"Unaccepted consumer package identity: {name} {row['version']}")
    if seen != MEMBERS or local_count != 1:
        raise ValueError("Consumer did not resolve both exact runtime Git members")
    return external


def _manifest(uri: str, revision: str) -> str:
    return f"""[package]
name = "{CONSUMER}"
version = "0.0.0"
edition = "2024"
publish = false

[dependencies]
forge-runtime = {{ git = {json.dumps(uri)}, rev = "{revision}", default-features = false }}
forge-wasmtime-probe = {{ git = {json.dumps(uri)}, rev = "{revision}", default-features = false }}

[profile.dev]
debug = 0

[profile.host]
inherits = "dev"
opt-level = 2
"""


if __name__ == "__main__":
    main()
