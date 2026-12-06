"""Build independent CPython IR references from verified, unmodified Forge fixtures."""

import json
import shutil
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import yaml

from .config import load
from .sources import materialize, safe_path


def prepare(root: Path) -> None:
    """Build independent CPython references from verified model and expected IR files."""
    config = load(root / "build.yml")["sources"]
    manifest = json.loads((root / config["inventory"]).read_text(encoding="utf-8"))
    source = manifest["forge"]
    expected_names = reference_names(root)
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
        reference = work / "original-cbpf"
        shutil.copytree(root / config["destination"] / "cbpf", reference / "cbpf")
        records = []
        models = sorted(fixtures.glob("*/model.py"))
        # These four additional references are explicitly derived/local, not
        # committed upstream expected IR. Retain the exact chamfer source too.
        enum_source = (fixtures / "component_enum_chamfer/model.py").read_text(
            encoding="utf-8"
        )
        prefix, separator, final = enum_source.rpartition("\nmodel = ")
        if (
            not separator
            or final.strip() != "CornerBracket(inner_corner_type=CornerType.CHAMFER)"
        ):
            raise ValueError("Unexpected frozen Enum fixture constructor")
        for name, constructor in (
            ("component_enum_fillet", "CornerBracket()"),
            (
                "component_enum_sharp",
                "CornerBracket(inner_corner_type=CornerType.SHARP)",
            ),
        ):
            path = fixtures / name / "model.py"
            path.parent.mkdir()
            path.write_text(
                prefix + "\nmodel = " + constructor + "\n", encoding="utf-8"
            )
            models.append(path)
        path = fixtures / "component_int_enum" / "model.py"
        path.parent.mkdir()
        shutil.copyfile(root / "runtime/fixtures/component_int_enum.py", path)
        models.append(path)
        path = fixtures / "ordinary_literal_constants" / "model.py"
        path.parent.mkdir()
        shutil.copyfile(root / "runtime/fixtures/ordinary_literal_constants.py", path)
        models.append(path)
        models.sort()
        if [model.parent.name for model in models] != expected_names:
            raise ValueError("Incomplete frozen reference case identities")
        for model in models:
            observed = _compile(reference, model)
            if model.parent.name == "bolted_flange":
                contract = json.loads(
                    model.with_name("geometry-contract.json").read_text(
                        encoding="utf-8"
                    )
                )
                verify_flange_intent(observed, contract)
            elif model.parent.name in (
                "component_enum_chamfer",
                "component_enum_fillet",
                "component_enum_sharp",
            ):
                verify_enum_intent(
                    observed, model.parent.name.removeprefix("component_enum_")
                )
            elif model.parent.name == "component_int_enum":
                verify_int_enum_intent(observed)
            elif model.parent.name == "ordinary_literal_constants":
                if {row["name"] for row in observed["parameters"]} != {
                    "length_mm",
                    "key_height_mm",
                }:
                    raise ValueError(
                        "Ordinary literal dimensions became extra parameters"
                    )
            else:
                expected = yaml.safe_load(
                    model.with_name("expected-ir.yml").read_text(encoding="utf-8")
                )
                if observed != expected:
                    raise ValueError(
                        f"Independent CPython IR mismatch: {model.parent.name}"
                    )
            records.append(
                {
                    "name": model.parent.name,
                    "source": model.read_bytes().decode("utf-8"),
                    "expected_ir": observed,
                }
            )
            print(f"CPython reference verified: {model.parent.name}", flush=True)
        result_path.write_text(
            json.dumps(
                {
                    "forge": source["commit"],
                    "case_names": expected_names,
                    "cases": records,
                },
                indent=2,
            ),
            encoding="utf-8",
        )


def reference_names(root: Path) -> list[str]:
    """Derive exact model identities from the inventory and retained baseline."""
    source = json.loads((root / "runtime/sources.json").read_text())["forge"]
    policy = json.loads((root / "runtime/reference-cases.json").read_text())
    targets = [row["target"] for row in source["fixtures"]]
    if len(set(targets)) != len(targets):
        raise ValueError("Duplicate reference target")
    model_paths = [path for path in targets if path.endswith("/model.py")]
    names = {path.removesuffix("/model.py") for path in model_paths}
    if not set(policy["required_models"]) <= names:
        raise ValueError("Missing retained model reference")
    derived = set(policy["derived_models"])
    if derived & names or any(not name.isidentifier() for name in names | derived):
        raise ValueError("Invalid or conflicting reference case identity")
    expected = {f"{name}/model.py" for name in names}
    expected.update(
        f"{name}/expected-ir.yml"
        for name in names - {"bolted_flange", "component_enum_chamfer"}
    )
    expected.add("bolted_flange/geometry-contract.json")
    if set(targets) != expected:
        raise ValueError("Missing or unexpected independent fixture input")
    return sorted(names | derived)


def diagnostic_names(root: Path) -> list[str]:
    """Return the retained independent diagnostic identities in execution order."""
    policy = json.loads((root / "runtime/reference-cases.json").read_text())
    return policy["diagnostics"]


def verify_case_names(rows: list[dict], expected: list[str]) -> None:
    """Reject missing, duplicate, reordered or substituted cases."""
    if (
        not isinstance(rows, list)
        or not expected
        or len(set(expected)) != len(expected)
        or [row["name"] for row in rows] != expected
    ):
        raise ValueError("Incomplete or unexpected reference case identities")


def read_reference_data(root: Path) -> dict:
    """Load exact current-pin IR references and check every expected case identity."""
    data = json.loads((root / "build/ir-references.json").read_text())
    source = json.loads((root / "runtime/sources.json").read_text())["forge"]
    expected = reference_names(root)
    if data["forge"] != source["commit"] or data["case_names"] != expected:
        raise ValueError("Stale or incomplete independent IR references")
    verify_case_names(data["cases"], expected)
    return data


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
        require(
            p["type"] == "parameter"
            and p["unit"] == expected["unit"]
            and p["expression"] == {"type": "literal", "value": expected["value"]},
            p["name"],
        )
    require(
        {p["name"] for p in params} == set(contract["parameters"]),
        "parameter identities",
    )
    bore = ir["objects"][0]["geometry"]
    require(
        bore["type"] == "hole"
        and bore["depth"] == "through_all"
        and bore["face"] == "top"
        and bore["diameter"]["name"] == "bore_diameter_mm",
        "final through bore on composite top",
    )
    join = bore["source"]["geometry"]
    require(join["type"] == "boolean" and join["operation"] == "join", "hub join")
    pattern = join["left"]["geometry"]
    require(
        pattern["type"] == "body_pattern"
        and pattern["kind"] == "circular"
        and pattern["direction"] == [0, 0, 1]
        and pattern["counts"][0]["name"] == "bolt_count"
        and pattern["source_step"] == 0,
        "direct applied circular pattern",
    )
    bolt = pattern["source"]["geometry"]
    require(
        bolt["type"] == "hole"
        and bolt["depth"] == "through_all"
        and bolt["diameter"]["name"] == "bolt_diameter_mm"
        and bolt["face"] == "top",
        "bolt hole",
    )
    require(bolt["source"]["geometry"]["type"] == "cylinder", "flange cylinder")
    attach = join["right"]["geometry"]
    require(
        attach["type"] == "attachment"
        and attach["target"]["name"] == "top"
        and attach["target"]["owner"] == join["left"]
        and attach["child"]["name"] == "bottom"
        and attach["child"]["owner"]["geometry"]["type"] == "cylinder"
        and attach["surface_offset"] == [0, 0],
        "unresolved hub on live composite TOP",
    )


def verify_enum_intent(ir: dict, variant: str) -> None:
    """Check the selected enum modifier and reachable numeric parameters."""

    def require(condition, label):
        if not condition:
            raise ValueError(f"Enum {variant} reference intent mismatch: {label}")

    require(ir["type"] == "model" and len(ir["objects"]) == 1, "one component")
    (component,) = ir["objects"]
    require(
        component["type"] == "component" and len(component["objects"]) == 1, "one body"
    )
    geometry = component["objects"][0]["geometry"]
    if variant == "sharp":
        require(
            ir.get("parameters", []) == [] and geometry["type"] == "box",
            "no modifier or parameter",
        )
    else:
        expected = {
            "type": "parameter",
            "name": "inner_corner_size_mm",
            "unit": "mm",
            "expression": {"type": "literal", "value": 4},
        }
        require(
            variant in ("fillet", "chamfer") and ir["parameters"] == [expected],
            "only reachable numeric dimension",
        )
        require(
            geometry["type"] == "edge_modifier"
            and geometry["kind"] == variant
            and geometry["size"] == expected,
            "selected modifier",
        )
        geometry = geometry["source"]["geometry"]
    require(
        geometry["type"] == "box"
        and [geometry[k] for k in ("length", "width", "height")] == [60, 40, 12],
        "literal base box",
    )


def verify_int_enum_intent(ir: dict) -> None:
    """Check that Python IntEnum values select geometry without creating parameters."""
    if (
        ir["type"] != "model"
        or ir.get("parameters", []) != []
        or len(ir["objects"]) != 1
    ):
        raise ValueError("IntEnum must remain a Python value, not a CAD parameter")
    (parent,) = ir["objects"]
    children = parent["objects"]
    if parent["type"] != "component" or len(children) != 2:
        raise ValueError("Unexpected nested IntEnum component structure")
    for child, length in zip(children, (20, 10), strict=True):
        if child["type"] != "component" or len(child["objects"]) != 1:
            raise ValueError("Unexpected IntEnum child")
        g = child["objects"][0]["geometry"]
        if g["type"] != "box" or [g[k] for k in ("length", "width", "height")] != [
            length,
            10,
            10,
        ]:
            raise ValueError("IntEnum selected wrong child geometry")


def _compile(reference: Path, model: Path) -> dict:
    script = """
import json, sys
from pathlib import Path
sys.path.insert(0, sys.argv[1])
from cbpf.forge import Forge

path = Path(sys.argv[2])
def check(model):
    if path.parent.name != "ordinary_literal_constants":
        return
    assert {parameter.name for parameter in model.parameters} == {"length_mm", "key_height_mm"}
    component, = model.objects
    body, = component.objects
    g = body.geometry
    assert g.length.evaluate() == 20
    assert g.width.evaluate() == 9
    assert g.height.evaluate() == 12.5

f = Forge()
model = f.load_file_model(path)
check(model)
file_ir = model.to_dict()
f.close()
f = Forge()
model = f.load_model(path.read_bytes(), filename="<bundled>")
check(model)
memory_ir = model.to_dict()
f.close()
print(json.dumps([file_ir, memory_ir]))
"""
    result = subprocess.run(
        [sys.executable, "-I", "-c", script, str(reference), str(model)],
        check=True,
        capture_output=True,
        encoding="utf-8",
        timeout=60,
    )
    file_ir, memory_ir = json.loads(result.stdout)
    if file_ir != memory_ir:
        raise ValueError(f"CPython file/memory IR mismatch: {model.parent.name}")
    return memory_ir


if __name__ == "__main__":
    prepare(Path(__file__).resolve().parents[4])
