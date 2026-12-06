"""Qualify the isolated project guest against exact S110 catalog sources."""

import json
import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

from .sources import materialize
from .wasm_source_input import HOST, HOST_TARGET, OUT, ROOT, build_guest

CATALOG = {
    "repo": "brainboxemb/2026-011-04.cad.cbpf.catalog",
    "commit": "99a33afeca70127265ee1339cbafc400e2d207d4",
}
ROWS = (
    {
        "path": "models/components/hub75_panel/cbpf/basic.py",
        "blob": "610378c40c7b4d0b368595888d958692f5bbafa2",
        "bytes": 414,
    },
    {
        "path": "models/components/hub75_panel/cbpf/HubPanel.py",
        "blob": "d1fce26a5c947bc369a7b8c7f539e1035e0fcbeb",
        "bytes": 7828,
    },
)


def main() -> None:
    """Build both exact validation guests and run the actual Wasmtime tests."""
    lock = ROOT / "Cargo.lock"
    original = lock.read_bytes()
    try:
        ordinary, _, _, _ = build_guest()
        project, _, _, _ = build_guest(project=True)
        fixture = _catalog_fixture()
        env = dict(
            os.environ,
            CARGO_TARGET_DIR=str(HOST_TARGET),
            FORGE_SOURCE_VALIDATION_GUEST=str(ordinary.resolve()),
            FORGE_PROJECT_VALIDATION_GUEST=str(project.resolve()),
            FORGE_PROJECT_CATALOG_INPUT=str(fixture.resolve()),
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
                "qualification",
                "--test",
                "project_validation",
                "--",
                "--ignored",
                "--nocapture",
            ],
            env=env,
            check=True,
            timeout=600,
        )
    finally:
        if lock.read_bytes() != original:
            raise RuntimeError("Project validation changed the committed lock")


def _catalog_fixture() -> Path:
    """Compare exact model bytes against ordinary CPython and S110 imports."""
    cache = ROOT / ".cache/python-sources"
    cache.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="cbpf-project-oracle-") as directory:
        root = Path(directory)
        shutil.copytree(ROOT / "src/frozen/cbpf", root / "cbpf")
        models = root / "model"
        models.mkdir()
        for row in ROWS:
            materialize(CATALOG, row, models / Path(row["path"]).name, cache)
        expected = root / "expected.json"
        subprocess.run(
            [
                sys.executable,
                "-I",
                "-c",
                "import json, sys; from pathlib import Path; "
                "root = Path(sys.argv[1]); sys.path.insert(0, str(root)); "
                "from cbpf.forge import Forge; "
                "forge = Forge(); forge.set_import_paths([root / 'model']); "
                "source = (root / 'model/basic.py').read_bytes(); "
                "ir = forge.load_model(source, filename='document://project/basic.py'); "
                "Path(sys.argv[2]).write_text(json.dumps(ir.to_dict()), encoding='utf-8')",
                str(root),
                str(expected),
            ],
            check=True,
            timeout=120,
        )
        path = OUT / "project-catalog-input.json"
        path.write_text(
            json.dumps(
                {
                    "catalog": CATALOG,
                    "files": ROWS,
                    "entry": (models / "basic.py").read_text(encoding="utf-8"),
                    "helper": (models / "HubPanel.py").read_text(encoding="utf-8"),
                    "expected_ir": json.loads(expected.read_text(encoding="utf-8")),
                }
            ),
            encoding="utf-8",
        )
    return path


if __name__ == "__main__":
    main()
