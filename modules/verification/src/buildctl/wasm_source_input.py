"""Qualify caller bytes in the same frozen Forge VM, with no host imports or CAD."""

import hashlib
import json
import os
import subprocess
import textwrap
from pathlib import Path

from . import sandbox_canaries
from .generated import sync_tree
from .guest_build import OUT, ROOT, TARGET, forge_guest_environment
from .references import diagnostic_names, read_reference_data, verify_case_names
from .wasm_diagnostics import cases as diagnostics
from .wasm_exports import SOURCE_CHECK_ABI, restrict_exports
from .wasmtime_probe import matches

GUEST = ROOT / "crates/forge-runtime-guest"
HOST = ROOT / "crates/forge-runtime-host"
GUEST_TARGET = ROOT / "target"
HOST_TARGET = ROOT / "target"


def inputs(targets: sandbox_canaries.Targets) -> list[dict]:
    """Construct dynamic source inputs from the independent model references."""
    rows = read_reference_data(ROOT)["cases"]
    diagnostic_rows = diagnostics(ROOT)
    verify_case_names(diagnostic_rows, diagnostic_names(ROOT))
    extras = [row for row in diagnostic_rows if row["kind"] != "ast"]
    for row in extras:
        if row["kind"] == "diagnostic":
            row["expected"]["path"] = "document://forge/model.py"
    probe = sandbox_canaries.fixture(targets)["source"]
    source = (
        "from cbpf import Box\ndef check_host():\n"
        + textwrap.indent(probe, "    ")
        + "\n    print(json.dumps(result, sort_keys=True))\ncheck_host()\nmodel=Box(1,2,3)\n"
    )
    return (
        rows
        + extras
        + [
            {
                "name": "dynamic_host_capabilities",
                "kind": "capability",
                "source": source,
            }
        ]
    )


def syntax_inputs(targets: sandbox_canaries.Targets) -> list[dict]:
    """Construct syntax-only cases and independent CPython compile expectations."""
    # Independent CPython compile-only oracle; never execute these sources.
    sources = {
        "valid_model": "from cbpf import Box\nmodel = Box(1,2,3)\n",
        "guessed_api_is_syntax_valid": "import cbpf\nplate = cbpf.box(80,40,5)\nmodel = plate.cut(1)\n",
        "raise_not_executed": "raise RuntimeError('must not execute')\n",
        "loop_not_executed": "while True:\n    pass\n",
        "write_not_executed": "open("
        + repr(str(targets.marker))
        + ", 'w').write('unexpected')\n",
        "blank_is_python": " \n\t\n",
        "missing_bracket": "from cbpf import Box\nmodel = Box(\n",
        "unicode_bracket": "label = 'é'; model = Box(\n",
        "missing_indent": "if True:\npass\n",
        "return_outside_function": "return 1\n",
    }
    rows = []
    for name, source in sources.items():
        try:
            compile(source, "document://forge/model.py", "exec")
        except SyntaxError as error:
            expected = {"ok": False, "line": error.lineno, "column": error.offset}
        else:
            expected = {"ok": True}
        rows.append({"name": name, "source": source, "expected": expected})
    if [r["expected"]["ok"] for r in rows] != [True] * 6 + [False] * 4:
        raise RuntimeError("Independent syntax fixture expectations changed")
    return rows


def verify_syntax(rows: list[dict], report: dict) -> None:
    """Check each syntax result against its independent expected outcome."""
    actual = report.get("syntax_cases", [])
    if len(actual) != len(rows):
        raise RuntimeError("Missing syntax-only results")
    for row, observed in zip(rows, actual, strict=True):
        result = observed["result"]
        expected = row["expected"]
        if (
            row["name"] != observed["name"]
            or result.get("stage") != "syntax"
            or result.get("ok") is not expected["ok"]
            or "ir" in result
            or "log" in result
        ):
            raise RuntimeError(f"Syntax-only result mismatch: {row['name']}")
        if expected["ok"]:
            if result.get("diagnostics") != []:
                raise RuntimeError("Valid source reported syntax errors")
        else:
            diagnostics = result.get("diagnostics", [])
            if len(diagnostics) != 1:
                raise RuntimeError("Missing syntax diagnostic")
            d = diagnostics[0]
            location = d["location"]
            if (
                d["code"] not in ("PYTHON_SYNTAX", "PYTHON_COMPILE")
                or d["severity"] != "error"
                or not d["message"]
                or result.get("status") != "invalid"
                or location["path"] != "document://forge/model.py"
                or location["line"] != expected["line"]
                or location["column"] != expected["column"]
            ):
                raise RuntimeError(f"Syntax diagnostic mismatch: {row['name']}: {d}")


def verify(rows: list[dict], report: dict, syntax_rows: list[dict]) -> None:
    """Check the dynamic source and syntax qualification report."""
    if (
        report.get("result") != "passed"
        or report.get("imports") != []
        or report.get("exports") != sorted(SOURCE_CHECK_ABI)
        or report.get("input_denials")
        != {"invalid_utf8": True, "blank": True, "reservation_and_seed": True}
        or report.get("public_api_denials")
        != {
            "empty_syntax": True,
            "oversize_syntax": True,
            "empty_ir": True,
            "oversize_ir": True,
        }
        or report.get("resource_trap") not in ("OutOfFuel", "Interrupt")
        or report.get("recovery") is not True
    ):
        raise RuntimeError("Incomplete source-input qualification")
    verify_syntax(syntax_rows, report)
    observed = report.get("cases", [])
    if len(observed) != len(rows):
        raise RuntimeError("Missing source results")
    for row, actual in zip(rows, observed, strict=True):
        if row["name"] != actual["name"]:
            raise RuntimeError("Source result order mismatch")
        result = actual["result"]
        if row.get("kind") == "capability":
            if result.get("ok") is not True:
                raise RuntimeError("Capability probe failed to produce model")
            lines = result.get("log", {}).get("text", "").splitlines()
            expected = json.dumps(
                {name: "denied" for name in sandbox_canaries.OPERATIONS}, sort_keys=True
            )
            if expected not in lines:
                raise RuntimeError("Missing actual capability denials")
        elif not matches(row, result):
            raise RuntimeError(f"Dynamic source mismatch: {row['name']}")


def build_guest(*, project: bool = False) -> tuple[Path, bytes, bytes, list[dict]]:
    """Build the ordinary or explicit project zero-import guest."""
    OUT.mkdir(exist_ok=True)
    frozen = GUEST / "src/frozen"
    sync_tree(ROOT / "src/frozen", frozen)
    subprocess.run(["rustup", "target", "add", TARGET], check=True, timeout=300)
    env = forge_guest_environment(GUEST_TARGET)
    subprocess.run(
        [
            "cargo",
            "build",
            "--locked",
            "--manifest-path",
            str(GUEST / "Cargo.toml"),
            "--profile",
            "guest",
            "--target",
            TARGET,
            *(["--features", "project-source"] if project else []),
        ],
        env=env,
        check=True,
        timeout=1500,
    )
    raw = (GUEST_TARGET / TARGET / "guest/forge_wasm_fixtures.wasm").read_bytes()
    module = OUT / (
        "forge_project_input.wasm" if project else "forge_source_input.wasm"
    )
    restricted, inventory = restrict_exports(
        raw, source_input=True, source_check=True, project=project
    )
    module.write_bytes(restricted)
    return module, raw, restricted, inventory


def main() -> None:
    """Build and qualify the dynamic source input guest and host."""
    OUT.mkdir(exist_ok=True)
    locks = [ROOT / "Cargo.lock"]
    before = [p.read_bytes() for p in locks]
    report = OUT / "wasm-source-input-results.json"
    verification = OUT / "wasm-source-input-verification.json"
    for path in (report, verification):
        path.unlink(missing_ok=True)
    try:
        module, raw, restricted, inventory = build_guest()
        subprocess.run(
            [
                "cargo",
                "build",
                "--locked",
                "--manifest-path",
                str(HOST / "Cargo.toml"),
                "--profile",
                "host",
                "--features",
                "qualification",
                "--bin",
                "forge-wasmtime-probe",
            ],
            env=dict(os.environ, CARGO_TARGET_DIR=str(HOST_TARGET)),
            check=True,
            timeout=1500,
        )
        subprocess.run(
            [
                "cargo",
                "test",
                "--locked",
                "--lib",
                "--manifest-path",
                str(HOST / "Cargo.toml"),
                "--profile",
                "host",
            ],
            env=dict(os.environ, CARGO_TARGET_DIR=str(HOST_TARGET)),
            check=True,
            timeout=300,
        )
        binary = HOST_TARGET / "host/forge-wasmtime-probe"
        cache = ROOT / ".cache"
        cache.mkdir(exist_ok=True)
        with sandbox_canaries.host_targets(cache) as (targets, environment):
            rows = inputs(targets)
            syntax_rows = syntax_inputs(targets)
            request = targets.sentinel.parent / "source-input.json"
            request.write_text(
                json.dumps({"cases": rows, "syntax_cases": syntax_rows}),
                encoding="utf-8",
            )
            subprocess.run(
                [str(binary), str(module), str(request), str(report), "--source-input"],
                env=environment,
                check=True,
                timeout=900,
            )
            verify(rows, json.loads(report.read_text(encoding="utf-8")), syntax_rows)
        verification.write_text(
            json.dumps(
                {
                    "result": "passed",
                    "source_cases": len(rows),
                    "syntax_cases": len(syntax_rows),
                    "host_side_effects": "none",
                    "guest_sha256": hashlib.sha256(restricted).hexdigest(),
                    "raw_guest_sha256": hashlib.sha256(raw).hexdigest(),
                    "raw_exports": inventory,
                    "host_sha256": hashlib.sha256(binary.read_bytes()).hexdigest(),
                    "lock_sha256": [
                        hashlib.sha256(data).hexdigest() for data in before
                    ],
                },
                indent=2,
            )
        )
    finally:
        if [p.read_bytes() for p in locks] != before:
            raise RuntimeError("Source-input qualification changed a committed lock")


if __name__ == "__main__":
    main()
