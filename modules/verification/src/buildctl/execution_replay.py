"""Prepare pinned upstream connector records for test-only consumer replay."""

import json
import tempfile
from pathlib import Path

from .sources import materialize


def prepare(root: Path, output: Path) -> dict:
    """Materialize and normalize the exact recorded execution replay fixtures."""
    inventory = json.loads(
        (root / "runtime/execution-replay.json").read_text(encoding="utf-8")
    )
    forge = json.loads((root / "runtime/sources.json").read_text(encoding="utf-8"))[
        "forge"
    ]
    if inventory["schema"] != 1 or any(
        inventory[k] != forge[k] for k in ("repo", "commit")
    ):
        raise ValueError("Replay inventory does not match frozen Forge")
    cache = root / ".cache/python-sources"
    cache.mkdir(parents=True, exist_ok=True)
    cases = []
    with tempfile.TemporaryDirectory(prefix="forge-replay-") as directory:
        for case in inventory["cases"]:
            name = case["name"]
            source, trace = case["files"]
            if not name.isidentifier() or [f["path"] for f in case["files"]] != [
                f"examples/{name}/model.py",
                f"examples/{name}/connector-fixture.json",
            ]:
                raise ValueError("Unexpected replay fixture path")
            files = [Path(directory) / file for file in ("model.py", "connector.json")]
            for row, path in zip(case["files"], files, strict=True):
                materialize(inventory, row, path, cache)
            calls = normalize(json.loads(files[1].read_text(encoding="utf-8")))
            cases.append(
                {
                    "name": name,
                    "source": files[0].read_text(encoding="utf-8"),
                    "source_blob": source["blob"],
                    "fixture_blob": trace["blob"],
                    "calls": calls,
                }
            )
    if not cases or len({c["name"] for c in cases}) != len(cases):
        raise ValueError("Empty or duplicate replay cases")
    data = {"forge_revision": inventory["commit"], "cases": cases}
    output.write_text(
        json.dumps(data, ensure_ascii=False, allow_nan=False), encoding="utf-8"
    )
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
        if (
            result.get("isError")
            or len(content) != 1
            or content[0]["type"] != "text"
            or not isinstance(arguments["command"], str)
            or not isinstance(arguments["params"], dict)
        ):
            raise ValueError("Unsupported recorded exchange")
        calls.append(
            {
                "command": arguments["command"],
                "params": arguments["params"],
                "reply": json.loads(content[0]["text"]),
            }
        )
    if not calls:
        raise ValueError("Empty connector fixture")
    return calls


def verify_report(report: dict, fixture: dict, identity: dict) -> None:
    """Check the replay outcomes against the fixture and trusted guest identity."""
    if (
        report["scope"] != "synthetic recorded construction only; no CAD geometry"
        or report["probe_recovery"] is not True
        or report["runtime_revision"] != identity["runtime_revision"]
        or not report["forge_revision"]
        == identity["forge_revision"]
        == fixture["forge_revision"]
        or report["guest_sha256"] != identity["sha256"]
        or report["event_payload_bytes"] != 0
    ):
        raise ValueError("Replay report identity or scope mismatch")
    if report["negative"] != [
        {"change": name, "status": "denied", "matched": 0, "delivered": 0}
        for name in ("command", "params")
    ]:
        raise ValueError("Replay mismatch was not denied")
    cases = report["cases"]
    if len(cases) != len(fixture["cases"]):
        raise ValueError("Missing replay cases")
    for row, expected in zip(cases, fixture["cases"], strict=True):
        if (
            any(
                row[key] != expected[key]
                for key in ("name", "source_blob", "fixture_blob")
            )
            or row["source_bytes"] != len(expected["source"].encode("utf-8"))
            or row["expected_calls"] != len(expected["calls"])
            or not 0 <= row["delivered"] <= row["matched"] <= row["expected_calls"]
            or not row["delivered"] <= row["dispatched"] <= row["attempted"]
        ):
            raise ValueError("Replay case identity or counter mismatch")
        if row["outcome"] == "recorded_prefix_complete":
            if (
                row["status"] != "denied"
                or row["replay_reason"] != "missing recorded final measurement"
                or row["delivered"] != row["expected_calls"]
            ):
                raise ValueError("Replay prefix claim not supported")
        elif row["outcome"] == "recorded_sequence_complete":
            if (
                row["status"] != "completed"
                or row["delivered"] != row["expected_calls"]
            ):
                raise ValueError("Replay sequence claim not supported")
        elif row["outcome"] != "incomplete":
            raise ValueError("Unknown replay outcome")
        events = row["events"]
        if (
            [e["sequence"] for e in events] != list(range(1, len(events) + 1))
            or any(
                e["correlation_id"] != row["name"] or e["payload"] is not None
                for e in events
            )
            or len({e["run_id"] for e in events}) != 1
            or events[0]["kind"] != "run.started"
            or events[-1]["kind"]
            != ("run.completed" if row["status"] == "completed" else "run.failed")
        ):
            raise ValueError("Invalid replay events")
        terminal = events[-1]["details"]
        for key in (
            "attempted",
            "dispatched",
            "delivered",
            "request_bytes",
            "response_bytes",
            "fuel_used",
            "final_memory_bytes",
            "handler_us",
            "status",
        ):
            if terminal[key] != row[key]:
                raise ValueError(f"Replay metric mismatch: {key}")
        if terminal["events_dropped"] != 0:
            raise ValueError("Dropped replay events")
