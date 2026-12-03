"""Build independent CPython IR references from verified, unmodified Forge fixtures."""
from concurrent.futures import ThreadPoolExecutor
import json
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

import yaml

from .config import load
from .sources import materialize, safe_path


def prepare(root: Path) -> None:
    config = load(root / "build.yml")["sources"]
    manifest = json.loads((root / config["inventory"]).read_text(encoding="utf-8"))
    source = manifest["forge"]
    cache = root / ".cache/python-sources"
    cache.mkdir(parents=True, exist_ok=True)
    output = root / "build"
    output.mkdir(exist_ok=True)
    result_path = output / "ir-references.json"
    result_path.unlink(missing_ok=True)
    with tempfile.TemporaryDirectory(dir=output, prefix="reference-") as directory:
        work = Path(directory)
        fixtures = work / "fixtures"
        fixtures.mkdir()
        items = []
        seen = set()
        for row in source["fixtures"]:
            target = safe_path(fixtures, row["target"])
            if row["target"] in seen:
                raise ValueError("Duplicate fixture path")
            seen.add(row["target"])
            target.parent.mkdir(parents=True, exist_ok=True)
            items.append((source, row, target, cache))
        with ThreadPoolExecutor(max_workers=8) as pool:
            list(pool.map(lambda item: materialize(*item), items))
        # Never put the RustPython stdlib or compatibility patches on CPython's path.
        reference = work / "original-forge"
        shutil.copytree(root / config["destination"] / "forge", reference / "forge")
        records = []
        models = sorted(fixtures.glob("*/model.py"))
        if len(models) != 32 or len(items) != 64:
            raise ValueError("Incomplete Step0056 fixture set")
        for model in models:
            expected = yaml.safe_load(model.with_name("expected-ir.yml").read_text(encoding="utf-8"))
            observed = _compile(reference, model)
            if observed != expected:
                raise ValueError(f"Independent CPython IR mismatch: {model.parent.name}")
            records.append({"name": model.parent.name,
                            "source": model.read_bytes().decode("utf-8"),
                            "expected_ir": observed})
            print(f"CPython reference verified: {model.parent.name}", flush=True)
        result_path.write_text(json.dumps({"forge": source["commit"], "cases": records}, indent=2),
                               encoding="utf-8")


def _compile(reference: Path, model: Path) -> dict:
    script = (
        "import json, sys; from pathlib import Path; "
        "sys.path.insert(0, sys.argv[1]); from forge.forge import Forge; "
        "f=Forge(); file_ir=f.load_file_model(Path(sys.argv[2])).to_dict(); f.close(); "
        "f=Forge(); memory_ir=f.load_model(Path(sys.argv[2]).read_bytes(), filename='<bundled>').to_dict(); "
        "f.close(); print(json.dumps([file_ir,memory_ir]))"
    )
    result = subprocess.run([sys.executable, "-I", "-c", script, str(reference), str(model)],
                            check=True, capture_output=True, encoding="utf-8", timeout=60)
    file_ir, memory_ir = json.loads(result.stdout)
    if file_ir != memory_ir:
        raise ValueError(f"CPython file/memory IR mismatch: {model.parent.name}")
    return memory_ir


if __name__ == "__main__":
    prepare(Path(__file__).resolve().parents[4])
