"""Prepare pinned upstream connector records for test-only consumer replay."""
import json
from pathlib import Path
import tempfile

from .sources import materialize


def prepare(root: Path, output: Path) -> dict:
    inventory = json.loads((root / "runtime/execution-replay.json").read_text(encoding="utf-8"))
    forge = json.loads((root / "runtime/sources.json").read_text(encoding="utf-8"))["forge"]
    if inventory["schema"] != 1 or any(inventory[k] != forge[k] for k in ("repo", "commit")):
        raise ValueError("Replay inventory does not match frozen Forge")
    cache = root / ".cache/python-sources"
    cache.mkdir(parents=True, exist_ok=True)
    cases = []
    with tempfile.TemporaryDirectory(prefix="forge-replay-") as directory:
        for case in inventory["cases"]:
            name = case["name"]
            source, trace = case["files"]
            if not name.isidentifier() or [f["path"] for f in case["files"]] != [
                    f"examples/{name}/model.py", f"examples/{name}/connector-fixture.json"]:
                raise ValueError("Unexpected replay fixture path")
            files = [Path(directory) / file for file in ("model.py", "connector.json")]
            for row, path in zip(case["files"], files, strict=True):
                materialize(inventory, row, path, cache)
            calls = normalize(json.loads(files[1].read_text(encoding="utf-8")))
            cases.append({"name": name, "source": files[0].read_text(encoding="utf-8"),
                          "source_blob": source["blob"], "fixture_blob": trace["blob"], "calls": calls})
    if not cases or len({c["name"] for c in cases}) != len(cases):
        raise ValueError("Empty or duplicate replay cases")
    data = {"forge_revision": inventory["commit"], "cases": cases}
    output.write_text(json.dumps(data, ensure_ascii=False, allow_nan=False), encoding="utf-8")
    return data


def normalize(records: list) -> list:
    """Extract recorded execute exchanges; no generated answers or geometry."""
    calls = []
    for row in records:
        request = row["request"]
        method = request["method"]
        if method in ("initialize", "notifications/initialized"):
            continue
        if method != "tools/call" or request["params"]["name"] != "execute":
            raise ValueError("Unexpected recorded RPC")
        arguments = request["params"]["arguments"]
        response = row["response"]
        if request["id"] != response["id"]:
            raise ValueError("Recorded RPC id mismatch")
        result = response["result"]
        content = result["content"]
        if (result.get("isError") or len(content) != 1 or content[0]["type"] != "text"
                or not isinstance(arguments["command"], str) or not isinstance(arguments["params"], dict)):
            raise ValueError("Unsupported recorded exchange")
        calls.append({"command": arguments["command"], "params": arguments["params"],
                      "reply": json.loads(content[0]["text"])})
    if not calls:
        raise ValueError("Empty connector fixture")
    return calls
