"""Qualify dynamic ForgeScript source with the existing checked staged host."""
import hashlib
import json
import os
import shutil
import subprocess

from .staged_python import ROOT, OUT, TARGET, GUEST, HOST, GUEST_TARGET, HOST_TARGET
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
        env = dict(os.environ, CARGO_TARGET_DIR=str(GUEST_TARGET), CARGO_PROFILE_DEV_OPT_LEVEL="1",
                   CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUSTFLAGS=
                   '--cfg=getrandom_backend="unsupported" -Clink-arg=--max-memory=268435456 -Clink-arg=-zstack-size=16777216')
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
        verification.write_text(json.dumps({"result": "passed", "cases": expected,
            "guest_sha256": hashlib.sha256(restricted).hexdigest(), "raw_exports": inventory,
            "host_sha256": hashlib.sha256(binary.read_bytes()).hexdigest(),
            "lock_sha256": [hashlib.sha256(data).hexdigest() for data in before]}, indent=2))
    finally:
        if [p.read_bytes() for p in locks] != before:
            raise RuntimeError("Qualification changed a committed lock")


if __name__ == "__main__":
    main()
