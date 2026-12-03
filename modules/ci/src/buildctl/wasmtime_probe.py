"""Isolated Wasmtime host lock and fixed guest qualification, no native dependency changes."""
import argparse
import base64
import hashlib
import json
import os
from pathlib import Path
import subprocess
import tomllib

from .wasm_bootstrap import ROOT, OUT, packages

PROBE = ROOT / "experiments/wasmtime-probe"
TARGET = ROOT / ".cache/wasmtime-probe-target"


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("action", choices=("lock", "probe"))
    args = parser.parse_args()
    OUT.mkdir(exist_ok=True)
    native = (ROOT / "Cargo.lock").read_bytes()
    guest = (ROOT / "experiments/wasm-forge-fixtures/Cargo.lock").read_bytes()
    try:
        if args.action == "lock":
            resolve(native)
        else:
            qualify()
    finally:
        if (ROOT / "Cargo.lock").read_bytes() != native or (ROOT / "experiments/wasm-forge-fixtures/Cargo.lock").read_bytes() != guest:
            raise RuntimeError("Experiment changed an accepted lock")


def resolve(native: bytes) -> None:
    lock = PROBE / "Cargo.lock"
    if lock.exists():
        raise RuntimeError("Wasmtime probe lock exists")
    lock.write_bytes(native)
    metadata(False)
    metadata(True)
    data = lock.read_bytes()
    (OUT / "wasmtime-Cargo.lock").write_bytes(data)
    (OUT / "wasmtime-lock.json").write_text(json.dumps({
        "sha256":hashlib.sha256(data).hexdigest(),
        "added":sorted(packages(data)-packages(native)),
        "removed":sorted(packages(native)-packages(data))}, indent=2))
    print("WASMTIME_LOCK_BASE64_BEGIN")
    encoded = base64.b64encode(data).decode("ascii")
    for start in range(0,len(encoded),120):
        print(encoded[start:start+120])
    print("WASMTIME_LOCK_BASE64_END")


def qualify() -> None:
    lock = PROBE / "Cargo.lock"
    before = lock.read_bytes()
    metadata(True)
    subprocess.run(["cargo","build","--locked","--manifest-path",str(PROBE/"Cargo.toml")],
                   env=dict(os.environ,CARGO_TARGET_DIR=str(TARGET)),check=True,timeout=1500)
    if lock.read_bytes() != before:
        raise RuntimeError("Wasmtime lock changed")
    module = OUT / "forge_wasm_fixtures.wasm"
    references = OUT / "wasm-forge-references.json"
    provenance = json.loads((OUT/"wasm-forge-provenance.json").read_text())
    for path, key in [(module,"wasm_sha256"),(references,"reference_sha256")]:
        if hashlib.sha256(path.read_bytes()).hexdigest() != provenance[key]:
            raise RuntimeError("Guest evidence mismatch")
    output = OUT / "wasmtime-results.json"
    log = OUT / "wasmtime-host.log"
    # Persist output even when the process deadline terminates the compiler/host.
    try:
        with log.open("w", encoding="utf-8") as stream:
            subprocess.run([str(TARGET/"debug/forge-wasmtime-probe"),str(module),str(references),str(output)],
                           stdout=stream,stderr=subprocess.STDOUT,check=True,timeout=600)
    finally:
        if log.exists():
            print(log.read_text(encoding="utf-8",errors="replace"),flush=True)
    result = json.loads(output.read_text())
    expected = json.loads(references.read_text())["cases"]
    rows = result["cases"]
    if len(expected)!=40 or len(rows)!=40 or result["result"]!="passed":
        raise RuntimeError("Incomplete Wasmtime fixture gate")
    for fixture, row in zip(expected, rows, strict=True):
        if row["name"]!=fixture["name"] or not matches(fixture,row["result"]):
            raise RuntimeError(f"Wasmtime mismatch: {fixture['name']}")
    if [x["name"] for x in result["canaries"]] != ["fuel","epoch","stack","memory","import"]:
        raise RuntimeError("Incomplete resource canaries")
    (OUT/"wasmtime-verification.json").write_text(json.dumps({
        "result":"passed","cases":len(rows),"canaries":len(result["canaries"]),
        "lock_sha256":hashlib.sha256(before).hexdigest(),
        "wasm_sha256":provenance["wasm_sha256"],"reference_sha256":provenance["reference_sha256"]},indent=2))


def matches(fixture: dict, result: dict) -> bool:
    kind = fixture.get("kind")
    expected = fixture.get("expected")
    if kind == "diagnostic":
        diagnostic = result.get("diagnostic", {})
        location = diagnostic.get("location", {})
        return result.get("ok") is False and diagnostic.get("code")==expected["code"] and location.get("line")==expected["line"] and location.get("path")==expected["path"]
    if kind == "ast":
        return result==expected
    if kind == "unicode":
        log = result.get("log", {})
        return result.get("ok") is True and expected["log"] in log.get("text","") and log.get("truncated") is False and any(p["name"]==expected["parameter"] for p in result["ir"]["parameters"])
    if kind == "output":
        log = result.get("log", {})
        return result.get("ok") is True and log.get("text")=="x"*expected["length"] and log.get("truncated") is True
    return result.get("ok") is True and result.get("ir")==fixture["expected_ir"]


def metadata(locked: bool) -> None:
    command = ["cargo","metadata","--format-version","1","--manifest-path",str(PROBE/"Cargo.toml")]
    if locked:
        command.append("--locked")
    with (OUT/"wasmtime-metadata.json").open("w",encoding="utf-8") as stream:
        subprocess.run(command,stdout=stream,check=True,timeout=300)


if __name__ == "__main__":
    main()
