"""Exercise actual local example programs with no CAD installation."""

import hashlib
import json
import subprocess
import tempfile
from pathlib import Path

from .wasm_source_input import HOST, HOST_TARGET, OUT, ROOT


def main() -> None:
    """Qualify sample native and isolated WASM calls with independent expectations."""
    manifest = json.loads((OUT / "validation-guest.json").read_text(encoding="utf-8"))
    guest = OUT / manifest["guest"]
    if (
        hashlib.sha256(guest.read_bytes()).hexdigest()
        != manifest["identity"]["guest_sha256"]
    ):
        raise ValueError("Local guest does not match prepared identity")
    native = [
        "cargo",
        "run",
        "--quiet",
        "--locked",
        "--features",
        "interpreter",
        "--example",
        "compile",
        "--",
        "--trusted-local",
    ]
    wasm = [
        "cargo",
        "run",
        "--quiet",
        "--locked",
        "--manifest-path",
        str(HOST / "Cargo.toml"),
        "--profile",
        "host",
        "--target-dir",
        str(HOST_TARGET),
        "--example",
        "validate",
        "--",
        "--trusted-guest",
        str(guest),
    ]
    model = ROOT / "examples/box.py"
    rows = []
    with tempfile.TemporaryDirectory() as directory:
        invalid = Path(directory) / "invalid.py"
        invalid.write_text("from forge import Box\nmodel = Box(\n", encoding="utf-8")
        for name, command, source, env, expected, ir in [
            ("native-model", native, model, None, True, True),
            ("native-invalid", native, invalid, None, False, False),
            ("wasm-syntax", wasm + ["--syntax"], model, None, True, False),
            ("wasm-model", wasm + ["--model"], model, None, True, True),
            ("wasm-invalid", wasm + ["--syntax"], invalid, None, False, False),
        ]:
            result = _run(command + [str(source)], env, expected)
            if (isinstance(result.get("ir"), dict)) != ir:
                raise ValueError(f"{name}: unexpected IR result")
            if (
                name.startswith("wasm-")
                and name != "wasm-model"
                and result.get("stage") != "syntax"
            ):
                raise ValueError(f"{name}: missing syntax stage")
            rows.append({"name": name, "ok": result["ok"], "ir": ir})
    (OUT / "local-examples.json").write_text(
        json.dumps(
            {
                "result": "passed",
                "identity": manifest["identity"],
                "cases": rows,
            },
            indent=2,
        ),
        encoding="utf-8",
    )
    print(f"Passed {len(rows)} actual local example cases")


def _run(command, env, expected):
    result = subprocess.run(
        command, cwd=ROOT, env=env, encoding="utf-8", capture_output=True, timeout=1500
    )
    if result.returncode != (0 if expected else 1):
        raise RuntimeError(
            f"Unexpected exit {result.returncode}: {result.stderr[-5000:]}"
        )
    payload = json.loads(result.stdout)
    if payload.get("ok") is not expected:
        raise ValueError(f"Unexpected example result: {payload}")
    return payload


if __name__ == "__main__":
    main()
