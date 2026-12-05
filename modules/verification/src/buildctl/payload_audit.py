"""Audit immutable catalog command sizes; prepare test-only generic callback input."""

import json
import tempfile
from pathlib import Path

from .sources import materialize, safe_path


def prepare(root: Path, output: Path) -> dict:
    """Materialize the pinned command and session records for the payload audit."""
    inventory = json.loads(
        (root / "runtime/payload-audit.json").read_text(encoding="utf-8")
    )
    if inventory["schema"] != 1:
        raise ValueError("Unsupported catalog audit schema")
    cache = root / ".cache/python-sources"
    cache.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="forge-payload-") as directory:
        stage = Path(directory)
        for row in inventory["files"]:
            target = safe_path(stage, row["path"])
            target.parent.mkdir(parents=True, exist_ok=True)
            materialize(inventory, row, target, cache)
        plan = json.loads((stage / "exp/build-plan.json").read_text(encoding="utf-8"))
        models, cases = [], []
        for model in plan["models"]:
            name = model["id"]
            base = stage / "exp/models" / name
            if not (base / "solidcraft.json").is_file():
                continue
            commands = json.loads(
                (base / "solidcraft.json").read_text(encoding="utf-8")
            )
            session = json.loads((base / "session.json").read_text(encoding="utf-8"))
            if (
                commands["format"] != "forge-dev-observed-native-commands"
                or commands["replayable"] is not False
            ):
                raise ValueError("Unexpected catalog evidence format")
            row, oversized = audit_model(name, commands["commands"], session)
            row["built_source_sha"] = model["built_source_sha"]
            models.append(row)
            cases.extend(oversized)
    if len(models) != 3 or len(cases) != 7:
        raise ValueError(
            "Expected three pinned models and seven oversized compact payloads"
        )
    data = {
        "catalog": inventory,
        "plan_forge": plan["forge"],
        "plan_source_sha": plan["source_sha"],
        "models": models,
        "cases": cases,
    }
    output.write_text(
        json.dumps(data, ensure_ascii=True, allow_nan=False), encoding="utf-8"
    )
    print("Catalog payload evidence:", json.dumps(models), flush=True)
    return data


def audit_model(name: str, commands: list, session: list) -> tuple[dict, list]:
    """Compare model command requests with the corresponding recorded session."""
    requests = {
        row["request"]["id"]: row["request"]["params"]
        for row in session
        if row.get("request", {}).get("method") == "tools/call"
    }
    sizes, cases = [], []
    for index, command in enumerate(commands):
        params = command["params"]
        compact = json.dumps(
            params, separators=(",", ":"), ensure_ascii=True, allow_nan=False
        )
        default = json.dumps(params, ensure_ascii=True, allow_nan=False)
        row = {
            "index": index,
            "command": command["command"],
            "compact_bytes": len(compact.encode("utf-8")),
            "default_bytes": len(default.encode("utf-8")),
        }
        sizes.append(row)
        if row["compact_bytes"] > 4096:
            cases.append(
                {
                    "name": f"{name}-{index}",
                    "recorded_command": command["command"],
                    "raw": default,
                    "wire_bytes": row["default_bytes"],
                }
            )
    replies = []
    for row in session:
        response = row.get("response", {})
        if response.get("id") not in requests:
            continue
        for content in response.get("result", {}).get("content", []):
            if content.get("type") != "text":
                continue
            raw = content["text"]
            decoded = json.loads(raw)
            compact = json.dumps(
                decoded, separators=(",", ":"), ensure_ascii=True, allow_nan=False
            )
            req = requests[response["id"]]
            replies.append(
                {
                    "id": response["id"],
                    "command": req["arguments"].get("command", req["name"]),
                    "raw_bytes": len(raw.encode("utf-8")),
                    "compact_bytes": len(compact.encode("utf-8")),
                }
            )
    if not sizes or not replies:
        raise ValueError("Missing catalog commands or responses")
    return {
        "name": name,
        "command_count": len(sizes),
        "request_count": len(requests),
        "max_compact_request": max(x["compact_bytes"] for x in sizes),
        "max_default_request": max(x["default_bytes"] for x in sizes),
        "compact_over_v1": sum(x["compact_bytes"] > 4096 for x in sizes),
        "default_over_v1": sum(x["default_bytes"] > 4096 for x in sizes),
        "max_raw_reply": max(x["raw_bytes"] for x in replies),
        "max_compact_reply": max(x["compact_bytes"] for x in replies),
        "commands": sizes,
        "replies": replies,
    }, cases


def verify_report(report: dict, data: dict, identity: dict) -> None:
    """Validate the payload audit report against the recorded data and guest identity."""
    if (
        report["runtime_revision"] != identity["runtime_revision"]
        or report["guest_sha256"] != identity["sha256"]
        or report["forge_revision"] != identity["forge_revision"]
        or report["probe_recovery"] is not True
        or report["scope"] != "generic callback only; no CAD"
        or report["request_limit"] != 4096
        or report["reply_limit"] != 65536
    ):
        raise ValueError("Invalid payload evidence identity")
    expected = [
        ("request-at-limit", 4096, 2, "guest_failed", 1, 1),
        ("request-over-limit", 4097, 2, "limit_exceeded", 0, 0),
        ("reply-at-limit", 2, 65536, "guest_failed", 1, 1),
        ("reply-over-limit", 2, 65537, "limit_exceeded", 1, 0),
    ] + [
        (case["name"], case["wire_bytes"], 2, "limit_exceeded", 0, 0)
        for case in data["cases"]
    ]
    keys = (
        "name",
        "wire_request_bytes",
        "planned_reply_bytes",
        "status",
        "dispatched",
        "delivered",
    )
    if [tuple(row[k] for k in keys) for row in report["cases"]] != expected:
        raise ValueError("Payload boundary cases differ from expected")
    opt = report["opt_in"]
    if opt["request_limit"] != 16384 or opt["probe_recovery"] is not True:
        raise ValueError("Missing opt-in boundary/recovery evidence")
    opt_expected = [
        ("opt-request-4097", 4097, 2, "guest_failed", 1, 1),
        ("opt-request-16384", 16384, 2, "guest_failed", 1, 1),
        ("opt-request-16385", 16385, 2, "limit_exceeded", 0, 0),
        ("opt-reply-65536", 2, 65536, "guest_failed", 1, 1),
        ("opt-reply-65537", 2, 65537, "limit_exceeded", 1, 0),
        (
            "opt-duplicate-key",
            len('{"p":"' + "x" * 5000 + '","p":1}'),
            2,
            "invalid_transport",
            0,
            0,
        ),
        (
            "opt-json-depth",
            len('{"p":' + "[" * 40 + '"' + "x" * 5000 + '"' + "]" * 40 + "}"),
            2,
            "invalid_transport",
            0,
            0,
        ),
    ] + [
        ("opt-" + case["name"], case["wire_bytes"], 2, "guest_failed", 1, 1)
        for case in data["cases"]
    ]
    opt_expected.append(("opt-aggregate", 4097, 2, "limit_exceeded", 0, 0))
    if [tuple(row[k] for k in keys) for row in opt["cases"]] != opt_expected:
        raise ValueError("Opt-in boundary cases differ from expected")
    for row in report["cases"] + opt["cases"]:
        events = row["events"]
        if (
            row["attempted"] != 1
            or row["handler_calls"] != row["dispatched"]
            or [e["sequence"] for e in events] != list(range(1, len(events) + 1))
            or any(
                e["correlation_id"] != row["name"] or e["payload"] is not None
                for e in events
            )
            or len({e["run_id"] for e in events}) != 1
            or events[0]["kind"] != "run.started"
            or events[-1]["kind"] != "run.failed"
        ):
            raise ValueError("Invalid boundary event evidence")
        limit = 16384 if row["name"].startswith("opt-") else 4096
        started = events[0]["details"]
        attempts = [event for event in events if event["kind"] == "command.attempt"]
        terminals = [
            event
            for event in events
            if event["kind"] in ("command.response", "command.error")
        ]
        if (
            len(attempts) != 1
            or len(terminals) != 1
            or started["max_request_bytes"] != limit
            or started["max_reply_bytes"] != 65536
            or started["max_command_name_bytes"] != 64
            or started["max_exchange_bytes"]
            != (4096 if row["name"] == "opt-aggregate" else 16 * 1024 * 1024)
        ):
            raise ValueError("Invalid effective payload limits or attempt count")
        declared = attempts[0]["details"]
        if (
            declared
            != {
                "declared_name_bytes": len("future.payload"),
                "declared_request_bytes": row["wire_request_bytes"],
                "declared_reply_capacity_bytes": 65536,
                "request_limit_bytes": limit,
            }
            or attempts[0]["command"] is not None
            or attempts[0]["call_id"] != terminals[0]["call_id"]
        ):
            raise ValueError("Invalid untrusted declared lengths")
        rejection = (
            None
            if row["delivered"]
            else "reply_serialization_limit"
            if row["planned_reply_bytes"] > 65536
            else "request_json"
            if row["name"] in ("opt-duplicate-key", "opt-json-depth")
            else "aggregate_quota"
            if row["name"] == "opt-aggregate"
            else "boundary_quota"
        )
        if terminals[0]["details"]["rejection"] != rejection:
            raise ValueError("Unexpected transport rejection classification")
        if rejection == "boundary_quota" and (
            row["request_bytes"] or row["response_bytes"]
        ):
            raise ValueError("Pre-decode rejection was charged as verified bytes")
        if rejection == "reply_serialization_limit" and row["response_bytes"]:
            raise ValueError("Bounded serialization reported unobserved reply bytes")
        if row["delivered"] and (
            row["request_bytes"] != row["wire_request_bytes"]
            or row["response_bytes"] != row["planned_reply_bytes"]
        ):
            raise ValueError("Delivered payload size changed")
