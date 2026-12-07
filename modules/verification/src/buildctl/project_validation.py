"""Qualify the isolated project guest against exact S110 catalog sources."""

import argparse
import json
import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

from .execution_guest import prepare_guest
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
WOOD_ROWS = (
    {
        "path": "models/assemblies/wood_leddisplay_V1/cbpf/model.py",
        "blob": "c5ade31c507a34e69fa12d1a4c0783baae461f3c",
        "bytes": 2609,
    },
    {
        "path": "models/assemblies/wood_leddisplay_V1/cbpf/WoodDisplayV1Assemblies.py",
        "blob": "0f2c5a8dc1c61469d2392806b8db54c0ca9b4d17",
        "bytes": 5436,
    },
    {
        "path": "models/assemblies/wood_leddisplay_V1/cbpf/WoodDisplayV1Materials.py",
        "blob": "4a1b140ebd1a7782dcd32c2406956422eba4a0b0",
        "bytes": 723,
    },
    {
        "path": "models/assemblies/wood_leddisplay_V1/cbpf/WoodDisplayV1Parts.py",
        "blob": "517f33e5c18729b3a797d906d3b9a3fe971eef0c",
        "bytes": 1507,
    },
    {
        "path": "models/assemblies/wood_leddisplay_V2/cbpf/model.py",
        "blob": "ffdef471f967ab8eb6090d7014c009e73bc73762",
        "bytes": 8610,
    },
    {
        "path": "models/assemblies/wood_leddisplay_V2/cbpf/WoodDisplayV2Assemblies.py",
        "blob": "6cd5305509dbaecf38bbcbf69c15c23bf69396d8",
        "bytes": 3553,
    },
    {
        "path": "models/assemblies/wood_leddisplay_V2/cbpf/WoodDisplayV2Materials.py",
        "blob": "7a49b8dd4b07cfa0f8f8f3350b4482d79bf3cd23",
        "bytes": 723,
    },
    {
        "path": "models/assemblies/wood_leddisplay_V2/cbpf/WoodDisplayV2Parts.py",
        "blob": "203f35ae59037a84577e244e0bd87e7625eaa1c8",
        "bytes": 1507,
    },
    {
        "path": "models/components/corner_bracket/cbpf/CornerBracket.py",
        "blob": "84ab30ff74e58917a3113394b24445d3447fdcb6",
        "bytes": 5838,
    },
)
CASES = (
    ("hub75-basic", ROWS),
    ("wood-leddisplay-v1", WOOD_ROWS[:4] + (ROWS[1], WOOD_ROWS[-1])),
    ("wood-leddisplay-v2", WOOD_ROWS[4:8] + (ROWS[1], WOOD_ROWS[-1])),
)


def main(*, execution: bool = False) -> None:
    """Build both exact validation guests and run the actual Wasmtime tests."""
    lock = ROOT / "Cargo.lock"
    original = lock.read_bytes()
    try:
        ordinary, _, _, _ = build_guest()
        project, _, _, _ = build_guest(project=True)
        fixture = _catalog_fixture()
        if execution:
            execution_guest, _, _ = prepare_guest()
        env = dict(
            os.environ,
            CARGO_TARGET_DIR=str(HOST_TARGET),
            FORGE_SOURCE_VALIDATION_GUEST=str(ordinary.resolve()),
            FORGE_PROJECT_VALIDATION_GUEST=str(project.resolve()),
            FORGE_PROJECT_CATALOG_INPUT=str(fixture.resolve()),
        )
        if execution:
            env.update(
                FORGE_PROJECT_EXECUTION_GUEST=str(execution_guest.resolve()),
                FORGE_EXECUTION_GUEST_DIR=str(execution_guest.parent.resolve()),
            )
        features = "qualification,project-preprocessor"
        if execution:
            features += ",execution"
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
                features,
                "--lib",
                "project_preprocessor::tests",
            ],
            env=env,
            check=True,
            timeout=600,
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
                features,
                "--test",
                "project_validation",
                *(["--test", "project_execution"] if execution else []),
                "--",
                "--ignored",
                "--nocapture",
                "--skip",
                "public_unified_validation_and_execution",
            ],
            env=env,
            check=True,
            timeout=600,
        )
    finally:
        if lock.read_bytes() != original:
            raise RuntimeError("Project validation changed the committed lock")


def qualify_unified() -> None:
    """Build the exact unified guest and exercise the real shared host."""
    lock = ROOT / "Cargo.lock"
    original = lock.read_bytes()
    try:
        guest, _, _ = prepare_guest(unified=True)
        env = dict(
            os.environ,
            CARGO_TARGET_DIR=str(HOST_TARGET),
            FORGE_EXECUTION_GUEST_DIR=str(guest.parent.resolve()),
        )
        command = [
            "cargo",
            "test",
            "--locked",
            "--manifest-path",
            str(HOST / "Cargo.toml"),
            "--profile",
            "host",
            "--features",
            "qualification,execution,project-preprocessor",
        ]
        subprocess.run(
            command + ["--lib"],
            env=env,
            check=True,
            timeout=600,
        )
        subprocess.run(
            command
            + [
                "--test",
                "project_execution",
                "--",
                "--ignored",
                "--nocapture",
                "--exact",
                "public_unified_validation_and_execution",
            ],
            env=env,
            check=True,
            timeout=600,
        )
    finally:
        if lock.read_bytes() != original:
            raise RuntimeError("Unified qualification changed the committed lock")


def _catalog_fixture() -> Path:
    """Compare exact model bytes against ordinary CPython and S110 imports."""
    cache = ROOT / ".cache/python-sources"
    cache.mkdir(parents=True, exist_ok=True)
    cases = []
    for name, rows in CASES:
        with tempfile.TemporaryDirectory(prefix="cbpf-project-oracle-") as directory:
            root = Path(directory)
            shutil.copytree(ROOT / "src/frozen/cbpf", root / "cbpf")
            for row in rows:
                target = root / row["path"]
                target.parent.mkdir(parents=True, exist_ok=True)
                materialize(CATALOG, row, target, cache)
            entry = Path(rows[0]["path"])
            expected = root / "expected.json"
            subprocess.run(
                [
                    sys.executable,
                    "-I",
                    "-c",
                    "import json, sys; from pathlib import Path; "
                    "root = Path(sys.argv[1]); sys.path.insert(0, str(root)); "
                    "from cbpf.forge import Forge; "
                    "forge = Forge(); "
                    "forge.set_import_paths([root / 'models/**/cbpf']); "
                    "entry = Path(sys.argv[3]); "
                    "source = (root / entry).read_bytes(); "
                    "ir = forge.load_model(source, "
                    "filename='document://project/' + entry.name); "
                    "Path(sys.argv[2]).write_text(json.dumps(ir.to_dict()), "
                    "encoding='utf-8')",
                    str(root),
                    str(expected),
                    str(entry),
                ],
                check=True,
                timeout=120,
            )
            cases.append(
                {
                    "name": name,
                    "files": rows,
                    "entry_path": entry.name,
                    "entry": (root / entry).read_bytes().decode("utf-8"),
                    "modules": [
                        {
                            "name": Path(row["path"]).stem,
                            "source": (root / row["path"]).read_bytes().decode("utf-8"),
                        }
                        for row in rows[1:]
                    ],
                    "expected_ir": json.loads(expected.read_text(encoding="utf-8")),
                }
            )
    path = OUT / "project-catalog-input.json"
    path.write_text(
        json.dumps({"catalog": CATALOG, "cases": cases}),
        encoding="utf-8",
    )
    return path


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--execution", action="store_true")
    mode.add_argument("--unified", action="store_true")
    args = parser.parse_args()
    if args.unified:
        qualify_unified()
    else:
        main(execution=args.execution)
