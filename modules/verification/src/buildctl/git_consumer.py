"""Qualify a conventional Cargo git/rev dependency, not a custom package format."""

import argparse
import hashlib
import json
import os
import shutil
import subprocess
import tempfile
import tomllib
from pathlib import Path

from .guest_build import OUT, ROOT

CONSUMER = "forge-runtime-consumer-smoke"
MEMBERS = {"forge-runtime", "forge-wasmtime-probe"}


def main() -> None:
    """Build and qualify an independent Cargo consumer with the selected guest."""
    parser = argparse.ArgumentParser()
    modes = parser.add_mutually_exclusive_group()
    modes.add_argument("--replay", action="store_true")
    modes.add_argument("--payload-audit", action="store_true")
    modes.add_argument("--large-payload", action="store_true")
    args = parser.parse_args()
    revision = subprocess.check_output(
        ["git", "rev-parse", "HEAD"], cwd=ROOT, text=True
    ).strip()
    lock = ROOT / "Cargo.lock"
    original = lock.read_bytes()
    workspace = tomllib.loads(original.decode())["package"]
    manifest = json.loads((OUT / "validation-guest.json").read_text(encoding="utf-8"))
    guest = OUT / manifest["guest"]
    if (
        manifest["schema"] != 2
        or manifest["identity"]["runtime_revision"] != revision
        or manifest["lock_sha256"] != [hashlib.sha256(original).hexdigest()]
        or hashlib.sha256(guest.read_bytes()).hexdigest()
        != manifest["identity"]["guest_sha256"]
    ):
        raise ValueError("Trusted guest identity does not match this checkout")
    execution_manifest = OUT / "execution-guest.json"
    execution = json.loads(execution_manifest.read_text(encoding="utf-8"))
    execution_guest = OUT / execution["guest"]
    if (
        execution["schema"] != 1
        or execution["identity"]["runtime_revision"] != revision
        or execution["lock_sha256"] != hashlib.sha256(original).hexdigest()
        or hashlib.sha256(execution_guest.read_bytes()).hexdigest()
        != execution["identity"]["sha256"]
    ):
        raise ValueError("Execution guest identity does not match this checkout")
    execution_report = OUT / "execution-consumer.json"
    execution_report.unlink(missing_ok=True)
    toolchain = tomllib.loads(
        (ROOT / "rust-toolchain.toml").read_text(encoding="utf-8")
    )["toolchain"]["channel"]
    env = dict(
        os.environ,
        CARGO_TARGET_DIR=str(ROOT / "target"),
        CARGO_NET_GIT_FETCH_WITH_CLI="true",
    )
    try:
        with tempfile.TemporaryDirectory(prefix="forge-consumer-") as directory:
            consumer = Path(directory)
            (consumer / "src").mkdir()
            for file in (
                "main.rs",
                "execution.rs",
                "replay.rs",
                "payload.rs",
                "large_payload.rs",
            ):
                shutil.copyfile(
                    ROOT / "examples/git_consumer" / file, consumer / "src" / file
                )
            (consumer / "Cargo.toml").write_text(
                _manifest(ROOT.as_uri(), revision), encoding="utf-8"
            )
            consumer_lock = consumer / "Cargo.lock"
            consumer_lock.write_bytes(original)
            # This one resolution is confined to the independent consumer.
            # The accepted external identities are checked before any build.
            cargo = ["cargo", "+" + toolchain]
            host = next(
                line.split(": ", 1)[1]
                for line in subprocess.check_output(
                    ["rustc", "+" + toolchain, "-vV"], text=True
                ).splitlines()
                if line.startswith("host: ")
            )
            metadata = json.loads(
                subprocess.check_output(
                    [
                        *cargo,
                        "metadata",
                        "--format-version",
                        "1",
                        "--filter-platform",
                        host,
                    ],
                    cwd=consumer,
                    env=env,
                    encoding="utf-8",
                    timeout=600,
                )
            )
            resolved = consumer_lock.read_bytes()
            rows = tomllib.loads(resolved.decode())["package"]
            count = verify_lock(workspace, rows, revision)
            if (
                subprocess.check_output(
                    ["git", "rev-parse", "HEAD"], cwd=ROOT, text=True
                ).strip()
                != revision
            ):
                raise RuntimeError(
                    "Runtime revision changed during consumer resolution"
                )
            messages = subprocess.check_output(
                [
                    *cargo,
                    "build",
                    "--locked",
                    "--profile",
                    "host",
                    "--message-format=json-render-diagnostics",
                ],
                cwd=consumer,
                env=env,
                encoding="utf-8",
                timeout=1500,
            )
            executable, footprint = measure_artifacts(
                metadata,
                [json.loads(line) for line in messages.splitlines() if line.strip()],
            )
            command = [
                str(executable),
                str(guest),
                str(execution_guest),
                str(execution_manifest),
                str(execution_report),
            ]
            if args.replay:
                from .execution_replay import prepare, verify_report

                fixture_input = consumer / "replay-input.json"
                replay_report = OUT / "execution-replay.json"
                replay_report.unlink(missing_ok=True)
                fixture_data = prepare(ROOT, fixture_input)
                command.extend(("replay", str(fixture_input), str(replay_report)))
            if args.payload_audit or args.large_payload:
                from .payload_audit import prepare as prepare_payload
                from .payload_audit import verify_report as verify_payload

                payload_input = OUT / "catalog-payload-audit.json"
                payload_report = OUT / "payload-boundary.json"
                payload_report.unlink(missing_ok=True)
                payload_data = prepare_payload(ROOT, payload_input)
                if args.large_payload:
                    from .large_payload import prepare as prepare_large
                    from .large_payload import verify as verify_large

                    large_manifest, large_identity, large_fixtures = prepare_large()
                    large_report = OUT / "large-payload-candidate.json"
                    large_report.unlink(missing_ok=True)
                    command.extend(("large", str(large_manifest), str(large_report)))
                else:
                    command.extend(("payload", str(payload_input), str(payload_report)))
            subprocess.run(
                command,
                cwd=consumer,
                env=env,
                check=True,
                timeout=900
                if args.large_payload
                else 600
                if args.replay or args.payload_audit
                else 300,
            )
            verify_execution(
                json.loads(execution_report.read_text(encoding="utf-8")),
                execution["identity"]["sha256"],
            )
            if args.replay:
                verify_report(
                    json.loads(replay_report.read_text(encoding="utf-8")),
                    fixture_data,
                    execution["identity"],
                )
            if args.large_payload:
                verify_large(
                    json.loads(large_report.read_text(encoding="utf-8")),
                    large_identity,
                    large_fixtures,
                )
                verify_execution(
                    json.loads(
                        (OUT / "large-v2-single-source.json").read_text(
                            encoding="utf-8"
                        )
                    ),
                    large_identity["sha256"],
                )
            if args.payload_audit or args.large_payload:
                verify_payload(
                    json.loads(payload_report.read_text(encoding="utf-8")),
                    payload_data,
                    execution["identity"],
                )
            if consumer_lock.read_bytes() != resolved:
                raise RuntimeError("Locked consumer build modified its own lock")
        (OUT / "git-consumer.json").write_text(
            json.dumps(
                {
                    "result": "passed",
                    "runtime_revision": revision,
                    "guest_sha256": manifest["identity"]["guest_sha256"],
                    "workspace_lock_sha256": hashlib.sha256(original).hexdigest(),
                    "external_packages": count,
                    "cases": 3,
                    "execution_cases": 9,
                    "footprint": footprint,
                    "consumer_lock_sha256": hashlib.sha256(resolved).hexdigest(),
                    "scope": "local Git dependency; no release or CAD acceptance",
                },
                indent=2,
            ),
            encoding="utf-8",
        )
    finally:
        if lock.read_bytes() != original:
            raise RuntimeError("Consumer changed the committed runtime lock")


def verify_execution(report: dict, sha256: str) -> None:
    """Verify generic execution outcomes and the exact trusted guest hash."""
    expected = [
        ("generic-roundtrip", "completed", 3, 3),
        ("consumer-denied", "denied", 1, 0),
        ("malformed-json", "invalid_transport", 0, 0),
        ("handler-timeout", "timeout", 1, 0),
        ("late-handler", "timeout", 1, 0),
        ("large-reply", "limit_exceeded", 1, 0),
        ("call-quota", "limit_exceeded", 4, 4),
        ("invalid-source", "invalid_request", 0, 0),
        ("fresh-recovery", "completed", 3, 3),
    ]
    rows = report["cases"]
    if (
        report["result"] != "passed"
        or report["probe_recovery"] is not True
        or report["guest_sha256"] != sha256
        or [(r["name"], r["status"], r["dispatched"], r["delivered"]) for r in rows]
        != expected
    ):
        raise ValueError("Incomplete independent execution consumer evidence")
    for row in rows:
        events = row["events"]
        if (
            [e["sequence"] for e in events] != list(range(1, len(events) + 1))
            or any(
                e["correlation_id"] != row["name"] or e["payload"] is not None
                for e in events
            )
            or len({e["run_id"] for e in events}) != 1
            or events[0]["kind"] != "run.started"
            or events[-1]["kind"]
            != ("run.completed" if row["status"] == "completed" else "run.failed")
        ):
            raise ValueError("Invalid live event evidence")


def verify_lock(workspace: list[dict], consumer: list[dict], revision: str) -> int:
    """Accept only the existing external identities and exactly pinned local members."""

    def identity(row):
        return tuple(row.get(key) for key in ("name", "version", "source", "checksum"))

    accepted = {identity(row) for row in workspace if row.get("source")}
    versions = {
        row["name"]: row["version"] for row in workspace if not row.get("source")
    }
    seen, external, local_count = set(), 0, 0
    for row in consumer:
        name, source = row["name"], row.get("source", "")
        if name == CONSUMER and not source and row["version"] == "0.0.0":
            local_count += 1
        elif (
            name in MEMBERS
            and source.startswith("git+file:")
            and source.endswith("?rev=" + revision + "#" + revision)
            and row["version"] == versions.get(name)
        ):
            if name in seen:
                raise ValueError(f"Duplicate consumer member: {name}")
            seen.add(name)
        elif identity(row) in accepted:
            external += 1
        else:
            raise ValueError(
                f"Unaccepted consumer package identity: {name} {row['version']}"
            )
    if seen != MEMBERS or local_count != 1:
        raise ValueError("Consumer did not resolve both exact runtime Git members")
    return external


def measure_artifacts(metadata: dict, messages: list[dict]) -> tuple[Path, dict]:
    """Measure only the compiler outputs selected by the actual consumer build.

    Fresh and rebuilt artifacts have the same accounting. Sizes are logical
    file lengths, not compressed cache size or linked executable contributions.
    """
    packages = {package["id"]: package for package in metadata["packages"]}
    libraries = {}
    owners = {}
    executables = set()
    for message in messages:
        if message.get("reason") != "compiler-artifact":
            continue
        package_id = message["package_id"]
        package = packages[package_id]
        target = message["target"]
        if package["name"] == CONSUMER and package["source"] is None:
            if "bin" in target["kind"] and message.get("executable"):
                executables.add(Path(message["executable"]).resolve())
            continue
        if not set(target["kind"]) & {
            "lib",
            "rlib",
            "dylib",
            "cdylib",
            "staticlib",
            "proc-macro",
        }:
            continue
        for filename in message["filenames"]:
            path = Path(filename).resolve()
            if path.suffix not in {
                ".rlib",
                ".rmeta",
                ".so",
                ".dll",
                ".dylib",
                ".a",
                ".lib",
            }:
                continue
            if path in owners:
                if owners[path] != package_id:
                    raise ValueError(
                        "Compiler output shared by different package identities"
                    )
                continue
            owners[path] = package_id
            libraries.setdefault(package_id, []).append(
                {"filename": path.name, "bytes": _file_size(path)}
            )
    if len(executables) != 1:
        raise ValueError("Expected exactly one consumer executable")
    executable = executables.pop()
    members, external = {}, []
    for package_id, files in sorted(libraries.items()):
        package = packages[package_id]
        files.sort(key=lambda row: row["filename"])
        row = {
            "name": package["name"],
            "version": package["version"],
            "files": files,
            "bytes": sum(file["bytes"] for file in files),
        }
        if package["name"] in MEMBERS and (package["source"] or "").startswith(
            "git+file:"
        ):
            if package["name"] in members:
                raise ValueError("Duplicate runtime library package")
            members[package["name"]] = row
        else:
            external.append(row)
    if set(members) != MEMBERS or any(
        not any(file["filename"].endswith(".rlib") for file in row["files"])
        for row in members.values()
    ):
        raise ValueError("Missing runtime member rlib")
    if not external:
        raise ValueError("Missing external library outputs")
    return executable, {
        "consumer_executable_bytes": _file_size(executable),
        "runtime_member_libraries": members,
        "external_library_bytes": sum(row["bytes"] for row in external),
        "external_library_files": sum(len(row["files"]) for row in external),
        "external_libraries": external,
        "scope": "unique Cargo-reported library files; logical bytes, not cache or linked size",
    }


def _file_size(path: Path) -> int:
    if not path.is_file() or path.stat().st_size <= 0:
        raise ValueError(f"Missing or empty compiler output: {path.name}")
    return path.stat().st_size


def _manifest(uri: str, revision: str) -> str:
    return f"""[package]
name = "{CONSUMER}"
version = "0.0.0"
edition = "2024"
publish = false

[dependencies]
forge-runtime = {{ git = {json.dumps(uri)}, rev = "{revision}", default-features = false }}
forge-wasmtime-probe = {{ git = {json.dumps(uri)}, rev = "{revision}", default-features = false, features = ["execution"] }}

[profile.dev]
debug = 0

[profile.host]
inherits = "dev"
opt-level = 2
"""


if __name__ == "__main__":
    main()
