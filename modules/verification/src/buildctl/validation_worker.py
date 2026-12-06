"""Build and qualify the immutable standalone validation worker for consumers."""

import hashlib
import json
import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

from .wasm_source_input import GUEST as GUEST  # Existing fixture patch seam.
from .wasm_source_input import HOST, HOST_TARGET, OUT, ROOT, build_guest

NAME = "forge-validation-worker"


def prepare_guest() -> tuple[Path, dict]:
    """Prepare the common immutable guest, without a native host build.

    This manifest records identity, not acceptance. Every consumer must
    qualify the actual host and guest combination.
    """
    locks = [ROOT / "Cargo.lock"]
    before = [p.read_bytes() for p in locks]
    manifest = OUT / "validation-guest.json"
    manifest.unlink(missing_ok=True)
    try:
        module, _, guest, _ = build_guest(project=True)
        forge = json.loads((ROOT / "runtime/sources.json").read_text(encoding="utf-8"))[
            "forge"
        ]
        revision = subprocess.check_output(
            ["git", "rev-parse", "HEAD"], cwd=ROOT, text=True
        ).strip()
        identity = {
            "runtime_revision": revision,
            "forge_step": forge["step"],
            "forge_revision": forge["commit"],
            "guest_sha256": hashlib.sha256(guest).hexdigest(),
        }
        manifest.write_text(
            json.dumps(
                {
                    "schema": 2,
                    "guest": module.name,
                    "identity": identity,
                    "lock_sha256": [
                        hashlib.sha256(data).hexdigest() for data in before
                    ],
                },
                indent=2,
            ),
            encoding="utf-8",
        )
        return module, identity
    finally:
        if [p.read_bytes() for p in locks] != before:
            raise RuntimeError("Validation guest preparation changed a committed lock")


def main() -> None:
    """Build the validation guest or qualify the matching native worker."""
    if sys.argv[1:] == ["--guest-only"]:
        prepare_guest()
        return
    if sys.argv[1:]:
        raise ValueError("Expected no arguments or --guest-only")
    locks = [ROOT / "Cargo.lock"]
    before = [p.read_bytes() for p in locks]
    try:
        module, identity = prepare_guest()
        env = dict(
            os.environ,
            CARGO_TARGET_DIR=str(HOST_TARGET),
            FORGE_VALIDATION_GUEST=str(module.resolve()),
            FORGE_VALIDATION_IDENTITY=json.dumps(identity, separators=(",", ":")),
        )
        command = [
            "cargo",
            "build",
            "--locked",
            "--manifest-path",
            str(HOST / "Cargo.toml"),
            "--profile",
            "host",
            "--features",
            "validation-worker",
            "--bin",
            NAME,
        ]
        subprocess.run(command, env=env, check=True, timeout=1500)
        command[1] = "test"
        command.append(
            "--lib"
        )  # Exercise the reusable validator and transport independently.
        subprocess.run(command, env=env, check=True, timeout=300)
        binary = HOST_TARGET / "host" / (NAME + (".exe" if os.name == "nt" else ""))
        qualify(binary, identity)
        package = OUT / "validation-worker"
        package.mkdir(exist_ok=True)
        target = package / binary.name
        shutil.copy2(binary, target)
        (package / "manifest.json").write_text(
            json.dumps(
                {
                    "schema": 2,
                    "result": "passed",
                    "identity": identity,
                    "executable": target.name,
                    "executable_sha256": hashlib.sha256(
                        target.read_bytes()
                    ).hexdigest(),
                    "lock_sha256": [
                        hashlib.sha256(data).hexdigest() for data in before
                    ],
                },
                indent=2,
            ),
            encoding="utf-8",
        )
    finally:
        if [p.read_bytes() for p in locks] != before:
            raise RuntimeError("Validation worker changed a committed lock")


def qualify(binary: Path, identity: dict) -> None:
    """Check actual worker requests, resource boundaries and recovery behavior."""
    with tempfile.TemporaryDirectory() as directory:
        marker = Path(directory) / "unexpected.txt"
        write = f"open({str(marker)!r}, 'w').write('unexpected')"
        good = "from cbpf import Box\nmodel = Box(1,2,3)\n"
        rows = [
            ("syntax", good, "syntax_valid"),
            ("syntax", "label = 'é'; model = Box(\n", "syntax_invalid"),
            ("syntax", "while True:\n    pass\n", "syntax_valid"),
            ("syntax", write, "syntax_valid"),
            ("model", good, "model_valid"),
            ("model", "from cbpf import MissingSymbol\n", "model_invalid"),
            ("model", "import cbpf\nmodel = cbpf.box(80,40,5)\n", "model_invalid"),
            ("model", "from cbpf import Box\nmodel = Box(0,2,3)\n", "model_invalid"),
            ("model", good + "while True:\n    pass\n", "model_unavailable"),
            ("model", good, "model_valid"),
            ("syntax", "x" * 65537, "unavailable"),
        ]
        def bundle(entry, helper=None):
            modules = (
                [{"kind": "module", "name": "Helper", "source": helper}]
                if helper is not None
                else []
            )
            return json.dumps(
                {
                    "schema": 1,
                    "entry": {"path": "entry.py", "source": entry},
                    "modules": modules,
                },
                sort_keys=True,
                ensure_ascii=False,
                separators=(",", ":"),
            )

        project_entry = "from Helper import make\nmodel = make()\n"
        helper = "from cbpf import Box\ndef make(): return Box(1,2,3)\n"
        valid_project = bundle(project_entry, helper)
        projects = [
            ("syntax", bundle(write, write), "syntax_valid"),
            ("model", valid_project, "model_valid"),
            ("syntax", bundle(project_entry, "def broken(\n"), "syntax_invalid"),
            ("syntax", bundle("def entry_bad(\n", helper), "syntax_invalid"),
            ("model", bundle(project_entry), "model_invalid"),
            (
                "model",
                bundle(project_entry, helper.replace("Box(1,", "Box(0,")),
                "model_invalid",
            ),
            ("model", valid_project + " ", "unavailable"),
            ("model", valid_project, "model_valid"),
        ]
        requests = [
            (mode, "source", source, status) for mode, source, status in rows
        ] + [
            (mode, "project", project, status) for mode, project, status in projects
        ]
        data = "".join(
            json.dumps({"request_id": i, "mode": mode, field: source}) + "\n"
            for i, (mode, field, source, _) in enumerate(requests, 1)
        ).encode("utf-8")
        result = subprocess.run(
            [str(binary)], input=data, capture_output=True, check=True, timeout=240
        )
        responses = [json.loads(line) for line in result.stdout.splitlines()]
        if responses[0] != {"schema": 1, "kind": "ready", "identity": identity}:
            raise RuntimeError("Worker identity mismatch")
        if len(responses) != len(requests) + 1 or marker.exists():
            raise RuntimeError("Worker responses or side-effect denial mismatch")
        for i, (row, (_, _, _, status)) in enumerate(
            zip(responses[1:], requests, strict=True), 1
        ):
            if (
                row["schema"] != 1
                or row["kind"] != "result"
                or row["request_id"] != i
                or row["outcome"]["status"] != status
            ):
                raise RuntimeError(f"Unexpected worker outcome {i}: {row}")
            outcome = row["outcome"]
            if "ir" in outcome or "log" in outcome:
                raise RuntimeError("Worker leaked raw model/log")
            if status.endswith("_invalid"):
                (diagnostic,) = outcome["diagnostics"]
                if set(diagnostic) != {"code", "message", "line", "column"}:
                    raise RuntimeError("Unexpected diagnostic contract")
        syntax = responses[2]["outcome"]["diagnostics"][0]
        if syntax["line"] != 1 or not syntax["column"]:
            raise RuntimeError("Missing Unicode syntax location")
        missing = responses[6]["outcome"]["diagnostics"][0]
        if missing["code"] != "API_SYMBOL_UNAVAILABLE" or missing["line"] != 1:
            raise RuntimeError("Missing symbol diagnostic changed")
        helper_error = responses[len(rows) + 3]["outcome"]["diagnostics"][0]
        if (
            not helper_error["message"].startswith("Helper.py: ")
            or helper_error["line"] is not None
            or helper_error["column"] is not None
        ):
            raise RuntimeError("Helper diagnostic must not target entry coordinates")
        entry_error = responses[len(rows) + 4]["outcome"]["diagnostics"][0]
        if entry_error["line"] != 1 or not entry_error["column"]:
            raise RuntimeError("Missing project entry syntax location")
        print(
            f"Validation worker passed {len(rows)} source and {len(projects)} "
            "project cases, including recovery and no syntax effects"
        )


if __name__ == "__main__":
    main()
