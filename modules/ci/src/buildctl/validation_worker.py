"""Build and qualify the immutable standalone validation worker for consumers."""
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile

from .wasm_source_input import ROOT, OUT, GUEST, HOST, HOST_TARGET, build_guest

NAME = "forge-validation-worker"


def main():
    locks = [ROOT / "Cargo.lock", GUEST / "Cargo.lock", HOST / "Cargo.lock"]
    before = [p.read_bytes() for p in locks]
    try:
        module, _, guest, _ = build_guest()
        forge = json.loads((ROOT / "runtime/sources.json").read_text(encoding="utf-8"))["forge"]
        revision = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT, text=True).strip()
        identity = {"runtime_revision": revision, "forge_step": forge["step"],
                    "forge_revision": forge["commit"],
                    "guest_sha256": hashlib.sha256(guest).hexdigest()}
        env = dict(os.environ, CARGO_TARGET_DIR=str(HOST_TARGET),
                   FORGE_VALIDATION_GUEST=str(module.resolve()),
                   FORGE_VALIDATION_IDENTITY=json.dumps(identity, separators=(",", ":")))
        command = ["cargo", "build", "--locked", "--manifest-path", str(HOST / "Cargo.toml"),
                   "--features", "validation-worker", "--bin", NAME]
        subprocess.run(command, env=env, check=True, timeout=1500)
        command[1] = "test"
        command.append("--lib")  # Exercise the reusable validator and transport independently.
        subprocess.run(command, env=env, check=True, timeout=300)
        binary = HOST_TARGET / "debug" / (NAME + (".exe" if os.name == "nt" else ""))
        qualify(binary, identity)
        package = OUT / "validation-worker"
        package.mkdir(exist_ok=True)
        target = package / binary.name
        shutil.copy2(binary, target)
        (package / "manifest.json").write_text(json.dumps({
            "schema": 1, "result": "passed", "identity": identity,
            "executable": target.name, "executable_sha256": hashlib.sha256(target.read_bytes()).hexdigest(),
            "lock_sha256": [hashlib.sha256(data).hexdigest() for data in before],
        }, indent=2), encoding="utf-8")
    finally:
        if [p.read_bytes() for p in locks] != before:
            raise RuntimeError("Validation worker changed a committed lock")


def qualify(binary: Path, identity: dict):
    with tempfile.TemporaryDirectory() as directory:
        marker = Path(directory) / "unexpected.txt"
        write = f"open({str(marker)!r}, 'w').write('unexpected')"
        good = "from forge import Box\nmodel = Box(1,2,3)\n"
        rows = [
            ("syntax", good, "syntax_valid"),
            ("syntax", "label = 'é'; model = Box(\n", "syntax_invalid"),
            ("syntax", "while True:\n    pass\n", "syntax_valid"),
            ("syntax", write, "syntax_valid"),
            ("model", good, "model_valid"),
            ("model", "from forge import MissingSymbol\n", "model_invalid"),
            ("model", "import forge\nmodel = forge.box(80,40,5)\n", "model_invalid"),
            ("model", "from forge import Box\nmodel = Box(0,2,3)\n", "model_invalid"),
            ("model", good + "while True:\n    pass\n", "model_unavailable"),
            ("model", good, "model_valid"),
            ("syntax", "x" * 65537, "unavailable"),
        ]
        data = "".join(json.dumps({"request_id": i, "mode": mode, "source": source}) + "\n"
                       for i, (mode, source, _) in enumerate(rows, 1)).encode("utf-8")
        result = subprocess.run([str(binary)], input=data, capture_output=True, check=True, timeout=240)
        responses = [json.loads(line) for line in result.stdout.splitlines()]
        if responses[0] != {"schema": 1, "kind": "ready", "identity": identity}:
            raise RuntimeError("Worker identity mismatch")
        if len(responses) != len(rows) + 1 or marker.exists():
            raise RuntimeError("Worker responses or side-effect denial mismatch")
        for i, (row, (_, _, status)) in enumerate(zip(responses[1:], rows, strict=True), 1):
            if (row["schema"] != 1 or row["kind"] != "result" or row["request_id"] != i
                    or row["outcome"]["status"] != status):
                raise RuntimeError(f"Unexpected worker outcome {i}: {row}")
            outcome = row["outcome"]
            if "ir" in outcome or "log" in outcome:
                raise RuntimeError("Worker leaked raw model/log")
            if status.endswith("_invalid"):
                diagnostic, = outcome["diagnostics"]
                if set(diagnostic) != {"code", "message", "line", "column"}:
                    raise RuntimeError("Unexpected diagnostic contract")
        syntax = responses[2]["outcome"]["diagnostics"][0]
        if syntax["line"] != 1 or not syntax["column"]:
            raise RuntimeError("Missing Unicode syntax location")
        missing = responses[6]["outcome"]["diagnostics"][0]
        if missing["code"] != "API_SYMBOL_UNAVAILABLE" or missing["line"] != 1:
            raise RuntimeError("Missing symbol diagnostic changed")
        print(f"Validation worker passed {len(rows)} serial source cases, including recovery and no syntax effects")


if __name__ == "__main__":
    main()
