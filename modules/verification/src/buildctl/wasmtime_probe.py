"""Isolated Wasmtime host lock and fixed guest qualification, no native dependency changes."""

import argparse
import hashlib
import json
import os
import subprocess

from . import resource_canaries, sandbox_canaries
from .guest_build import OUT, ROOT
from .references import diagnostic_names, reference_names, verify_case_names

PROBE = ROOT / "crates/forge-runtime-host"
TARGET = ROOT / "target"


def main() -> None:
    """Select the fixed guest, capability or resource qualification."""
    parser = argparse.ArgumentParser()
    parser.add_argument("action", choices=("probe", "capabilities", "resources"))
    args = parser.parse_args()
    OUT.mkdir(exist_ok=True)
    native = (ROOT / "Cargo.lock").read_bytes()
    try:
        if args.action in ("capabilities", "resources"):
            capability_gate(resources=args.action == "resources")
        else:
            report = OUT / "wasmtime-verification.json"
            report.unlink(missing_ok=True)
            report.write_text(json.dumps(qualify(), indent=2))
    finally:
        if (ROOT / "Cargo.lock").read_bytes() != native:
            raise RuntimeError("Experiment changed an accepted lock")


def capability_gate(*, resources: bool = False) -> None:
    """Run host capability denial checks with optional resource fixtures."""
    # The guest build imports POSIX resource limits; keep Windows fast imports portable.
    from . import wasm_fixtures

    report = OUT / (
        "wasmtime-resource-verification.json"
        if resources
        else "wasmtime-capability-verification.json"
    )
    report.unlink(missing_ok=True)
    # Never place the host-only sentinel or environment value in artifact paths.
    root = ROOT / ".cache"
    root.mkdir(exist_ok=True)
    with sandbox_canaries.host_targets(root) as (targets, environment):
        wasm_fixtures.build(
            capability_fixture=sandbox_canaries.fixture(targets), resources=resources
        )
        verification = qualify(
            capabilities=True, resources=resources, environment=environment
        )
    # Host filesystem/socket assertions run on context exit. Only now publish success.
    verification["host_side_effects"] = "none"
    report.write_text(json.dumps(verification, indent=2))


def expected_cases(
    data: dict, capabilities: bool, resources: bool = False
) -> list[dict]:
    """Resolve the exact fixed fixture inventory for the selected mode."""
    if resources:
        if (
            not capabilities
            or data.get("resource_cases") != resource_canaries.fixtures()
        ):
            raise RuntimeError("Incomplete fixed resource fixture set")
    elif "resource_cases" in data:
        raise RuntimeError("Unexpected fixed resource fixtures")
    cases = data.get("cases")
    expected = reference_names(ROOT) + diagnostic_names(ROOT)
    source = json.loads((ROOT / "runtime/sources.json").read_text())["forge"]
    if data.get("forge") != source["commit"] or data.get("case_names") != expected:
        raise RuntimeError("Stale or incomplete Wasmtime baseline fixture set")
    try:
        verify_case_names(cases, expected)
    except (ValueError, KeyError, TypeError) as error:
        raise RuntimeError("Incomplete Wasmtime baseline fixture set") from error
    if not capabilities:
        if "capability_cases" in data:
            raise RuntimeError("Unexpected fixed capability fixture")
        return cases
    extra = data.get("capability_cases")
    if (
        not isinstance(extra, list)
        or len(extra) != 1
        or not isinstance(extra[0], dict)
        or extra[0].get("name") != "python_host_capabilities"
        or extra[0].get("kind") != "ast"
        or not sandbox_canaries.matches(extra[0].get("expected"))
    ):
        raise RuntimeError("Incomplete fixed capability fixture set")
    return cases + extra


def qualify(
    *,
    capabilities: bool = False,
    resources: bool = False,
    environment: dict | None = None,
) -> dict:
    """Execute the fixed WASM guest and verify its results independently."""
    lock = ROOT / "Cargo.lock"
    before = lock.read_bytes()
    metadata()
    subprocess.run(
        [
            "cargo",
            "build",
            "--locked",
            "--manifest-path",
            str(PROBE / "Cargo.toml"),
            "--profile",
            "host",
            "--features",
            "qualification",
            "--bin",
            "forge-wasmtime-probe",
        ],
        env=dict(os.environ, CARGO_TARGET_DIR=str(TARGET)),
        check=True,
        timeout=1500,
    )
    if lock.read_bytes() != before:
        raise RuntimeError("Wasmtime lock changed")
    module = OUT / "forge_wasm_fixtures.wasm"
    references = OUT / "wasm-forge-references.json"
    provenance = json.loads((OUT / "wasm-forge-provenance.json").read_text())
    for path, key in [(module, "wasm_sha256"), (references, "reference_sha256")]:
        if hashlib.sha256(path.read_bytes()).hexdigest() != provenance[key]:
            raise RuntimeError("Guest evidence mismatch")
    expected = expected_cases(
        json.loads(references.read_text()), capabilities, resources
    )
    output = OUT / "wasmtime-results.json"
    output.unlink(missing_ok=True)
    log = OUT / "wasmtime-host.log"
    command = [
        str(TARGET / "host/forge-wasmtime-probe"),
        str(module),
        str(references),
        str(output),
    ]
    if resources:
        command.append("--resources")
    elif capabilities:
        command.append("--capabilities")
    # Persist output even when the process deadline terminates the compiler/host.
    try:
        with log.open("w", encoding="utf-8") as stream:
            subprocess.run(
                command,
                env=environment,
                stdout=stream,
                stderr=subprocess.STDOUT,
                check=True,
                timeout=600,
            )
    finally:
        if log.exists():
            print(log.read_text(encoding="utf-8", errors="replace"), flush=True)
    result = json.loads(output.read_text())
    rows = result["cases"]
    if (
        len(rows) != len(expected)
        or result["result"] != "passed"
        or result.get("capability_mode") is not capabilities
    ):
        raise RuntimeError("Incomplete Wasmtime fixture gate")
    for fixture, row in zip(expected, rows, strict=True):
        if row["name"] != fixture["name"] or not matches(fixture, row["result"]):
            raise RuntimeError(f"Wasmtime mismatch: {fixture['name']}")
    if [x["name"] for x in result["canaries"]] != [
        "fuel",
        "epoch",
        "stack",
        "memory",
        "import",
    ]:
        raise RuntimeError("Incomplete resource canaries")
    if result.get("resource_mode") is not resources or not resource_canaries.matches(
        result.get("resource_cases"), resources
    ):
        raise RuntimeError("Incomplete Python resource qualification")
    if capabilities and not sandbox_canaries.matches(rows[-1]["result"]):
        raise RuntimeError("Unexpected capability result")
    return {
        "result": "passed",
        "cases": len(rows),
        "canaries": len(result["canaries"]),
        "capability_cases": int(capabilities),
        "resource_cases": len(result["resource_cases"]),
        "lock_sha256": hashlib.sha256(before).hexdigest(),
        "wasm_sha256": provenance["wasm_sha256"],
        "reference_sha256": provenance["reference_sha256"],
    }


def matches(fixture: dict, result: dict) -> bool:
    """Compare a single fixture result with its independent expectation."""
    kind = fixture.get("kind")
    expected = fixture.get("expected")
    if kind == "diagnostic":
        diagnostic = result.get("diagnostic", {})
        location = diagnostic.get("location", {})
        return (
            result.get("ok") is False
            and diagnostic.get("code") == expected["code"]
            and location.get("line") == expected["line"]
            and location.get("path") == expected["path"]
        )
    if kind == "ast":
        return result == expected
    if kind == "unicode":
        log = result.get("log", {})
        return (
            result.get("ok") is True
            and expected["log"] in log.get("text", "")
            and log.get("truncated") is False
            and any(
                p["name"] == expected["parameter"] for p in result["ir"]["parameters"]
            )
        )
    if kind == "output":
        log = result.get("log", {})
        return (
            result.get("ok") is True
            and log.get("text") == "x" * expected["length"]
            and log.get("truncated") is True
        )
    return result.get("ok") is True and result.get("ir") == fixture["expected_ir"]


def metadata() -> None:
    """Record locked Cargo metadata for the Wasmtime qualification host."""
    command = [
        "cargo",
        "metadata",
        "--locked",
        "--format-version",
        "1",
        "--manifest-path",
        str(PROBE / "Cargo.toml"),
    ]
    with (OUT / "wasmtime-metadata.json").open("w", encoding="utf-8") as stream:
        subprocess.run(command, stdout=stream, check=True, timeout=300)


if __name__ == "__main__":
    main()
