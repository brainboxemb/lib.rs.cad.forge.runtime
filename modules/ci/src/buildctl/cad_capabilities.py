"""Review the narrow named grant data against exact native schema evidence.

This is a bounded compatibility check, not a general JSON Schema validator
or permission grant. Runtime policy intentionally accepts a smaller subset.
"""
import hashlib
import json
from pathlib import Path
import re
import tempfile

from .sources import materialize

REFERENCE = "brainboxemb/tool.cad.reference"
MANIFEST = "crates/forge-runtime-host/contracts/solidcraft-0.54.1.json"
SOURCE_RECORD = {"blob": "8abdd653c201634efb038601621d77e0bc9ffed5", "bytes": 480}


def verify(root: Path, evidence: Path) -> None:
    """Resolve immutable reference records; never update the trusted manifest."""
    raw = (root / MANIFEST).read_bytes()
    grant = _decode(raw)
    if (grant["schema"] != 1 or grant["backend_version"] != "0.54.1"
            or not re.fullmatch(r"[a-f0-9]{40}", grant["reference_revision"])
            or not re.fullmatch(r"[a-f0-9]{64}", grant["registry_sha256"])):
        raise ValueError("Invalid native capability identity")
    source = {"repo": REFERENCE, "commit": grant["reference_revision"]}
    prefix = f"reference/solidcraft/versions/{grant['backend_version']}/"
    cache = root / ".cache/python-sources"
    cache.mkdir(parents=True, exist_ok=True)
    records = []
    with tempfile.TemporaryDirectory(prefix="cad-schema-") as directory:
        target = Path(directory) / "record.json"

        def fetch(relative, row):
            materialize(source, {"path": prefix + relative, "blob": row["blob"],
                                 "bytes": row["bytes"]}, target, cache)
            return _decode(target.read_bytes())

        metadata = fetch("DESCRIBE_SOURCE.json", SOURCE_RECORD)
        if (metadata["backend"] != "solidcraft" or metadata["version"] != grant["backend_version"]
                or metadata["registry_sha256"] != grant["registry_sha256"]):
            raise ValueError("Native registry identity mismatch")
        for name, row in grant["commands"].items():
            if not re.fullmatch(r"[a-z0-9._-]{1,64}", name):
                raise ValueError("Invalid exact native command name")
            record = fetch(f"describe/{name}.json", row)
            verify_record(name, row, record)
            records.append({"name": name, "blob": row["blob"], "bytes": row["bytes"]})
            print(f"Native schema grant verified: {name}", flush=True)
    evidence.write_text(json.dumps({
        "result": "passed", "reference": source, "backend": grant["backend_version"],
        "registry_sha256": grant["registry_sha256"],
        "manifest_sha256": hashlib.sha256(raw).hexdigest(),
        "schema_records": records,
        "scope": "reviewed literal creation and normalized measurement subset; no execution grant",
    }, indent=2), encoding="utf-8")


def verify_record(name: str, grant: dict, records: list) -> None:
    """Require each granted field/effect to exist in the pinned native schema."""
    if not isinstance(records, list) or len(records) != 1 or records[0]["id"] != name:
        raise ValueError(f"Native command identity mismatch: {name}")
    record = records[0]
    inp, out = record.get("input"), record.get("output")
    if not isinstance(inp, dict) or not isinstance(out, dict):
        raise ValueError(f"Missing typed native schema: {name}")
    if inp.get("additionalProperties") is not False:
        raise ValueError(f"Unreviewed open native input schema: {name}")
    props = inp["properties"]
    required = set(inp.get("required", []))
    variants = grant["variants"]
    if grant["effect"] == "create_body":
        defs = inp["$defs"]
        if not (_has_ref(props["operation"], "Operation") and "new" in defs["Operation"]["enum"]
                and "string" in props["body_name"]["type"]):
            raise ValueError(f"Missing explicit new-body capability: {name}")
        operations = grant["operations"]
        if (not operations or "new" not in operations
                or len(set(operations)) != len(operations)
                or not set(operations) <= {"new", "join", "cut", "intersect"}
                or not set(operations) <= set(defs["Operation"]["enum"])):
            raise ValueError(f"Native primitive operation mismatch: {name}")
        if set(operations) - {"new"} and not (
                _has_ref(props.get("targets", {}), "StringList")
                and _string_list(defs["StringList"])):
            raise ValueError(f"Missing explicit native body targets: {name}")
        for fields in variants:
            keys = set(fields) | {"operation", "body_name"}
            if (not required <= keys <= set(props)
                    or (set(operations) - {"new"} and not required <= set(fields) | {"operation", "targets"})):
                raise ValueError(f"Native field mismatch: {name}")
            for field, kind in fields.items():
                if kind in ("length", "length_ref"):
                    valid = (_has_ref(props[field], "LengthExpr") and _length(defs)
                             and (kind == "length" or any(
                                 item.get("type") == "string" for item in defs["LengthExpr"]["anyOf"])))
                elif kind == "point":
                    valid = _has_ref(props[field], "PointExpr3") and _point(defs)
                else:
                    valid = False
                if not valid:
                    raise ValueError(f"Unreviewed native field kind: {name}.{field}")
        _verify_inventory(name, out)
    elif grant["effect"] == "consume_tool":
        if variants != [{"operation": "boolean_operation", "target": "owned_body",
                         "tools": "single_owned_tool", "keep_tools": "false"}]:
            raise ValueError(f"Unreviewed tool consumption: {name}")
        defs = inp["$defs"]
        if (not required <= {"operation", "target", "tools", "keep_tools"}
                or props["target"].get("type") != "string"
                or not _string_list(props["tools"])
                or "boolean" not in props["keep_tools"].get("type", [])
                or not _has_ref(props["operation"], "CombineOperation")
                or not {"join", "cut", "intersect"} <= set(defs["CombineOperation"]["enum"])):
            raise ValueError(f"Missing explicit native tool-consumption contract: {name}")
        _verify_inventory(name, out)
    elif grant["effect"] == "create_parameter":
        if variants != [{"name": "identifier", "expression": "length", "unit": "mm"}]:
            raise ValueError(f"Unreviewed parameter declaration: {name}")
        if (not required <= {"name", "expression", "unit"}
                or props["name"].get("type") != "string"
                or "number" not in props["expression"].get("type", [])
                or "string" not in props["unit"].get("type", [])
                or not any("expression" in item.get("required", [])
                           and "number" in item["properties"]["expression"].get("type", [])
                           for item in inp.get("anyOf", []))):
            raise ValueError(f"Missing literal numeric parameter input: {name}")
        if ("name" not in out.get("required", [])
                or out["properties"]["name"].get("type") != "string"
                or not any({"unit", "value", "display_value"} <= set(item.get("required", []))
                           and "number" in item["properties"]["value"].get("type", [])
                           and "number" in item["properties"]["display_value"].get("type", [])
                           and "string" in item["properties"]["unit"].get("type", [])
                           for item in out.get("anyOf", []))):
            raise ValueError(f"Missing numeric parameter acknowledgment: {name}")
    elif grant["effect"] == "measure":
        if variants != [{}] or required or not _has_ref(out, "MeasuredBodies"):
            raise ValueError(f"Native measurement selection mismatch: {name}")
        defs = out["$defs"]
        if not ({"body_count", "bodies"} <= set(defs["MeasuredBodies"]["required"])
                and {"closed", "volume_mm3", "bbox"} <= set(defs["BodyFigures"]["required"])
                and "name" in defs["MeasuredBody"]["properties"]
                and {"min", "max"} <= set(defs["BoundingBox"]["required"])):
            raise ValueError(f"Missing normalized measurement fields: {name}")
    else:
        raise ValueError(f"Unknown grant effect: {name}")


def _verify_inventory(name, out):
    inventories = {"bodies", "created_bodies", "changed_bodies", "removed_bodies"}
    if not inventories <= set(out.get("required", [])):
        raise ValueError(f"Missing native ownership inventories: {name}")
    if any(out["properties"][key].get("type") != "array"
           or out["properties"][key]["items"].get("type") != "string"
           for key in inventories):
        raise ValueError(f"Invalid native ownership inventories: {name}")


def _string_list(schema):
    return any(item.get("type") == "array" and item.get("items", {}).get("type") == "string"
               and item.get("minItems", 0) <= 1 <= item.get("maxItems", 1)
               for item in [schema, *schema.get("anyOf", [])])


def _decode(raw):
    def pairs(items):
        result = {}
        for key, value in items:
            if key in result:
                raise ValueError(f"Duplicate key: {key}")
            result[key] = value
        return result
    return json.loads(raw, object_pairs_hook=pairs)


def _has_ref(schema, name):
    ref = "#/$defs/" + name
    return schema.get("$ref") == ref or any(
        item.get("$ref") == ref for item in schema.get("anyOf", []))


def _length(defs, minimum=0, maximum=1000):
    return any(item.get("type") == "number"
               and item.get("exclusiveMinimum", minimum) < minimum
               and item.get("exclusiveMaximum", maximum) > maximum
               for item in defs["LengthExpr"]["anyOf"])


def _point(defs):
    return _length(defs, -10000, 10000) and any(
        item.get("type") == "array" and item.get("minItems") == 3
        and item.get("maxItems") == 3 and _has_ref(item.get("items", {}), "LengthExpr")
        for item in defs["PointExpr3"]["anyOf"])
