"""Generate source identity and lock inventory, never release authorization."""

import argparse
import hashlib
import json
import re
import subprocess
import tomllib
from collections.abc import Callable
from pathlib import Path

from .wasm_exports import SOURCE_CHECK_ABI

ROOT = Path(__file__).resolve().parents[4]
MANIFESTS = (
    "Cargo.toml",
    "crates/forge-runtime-guest/Cargo.toml",
    "crates/forge-runtime-host/Cargo.toml",
)
INPUTS = (
    "runtime/sources.json",
    "patches/rustpython/portable.json",
    "rust-toolchain.toml",
    "ci.yml",
    ".cargo/config.toml",
    "LICENSE",
    "LICENSES/RustPython-MIT.txt",
    "LICENSES/Python-PSF.txt",
    "LICENSES/README.md",
    "LICENSES/source-status.json",
    "modules/build/src/buildctl/wasm_exports.py",
)


def inventory(root: Path, revision: str) -> dict:
    """Read immutable Git objects, not a possibly dirty checkout or cached report."""
    if not re.fullmatch(r"[0-9a-f]{40}", revision):
        raise ValueError("Expected a complete immutable Git commit")
    resolved = (
        _git(root, "rev-parse", "--verify", revision + "^{commit}").decode().strip()
    )
    if resolved != revision:
        raise ValueError("Revision is not the exact commit")
    # The ABI constant is from this executable's checkout; forbid mixing it
    # with a different committed implementation when generating the inventory.
    abi_path = "modules/build/src/buildctl/wasm_exports.py"
    if (root / abi_path).read_bytes() != _git(root, "show", f"{revision}:{abi_path}"):
        raise ValueError("ABI definition differs from selected commit")
    return describe(revision, lambda path: _git(root, "show", f"{revision}:{path}"))


def describe(revision: str, read: Callable[[str], bytes]) -> dict:
    """Produce deterministic identity from a single source snapshot."""
    data = {path: read(path) for path in INPUTS}
    sources = json.loads(data["runtime/sources.json"])
    forge_license = json.loads(data["LICENSES/source-status.json"])["forge_dev"]
    if forge_license["revision"] != sources["forge"]["commit"]:
        raise ValueError("Forge source license status must match the pinned revision")
    toolchain = tomllib.loads(data["rust-toolchain.toml"].decode())["toolchain"][
        "channel"
    ]
    lock_bytes = read("Cargo.lock")
    rows = tomllib.loads(lock_bytes.decode())["package"]
    packages = [
        {
            key: row[key]
            for key in ("name", "version", "source", "checksum")
            if key in row
        }
        for row in rows
    ]
    packages.sort(key=lambda row: (row["name"], row["version"], row.get("source", "")))
    common = (
        tomllib.loads(read("Cargo.toml").decode())
        .get("workspace", {})
        .get("package", {})
    )
    members = []
    for path in MANIFESTS:
        content = read(path)
        package = _package_metadata(tomllib.loads(content.decode())["package"], common)
        if (
            sum(
                row["name"] == package["name"]
                and row["version"] == package["version"]
                and "source" not in row
                for row in rows
            )
            != 1
        ):
            raise ValueError(f"Package identity not present in Cargo.lock: {path}")
        members.append(
            {
                "manifest": path,
                "manifest_sha256": _sha(content),
                "package": {
                    key: package[key] for key in ("name", "version", "license")
                },
            }
        )
    wasmtime = [row for row in packages if row["name"] == "wasmtime"]
    if len(wasmtime) != 1:
        raise ValueError("Expected exactly one locked Wasmtime package")
    rustpython = {}
    for name in ("rustpython-vm", "rustpython-stdlib"):
        identities = [row for row in packages if row["name"] == name]
        if len(identities) != 1 or not identities[0].get("source", "").endswith(
            "#" + sources["stdlib"]["commit"]
        ):
            raise ValueError(f"{name} lock does not match frozen stdlib revision")
        rustpython[name] = identities[0]
    return {
        "schema": 2,
        "kind": "source-inventory",
        "runtime_revision": revision,
        "runtime": members[0]["package"],
        "rust_toolchain": toolchain,
        "rustpython": rustpython,
        "wasmtime": wasmtime[0],
        "forge": {
            key: sources["forge"][key]
            for key in ("repo", "step", "commit", "package_version")
        },
        "stdlib": {key: sources["stdlib"][key] for key in ("repo", "commit")},
        "forge_license_status": forge_license,
        "frozen_file_counts": {
            group: len(sources[group]["files"]) for group in ("forge", "stdlib")
        },
        "input_sha256": {path: _sha(content) for path, content in sorted(data.items())},
        "validation_guest_contract": {
            "format": "core-wasm",
            "expected_imports": [],
            "expected_exports": sorted(SOURCE_CHECK_ABI),
        },
        "workspace": {
            "lock": "Cargo.lock",
            "lock_sha256": _sha(lock_bytes),
            "locked_packages": packages,
            "members": members,
        },
        "limitations": [
            "Source and lock identity only; not an artifact, build or qualification report.",
            "Locked packages include optional and other-platform dependencies; not a linked-binary SBOM.",
            "No guest/artifact hash or redistribution approval is inferred.",
        ],
    }


def main() -> None:
    """Write the deterministic source inventory for the selected immutable revision."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--revision", help="Exact commit SHA; defaults to checked-out HEAD"
    )
    args = parser.parse_args()
    revision = args.revision or _git(ROOT, "rev-parse", "HEAD").decode().strip()
    result = inventory(ROOT, revision)
    out = ROOT / "build" / "release-inventory.json"
    out.parent.mkdir(exist_ok=True)
    temporary = out.with_suffix(".tmp")
    temporary.write_bytes(
        (json.dumps(result, indent=2, sort_keys=True) + "\n").encode()
    )
    temporary.replace(out)
    print(
        f"Recorded one workspace lock, {len(result['workspace']['members'])} members for {revision}; not release evidence"
    )


def _package_metadata(package: dict, common: dict) -> dict:
    values = {}
    for key in ("name", "version", "license"):
        value = package[key]
        if isinstance(value, dict):
            if value != {"workspace": True} or key not in common:
                raise ValueError(f"Unresolved workspace package metadata: {key}")
            value = common[key]
        if not isinstance(value, str) or not value:
            raise ValueError(f"Invalid package metadata: {key}")
        values[key] = value
    return values


def _git(root: Path, *args: str) -> bytes:
    return subprocess.check_output(["git", "-C", str(root), *args], timeout=30)


def _sha(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


if __name__ == "__main__":
    main()
