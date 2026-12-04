"""Qualify dynamic ForgeScript source with the existing checked staged host."""
import hashlib
import json
import os
import shutil
import subprocess

from .staged_python import ROOT, OUT, TARGET, GUEST, HOST, GUEST_TARGET, HOST_TARGET
from .wasm_bootstrap import forge_guest_environment
from .wasm_exports import SOURCE_ABI, restrict_exports


def main():
    OUT.mkdir(exist_ok=True)
    locks = [ROOT / "Cargo.lock", GUEST / "Cargo.lock", HOST / "Cargo.lock"]
    before = [p.read_bytes() for p in locks]
    report = OUT / "staged-source-results.json"
    verification = OUT / "staged-source-verification.json"
    for path in (report, verification):
        path.unlink(missing_ok=True)
    try:
        frozen = GUEST / "src/frozen"
        if frozen.exists():
            shutil.rmtree(frozen)
        shutil.copytree(ROOT / "src/frozen", frozen)
        subprocess.run(["rustup", "target", "add", TARGET], check=True, timeout=300)
        env = forge_guest_environment(GUEST_TARGET)
        subprocess.run(["cargo", "build", "--locked", "--manifest-path", str(GUEST / "Cargo.toml"),
                        "--target", TARGET, "--features", "source-input,staged-callback"],
                       env=env, check=True, timeout=1500)
        raw = (GUEST_TARGET / TARGET / "debug/forge_wasm_fixtures.wasm").read_bytes()
        restricted, inventory = restrict_exports(raw, source_input=True)
        module = OUT / "forge_staged_source.wasm"
        module.write_bytes(restricted)
        subprocess.run(["cargo", "build", "--locked", "--manifest-path", str(HOST / "Cargo.toml"),
                        "--features", "staged-abi", "--bin", "staged-source"],
                       env=dict(os.environ, CARGO_TARGET_DIR=str(HOST_TARGET)), check=True, timeout=1500)
        binary = HOST_TARGET / "debug/staged-source"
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
        verification.write_text(json.dumps({"result": "passed", "cases": expected,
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
