"""Branch-only v2 project validation candidate, built with the existing guest profile."""
import hashlib
import json
import os
import subprocess

from .generated import sync_tree
from .guest_build import ROOT, OUT, TARGET, PROBE, forge_guest_environment
from .wasm_exports import restrict_exports, PROJECT_CHECK_ABI, PROJECT_EXEC_ABI


def prepare():
    lock = (ROOT / "Cargo.lock").read_bytes()
    try:
        sync_tree(ROOT / "src/frozen", PROBE / "src/frozen")
        subprocess.run(["cargo", "build", "--locked", "--manifest-path", str(PROBE / "Cargo.toml"),
                        "--profile", "guest", "--target", TARGET, "--no-default-features",
                        "--features", "project-source"],
                       env=forge_guest_environment(ROOT / "target"), check=True, timeout=1500)
        raw = (ROOT / "target" / TARGET / "guest/forge_wasm_fixtures.wasm").read_bytes()
        guest, _ = restrict_exports(raw, source_input=True, source_check=True, project_check=True)
        module = OUT / "forge_project_input.wasm"
        module.write_bytes(guest)
        manifest = OUT / "project-guest-candidate.json"
        identity = {"abi": 2, "guest": module.name, "guest_sha256": hashlib.sha256(guest).hexdigest(),
                    "runtime_revision": subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT, text=True).strip(),
                    "forge_revision": json.loads((ROOT / "runtime/sources.json").read_text(encoding="utf-8"))["forge"]["commit"],
                    "lock_sha256": hashlib.sha256(lock).hexdigest(), "exports": sorted(PROJECT_CHECK_ABI)}
        subprocess.run(["cargo", "build", "--locked", "--manifest-path", str(PROBE / "Cargo.toml"),
                        "--profile", "guest", "--target", TARGET, "--no-default-features",
                        "--features", "project-source,staged-callback"],
                       env=forge_guest_environment(ROOT / "target"), check=True, timeout=1500)
        raw = (ROOT / "target" / TARGET / "guest/forge_wasm_fixtures.wasm").read_bytes()
        execution, _ = restrict_exports(raw, source_input=True, project_execution=True)
        executable_guest = OUT / "forge_project_execution.wasm"
        executable_guest.write_bytes(execution)
        execution_manifest = OUT / "project-execution-guest-candidate.json"
        execution_identity = {"runtime_revision": identity["runtime_revision"],
                              "forge_revision": identity["forge_revision"],
                              "sha256": hashlib.sha256(execution).hexdigest(), "abi": 2}
        execution_manifest.write_text(json.dumps({"schema": 1, "guest": executable_guest.name,
            "identity": execution_identity, "lock_sha256": identity["lock_sha256"],
            "exports": sorted(PROJECT_EXEC_ABI)}, indent=2), encoding="utf-8")
        identity["execution_manifest"] = execution_manifest.name
        identity["execution_sha256"] = execution_identity["sha256"]
        manifest.write_text(json.dumps(identity, indent=2), encoding="utf-8")
        subprocess.run(["cargo", "test", "--locked", "--manifest-path",
                        str(ROOT / "crates/forge-runtime-host/Cargo.toml"), "--profile", "host",
                        "--features", "qualification", "--test", "project_candidate", "--", "--ignored", "--nocapture"],
                       env=dict(os.environ, CARGO_TARGET_DIR=str(ROOT / "target"),
                                FORGE_PROJECT_VALIDATION_GUEST=str(module),
                                FORGE_PROJECT_EXECUTION_GUEST=str(executable_guest)),
                       check=True, timeout=600)
        from .project_catalog import prepare as prepare_catalog
        prepare_catalog()
        return manifest, identity
    finally:
        if (ROOT / "Cargo.lock").read_bytes() != lock:
            raise RuntimeError("Project candidate changed committed lock")


def verify(report, identity):
    expected = ["v1-rejects-project", "v2-single-source", "project-ir", "explicit-package", "syntax-no-execution",
                "helper-syntax-location", "missing-module", "helper-runtime-diagnostic", "fresh-store", "recovery",
                "circular-import", "fresh-helper-content", "multiple-syntax-errors"]
    if (report["scope"] != "branch-only project validation; no CAD"
            or report["guest_sha256"] != identity["guest_sha256"]
            or report["runtime_revision"] != identity["runtime_revision"]
            or report["forge_revision"] != identity["forge_revision"]
            or [row["name"] for row in report["cases"]] != expected):
        raise ValueError("Incomplete project candidate evidence")
    helper = report["cases"][7]["result"]["diagnostic"]
    # Preserve the actual runtime location for review; do not claim helper location parity.
    if "HELPER_DIAGNOSTIC_MARKER" not in helper["message"]:
        raise ValueError("Missing helper runtime diagnostic")


def verify_execution(report, identity, single_source):
    expected = [("v1-project-denied", "invalid_request", 0, 0),
                ("project-roundtrip", "completed", 3, 3),
                ("project-denied", "denied", 1, 0),
                ("project-recovery", "completed", 3, 3)]
    if (report["scope"] != "branch-only project execution; synthetic peer; no CAD"
            or report["guest_sha256"] != identity["execution_sha256"]
            or report["runtime_revision"] != identity["runtime_revision"]
            or report["forge_revision"] != identity["forge_revision"]
            or [(r["name"], r["status"], r["dispatched"], r["delivered"]) for r in report["cases"]] != expected):
        raise ValueError("Incomplete project execution evidence")
    from .git_consumer import verify_execution as verify_single
    verify_single(single_source, identity["execution_sha256"])
    hashes = set()
    for row in report["cases"]:
        events = row["events"]
        if ([e["sequence"] for e in events] != list(range(1, len(events) + 1))
                or any(e["correlation_id"] != row["name"] or e["payload"] is not None for e in events)
                or len({e["run_id"] for e in events}) != 1
                or events[0]["kind"] != "run.started"
                or events[-1]["kind"] != ("run.completed" if row["status"] == "completed" else "run.failed")):
            raise ValueError("Invalid project event stream")
        meta = events[0]["details"]
        hashes.add(meta["project_sha256"])
        if (meta["source_sha256"] is not None or len(meta["project_sha256"]) != 64
                or meta["project_module_count"] != 2 or meta["project_wire_bytes"] <= meta["source_bytes"]
                or meta["abi"] != (1 if row["name"] == "v1-project-denied" else 2)):
            raise ValueError("Invalid project start metadata")
    if len(hashes) != 1:
        raise ValueError("Project identity changed across runs")
