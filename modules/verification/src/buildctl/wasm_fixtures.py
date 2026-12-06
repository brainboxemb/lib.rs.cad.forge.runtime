"""Isolated bundled Forge fixture probe."""

import argparse
import hashlib
import json
import resource
import subprocess

from .generated import sync_tree
from .guest_build import OUT, ROOT, TARGET, forge_guest_environment, metadata
from .references import diagnostic_names, read_reference_data, verify_case_names
from .wasm_diagnostics import cases as diagnostic_cases
from .wasm_exports import restrict_exports

PROBE = ROOT / "crates" / "forge-runtime-guest"
PREFIX = "wasm-forge"
TARGET_DIR = ROOT / "target"


def main() -> None:
    """Build the fixed fixture WASM guest using the requested command."""
    parser = argparse.ArgumentParser()
    parser.add_argument("action", choices=("build",))
    parser.parse_args()
    OUT.mkdir(exist_ok=True)
    original = (ROOT / "Cargo.lock").read_bytes()
    try:
        build()
    finally:
        if (ROOT / "Cargo.lock").read_bytes() != original:
            raise RuntimeError("Probe changed the production lock")


def build(*, capability_fixture: dict | None = None, resources: bool = False) -> None:
    """Build the guest from independent references and optional resource probes."""
    lock = ROOT / "Cargo.lock"
    if not lock.is_file():
        raise RuntimeError("Commit the workspace lock first")
    before = lock.read_bytes()
    metadata(probe=PROBE, prefix=PREFIX)
    data = read_reference_data(ROOT)
    # Expected IR and diagnostics remain outside the guest.
    diagnostics = diagnostic_cases(ROOT)
    names = diagnostic_names(ROOT)
    verify_case_names(diagnostics, names)
    data["case_names"] += names
    data["cases"] += diagnostics
    verify_case_names(data["cases"], data["case_names"])
    if capability_fixture is not None:
        if (
            capability_fixture.get("name") != "python_host_capabilities"
            or capability_fixture.get("kind") != "ast"
        ):
            raise ValueError("Unexpected fixed capability fixture")
        data["capability_cases"] = [capability_fixture]
    if resources:
        if capability_fixture is None:
            raise ValueError("Resource gate requires capability baseline")
        from .resource_canaries import fixtures as resource_fixtures

        data["resource_cases"] = resource_fixtures()
    bundled = (
        data["cases"]
        + data.get("capability_cases", [])
        + data.get("resource_cases", [])
    )
    references = OUT / "wasm-forge-references.json"
    references.write_text(json.dumps(data, indent=2), encoding="utf-8")
    fixtures = PROBE / "tests/qualification/fixtures"
    fixtures.mkdir(exist_ok=True)
    (fixtures / "sources.json").write_text(
        json.dumps(
            [
                {
                    "source": c["source"],
                    "ast": c.get("kind") in ("ast", "resource"),
                    "resource": c.get("kind") == "resource",
                }
                for c in bundled
            ]
        ),
        encoding="utf-8",
    )
    frozen = PROBE / "src/frozen"
    sync_tree(ROOT / "src/frozen", frozen)
    subprocess.run(["rustup", "target", "add", TARGET], check=True, timeout=300)
    env = forge_guest_environment(TARGET_DIR)
    subprocess.run(
        [
            "cargo",
            "build",
            "--locked",
            "--manifest-path",
            str(PROBE / "Cargo.toml"),
            "--profile",
            "guest",
            "--target",
            TARGET,
            "--no-default-features",
            "--features",
            "fixed-fixtures",
        ],
        env=env,
        check=True,
        timeout=1500,
    )
    if lock.read_bytes() != before:
        raise RuntimeError("Locked probe build changed its lock")
    wasm = TARGET_DIR / TARGET / "guest" / "forge_wasm_fixtures.wasm"
    raw = wasm.read_bytes()
    restricted, inventory = restrict_exports(raw)
    published = OUT / wasm.name
    published.write_bytes(restricted)
    provenance = {
        "raw_wasm_sha256": hashlib.sha256(raw).hexdigest(),
        "raw_exports": inventory,
        "wasm_sha256": hashlib.sha256(restricted).hexdigest(),
        "wasm_bytes": len(restricted),
        "lock_sha256": hashlib.sha256(before).hexdigest(),
        "reference_sha256": hashlib.sha256(references.read_bytes()).hexdigest(),
        "rustc": subprocess.check_output(["rustc", "-V"], text=True).strip(),
        "target": TARGET,
        "scope": "fixed Forge IR and diagnostics"
        + (
            " plus fixed capability canary"
            if capability_fixture is not None
            else " only"
        )
        + (" and resource canaries" if resources else ""),
    }
    (OUT / "wasm-forge-provenance.json").write_text(
        json.dumps(provenance, indent=2), encoding="utf-8"
    )
    # V8's native call stack is independent of the WASM linear-memory stack.
    # Keep finite host and guest stack limits; do not disable Python checks.
    soft, hard = resource.getrlimit(resource.RLIMIT_STACK)
    requested = 32 * 1024 * 1024
    if soft != resource.RLIM_INFINITY and soft < requested:
        if hard != resource.RLIM_INFINITY and hard < requested:
            raise RuntimeError(
                "Host hard stack limit is below the fixture runner requirement"
            )
        resource.setrlimit(resource.RLIMIT_STACK, (requested, hard))
    subprocess.run(
        [
            "node",
            "--stack-size=8192",
            str(PROBE / "tests/qualification/fixed_guest.mjs"),
            str(published),
            str(references),
            str(OUT / "wasm-forge-engine.json"),
        ],
        check=True,
        timeout=300,
    )


if __name__ == "__main__":
    main()
