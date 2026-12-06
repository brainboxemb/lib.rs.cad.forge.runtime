"""Generate a candidate inventory from an explicitly pinned accepted root snapshot.

Review by default; explicitly apply a coherent update without committing it.
"""

import argparse
import base64
import hashlib
import json
import re
import subprocess
import tempfile
import tomllib
from pathlib import Path, PurePosixPath

from .sources import git_blob

ROOT = Path(__file__).resolve().parents[4]
REPO = "brainboxemb/lib.py.cad.cbpf"


def main() -> None:
    """Review or explicitly prepare an immutable CBPF snapshot update."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--step", help="Accepted snapshot label, e.g. step0084")
    parser.add_argument("--revision", help="Full commit SHA of that snapshot")
    parser.add_argument("--package", choices=("forge", "cbpf"))
    parser.add_argument(
        "--apply", action="store_true", help="Update the three pins together"
    )
    parser.add_argument(
        "--add-case",
        action="append",
        default=[],
        help="Explicit new upstream example pair to freeze",
    )
    args = parser.parse_args()
    current = ROOT / "runtime/sources.json"
    before = current.read_bytes()
    previous = json.loads(before)["forge"]
    if previous["repo"] != REPO or (args.revision and not args.step):
        raise ValueError("Specify a snapshot step, optionally with its exact revision")
    if (args.apply or args.add_case) and not args.step:
        raise ValueError("Applying or adding cases requires an explicit snapshot step")
    replay_path = ROOT / "runtime/execution-replay.json"
    license_path = ROOT / "LICENSES/source-status.json"
    replay_before = replay_path.read_bytes()
    license_before = license_path.read_bytes()
    replay = json.loads(replay_before)
    license_status = json.loads(license_before)
    originals = {
        current: before,
        replay_path: replay_before,
        license_path: license_before,
    }
    paths = [path.relative_to(ROOT).as_posix() for path in originals]
    if args.apply and git(ROOT, "status", "--porcelain", "--", *paths):
        raise ValueError("Commit or restore pending inventory changes before applying")
    package = args.package or package_namespace(previous)
    if args.package and not args.step and package != package_namespace(previous):
        raise ValueError("A package transition requires an explicit snapshot")
    step = args.step or previous["step"]
    if not re.fullmatch(r"step[0-9]{4}", step):
        raise ValueError("Expected an accepted step label")
    if args.apply and package != package_namespace(previous):
        raise ValueError(
            "Package namespace transitions require explicit implementation review"
        )
    tag = f"refs/tags/snapshot/{step}"
    listing = git(ROOT, "ls-remote", "--refs", f"https://github.com/{REPO}.git", tag)
    revision = resolve_snapshot(
        step, listing, args.revision or (previous["commit"] if not args.step else None)
    )
    targets = fixture_paths(previous, args.add_case)
    replay_paths = (
        [row["path"] for case in replay["cases"] for row in case["files"]]
        if args.apply or not args.step
        else []
    )
    with tempfile.TemporaryDirectory(prefix="forge-inventory-") as directory:
        source = Path(directory)
        prefix = "src/"
        package_path = "pyproject.toml"
        wanted = [prefix + package, package_path, "step.txt"] + sorted(
            set(targets.values()) | set(replay_paths)
        )
        tree = checkout(source, revision, wanted)
        if "step.txt" in tree:
            record(source, tree, "step.txt", "step.txt")
            if (source / "step.txt").read_text(encoding="utf-8").strip() != step:
                raise ValueError("Snapshot step marker disagrees with tag")
        elif int(step.removeprefix("step")) >= 83:
            raise ValueError("Missing root step marker")
        record(source, tree, package_path, package_path)
        project = tomllib.loads((source / package_path).read_text(encoding="utf-8"))[
            "project"
        ]
        if project["name"] != {"forge": "forge-dev", "cbpf": "cbpf"}[package]:
            raise ValueError("Package namespace does not match project metadata")
        version = project["version"]
        paths = sorted(p for p in tree if p.startswith(prefix + package + "/"))
        if not paths or any(not p.endswith(".py") for p in paths):
            raise ValueError("Review new non-Python package resources before freezing")
        files = [record(source, tree, p, p.removeprefix(prefix)) for p in paths]
        fixtures = [record(source, tree, targets[t], t) for t in sorted(targets)]
        old_files = {r["target"]: r["blob"] for r in previous["files"]}
        new_files = {r["target"]: r["blob"] for r in files}
        old_fixtures = {r["target"]: r["blob"] for r in previous["fixtures"]}
        new_fixtures = {r["target"]: r["blob"] for r in fixtures}
        candidate = {
            "repo": REPO,
            "commit": revision,
            "step": step,
            "package_version": version,
            "files": files,
            "fixtures": fixtures,
        }
        result = json.dumps(candidate, indent=2) + "\n"
        review_status = "candidate_only"
        if args.apply or not args.step:
            replay_rows = {
                path: record(source, tree, path, path) for path in replay_paths
            }
            updated = update_metadata(
                json.loads(before), candidate, replay, license_status, replay_rows
            )
            if args.apply:
                apply_metadata(originals, dict(zip(originals, updated, strict=True)))
                review_status = "prepared_update"
                print("CBPF_UPDATE_PREPARED: inspect the Git diff before qualifying")
            else:
                if any(
                    json.loads(data) != value
                    for data, value in zip(originals.values(), updated, strict=True)
                ):
                    raise ValueError(
                        "Current inventory differs from the accepted snapshot"
                    )
                review_status = "verified_current"
                print(f"CBPF_INVENTORY_VERIFIED: {step} {revision}")
        output = ROOT / "build"
        output.mkdir(exist_ok=True)
        (output / "forge-inventory-candidate.json").write_text(result, encoding="utf-8")
        (output / "forge-inventory-review.json").write_text(
            json.dumps(
                {
                    "result": review_status,
                    "source": revision,
                    "tag": tag,
                    "source_files": len(files),
                    "fixture_files": len(fixtures),
                    "added_modules": sorted(new_files.keys() - old_files.keys()),
                    "removed_modules": sorted(old_files.keys() - new_files.keys()),
                    "changed_modules": sorted(
                        k
                        for k in old_files.keys() & new_files.keys()
                        if old_files[k] != new_files[k]
                    ),
                    "added_fixtures": sorted(new_fixtures.keys() - old_fixtures.keys()),
                    "changed_fixtures": sorted(
                        k
                        for k in old_fixtures.keys() & new_fixtures.keys()
                        if old_fixtures[k] != new_fixtures[k]
                    ),
                    "candidate_sha256": hashlib.sha256(result.encode()).hexdigest(),
                    "old_inventory_sha256": hashlib.sha256(before).hexdigest(),
                },
                indent=2,
            ),
            encoding="utf-8",
        )
        if args.step and not args.apply:
            encoded = base64.b64encode(result.encode()).decode("ascii")
            print("FORGE_INVENTORY_BASE64_BEGIN")
            for i in range(0, len(encoded), 120):
                print(encoded[i : i + 120])
            print("FORGE_INVENTORY_BASE64_END", flush=True)
    if not args.apply and any(
        path.read_bytes() != data for path, data in originals.items()
    ):
        raise ValueError("Candidate generation changed the active inventory")


def resolve_snapshot(step: str, listing: bytes, revision: str | None = None) -> str:
    """Resolve exactly one accepted snapshot tag, or verify its explicit revision."""
    if revision is None:
        revision = listing.decode("ascii").split("\t", 1)[0]
    verify_snapshot(step, revision, listing)
    return revision


def update_metadata(
    manifest: dict,
    candidate: dict,
    replay: dict,
    license_status: dict,
    replay_rows: dict,
) -> tuple[dict, dict, dict]:
    """Prepare a same-namespace update without replacing independent evidence."""
    previous = manifest["forge"]
    if (
        candidate["repo"] != previous["repo"]
        or package_namespace(candidate) != package_namespace(previous)
        or replay["schema"] != 1
        or replay["repo"] != previous["repo"]
        or replay["commit"] != previous["commit"]
    ):
        raise ValueError("Inconsistent source or replay identity")
    old = {row["target"]: row for row in previous["fixtures"]}
    new = {row["target"]: row for row in candidate["fixtures"]}
    if len(new) != len(candidate["fixtures"]) or not old.keys() <= new.keys():
        raise ValueError("Missing or duplicate existing fixture targets")
    for target, row in old.items():
        updated = new[target]
        if updated["path"] != row["path"] or (
            not target.endswith(".py") and updated != row
        ):
            raise ValueError(f"Review independent expectation change: {target}")
    cases = []
    for case in replay["cases"]:
        files = []
        for row in case["files"]:
            current = replay_rows[row["path"]]
            exact = {key: current[key] for key in ("path", "blob", "bytes")}
            if not row["path"].endswith("/model.py") and exact != row:
                raise ValueError(f"Review recorded connector change: {row['path']}")
            files.append(exact)
        cases.append({**case, "files": files})
    status = license_status["forge_dev"]
    if (
        status["revision"] != previous["commit"]
        or (
            candidate["commit"] != previous["commit"]
            and (
                status["license"] != "UNKNOWN"
                or status["redistribution_approved"] is not False
            )
        )
    ):
        raise ValueError("Review source licensing before changing its revision")
    return (
        {**manifest, "forge": candidate},
        {**replay, "commit": candidate["commit"], "cases": cases},
        {**license_status, "forge_dev": {**status, "revision": candidate["commit"]}},
    )


def apply_metadata(originals: dict[Path, bytes], updated: dict[Path, dict]) -> None:
    """Write all reviewed metadata together; restore originals on a write failure."""
    if originals.keys() != updated.keys() or any(
        path.read_bytes() != data for path, data in originals.items()
    ):
        raise ValueError("Inventory changed during snapshot review")
    changed = {
        path: (json.dumps(data, indent=2) + "\n").encode()
        for path, data in updated.items()
        if json.loads(originals[path]) != data
    }
    written = []
    try:
        for path, data in changed.items():
            written.append(path)
            path.write_bytes(data)
    except OSError:
        for path in written:
            path.write_bytes(originals[path])
        raise


def package_namespace(inventory: dict) -> str:
    """Identify the single supported import namespace from verified source targets."""
    packages = {row["target"].split("/", 1)[0] for row in inventory["files"]}
    if packages not in ({"forge"}, {"cbpf"}):
        raise ValueError("Expected exactly one supported source package")
    return packages.pop()


def fixture_paths(previous: dict, new_cases: list[str]) -> dict[str, str]:
    """Retain every prior fixture target, including test-only source locations."""
    result = {}
    prefix = previous["step"] + "/"
    for row in previous["fixtures"]:
        target = row["target"]
        path = row["path"].removeprefix(prefix)
        if target in result or not path.startswith(("examples/", "tests/")):
            raise ValueError("Invalid or duplicate fixture mapping")
        result[target] = path
    for case in new_cases:
        if not re.fullmatch(r"[a-z0-9_][a-z0-9_-]*", case):
            raise ValueError("Expected an explicit example directory name")
        for file in ("model.py", "expected-ir.yml"):
            target = f"{case}/{file}"
            if target in result:
                raise ValueError("Fixture target already exists")
            result[target] = f"examples/{target}"
    return result


def verify_snapshot(step: str, revision: str, listing: bytes) -> None:
    """Require the exact immutable accepted snapshot tag, not a moving branch."""
    if not re.fullmatch(r"step[0-9]{4}", step) or not re.fullmatch(
        r"[0-9a-f]{40}", revision
    ):
        raise ValueError("Expected a step label and full immutable commit")
    expected = f"{revision}\trefs/tags/snapshot/{step}"
    if listing.decode("ascii").strip() != expected:
        raise ValueError("Accepted snapshot tag does not match the explicit revision")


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
        if (
            mode not in ("100644", "100755")
            or kind != "blob"
            or len(blob) != 40
            or any(c not in "0123456789abcdef" for c in blob)
            or not rel.parts
            or rel.is_absolute()
            or ".." in rel.parts
            or "\\" in path
            or ":" in path
            or path in rows
        ):
            raise ValueError(f"Unexpected source tree entry: {path}")
        rows[path] = blob
    return rows


def record(root: Path, tree: dict[str, str], path: str, target: str) -> dict:
    """Verify a checked-out regular file against its Git blob and record its identity."""
    file = root / path
    if (
        not file.is_file()
        or file.is_symlink()
        or not file.resolve().is_relative_to(root.resolve())
    ):
        raise ValueError(f"Missing regular file: {path}")
    data = file.read_bytes()
    blob = tree[path]
    if git_blob(data) != blob:
        raise ValueError(f"Checkout bytes differ from Git object: {path}")
    return {"path": path, "target": target, "blob": blob, "bytes": len(data)}


def git(work: Path, *args: str) -> bytes:
    """Execute Git with reproducible line endings in the specified checkout."""
    return subprocess.run(
        ["git", "-c", "core.autocrlf=false", "-C", str(work), *args],
        check=True,
        stdout=subprocess.PIPE,
        timeout=600,
    ).stdout


def checkout(work: Path, revision: str, paths: list[str]) -> dict[str, str]:
    """Fetch the exact revision and materialize only the requested source paths."""
    git(work, "init", "-q")
    git(work, "remote", "add", "origin", f"https://github.com/{REPO}.git")
    git(work, "fetch", "--depth=1", "--filter=blob:none", "origin", revision)
    if git(work, "rev-parse", "FETCH_HEAD").decode().strip() != revision:
        raise ValueError("Unexpected fetched revision")
    git(work, "sparse-checkout", "init", "--no-cone")
    git(work, "sparse-checkout", "set", "--no-cone", *["/" + p for p in paths])
    git(work, "checkout", "--detach", revision)
    return tree_rows(git(work, "ls-tree", "-r", "-z", revision, "--", *paths))


if __name__ == "__main__":
    main()
