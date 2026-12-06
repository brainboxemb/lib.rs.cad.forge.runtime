"""Collect declared Cargo license metadata and notice hashes for review, not approval."""

import hashlib
import json
import subprocess
from pathlib import Path

from .release_inventory import MANIFESTS, ROOT, inventory

# Each graph matches an existing build's feature/target selection. Metadata
# includes build/dev dependencies and is not proof of what a binary links.
GRAPHS = (
    ("native-core", MANIFESTS[0], (), "host"),
    ("native-interpreter", MANIFESTS[0], ("interpreter",), "host"),
    ("wasm-validation", MANIFESTS[1], ("source-input",), "wasm32-unknown-unknown"),
    (
        "wasm-staging",
        MANIFESTS[1],
        ("staged-callback", "source-input"),
        "wasm32-unknown-unknown",
    ),
    ("wasmtime-validation", MANIFESTS[2], ("validation-worker",), "host"),
    ("wasmtime-staging", MANIFESTS[2], ("staged-abi",), "host"),
)
MAX_NOTICE_BYTES = 1024 * 1024


def summarize_graph(
    metadata: dict, locked: list[dict], member: str | None = None
) -> list[dict]:
    """Resolve package identities against a single immutable lock inventory."""

    def identity(row):
        return row["name"], row["version"], row.get("source") or ""

    lock = {identity(row): row for row in locked}
    packages = {row["id"]: row for row in metadata["packages"]}
    graph = metadata["resolve"]
    nodes = {row["id"]: row for row in graph["nodes"]}
    if member is None:
        root = graph["root"]
    else:
        candidates = [
            p for p in metadata["workspace_members"] if packages[p]["name"] == member
        ]
        if len(candidates) != 1:
            raise ValueError(f"Expected exactly one workspace member: {member}")
        root = candidates[0]
    pending = [root]
    seen = set()
    rows = []
    while pending:
        package_id = pending.pop()
        if package_id in seen:
            continue
        seen.add(package_id)
        package = packages[package_id]
        node = nodes[package_id]
        pending.extend(dep["pkg"] for dep in node["deps"])
        key = identity(package)
        if key not in lock:
            raise ValueError(f"Resolved package not in committed lock: {key}")
        notices, declared_file = _notices(package)
        rows.append(
            {
                **lock[key],
                "features": sorted(node["features"]),
                "declared_license": package.get("license"),
                "declared_license_file": declared_file,
                "notice_files": notices,
                "repository": package.get("repository"),
            }
        )
    return sorted(rows, key=identity)


def main() -> None:
    """Record dependency identities and license notices for the exact checkout."""
    revision = _command(["git", "rev-parse", "HEAD"]).decode().strip()
    source = inventory(ROOT, revision)
    # Cargo reads the worktree, so make sure its manifests and locks are the
    # exact committed bytes before and after the metadata invocations.
    workspace = source["workspace"]
    files = {
        member["manifest"]: member["manifest_sha256"] for member in workspace["members"]
    }
    files["Cargo.lock"] = workspace["lock_sha256"]
    _verify_inputs(files)
    host = next(
        line.split(": ", 1)[1]
        for line in _command(["rustc", "-vV"]).decode().splitlines()
        if line.startswith("host: ")
    )
    members = {row["manifest"]: row["package"]["name"] for row in workspace["members"]}
    graphs = []
    try:
        for name, manifest, features, platform in GRAPHS:
            target = host if platform == "host" else platform
            command = [
                "cargo",
                "metadata",
                "--locked",
                "--format-version",
                "1",
                "--manifest-path",
                manifest,
                "--filter-platform",
                target,
                "--no-default-features",
            ]
            if features:
                command += ["--features", ",".join(features)]
            metadata = json.loads(_command(command))
            rows = summarize_graph(
                metadata, workspace["locked_packages"], members[manifest]
            )
            review = [
                {
                    "name": row["name"],
                    "version": row["version"],
                    "source": row.get("source"),
                }
                for row in rows
                if not row["declared_license"] and not row["declared_license_file"]
            ]
            graphs.append(
                {
                    "name": name,
                    "manifest": manifest,
                    "target": target,
                    "features": list(features),
                    "packages": rows,
                    "missing_declared_license": review,
                }
            )
            print(
                f"{name}: {len(rows)} resolved packages; {len(review)} lack declared licensing metadata"
            )
    finally:
        _verify_inputs(files)
    output = {
        "schema": 2,
        "kind": "dependency-license-inventory",
        "runtime_revision": revision,
        "host_target": host,
        "graphs": graphs,
        "limitations": [
            "Declared metadata and top-level notice file hashes only; not a legal review.",
            "Build and dev dependencies and workspace-unified features may be included; not a linked-binary SBOM.",
            "Individual file notices and frozen Python/Forge source rights require separate review.",
            "No package is automatically authorized for redistribution.",
        ],
    }
    path = ROOT / "build" / "dependency-licenses.json"
    path.parent.mkdir(exist_ok=True)
    temporary = path.with_suffix(".tmp")
    temporary.write_bytes(
        (json.dumps(output, indent=2, sort_keys=True) + "\n").encode()
    )
    temporary.replace(path)


def _notices(package: dict) -> tuple[list[dict], str | None]:
    root = Path(package["manifest_path"]).parent
    declared = package.get("license_file")
    # Cargo may return an absolute path. Report a relative name only; do not
    # follow paths escaping the package or read external symlinks.
    declared_name = None
    candidates = []
    if declared:
        path = root / declared
        try:
            declared_name = path.relative_to(root).as_posix()
        except ValueError:
            declared_name = "<outside package>"
        candidates.append(path)
    candidates.extend(
        path
        for path in root.iterdir()
        if path.name.upper().startswith(("LICENSE", "COPYING", "NOTICE", "COPYRIGHT"))
    )
    rows = {}
    for path in candidates:
        try:
            resolved = path.resolve(strict=True)
            relative = resolved.relative_to(root.resolve()).as_posix()
        except (OSError, ValueError):
            continue
        if not resolved.is_file() or resolved.stat().st_size > MAX_NOTICE_BYTES:
            continue
        rows[relative] = {
            "path": relative,
            "sha256": hashlib.sha256(resolved.read_bytes()).hexdigest(),
        }
    return [rows[key] for key in sorted(rows)], declared_name


def _verify_inputs(files: dict) -> None:
    for path, digest in files.items():
        if hashlib.sha256((ROOT / path).read_bytes()).hexdigest() != digest:
            raise ValueError(
                f"Working input differs from committed release identity: {path}"
            )


def _command(argv: list[str]) -> bytes:
    return subprocess.check_output(argv, cwd=ROOT, timeout=600)


if __name__ == "__main__":
    main()
