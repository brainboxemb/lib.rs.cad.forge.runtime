"""Qualify dynamic ForgeScript source with the existing checked staged host."""
import hashlib
import json
import math
import os
from .generated import sync_tree
from .cad_capabilities import verify as verify_cad_capabilities
import subprocess

from .staged_python import ROOT, OUT, TARGET, GUEST, HOST, GUEST_TARGET, HOST_TARGET
from .guest_build import forge_guest_environment
from .wasm_exports import SOURCE_ABI, restrict_exports


# Independent expectations for actual named callbacks. No CAD or publication.
BOX_PARAMS = dict(length=60, width=40, height=10, corner=[-30,-20,-5],
                  body_name="FixtureBody", operation="new")
SPHERE_PARAMS = dict(radius=5, center=[12,-3,7], body_name="RoundBody", operation="new")
BOX_TRACE = dict(command="solid.box", params=BOX_PARAMS)
SPHERE_TRACE = dict(command="solid.sphere", params=SPHERE_PARAMS)
MEASURE_TRACE = dict(command="inspect.measure", params={})
MOVED_SPHERE_TRACE = dict(command="solid.sphere", params=dict(SPHERE_PARAMS, center=[80,-3,7]))
LENGTH_DECL = dict(command="parameters.add", params=dict(name="size_mm", expression=5, unit="mm"))
LENGTH_BOX = dict(command="solid.box", params=dict(length="size_mm", width=40, height=10,
                 center=[0,0,0], body_name="FixtureBody", operation="new"))
LENGTH_SPHERE = dict(command="solid.sphere", params=dict(radius="size_mm", center=[80,-3,7],
                    body_name="RoundBody", operation="new"))
LENGTH_TRACE = [LENGTH_DECL, LENGTH_BOX, LENGTH_SPHERE, MEASURE_TRACE]
def box_trace(length, corner, name=None, operation="new", target=None):
    params = dict(length=length, width=10, height=10, corner=corner, operation=operation)
    if name is not None:
        params["body_name"] = name
    else:
        params["targets"] = [target]
    return dict(command="solid.box", params=params)


BOOLEAN_START = box_trace(20, [-10,-5,-5], name="Plate")
BOOLEAN_JOIN = box_trace(10, [5,-5,-5], operation="join", target="Plate")
BOOLEAN_CUT = box_trace(10, [5,-5,-5], operation="cut", target="Plate")
BOOLEAN_INTERSECT = box_trace(10, [5,-5,-5], operation="intersect", target="Plate")
SPHERE_CUT = dict(command="solid.sphere", params=dict(radius=2, center=[0,0,0],
                  targets=["Plate"], operation="cut"))
COMPOSITE_TRACE = [
    box_trace(30, [-15,-5,-5], name="Plate"),
    box_trace(10, [5,-5,-5], name="Tool"),
    box_trace(10, [10,-5,-5], operation="join", target="Tool"),
    dict(command="solid.combine", params=dict(operation="cut", target="Plate",
                                              tools=["Tool"], keep_tools=False)),
    MEASURE_TRACE,
]
NAMED_CASES = {
    "named-box": (None, 2, 2, [BOX_TRACE, MEASURE_TRACE], ["FixtureBody"], [24000]),
    "named-sphere": (None, 2, 2, [SPHERE_TRACE, MEASURE_TRACE], ["RoundBody"], [4/3*math.pi*125]),
    "named-denied": ("Policy", 0, 0, [], None, None),
    "named-duplicate": ("Policy", 0, 0, [], None, None),
    "named-foreign-body": ("Host", 1, 0, [BOX_TRACE], None, None),
    "named-malformed-reply": ("Host", 1, 0, [SPHERE_TRACE], None, None),
    "named-foreign-measure": ("Host", 2, 1, [SPHERE_TRACE, MEASURE_TRACE], None, None),
    "named-host-failure": ("Host", 1, 0, [BOX_TRACE], None, None),
    "named-fresh-recovery": (None, 2, 2, [SPHERE_TRACE, MEASURE_TRACE], ["RoundBody"], [4/3*math.pi*125]),
    "named-mixed": (None, 3, 3, [BOX_TRACE, MOVED_SPHERE_TRACE, MEASURE_TRACE],
                    ["FixtureBody", "RoundBody"], [24000, 4/3*math.pi*125]),
    "named-length-mixed": (None, 4, 4, LENGTH_TRACE, ["FixtureBody", "RoundBody"], [2000, 4/3*math.pi*125]),
    "named-length-bad-ack": ("Host", 1, 0, [LENGTH_DECL], None, None),
    "named-length-unknown": ("Policy", 0, 0, [], None, None),
    "named-length-expression": ("Policy", 1, 1, [LENGTH_DECL], None, None),
    "named-length-recovery": (None, 4, 4, LENGTH_TRACE, ["FixtureBody", "RoundBody"], [2000, 4/3*math.pi*125]),
    "named-join": (None, 3, 3, [BOOLEAN_START, BOOLEAN_JOIN, MEASURE_TRACE], ["Plate"], [2500]),
    "named-cut": (None, 3, 3, [BOOLEAN_START, BOOLEAN_CUT, MEASURE_TRACE], ["Plate"], [1500]),
    "named-intersect": (None, 3, 3, [BOOLEAN_START, BOOLEAN_INTERSECT, MEASURE_TRACE], ["Plate"], [500]),
    "named-sphere-cut": (None, 3, 3, [BOOLEAN_START, SPHERE_CUT, MEASURE_TRACE], ["Plate"], [2000-4/3*math.pi*8]),
    "named-composite-cut": (None, 5, 5, COMPOSITE_TRACE, ["Plate"], [2000]),
    "named-mutation-foreign": ("Policy", 0, 0, [], None, None),
    "named-mutation-bad-ack": ("Host", 2, 1, [BOOLEAN_START, BOOLEAN_CUT], None, None),
    "named-mutation-recovery": (None, 3, 3, [BOOLEAN_START, BOOLEAN_JOIN, MEASURE_TRACE], ["Plate"], [2500]),
}
LENGTH_COUNTS = {"named-length-mixed": 1, "named-length-bad-ack": 0,
                 "named-length-unknown": 0, "named-length-expression": 1,
                 "named-length-recovery": 1}


def verify_named(proof):
    if proof.get("named_backend_mismatch_denied") is not True:
        return False
    rows = proof.get("named_cases")
    if not isinstance(rows, list) or [r.get("name") for r in rows] != list(NAMED_CASES):
        return False
    for row, (failure, calls, delivered, trace, bodies, expected_volumes) in zip(rows, NAMED_CASES.values(), strict=True):
        success = failure is None
        if ((row.get("failure"), row.get("calls"), row.get("delivered"), row.get("trace"))
                != (failure, calls, delivered, trace)
                or row.get("finished") is not success or row.get("publication") is not False):
            return False
        if row["name"] in LENGTH_COUNTS and row.get("parameter_count") != LENGTH_COUNTS[row["name"]]:
            return False
        guest = row.get("guest", {})
        if guest.get("ok") is not success:
            return False
        if success:
            volumes = guest.get("volumes_mm3", [])
            if (guest.get("bodies") != bodies or guest.get("native_calls") != len(trace) - 1
                    or len(volumes) != len(expected_volumes) or not all(
                        math.isclose(v, expected, abs_tol=1e-8, rel_tol=0)
                        for v, expected in zip(volumes, expected_volumes, strict=True))):
                return False
    return True


def main():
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
        frozen = GUEST / "src/frozen"
        sync_tree(ROOT / "src/frozen", frozen)
        subprocess.run(["rustup", "target", "add", TARGET], check=True, timeout=300)
        env = forge_guest_environment(GUEST_TARGET)
        subprocess.run(["cargo", "build", "--locked", "--manifest-path", str(GUEST / "Cargo.toml"), "--profile", "guest",
                        "--target", TARGET, "--no-default-features", "--features", "source-input,staged-callback"],
                       env=env, check=True, timeout=1500)
        raw = (GUEST_TARGET / TARGET / "guest/forge_wasm_fixtures.wasm").read_bytes()
        restricted, inventory = restrict_exports(raw, source_input=True)
        module = OUT / "forge_staged_source.wasm"
        module.write_bytes(restricted)
        subprocess.run(["cargo", "build", "--locked", "--manifest-path", str(HOST / "Cargo.toml"), "--profile", "host",
                        "--features", "staged-abi", "--bin", "staged-source"],
                       env=dict(os.environ, CARGO_TARGET_DIR=str(HOST_TARGET)), check=True, timeout=1500)
        subprocess.run(["cargo", "test", "--locked", "--manifest-path", str(HOST / "Cargo.toml"), "--profile", "host",
                        "--features", "staged-abi", "--lib", "named_policy::tests"],
                       env=dict(os.environ, CARGO_TARGET_DIR=str(HOST_TARGET)), check=True, timeout=300)
        binary = HOST_TARGET / "host/staged-source"
        subprocess.run([str(binary), str(module), str(report)], check=True, timeout=180)
        proof = json.loads(report.read_text())
        rows = proof["cases"]
        expected = ["source-a", "source-b", "syntax-error", "caught-denial", "fresh-recovery"]
        if (proof["result"] != "passed" or proof["imports"] != ["forge_stage.call"]
                or proof["exports"] != sorted(SOURCE_ABI) or proof["invalid_source_denied"] is not True
                or [r["name"] for r in rows] != expected
                or [r["authorized"] for r in rows] != [True, True, False, False, True]
                or [r["calls"] for r in rows] != [2, 2, 0, 0, 2]):
            raise ValueError("Incomplete dynamic staged qualification")
        parameter_cases = proof["parameter_cases"]
        expected_parameters = ["direct-reference", "bad-parameter-reply", "unknown-reference",
                               "default-mode-denial", "parameter-fresh-recovery"]
        if ([r["name"] for r in parameter_cases] != expected_parameters
                or [r["calls"] for r in parameter_cases] != [3, 1, 0, 0, 3]
                or [r["delivered"] for r in parameter_cases] != [3, 0, 0, 0, 3]
                or [r["failure"] for r in parameter_cases] != [None, "Host", "Policy", "Policy", None]
                or any(r["publication"] is not False for r in parameter_cases)):
            raise ValueError("Incomplete staged parameter qualification")
        hole_cases = proof["hole_cases"]
        expected_holes = ["four-countersinks", "simple-hole", "edge-denied", "overlap-denied",
                          "default-hole-denied", "hole-fresh-recovery"]
        if ([r["name"] for r in hole_cases] != expected_holes
                or [r["calls"] for r in hole_cases] != [6, 3, 1, 2, 1, 3]
                or [r["holes"] for r in hole_cases] != [4, 1, 0, 1, 0, 1]
                or [r["failure"] for r in hole_cases] != [None, None, "Policy", "Policy", "Policy", None]
                or any(r["publication"] is not False for r in hole_cases)):
            raise ValueError("Incomplete staged top-hole qualification")
        if not verify_named(proof):
            raise ValueError("Incomplete generic named callback qualification")
        verification.write_text(json.dumps({"result": "passed", "cases": expected,
            "named_cases": list(NAMED_CASES), "named_backend_mismatch_denied": True,
            "hole_cases": expected_holes,
            "parameter_cases": expected_parameters,
            "guest_sha256": hashlib.sha256(restricted).hexdigest(), "raw_exports": inventory,
            "host_sha256": hashlib.sha256(binary.read_bytes()).hexdigest(),
            "lock_sha256": [hashlib.sha256(data).hexdigest() for data in before]}, indent=2))
    finally:
        if [p.read_bytes() for p in locks] != before:
            raise RuntimeError("Qualification changed a committed lock")


if __name__ == "__main__":
    main()
