"""One-shot experimental lock review; never modify the accepted checkout."""
import hashlib
import io
import json
from pathlib import Path
import subprocess
import tempfile
import tomllib
import zipfile

from .guest_build import ROOT, OUT

ALLOWED = {"rayon", "rayon-core", "crossbeam-deque", "crossbeam-epoch",
           "crossbeam-utils", "either"}
REGISTRY = "registry+https://github.com/rust-lang/crates.io-index"


def main():
    original = (ROOT / "Cargo.lock").read_bytes()
    manifest = (ROOT / "Cargo.toml").read_bytes()
    OUT.mkdir(exist_ok=True)
    for name in ("parallel-candidate.lock", "parallel-lock-review.json"):
        (OUT / name).unlink(missing_ok=True)
    archive = subprocess.check_output(["git", "archive", "--format=zip", "HEAD"], cwd=ROOT, timeout=60)
    with tempfile.TemporaryDirectory(prefix="forge-parallel-review-") as directory:
        root = Path(directory)
        with zipfile.ZipFile(io.BytesIO(archive)) as source:
            source.extractall(root)
        lock = root / "Cargo.lock"
        cargo_toml = root / "Cargo.toml"
        if lock.read_bytes() != original or cargo_toml.read_bytes() != manifest:
            raise ValueError("Candidate archive differs from checkout")
        content = cargo_toml.read_text(encoding="utf-8")
        old = 'features = ["cranelift", "runtime", "std", "wat"]'
        new = 'features = ["cranelift", "runtime", "std", "wat", "parallel-compilation"]'
        if content.count(old) != 1:
            raise ValueError("Expected one exact Wasmtime feature declaration")
        cargo_toml.write_text(content.replace(old, new), encoding="utf-8")
        # Intentionally unlocked only in this temporary candidate checkout.
        metadata = json.loads(subprocess.check_output(
            ["cargo", "metadata", "--format-version", "1", "--manifest-path",
             str(root / "crates/forge-runtime-host/Cargo.toml")],
            cwd=root, encoding="utf-8", timeout=600))
        candidate = lock.read_bytes()
        evidence = review(original, candidate, metadata)
        # Re-resolve with the exact generated lock; no additional changes allowed.
        subprocess.run(["cargo", "metadata", "--locked", "--format-version", "1",
                        "--manifest-path", str(root / "crates/forge-runtime-host/Cargo.toml")],
                       cwd=root, stdout=subprocess.DEVNULL, check=True, timeout=300)
        if lock.read_bytes() != candidate:
            raise ValueError("Locked metadata changed candidate lock")
        if (ROOT / "Cargo.lock").read_bytes() != original or (ROOT / "Cargo.toml").read_bytes() != manifest:
            raise ValueError("Accepted checkout modified")
        (OUT / "parallel-candidate.lock").write_bytes(candidate)
        (OUT / "parallel-lock-review.json").write_text(json.dumps(evidence, indent=2), encoding="utf-8")
        print(json.dumps(evidence, indent=2))


def review(original: bytes, candidate: bytes, metadata: dict) -> dict:
    old, new = [_packages(raw) for raw in (original, candidate)]
    if not old.keys() <= new.keys():
        raise ValueError(f"Existing package identity changed: {sorted(old.keys() - new.keys())}")
    additions = new.keys() - old.keys()
    if not additions or {key[0] for key in additions} - ALLOWED:
        raise ValueError(f"Unexpected new package identities: {sorted(additions)}")
    if any(key[2] != REGISTRY or not key[3] for key in additions):
        raise ValueError("Candidate added a non-registry or unchecksummed package")
    old_names = {key[0] for key in old}
    if any(key[0] in old_names for key in additions):
        raise ValueError("Candidate adds a different version/source of an accepted name")
    changed = []
    for key in sorted(old):
        before = set(old[key].get("dependencies", []))
        after = set(new[key].get("dependencies", []))
        if before != after:
            changed.append({"package": list(key), "removed_edges": sorted(before - after),
                            "added_edges": sorted(after - before)})
    packages = {p["id"]: p for p in metadata["packages"]}
    nodes = metadata["resolve"]["nodes"]
    wasmtime = [n for n in nodes if packages[n["id"]]["name"] == "wasmtime"]
    if len(wasmtime) != 1 or packages[wasmtime[0]["id"]]["version"] != "48.0.10":
        raise ValueError("Unexpected Wasmtime identity")
    features = wasmtime[0]["features"]
    if "parallel-compilation" not in features or "default" in features:
        raise ValueError("Did not resolve only the explicit parallel feature")
    added_names = {key[0] for key in additions}
    licenses = [{"name": p["name"], "version": p["version"], "license": p.get("license")}
                for p in packages.values() if p["name"] in added_names]
    return {"scope": "candidate lock review only, no build or release",
            "old_sha256": hashlib.sha256(original).hexdigest(),
            "candidate_sha256": hashlib.sha256(candidate).hexdigest(),
            "old_packages": len(old), "candidate_packages": len(new),
            "added_identities": [list(key) for key in sorted(additions)],
            "changed_existing_edges": changed,
            "wasmtime_features": sorted(features),
            "added_licenses": sorted(licenses, key=lambda p: p["name"])}


def _packages(raw: bytes) -> dict:
    rows = tomllib.loads(raw.decode("utf-8"))["package"]
    packages = {(p["name"], p["version"], p.get("source", ""), p.get("checksum", "")): p for p in rows}
    if len(packages) != len(rows):
        raise ValueError("Duplicate package identity")
    return packages


if __name__ == "__main__":
    main()
