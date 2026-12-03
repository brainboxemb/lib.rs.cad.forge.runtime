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
        if len(models) != 37 or len(items) != 74:
            raise ValueError("Incomplete Step0062 fixture set")
        for model in models:
            observed = _compile(reference, model)
            if model.parent.name == "bolted_flange":
                contract = json.loads(model.with_name("geometry-contract.json").read_text(encoding="utf-8"))
                verify_flange_intent(observed, contract)
            else:
                expected = yaml.safe_load(model.with_name("expected-ir.yml").read_text(encoding="utf-8"))
                if observed != expected:
                    raise ValueError(f"Independent CPython IR mismatch: {model.parent.name}")
            records.append({"name": model.parent.name,
                            "source": model.read_bytes().decode("utf-8"),
                            "expected_ir": observed})
            print(f"CPython reference verified: {model.parent.name}", flush=True)
        result_path.write_text(json.dumps({"forge": source["commit"], "cases": records}, indent=2),
                               encoding="utf-8")


def verify_flange_intent(ir: dict, contract: dict) -> None:
    """Check independent authored intent; geometry contract is not expected IR."""
    def require(condition, label):
        if not condition:
            raise ValueError(f"Bolted flange reference intent mismatch: {label}")

    require(ir["type"] == "model" and len(ir["objects"]) == 1, "one root")
    params = ir["parameters"]
    require(len(params) == len(contract["parameters"]), "parameter count")
    for p in params:
        expected = contract["parameters"][p["name"]]
        require(p["type"] == "parameter" and p["unit"] == expected["unit"]
                and p["expression"] == {"type": "literal", "value": expected["value"]},
                p["name"])
    require({p["name"] for p in params} == set(contract["parameters"]), "parameter identities")
    bore = ir["objects"][0]["geometry"]
    require(bore["type"] == "hole" and bore["depth"] == "through_all"
            and bore["face"] == "top" and bore["diameter"]["name"] == "bore_diameter_mm",
            "final through bore on composite top")
    join = bore["source"]["geometry"]
    require(join["type"] == "boolean" and join["operation"] == "join", "hub join")
    pattern = join["left"]["geometry"]
    require(pattern["type"] == "body_pattern" and pattern["kind"] == "circular"
            and pattern["direction"] == [0, 0, 1]
            and pattern["counts"][0]["name"] == "bolt_count"
            and pattern["source_step"] == 0, "direct applied circular pattern")
    bolt = pattern["source"]["geometry"]
    require(bolt["type"] == "hole" and bolt["depth"] == "through_all"
            and bolt["diameter"]["name"] == "bolt_diameter_mm" and bolt["face"] == "top",
            "bolt hole")
    require(bolt["source"]["geometry"]["type"] == "cylinder", "flange cylinder")
    attach = join["right"]["geometry"]
    require(attach["type"] == "attachment" and attach["target"]["name"] == "top"
            and attach["target"]["owner"] == join["left"]
            and attach["child"]["name"] == "bottom"
            and attach["child"]["owner"]["geometry"]["type"] == "cylinder"
            and attach["surface_offset"] == [0, 0], "unresolved hub on live composite TOP")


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
