"""Explicit maintenance: generate a candidate Forge source inventory, never update the live pin.

Only Git objects from an accepted immutable Forge snapshot are read. The
existing materializer remains the runtime build path.
"""
import base64
import hashlib
import json
from pathlib import Path, PurePosixPath
import subprocess
import tempfile

from .sources import git_blob

ROOT = Path(__file__).resolve().parents[4]
REPO = "brainboxemb/lib.py.cad.forge.DEV"
SOURCE = "b54cb6c0c267fe2c4a6695e985156bc78d1f9f34"
BUILD = "0e6dbaaf12150706650bcea272887331b4a07611"
STEP = "step0077"
NEW_CASES = (
    "contour_copy_mirror", "mirror_shape", "presentation", "shell_box",
    "text2d", "tube_oval", "tube_rect", "tube_round",
)


def fixture_targets(previous: dict) -> list[str]:
    """Retain every prior fixture target and add eight exact upstream pairs."""
    targets = [row["target"] for row in previous["fixtures"]]
    if len(targets) != 75 or len(set(targets)) != 75:
        raise ValueError("Unexpected prior fixture inventory")
    for case in NEW_CASES:
        targets.extend(f"{case}/{file}" for file in ("model.py", "expected-ir.yml"))
    if len(targets) != 91 or len(set(targets)) != 91:
        raise ValueError("Invalid new fixture inventory")
    return sorted(targets)


def fixture_paths(previous: dict) -> dict[str, str]:
    """Preserve original upstream locations, including test-only fixtures."""
    result = {}
    for row in previous["fixtures"]:
        if not row["path"].startswith(previous["step"] + "/"):
            raise ValueError("Unexpected prior fixture source location")
        result[row["target"]] = STEP + row["path"][len(previous["step"]):]
    for case in NEW_CASES:
        for file in ("model.py", "expected-ir.yml"):
            target = f"{case}/{file}"
            result[target] = f"{STEP}/examples/{target}"
    if sorted(result) != fixture_targets(previous):
        raise ValueError("Unexpected fixture mapping")
    return result


def tree_rows(data: bytes) -> dict[str, str]:
    """Parse NUL-delimited git ls-tree output; no symlinks or submodules."""
    rows = {}
    for entry in data.split(b"\0"):
        if not entry:
            continue
        metadata, raw_path = entry.split(b"\t", 1)
        mode, kind, blob = metadata.decode("ascii").split()
        path = raw_path.decode("utf-8")
        rel = PurePosixPath(path)
        if (mode not in ("100644", "100755") or kind != "blob"
                or len(blob) != 40 or any(c not in "0123456789abcdef" for c in blob)
                or not rel.parts or rel.is_absolute() or ".." in rel.parts
                or "\\" in path or ":" in path or path in rows):
            raise ValueError(f"Unexpected source tree entry: {path}")
        rows[path] = blob
    return rows


def record(root: Path, tree: dict[str, str], path: str, target: str) -> dict:
    file = root / path
    if not file.is_file() or file.is_symlink() or not file.resolve().is_relative_to(root.resolve()):
        raise ValueError(f"Missing regular file: {path}")
    data = file.read_bytes()
    blob = tree[path]
    if git_blob(data) != blob:
        raise ValueError(f"Checkout bytes differ from Git object: {path}")
    return {"path": path, "target": target, "blob": blob, "bytes": len(data)}


def git(work: Path, *args: str) -> bytes:
    return subprocess.run(["git", "-c", "core.autocrlf=false", "-C", str(work), *args],
                          check=True, stdout=subprocess.PIPE, timeout=600).stdout


def checkout(work: Path, revision: str, paths: list[str]) -> dict[str, str]:
    git(work, "init", "-q")
    git(work, "remote", "add", "origin", f"https://github.com/{REPO}.git")
    git(work, "fetch", "--depth=1", "--filter=blob:none", "origin", revision)
    if git(work, "rev-parse", "FETCH_HEAD").decode().strip() != revision:
        raise ValueError("Unexpected fetched revision")
    git(work, "sparse-checkout", "init", "--no-cone")
    git(work, "sparse-checkout", "set", "--no-cone", *["/" + p for p in paths])
    git(work, "checkout", "--detach", revision)
    return tree_rows(git(work, "ls-tree", "-r", "-z", revision, "--", *paths))


def main():
    current = ROOT / "runtime/sources.json"
    before = current.read_bytes()
    manifest = json.loads(before)
    previous = manifest["forge"]
    if previous["step"] != "step0063" or previous["repo"] != REPO:
        raise ValueError("Inventory refresh requires the exact prior lane")
    targets = fixture_paths(previous)
    with tempfile.TemporaryDirectory(prefix="forge-inventory-") as directory:
        root = Path(directory)
        source = root / "source"
        build = root / "evidence"
        source.mkdir()
        build.mkdir()
        manifest_path = f"{STEP}/manifest.json"
        evidence_tree = checkout(build, BUILD, [manifest_path])
        record(build, evidence_tree, manifest_path, "manifest.json")
        evidence = json.loads((build / manifest_path).read_text(encoding="utf-8"))
        if (evidence["source_sha"] != SOURCE or evidence["step"] != STEP
                or evidence["result"] != "passed" or evidence["exploratory"]
                or not all(v == "passed" for v in evidence["gates"].values())):
            raise ValueError("Upstream qualification not accepted")
        prefix = f"{STEP}/src/"
        package_path = f"{STEP}/pyproject.toml"
        wanted = [prefix + "forge", package_path] + list(targets.values())
        tree = checkout(source, SOURCE, wanted)
        import tomllib
        version = tomllib.loads((source / package_path).read_text(encoding="utf-8"))["project"]["version"]
        record(source, tree, package_path, "pyproject.toml")
        paths = sorted(p for p in tree if p.startswith(prefix + "forge/"))
        if not paths or any(not p.endswith(".py") for p in paths):
            raise ValueError("Review new non-Python package resources before freezing")
        files = [record(source, tree, p, p.removeprefix(prefix)) for p in paths]
        fixtures = [record(source, tree, targets[t], t) for t in sorted(targets)]
        old_files = {r["target"] for r in previous["files"]}
        new_files = {r["target"] for r in files}
        candidate = {"repo": REPO, "commit": SOURCE, "step": STEP,
                     "package_version": version, "files": files, "fixtures": fixtures}
        result = json.dumps(candidate, indent=2) + "\n"
        output = ROOT / "build"
        output.mkdir(exist_ok=True)
        (output / "forge-inventory-candidate.json").write_text(result, encoding="utf-8")
        (output / "forge-inventory-review.json").write_text(json.dumps({
            "result": "candidate_only", "source": SOURCE, "build": BUILD,
            "source_files": len(files), "fixture_files": len(fixtures),
            "added_modules": sorted(new_files - old_files),
            "removed_modules": sorted(old_files - new_files),
            "candidate_sha256": hashlib.sha256(result.encode()).hexdigest(),
            "old_inventory_sha256": hashlib.sha256(before).hexdigest(),
            "upstream_manifest_blob": evidence_tree[manifest_path],
        }, indent=2), encoding="utf-8")
        # Transfer only the Forge section for explicit review/commit, never stdlib.
        encoded = base64.b64encode(result.encode()).decode("ascii")
        print("FORGE_INVENTORY_BASE64_BEGIN")
        for i in range(0, len(encoded), 120):
            print(encoded[i:i+120])
        print("FORGE_INVENTORY_BASE64_END", flush=True)
    if current.read_bytes() != before:
        raise ValueError("Candidate generation changed the active inventory")


if __name__ == "__main__":
    main()
