"""Branch-only v2 project validation candidate, built with the existing guest profile."""
import hashlib
import json
import subprocess

from .generated import sync_tree
from .guest_build import ROOT, OUT, TARGET, PROBE, forge_guest_environment
from .wasm_exports import restrict_exports, PROJECT_CHECK_ABI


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
        manifest.write_text(json.dumps(identity, indent=2), encoding="utf-8")
        return manifest, identity
    finally:
        if (ROOT / "Cargo.lock").read_bytes() != lock:
            raise RuntimeError("Project candidate changed committed lock")


def verify(report, identity):
    expected = ["v1-rejects-project", "v2-single-source", "project-ir", "explicit-package", "syntax-no-execution",
                "helper-syntax-location", "missing-module", "helper-runtime-diagnostic", "fresh-store", "recovery"]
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
