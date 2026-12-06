"""Qualify dynamic ForgeScript source with the existing checked staged host."""

import hashlib
import json
import math
import os
import subprocess

from .cad_capabilities import verify as verify_cad_capabilities
from .execution_guest import prepare_guest
from .staged_python import HOST, HOST_TARGET, OUT, ROOT
from .wasm_exports import PROJECT_RUN_ABI

# Independent expectations for actual named callbacks. No CAD or publication.
BOX_PARAMS = dict(
    length=60,
    width=40,
    height=10,
    corner=[-30, -20, -5],
    body_name="FixtureBody",
    operation="new",
)
SPHERE_PARAMS = dict(
    radius=5, center=[12, -3, 7], body_name="RoundBody", operation="new"
)
BOX_TRACE = dict(command="solid.box", params=BOX_PARAMS)
SPHERE_TRACE = dict(command="solid.sphere", params=SPHERE_PARAMS)
MEASURE_TRACE = dict(command="inspect.measure", params={})
MOVED_SPHERE_TRACE = dict(
    command="solid.sphere", params=dict(SPHERE_PARAMS, center=[80, -3, 7])
)
LENGTH_DECL = dict(
    command="parameters.add", params=dict(name="size_mm", expression=5, unit="mm")
)
LENGTH_BOX = dict(
    command="solid.box",
    params=dict(
        length="size_mm",
        width=40,
        height=10,
        center=[0, 0, 0],
        body_name="FixtureBody",
        operation="new",
    ),
)
LENGTH_SPHERE = dict(
    command="solid.sphere",
    params=dict(
        radius="size_mm", center=[80, -3, 7], body_name="RoundBody", operation="new"
    ),
)
LENGTH_TRACE = [LENGTH_DECL, LENGTH_BOX, LENGTH_SPHERE, MEASURE_TRACE]
NAMED_CASES = {
    "named-box": (None, 2, 2, [BOX_TRACE, MEASURE_TRACE], ["FixtureBody"], [24000]),
    "named-sphere": (
        None,
        2,
        2,
        [SPHERE_TRACE, MEASURE_TRACE],
        ["RoundBody"],
        [4 / 3 * math.pi * 125],
    ),
    "named-denied": ("Policy", 0, 0, [], None, None),
    "named-duplicate": ("Policy", 0, 0, [], None, None),
    "named-foreign-body": ("Host", 1, 0, [BOX_TRACE], None, None),
    "named-malformed-reply": ("Host", 1, 0, [SPHERE_TRACE], None, None),
    "named-foreign-measure": ("Host", 2, 1, [SPHERE_TRACE, MEASURE_TRACE], None, None),
    "named-host-failure": ("Host", 1, 0, [BOX_TRACE], None, None),
    "named-fresh-recovery": (
        None,
        2,
        2,
        [SPHERE_TRACE, MEASURE_TRACE],
        ["RoundBody"],
        [4 / 3 * math.pi * 125],
    ),
    "named-mixed": (
        None,
        3,
        3,
        [BOX_TRACE, MOVED_SPHERE_TRACE, MEASURE_TRACE],
        ["FixtureBody", "RoundBody"],
        [24000, 4 / 3 * math.pi * 125],
    ),
    "named-length-mixed": (
        None,
        4,
        4,
        LENGTH_TRACE,
        ["FixtureBody", "RoundBody"],
        [2000, 4 / 3 * math.pi * 125],
    ),
    "named-length-bad-ack": ("Host", 1, 0, [LENGTH_DECL], None, None),
    "named-length-unknown": ("Policy", 0, 0, [], None, None),
    "named-length-expression": ("Policy", 1, 1, [LENGTH_DECL], None, None),
    "named-length-recovery": (
        None,
        4,
        4,
        LENGTH_TRACE,
        ["FixtureBody", "RoundBody"],
        [2000, 4 / 3 * math.pi * 125],
    ),
}
LENGTH_COUNTS = {
    "named-length-mixed": 1,
    "named-length-bad-ack": 0,
    "named-length-unknown": 0,
    "named-length-expression": 1,
    "named-length-recovery": 1,
}


def verify_named(proof: dict) -> bool:
    """Check the named callback protocol and its independent denial expectations."""
    if proof.get("named_backend_mismatch_denied") is not True:
        return False
    rows = proof.get("named_cases")
    if not isinstance(rows, list) or [r.get("name") for r in rows] != list(NAMED_CASES):
        return False
    for row, (failure, calls, delivered, trace, bodies, expected_volumes) in zip(
        rows, NAMED_CASES.values(), strict=True
    ):
        success = failure is None
        if (
            (
                row.get("failure"),
                row.get("calls"),
                row.get("delivered"),
                row.get("trace"),
            )
            != (failure, calls, delivered, trace)
            or row.get("finished") is not success
            or row.get("publication") is not False
        ):
            return False
        if (
            row["name"] in LENGTH_COUNTS
            and row.get("parameter_count") != LENGTH_COUNTS[row["name"]]
        ):
            return False
        guest = row.get("guest", {})
        if guest.get("ok") is not success:
            return False
        if success:
            volumes = guest.get("volumes_mm3", [])
            if (
                guest.get("bodies") != bodies
                or guest.get("native_calls") != len(trace) - 1
                or len(volumes) != len(expected_volumes)
                or not all(
                    math.isclose(v, expected, abs_tol=1e-8, rel_tol=0)
                    for v, expected in zip(volumes, expected_volumes, strict=True)
                )
            ):
                return False
    return True


def main() -> None:
    """Qualify the staged source guest and generic named command callbacks."""
    OUT.mkdir(exist_ok=True)
    locks = [ROOT / "Cargo.lock"]
    before = [p.read_bytes() for p in locks]
    report = OUT / "staged-source-results.json"
    verification = OUT / "staged-source-verification.json"
    capabilities = OUT / "cad-capability-verification.json"
    for path in (report, verification, capabilities):
        path.unlink(missing_ok=True)
    try:
        verify_cad_capabilities(ROOT, capabilities)
        module, restricted, inventory = prepare_guest()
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
                "staged-abi",
                "--bin",
                "staged-source",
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
                "--manifest-path",
                str(HOST / "Cargo.toml"),
                "--profile",
                "host",
                "--features",
                "staged-abi",
                "--lib",
            ],
            env=dict(os.environ, CARGO_TARGET_DIR=str(HOST_TARGET)),
            check=True,
            timeout=300,
        )
        suffix = ".exe" if os.name == "nt" else ""
        binary = HOST_TARGET / "host" / f"staged-source{suffix}"
        subprocess.run([str(binary), str(module), str(report)], check=True, timeout=180)
        proof = json.loads(report.read_text())
        rows = proof["cases"]
        expected = [
            "source-a",
            "source-b",
            "syntax-error",
            "caught-denial",
            "fresh-recovery",
        ]
        if (
            proof["result"] != "passed"
            or proof["imports"] != ["forge_stage.call"]
            or proof["exports"] != sorted(PROJECT_RUN_ABI)
            or proof["invalid_source_denied"] is not True
            or [r["name"] for r in rows] != expected
            or [r["authorized"] for r in rows] != [True, True, False, False, True]
            or [r["calls"] for r in rows] != [2, 2, 0, 0, 2]
        ):
            raise ValueError("Incomplete dynamic staged qualification")
        parameter_cases = proof["parameter_cases"]
        expected_parameters = [
            "direct-reference",
            "bad-parameter-reply",
            "unknown-reference",
            "default-mode-denial",
            "parameter-fresh-recovery",
        ]
        if (
            [r["name"] for r in parameter_cases] != expected_parameters
            or [r["calls"] for r in parameter_cases] != [3, 1, 0, 0, 3]
            or [r["delivered"] for r in parameter_cases] != [3, 0, 0, 0, 3]
            or [r["failure"] for r in parameter_cases]
            != [None, "Host", "Policy", "Policy", None]
            or any(r["publication"] is not False for r in parameter_cases)
        ):
            raise ValueError("Incomplete staged parameter qualification")
        hole_cases = proof["hole_cases"]
        expected_holes = [
            "four-countersinks",
            "simple-hole",
            "edge-denied",
            "overlap-denied",
            "default-hole-denied",
            "hole-fresh-recovery",
        ]
        if (
            [r["name"] for r in hole_cases] != expected_holes
            or [r["calls"] for r in hole_cases] != [6, 3, 1, 2, 1, 3]
            or [r["holes"] for r in hole_cases] != [4, 1, 0, 1, 0, 1]
            or [r["failure"] for r in hole_cases]
            != [None, None, "Policy", "Policy", "Policy", None]
            or any(r["publication"] is not False for r in hole_cases)
        ):
            raise ValueError("Incomplete staged top-hole qualification")
        if not verify_named(proof):
            raise ValueError("Incomplete generic named callback qualification")
        verification.write_text(
            json.dumps(
                {
                    "result": "passed",
                    "cases": expected,
                    "named_cases": list(NAMED_CASES),
                    "named_backend_mismatch_denied": True,
                    "hole_cases": expected_holes,
                    "parameter_cases": expected_parameters,
                    "guest_sha256": hashlib.sha256(restricted).hexdigest(),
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
            raise RuntimeError("Qualification changed a committed lock")


if __name__ == "__main__":
    main()
