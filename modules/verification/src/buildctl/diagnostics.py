"""Compare a pinned upstream binary with CPython without changing runtime dependencies."""

import hashlib
import json
import os
import platform
import shutil
import subprocess
import sys
import tempfile
import urllib.request
import zipfile
from pathlib import Path

from .config import load


def compare(root: Path) -> None:
    """Compare the pinned interpreter diagnostics with the independent fixture."""
    if platform.system() != "Linux" or platform.machine() != "x86_64":
        raise RuntimeError(
            "The diagnostic experiment uses the pinned Linux x86_64 binary"
        )
    candidate = load(root / "build.yml")["diagnostics_candidate"]
    cache = root / ".cache" / "diagnostics" / candidate["tag"]
    cache.mkdir(parents=True, exist_ok=True)
    fixture = root / "tests/fixtures/source_locations.py"
    expected = _run(sys.executable, fixture, os.environ.copy())
    base = (
        "https://github.com/RustPython/RustPython/releases/download/" + candidate["tag"]
    )
    binary = _asset(base, candidate["assets"]["interpreter"], cache)
    archive = _asset(base, candidate["assets"]["stdlib"], cache)
    binary.chmod(0o700)
    with tempfile.TemporaryDirectory(dir=cache) as directory:
        with zipfile.ZipFile(archive) as bundle:
            bundle.extractall(directory)
        modules = list(Path(directory).rglob("encodings/__init__.py"))
        if len(modules) != 1:
            raise RuntimeError("Unexpected upstream stdlib archive layout")
        env = dict(os.environ, RUSTPYTHONPATH=str(modules[0].parent.parent.resolve()))
        actual = _run(binary, fixture, env)
    mismatches = {
        name: {"expected": value, "actual": actual.get(name)}
        for name, value in expected.items()
        if actual.get(name) != value
    }
    report = {
        "candidate": candidate,
        "cpython": expected,
        "rustpython": actual,
        "mismatches": mismatches,
        "result": "failed" if mismatches else "passed",
    }
    output = root / "build"
    output.mkdir(exist_ok=True)
    (output / "diagnostics-candidate.json").write_text(
        json.dumps(report, indent=2), encoding="utf-8"
    )
    print(json.dumps(report, indent=2), flush=True)
    if mismatches:
        raise RuntimeError("Upstream diagnostic parity not established")


def _asset(base: str, spec: dict, cache: Path) -> Path:
    name = spec["name"]
    if Path(name).name != name or len(spec["sha256"]) != 64:
        raise ValueError("Invalid asset pin")
    path = cache / name
    if path.exists() and _digest(path) == spec["sha256"]:
        return path
    temporary = path.with_suffix(path.suffix + ".part")
    try:
        with (
            urllib.request.urlopen(base + "/" + name, timeout=120) as source,
            temporary.open("wb") as target,
        ):
            shutil.copyfileobj(source, target)
        if _digest(temporary) != spec["sha256"]:
            raise ValueError("Upstream asset checksum mismatch")
        temporary.replace(path)
    finally:
        temporary.unlink(missing_ok=True)
    return path


def _digest(path: Path) -> str:
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def _run(binary, fixture: Path, env: dict) -> dict:
    run = subprocess.run(
        [str(binary), str(fixture)],
        env=env,
        capture_output=True,
        encoding="utf-8",
        timeout=60,
        check=False,
    )
    if run.returncode:
        raise RuntimeError(f"Interpreter exited with {run.returncode}: {run.stderr}")
    return json.loads(run.stdout)


if __name__ == "__main__":
    compare(Path(__file__).resolve().parents[4])
